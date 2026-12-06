//! 人格运行时的测试替身。
//!
//! 这里刻意不依赖任何存储实现：人格运行时只认 `vp_domain::ports` 里的
//! 仓储接口，换成任何实现都应当能工作。

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use vp_domain::persona::{
    AssetKind, AssetVersions, Identity, PersonaAsset, PersonaContract, PersonaRelease, Stance, Taste,
    Tone,
};
use vp_domain::ports::{PersonaRepository, RepositoryError};

/// 内存人格仓储。
pub struct 假人格仓储 {
    资产: RefCell<BTreeMap<(String, AssetKind, i64), PersonaAsset>>,
    发布版本: RefCell<BTreeMap<String, PersonaRelease>>,
    生效版本: RefCell<BTreeMap<String, String>>,
}

impl 假人格仓储 {
    pub fn new() -> Self {
        Self {
            资产: RefCell::new(BTreeMap::new()),
            发布版本: RefCell::new(BTreeMap::new()),
            生效版本: RefCell::new(BTreeMap::new()),
        }
    }

    /// 指定某个数字人的当前生效版本。
    pub fn 设生效版本(&self, person_id: &str, release_id: &str) {
        self.生效版本
            .borrow_mut()
            .insert(person_id.to_string(), release_id.to_string());
    }

    /// 直接塞入一份资产，用于构造「资产内容被改过」的场景。
    pub fn 塞资产(&self, person_id: &str, kind: AssetKind, version: i64, asset: PersonaAsset) {
        self.资产
            .borrow_mut()
            .insert((person_id.to_string(), kind, version), asset);
    }

    /// 删掉一份资产，用于构造「资产缺失」的场景。
    pub fn 删资产(&self, person_id: &str, kind: AssetKind, version: i64) {
        self.资产
            .borrow_mut()
            .remove(&(person_id.to_string(), kind, version));
    }

    /// 把契约的四类资产都存到同一个版本上。
    ///
    /// 多数用例要的是「四类资产齐了」，不是「四类各是第几版」；
    /// 逐类版本化的用例自己调 `save_asset`。
    pub fn 保存资产(&self, contract: &PersonaContract, version: i64) {
        for kind in AssetKind::all() {
            self.save_asset(&contract.person_id, kind, version, &contract.asset(kind))
                .expect("保存资产");
        }
    }
}

impl Default for 假人格仓储 {
    fn default() -> Self {
        Self::new()
    }
}

impl PersonaRepository for 假人格仓储 {
    fn save_asset(
        &self,
        person_id: &str,
        kind: AssetKind,
        version: i64,
        asset: &PersonaAsset,
    ) -> Result<(), RepositoryError> {
        self.资产
            .borrow_mut()
            .insert((person_id.to_string(), kind, version), asset.clone());
        Ok(())
    }

    fn latest_asset_version(
        &self,
        person_id: &str,
        kind: AssetKind,
    ) -> Result<Option<i64>, RepositoryError> {
        let 资产 = self.资产.borrow();
        Ok(资产
            .keys()
            .filter(|(person, k, _)| person == person_id && *k == kind)
            .map(|(_, _, version)| *version)
            .max())
    }

    fn load_contract(
        &self,
        person_id: &str,
        versions: &AssetVersions,
    ) -> Result<Option<PersonaContract>, RepositoryError> {
        let 资产 = self.资产.borrow();
        let get = |kind: AssetKind| {
            versions.get(&kind).and_then(|version| {
                资产
                    .get(&(person_id.to_string(), kind, *version))
                    .cloned()
            })
        };
        let (Some(identity), Some(tone), Some(stance), Some(taste)) = (
            get(AssetKind::Identity),
            get(AssetKind::Tone),
            get(AssetKind::Stance),
            get(AssetKind::Taste),
        ) else {
            return Ok(None);
        };

        Ok(Some(PersonaContract {
            schema_version: "1.0".to_string(),
            person_id: person_id.to_string(),
            identity: identity.as_identity().cloned().unwrap_or_default(),
            tone: tone.as_tone().cloned().unwrap_or_default(),
            stance: stance.as_stance().cloned().unwrap_or_default(),
            taste: taste.as_taste().cloned().unwrap_or_default(),
        }))
    }

    fn load_asset(
        &self,
        person_id: &str,
        kind: AssetKind,
        version: i64,
    ) -> Result<Option<PersonaAsset>, RepositoryError> {
        Ok(self
            .资产
            .borrow()
            .get(&(person_id.to_string(), kind, version))
            .cloned())
    }

    fn save_release(&self, release: &PersonaRelease) -> Result<(), RepositoryError> {
        self.发布版本
            .borrow_mut()
            .insert(release.release_id.clone(), release.clone());
        Ok(())
    }

    fn load_release(&self, release_id: &str) -> Result<Option<PersonaRelease>, RepositoryError> {
        Ok(self.发布版本.borrow().get(release_id).cloned())
    }

    fn latest_released(&self, person_id: &str) -> Result<Option<PersonaRelease>, RepositoryError> {
        let release_id = self.生效版本.borrow().get(person_id).cloned();
        match release_id {
            Some(id) => self.load_release(&id),
            None => Ok(None),
        }
    }

    fn list_releases(&self, person_id: &str) -> Result<Vec<PersonaRelease>, RepositoryError> {
        let mut items: Vec<PersonaRelease> = self
            .发布版本
            .borrow()
            .values()
            .filter(|release| release.person_id == person_id)
            .cloned()
            .collect();
        items.sort_by_key(|项| std::cmp::Reverse(项.created_at));
        Ok(items)
    }
}

/// 一份完整的人格契约。
pub fn 契约() -> PersonaContract {
    PersonaContract {
        schema_version: "1.0".into(),
        person_id: "v-people-growdu".into(),
        identity: Identity {
            display_name: "Growdu".into(),
            positioning: "技术型数字人".into(),
            background: Some("长期从事数据库内核研究".into()),
            audience: vec!["数据库工程师".into()],
            redlines: vec!["不编造技术事实".into()],
        },
        tone: Tone {
            language: "zh-CN".into(),
            style: vec!["准确".into()],
            preferences: vec!["先给结论，再解释机制".into()],
            forbidden_phrases: vec!["未经证实的绝对化宣传".into()],
            vocabulary: Default::default(),
            output_format: Some("markdown".into()),
        },
        stance: Stance {
            traits: vec!["严谨".into()],
            temperament: vec!["冷静".into()],
            values: vec!["先保真，再润色".into()],
            principles: vec!["区分事实、推断和观点".into()],
            decision_rules: vec!["证据不足时明确表达不确定性".into()],
            allowed_behaviors: vec!["解释技术机制".into()],
            forbidden_behaviors: vec!["代替用户作决策承诺".into()],
            uncertainty_policy: Some("明确说明不确定的部分".into()),
            safety_constraints: vec!["不输出可被直接利用的漏洞细节".into()],
        },
        taste: Taste {
            topics: vec!["数据库内核".into()],
            formats: vec!["技术文章".into()],
            aesthetic: vec!["结构清晰".into()],
            preferred_models: vec!["claude-sonnet".into()],
            preferred_tools: vec!["ripgrep".into()],
            modality_preferences: Default::default(),
        },
    }
}
