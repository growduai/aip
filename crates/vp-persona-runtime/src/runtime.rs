//! 人格运行时。
//!
//! 依据 `docs/kernel.md` §4.1：人格运行时负责契约加载、版本解析、约束生成、
//! 属性优先级处理、一致性检查与版本快照；**不负责**知识检索、记忆提取、
//! 直接调用模型与自动发布人格。

use std::collections::BTreeMap;

use vp_domain::persona::{
    AssetKind, ContractError, PersonaAsset, PersonaContract, PersonaRelease,
};
use vp_domain::ports::{PersonaRepository, RepositoryError};

use crate::anchor::{check_output, ConsistencyReport};
use crate::context::PersonaRuntimeContext;
use crate::policy::PersonaLoadPolicy;

/// 人格运行时错误。
#[derive(Debug, thiserror::Error)]
pub enum PersonaError {
    #[error("仓储错误：{0}")]
    Repository(#[from] RepositoryError),

    #[error("契约不合法：{0}")]
    Contract(#[from] ContractError),

    #[error("找不到人格发布版本：{0}")]
    ReleaseNotFound(String),

    #[error("数字人 {0} 还没有生效的人格版本")]
    NoActiveRelease(String),

    #[error("发布版本 {release_id} 引用的资产缺失：{kind:?} v{version}")]
    AssetMissing {
        release_id: String,
        kind: AssetKind,
        version: i64,
    },

    #[error("发布版本 {release_id} 引用的资产与发布记录不一致：{kind:?} v{version}")]
    ChecksumMismatch {
        release_id: String,
        kind: AssetKind,
        version: i64,
    },

    #[error("发布版本 {0} 没有覆盖全部四类资产")]
    IncompleteRelease(String),
}

/// 人格运行时。
///
/// 只依赖 `vp_domain::ports` 的仓储接口，不接触具体存储实现
/// （`docs/kernel.md` §8.1 约束 3）。
pub struct PersonaRuntime<'a> {
    repo: &'a dyn PersonaRepository,
    policy: PersonaLoadPolicy,
}

impl<'a> PersonaRuntime<'a> {
    /// 使用默认加载策略。
    pub fn new(repo: &'a dyn PersonaRepository) -> Self {
        Self {
            repo,
            policy: PersonaLoadPolicy::default(),
        }
    }

    /// 使用自定义加载策略。
    pub fn with_policy(repo: &'a dyn PersonaRepository, policy: PersonaLoadPolicy) -> Self {
        Self { repo, policy }
    }

    /// 加载当前生效的人格版本。
    pub fn load_active(
        &self,
        person_id: &str,
        task_type: &str,
    ) -> Result<PersonaRuntimeContext, PersonaError> {
        let release = self
            .repo
            .latest_released(person_id)?
            .ok_or_else(|| PersonaError::NoActiveRelease(person_id.to_string()))?;
        self.build_context(&release, task_type)
    }

    /// 加载指定人格版本。
    ///
    /// 任务可以显式指定版本：执行期间锁定该版本，
    /// 人格后续如何变化都不影响这次任务（`docs/kernel.md` §7.3）。
    pub fn load_release(
        &self,
        release_id: &str,
        task_type: &str,
    ) -> Result<PersonaRuntimeContext, PersonaError> {
        let release = self
            .repo
            .load_release(release_id)?
            .ok_or_else(|| PersonaError::ReleaseNotFound(release_id.to_string()))?;
        self.build_context(&release, task_type)
    }

    /// 检查产出是否违反人格约束。
    ///
    /// 依据 `docs/kernel.md` §2.1.3 第 6 条：人格运行时要对执行结果
    /// 做一致性检查——这一步以前只写在文档里，运行时没人真的调它。
    ///
    /// 机械能判定的只有禁语：红线与安全约束是自然语言原则，
    /// 交给评测集与人工审核（见 `anchor::check_output` 的说明）。
    ///
    /// 用契约的**全量**快照来查：禁语属于恒定加载层，
    /// 任何任务类型都在场（`policy::ALWAYS_LOADED`）。
    pub fn 检查产出(
        &self,
        上下文: &PersonaRuntimeContext,
        产出: &str,
    ) -> ConsistencyReport {
        check_output(&上下文.contract, 产出)
    }

    /// 解析发布版本对应的契约。
    ///
    /// 按发布记录逐类取出资产，并核对校验和：
    /// 资产在发布之后被改动过，就不能当作这份发布版本的内容。
    pub fn parse_release(&self, release: &PersonaRelease) -> Result<PersonaContract, PersonaError> {
        let mut assets: BTreeMap<AssetKind, PersonaAsset> = BTreeMap::new();

        for item in &release.items {
            let asset = self
                .repo
                .load_asset(&release.person_id, item.asset_kind, item.asset_version)?
                .ok_or(PersonaError::AssetMissing {
                    release_id: release.release_id.clone(),
                    kind: item.asset_kind,
                    version: item.asset_version,
                })?;

            if asset.checksum() != item.checksum {
                return Err(PersonaError::ChecksumMismatch {
                    release_id: release.release_id.clone(),
                    kind: item.asset_kind,
                    version: item.asset_version,
                });
            }

            assets.insert(item.asset_kind, asset);
        }

        let mut contract = PersonaContract {
            schema_version: vp_domain::persona::SUPPORTED_SCHEMA_VERSION.to_string(),
            person_id: release.person_id.clone(),
            ..Default::default()
        };

        for kind in AssetKind::all() {
            let asset = assets.get(&kind).ok_or_else(|| {
                PersonaError::IncompleteRelease(release.release_id.clone())
            })?;
            match kind {
                AssetKind::Identity => {
                    contract.identity = asset.as_identity().cloned().unwrap_or_default()
                }
                AssetKind::Tone => contract.tone = asset.as_tone().cloned().unwrap_or_default(),
                AssetKind::Stance => contract.stance = asset.as_stance().cloned().unwrap_or_default(),
                AssetKind::Taste => contract.taste = asset.as_taste().cloned().unwrap_or_default(),
            }
        }

        contract.validate()?;
        Ok(contract)
    }

    /// 组装运行时上下文。
    fn build_context(
        &self,
        release: &PersonaRelease,
        task_type: &str,
    ) -> Result<PersonaRuntimeContext, PersonaError> {
        let contract = self.parse_release(release)?;
        let loaded_fields = self.policy.fields_for(task_type);
        let redlines = contract.identity.redlines.clone();

        Ok(PersonaRuntimeContext {
            persona_id: contract.person_id.clone(),
            persona_release_id: release.release_id.clone(),
            contract,
            loaded_fields,
            redlines,
        })
    }
}
