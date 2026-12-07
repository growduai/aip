//! 人格发布版本。
//!
//! 依据 `docs/kernel.md` §6.1 / §7.3：发布版本不可变；发布必须绑定评测记录
//! 与审批人，并保留明确的回滚目标。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::change_level::AssetKind;
use super::contract::{AssetVersions, ContractError, PersonaContract};

/// 发布版本状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseStatus {
    Draft,
    Released,
    Archived,
}

/// 发布版本引用的单个资产版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseItem {
    pub asset_kind: AssetKind,
    pub asset_id: String,
    pub asset_version: i64,
    /// 资产内容校验和，用于定位是哪一类资产发生了变化。
    pub checksum: String,
}

/// 发布相关错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReleaseError {
    #[error("契约校验未通过：{0}")]
    InvalidContract(#[from] ContractError),
    #[error("发布版本缺少资产：{0:?}")]
    MissingAsset(AssetKind),
    #[error("发布版本没有给 {0:?} 指版本号")]
    MissingAssetVersion(AssetKind),
    #[error("发布必须记录审批人")]
    EmptyApprover,
    #[error("发布必须绑定评测记录")]
    EmptyEvaluation,
    #[error("只有草稿状态的发布版本可以发布，当前为 {0:?}")]
    NotDraft(ReleaseStatus),
}

/// 不可变的人格发布版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonaRelease {
    pub release_id: String,
    pub person_id: String,
    pub status: ReleaseStatus,
    /// 回滚目标。自动发布的前置条件之一是「有明确回滚目标」。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_release_id: Option<String>,
    /// Persona Anchor 快照。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor_snapshot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evaluation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_by: Option<String>,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at: Option<DateTime<Utc>>,
    pub items: Vec<ReleaseItem>,
}

impl PersonaRelease {
    /// 由契约创建一份草稿发布版本。
    pub fn new_draft(
        release_id: impl Into<String>,
        contract: &PersonaContract,
    ) -> Result<Self, ReleaseError> {
        Self::new_draft_with_version(release_id, contract, 1)
    }

    /// 由契约创建一份草稿发布版本，四类资产引用同一个版本号。
    ///
    /// 只在「四类资产恰好同版本」时用得上——首装时四类都是第 1 版。
    /// 版本号各自独立之后，逐类指定的入口是 `new_draft_with_versions`。
    pub fn new_draft_with_version(
        release_id: impl Into<String>,
        contract: &PersonaContract,
        asset_version: i64,
    ) -> Result<Self, ReleaseError> {
        let versions = AssetKind::all()
            .into_iter()
            .map(|kind| (kind, asset_version))
            .collect();
        Self::new_draft_with_versions(release_id, contract, &versions)
    }

    /// 由契约创建一份草稿发布版本，逐类指定引用的资产版本。
    ///
    /// 四类资产各自独立版本化：一个发布版本引用的是四类资产各自的
    /// 某一版，不是四类共用的某一版（`docs/ui.md` §4.3.2）。
    pub fn new_draft_with_versions(
        release_id: impl Into<String>,
        contract: &PersonaContract,
        versions: &AssetVersions,
    ) -> Result<Self, ReleaseError> {
        contract.validate()?;

        let mut items = Vec::with_capacity(AssetKind::all().len());
        for kind in AssetKind::all() {
            let version = versions
                .get(&kind)
                .copied()
                .ok_or(ReleaseError::MissingAssetVersion(kind))?;
            items.push(ReleaseItem {
                asset_kind: kind,
                asset_id: format!("{}:{}:{version}", contract.person_id, kind.as_str()),
                asset_version: version,
                checksum: contract.asset(kind).checksum(),
            });
        }

        Ok(Self {
            release_id: release_id.into(),
            person_id: contract.person_id.clone(),
            status: ReleaseStatus::Draft,
            previous_release_id: None,
            anchor_snapshot: None,
            evaluation_id: None,
            approved_by: None,
            created_at: Utc::now(),
            published_at: None,
            items,
        })
    }

    /// 发布该版本。
    pub fn publish(
        &mut self,
        approved_by: &str,
        evaluation_id: &str,
    ) -> Result<(), ReleaseError> {
        if self.status != ReleaseStatus::Draft {
            return Err(ReleaseError::NotDraft(self.status));
        }
        if approved_by.trim().is_empty() {
            return Err(ReleaseError::EmptyApprover);
        }
        if evaluation_id.trim().is_empty() {
            return Err(ReleaseError::EmptyEvaluation);
        }
        for kind in AssetKind::all() {
            if !self.items.iter().any(|i| i.asset_kind == kind) {
                return Err(ReleaseError::MissingAsset(kind));
            }
        }

        self.approved_by = Some(approved_by.to_string());
        self.evaluation_id = Some(evaluation_id.to_string());
        self.published_at = Some(Utc::now());
        self.status = ReleaseStatus::Released;
        Ok(())
    }

    /// 明确的回滚目标。自动发布要求此处非空。
    pub fn rollback_target(&self) -> Option<&str> {
        self.previous_release_id.as_deref()
    }

