//! 人格编排服务。
//!
//! 应用层通过仓储接口协调人格的编辑、发布、回滚与版本比较，
//! 并把人格版本固定到任务的执行上下文上。
//! 它**不直接依赖具体存储实现**（`docs/kernel.md` §8.1 约束 3）。

use vp_domain::persona::{
    AssetKind, AssetVersions, ContractError, PersonaContract, PersonaRelease, ReleaseError,
    ReleaseStatus,
};
use vp_domain::ports::{PersonaRepository, TaskRepository};
use vp_domain::task::TaskContextSnapshot;
use vp_persona_runtime::{
    check_drift, diff, DriftReport, FieldChange, PersonaAnchor, PersonaError as RuntimeError,
    PersonaRuntime, PersonaRuntimeContext,
};

/// 人格编排错误。
#[derive(Debug, thiserror::Error)]
pub enum PersonaError {
    #[error("人格运行时错误：{0}")]
    Runtime(#[from] RuntimeError),

    #[error("契约不合法：{0}")]
    Contract(#[from] ContractError),

    #[error("发布失败：{0}")]
    Release(#[from] ReleaseError),

    #[error("序列化失败：{0}")]
    Serialization(#[from] serde_json::Error),

    #[error("找不到人格发布版本：{0}")]
    ReleaseNotFound(String),

    #[error("不能回滚到草稿版本：{0}")]
    CannotRollbackToDraft(String),

    #[error("任务不能绑定草稿版本：{0}")]
    CannotBindDraft(String),

    #[error("发布版本 {0} 没有锚点快照")]
    NoAnchor(String),
}

/// 人格编排服务。
pub struct PersonaService<'a> {
    persona: &'a dyn PersonaRepository,
    tasks: &'a dyn TaskRepository,
}

impl<'a> PersonaService<'a> {
    pub fn new(persona: &'a dyn PersonaRepository, tasks: &'a dyn TaskRepository) -> Self {
        Self { persona, tasks }
    }

    /// 人格运行时。
    fn runtime(&self) -> PersonaRuntime<'_> {
        PersonaRuntime::new(self.persona)
    }

    /// 保存一份人格草稿。
    ///
    /// 草稿不影响当前发布版本：资产写入发布版本引用的具体版本，
    /// 发布版本以 `draft` 状态入库，不参与生效版本的判定。
    ///
    /// 四类资产各自独立版本化：只有内容变了的类别才升版本，
    /// 没变的类别沿用它现在的版本号（`docs/ui.md` §4.3.2）。
    pub fn save_draft(
        &self,
        contract: &PersonaContract,
        release_id: &str,
    ) -> Result<PersonaRelease, PersonaError> {
        contract.validate()?;

        let versions = self.next_asset_versions(contract)?;
        for kind in AssetKind::all() {
            let version = versions
                .get(&kind)
                .copied()
                .ok_or(PersonaError::Release(ReleaseError::MissingAssetVersion(kind)))?;
            self.persona
                .save_asset(&contract.person_id, kind, version, &contract.asset(kind))
                .map_err(RuntimeError::from)?;
        }

        let release = PersonaRelease::new_draft_with_versions(release_id, contract, &versions)?;
        self.persona
            .save_release(&release)
            .map_err(RuntimeError::from)?;
        Ok(release)
    }

    /// 发布一个人格版本。
    ///
    /// 发布必须留下两样东西：此前的生效版本（回滚目标）与锚点快照。
    pub fn publish(
        &self,
        release_id: &str,
        approved_by: &str,
        evaluation_id: &str,
    ) -> Result<PersonaRelease, PersonaError> {
        let mut release = self.release_of(release_id)?;
        let contract = self.runtime().parse_release(&release)?;

        if release.anchor_snapshot.is_none() {
            release.anchor_snapshot = Some(self.resolve_anchor_snapshot(&release.person_id, &contract)?);
        }

        if release.previous_release_id.is_none() {
            release.previous_release_id = self
                .persona
                .latest_released(&release.person_id)
                .map_err(RuntimeError::from)?
                .map(|current| current.release_id);
        }

        release.publish(approved_by, evaluation_id)?;
        self.persona
            .save_release(&release)
            .map_err(RuntimeError::from)?;
        Ok(release)
    }

    /// 回滚到指定版本。
    ///
    /// 回滚不是抹掉历史，而是用目标版本的资产重新发布一个新版本：
    /// 此前生效的版本被记为上一版本，旧版本本身仍然留在版本列表里。
    pub fn rollback(
        &self,
        target_release_id: &str,
        approved_by: &str,
        evaluation_id: &str,
    ) -> Result<PersonaRelease, PersonaError> {
        let target = self.release_of(target_release_id)?;

        if target.status == ReleaseStatus::Draft {
            return Err(PersonaError::CannotRollbackToDraft(
                target_release_id.to_string(),
            ));
        }

        let current = self
            .persona
            .latest_released(&target.person_id)
            .map_err(RuntimeError::from)?;

        let mut release = PersonaRelease::derive_from(
            self.derived_release_id(&target.person_id, &target.release_id)?,
            &target,
        );
        release.previous_release_id = current.map(|current| current.release_id);
        release.publish(approved_by, evaluation_id)?;

        self.persona
            .save_release(&release)
            .map_err(RuntimeError::from)?;
        Ok(release)
    }

    /// 列出该数字人的全部版本，按生效时间倒序。
    pub fn list_versions(&self, person_id: &str) -> Result<Vec<PersonaRelease>, PersonaError> {
        Ok(self
            .persona
            .list_releases(person_id)
            .map_err(RuntimeError::from)?)
    }

    /// 比较两个版本，返回发生变化的字段。
    pub fn compare_versions(
        &self,
        left_release_id: &str,
        right_release_id: &str,
    ) -> Result<Vec<FieldChange>, PersonaError> {
        let left = self.contract_of_release(left_release_id)?;
        let right = self.contract_of_release(right_release_id)?;
        Ok(diff(&left, &right))
    }

    /// 把人格版本固定到任务的执行上下文上。
    ///
    /// 任务启动时调用一次；此后人格怎么发布、回滚，都不影响这次任务。
    pub fn bind_task_version(
        &self,
        snapshot: &mut TaskContextSnapshot,
        release_id: &str,
    ) -> Result<(), PersonaError> {
        let release = self.release_of(release_id)?;

        if release.status == ReleaseStatus::Draft {
            return Err(PersonaError::CannotBindDraft(release_id.to_string()));
        }

        snapshot.persona_release_id = release.release_id;
        self.tasks
            .save_context(snapshot)
            .map_err(RuntimeError::from)?;
        Ok(())
    }

    /// 当前生效版本的人格运行上下文。
    pub fn active_context(
        &self,
        person_id: &str,
        task_type: &str,
    ) -> Result<PersonaRuntimeContext, PersonaError> {
        Ok(self.runtime().load_active(person_id, task_type)?)
    }

    /// 指定版本的人格运行上下文。
    pub fn release_context(
        &self,
        release_id: &str,
        task_type: &str,
    ) -> Result<PersonaRuntimeContext, PersonaError> {
        Ok(self.runtime().load_release(release_id, task_type)?)
    }

    /// 某个发布版本相对锚点的漂移。
    pub fn drift_against_anchor(&self, release_id: &str) -> Result<DriftReport, PersonaError> {
        let release = self.release_of(release_id)?;
        let contract = self.runtime().parse_release(&release)?;

        let snapshot = release
            .anchor_snapshot
            .ok_or_else(|| PersonaError::NoAnchor(release_id.to_string()))?;
        let anchor = PersonaAnchor::from_snapshot(&snapshot)?;

        Ok(check_drift(&anchor, &contract))
    }

    /// 当前生效的发布版本。
    pub fn active_release(&self, person_id: &str) -> Result<Option<PersonaRelease>, PersonaError> {
        Ok(self
            .persona
            .latest_released(person_id)
            .map_err(RuntimeError::from)?)
    }

    /// 发布版本对应的契约。
    pub fn contract_of_release(&self, release_id: &str) -> Result<PersonaContract, PersonaError> {
        let release = self.release_of(release_id)?;
        Ok(self.runtime().parse_release(&release)?)
    }

    /// 读取发布版本。
    fn release_of(&self, release_id: &str) -> Result<PersonaRelease, PersonaError> {
        self.persona
            .load_release(release_id)
            .map_err(RuntimeError::from)?
            .ok_or_else(|| PersonaError::ReleaseNotFound(release_id.to_string()))
    }

    /// 逐类资产的下一个版本号。
    ///
    /// 内容没变的类别沿用它现在的版本号——改动一类资产不该牵动其他三类
    /// （`docs/ui.md` §4.3.2「每类资产独立保存与独立版本化」）。
    /// 比对的是内容校验和：内容一样就是同一版，不因为又点了一次保存而升版。
    fn next_asset_versions(
        &self,
        contract: &PersonaContract,
    ) -> Result<AssetVersions, PersonaError> {
        let mut versions = AssetVersions::new();

        for kind in AssetKind::all() {
            let 现在的 = self
                .persona
                .latest_asset_version(&contract.person_id, kind)
                .map_err(RuntimeError::from)?;
            let 新内容 = contract.asset(kind);

            let 内容没变 = match 现在的 {
                Some(version) => self
                    .persona
                    .load_asset(&contract.person_id, kind, version)
                    .map_err(RuntimeError::from)?
                    .is_some_and(|旧内容| 旧内容.checksum() == 新内容.checksum()),
                None => false,
            };

            let version = match (现在的, 内容没变) {
                (Some(version), true) => version,
                (Some(version), false) => version + 1,
                (None, _) => 1,
            };
            versions.insert(kind, version);
        }

        Ok(versions)
    }

    /// 锚点快照：沿用当前生效版本的锚点；没有则由本次确立。
    fn resolve_anchor_snapshot(
        &self,
        person_id: &str,
        contract: &PersonaContract,
    ) -> Result<String, PersonaError> {
        if let Some(current) = self
            .persona
            .latest_released(person_id)
            .map_err(RuntimeError::from)?
        {
            if let Some(snapshot) = current.anchor_snapshot {
                return Ok(snapshot);
            }
        }
        Ok(PersonaAnchor::from_contract(contract).to_snapshot()?)
    }

    /// 回滚派生出的版本标识。
    fn derived_release_id(
        &self,
        person_id: &str,
        target_release_id: &str,
    ) -> Result<String, PersonaError> {
        let count = self
            .persona
            .list_releases(person_id)
            .map_err(RuntimeError::from)?
            .len()
            + 1;
        Ok(format!("{target_release_id}-rollback-{count}"))
    }
}
