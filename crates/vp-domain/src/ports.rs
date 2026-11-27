//! 仓储接口。
//!
//! 领域层定义接口，存储层提供实现（端口-适配器）。
//! 这样运行时只依赖 `vp-domain` 的接口，不依赖具体存储
//! （`kernel.md` §8.1 约束 3）。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::persona::{AssetKind, PersonaAsset, PersonaContract, PersonaRelease};
use crate::task::{Task, TaskContextSnapshot};

/// 数字人主体。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VPerson {
    pub person_id: String,
    pub display_name: String,
    pub positioning: String,
    pub instance_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// 仓储操作失败。
#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("存储层错误：{0}")]
    Storage(String),

    #[error("数据格式不合法：{0}")]
    InvalidData(String),

    #[error("人格契约不合法：{0}")]
    Contract(#[from] crate::persona::ContractError),

    #[error("找不到记录：{entity} {id}")]
    NotFound { entity: &'static str, id: String },
}

/// 数字人主体仓储。
pub trait PersonRepository {
    /// 新增或更新数字人。
    fn upsert_person(&self, person: &VPerson) -> Result<(), RepositoryError>;

    /// 按标识读取数字人。
    fn get_person(&self, person_id: &str) -> Result<Option<VPerson>, RepositoryError>;
}

/// 人格仓储。
pub trait PersonaRepository {
    /// 保存契约的四类资产。同一版本的四类资产整体覆盖写入。
    fn save_assets(
        &self,
        contract: &PersonaContract,
        version: i64,
    ) -> Result<(), RepositoryError>;

    /// 按版本还原完整人格契约。
    fn load_contract(
        &self,
        person_id: &str,
        version: i64,
    ) -> Result<Option<PersonaContract>, RepositoryError>;

    /// 按类别与版本读取单类资产。
    ///
    /// 四类资产各自独立版本化，发布版本按类别引用具体版本，
    /// 因此解析发布版本时必须能单独读出其中一类。
    fn load_asset(
        &self,
        person_id: &str,
        kind: AssetKind,
        version: i64,
    ) -> Result<Option<PersonaAsset>, RepositoryError>;

    /// 保存发布版本及其引用的资产条目。
    fn save_release(&self, release: &PersonaRelease) -> Result<(), RepositoryError>;

    /// 按标识读取发布版本。
    fn load_release(&self, release_id: &str) -> Result<Option<PersonaRelease>, RepositoryError>;

    /// 读取某个数字人当前生效的发布版本。
    fn latest_released(&self, person_id: &str) -> Result<Option<PersonaRelease>, RepositoryError>;

    /// 列出某个数字人的全部发布版本，按生效时间倒序。
    ///
    /// 草稿没有生效时间，按创建时间参与排序。
    fn list_releases(&self, person_id: &str) -> Result<Vec<PersonaRelease>, RepositoryError>;
}

/// 任务仓储。
pub trait TaskRepository {
    /// 保存任务主记录。
    fn save_task(&self, task: &Task) -> Result<(), RepositoryError>;

    /// 读取任务主记录。
    fn load_task(&self, task_id: &str) -> Result<Option<Task>, RepositoryError>;

    /// 保存任务的执行上下文快照。
    fn save_context(&self, snapshot: &TaskContextSnapshot) -> Result<(), RepositoryError>;

    /// 读取任务的执行上下文快照。
    fn load_context(&self, task_id: &str) -> Result<Option<TaskContextSnapshot>, RepositoryError>;
}