    /// 以同样的资产派生一个新版本。
    ///
    /// 用于回滚：回滚不是抹掉历史，而是用目标版本的资产重新发布一个新版本。
    /// 锚点快照随源版本一并带过去——锚点是历史基准，不能在回滚时被重置。
    pub fn derive_from(release_id: impl Into<String>, source: &PersonaRelease) -> Self {
        Self {
            release_id: release_id.into(),
            person_id: source.person_id.clone(),
            status: ReleaseStatus::Draft,
            previous_release_id: None,
            anchor_snapshot: source.anchor_snapshot.clone(),
            evaluation_id: None,
            approved_by: None,
            created_at: Utc::now(),
            published_at: None,
            items: source.items.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persona::{Identity, Taste, Tone};

    fn 契约() -> PersonaContract {
        PersonaContract {
            person_id: "p-1".into(),
            identity: Identity {
                display_name: "Growdu".into(),
                positioning: "技术型数字人".into(),
                redlines: vec!["不编造技术事实".into()],
                ..Default::default()
            },
            tone: Tone {
                language: "zh-CN".into(),
                ..Default::default()
            },
            taste: Taste {
                topics: vec!["数据库内核".into()],
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn 校验和是确定的() {
        let c = 契约();
        let a = PersonaRelease::new_draft("r1", &c).unwrap();
        let b = PersonaRelease::new_draft("r2", &c).unwrap();
        let checksums = |r: &PersonaRelease| -> Vec<String> {
            r.items.iter().map(|i| i.checksum.clone()).collect()
        };
        assert_eq!(checksums(&a), checksums(&b));
    }

    #[test]
    fn 内容变化会改变校验和() {
        let mut c = 契约();
        let before = PersonaRelease::new_draft("r1", &c).unwrap();
        c.taste.topics.push("分布式系统".into());
        let after = PersonaRelease::new_draft("r2", &c).unwrap();

        let taste_before = before
            .items
            .iter()
            .find(|i| i.asset_kind == AssetKind::Taste)
            .unwrap()
            .checksum
            .clone();
        let taste_after = after
            .items
            .iter()
            .find(|i| i.asset_kind == AssetKind::Taste)
            .unwrap()
            .checksum
            .clone();
        assert_ne!(taste_before, taste_after);
    }

    #[test]
    fn 已发布的版本不能再次发布() {
        let c = 契约();
        let mut r = PersonaRelease::new_draft("r1", &c).unwrap();
        r.publish("human:owner", "eval-001").unwrap();
        assert!(matches!(
            r.publish("human:owner", "eval-002"),
            Err(ReleaseError::NotDraft(ReleaseStatus::Released))
        ));
    }

    #[test]
    fn 契约不合法时不能创建发布版本() {
        let mut c = 契约();
        c.identity.display_name.clear();
        assert!(PersonaRelease::new_draft("r1", &c).is_err());
    }

    #[test]
    fn 发布版本引用它自己声明的资产版本() {
        // 资产版本必须与创建时传入的一致：写成固定的 1 会让指向 v2 资产的
        // 发布版本实际引用 v1，解析时拿到的就是旧资产。
        let c = 契约();
        let release = PersonaRelease::new_draft_with_version("r1", &c, 2).expect("创建草稿");

        for item in &release.items {
            assert_eq!(item.asset_version, 2, "资产版本被写死了");
            assert!(item.asset_id.ends_with(":2"), "资产标识也应带上版本号");
        }
    }

    #[test]
    fn 四类资产各自引用自己的版本号() {
        // 四类资产独立版本化：发布版本引用的是逐类的版本号，
        // 不是四类共用的一个（`docs/ui.md` §4.3.2）。
        let c = 契约();
        let versions = AssetVersions::from([
            (AssetKind::Identity, 1),
            (AssetKind::Tone, 3),
            (AssetKind::Stance, 2),
            (AssetKind::Taste, 1),
        ]);
        let release = PersonaRelease::new_draft_with_versions("r1", &c, &versions).expect("创建草稿");

        let 版本 = |kind: AssetKind| {
            release
                .items
                .iter()
                .find(|item| item.asset_kind == kind)
                .expect("四类资产齐全")
                .asset_version
        };
        assert_eq!(版本(AssetKind::Identity), 1);
        assert_eq!(版本(AssetKind::Tone), 3);
        assert_eq!(版本(AssetKind::Stance), 2);
        assert_eq!(版本(AssetKind::Taste), 1);

        // 资产标识也得带上各自的版本号，否则装载时取不到那一版。
        let 语气 = release
            .items
            .iter()
            .find(|item| item.asset_kind == AssetKind::Tone)
            .expect("语气资产");
        assert!(
            语气.asset_id.ends_with(":3"),
            "资产标识应带上这一类自己的版本号：{}",
            语气.asset_id
        );
    }

    #[test]
    fn 少了某类的版本号就造不出发布版本() {
        // 少给一类版本号不能默默按 1 算——那会让发布版本引用到
        // 一份从来没存在过的资产组合。
        let c = 契约();
        let versions = AssetVersions::from([(AssetKind::Identity, 1)]);
        assert!(matches!(
            PersonaRelease::new_draft_with_versions("r1", &c, &versions),
            Err(ReleaseError::MissingAssetVersion(_))
        ));
    }
}
