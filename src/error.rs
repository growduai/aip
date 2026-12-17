//! 统一错误模型（detailed-design §16）：类别码 + 用户文案 + hint + 退出码。

#[derive(Debug, thiserror::Error)]
pub enum VpeopleError {
    #[error("工作区已初始化：{0}（如需接管旧数据请使用 --adopt）")]
    WorkspaceExists(String),

    #[error("工作区未找到：{0}（先运行 `vp workspace init` 或用 --workspace 指定路径）")]
    WorkspaceMissing(String),

    #[error("Person 未找到：{0}")]
    PersonMissing(String),

    #[error("用法错误：{0}")]
    Usage(String),

    #[error("数据库错误：{0}")]
    Db(#[from] sqlx::Error),

    #[error("迁移失败：{0}")]
    Migrate(#[from] sqlx::migrate::MigrateError),

    #[error("IO 错误：{0}")]
    Io(#[from] std::io::Error),

    #[error("数据错误：{0}")]
    Json(#[from] serde_json::Error),
}

impl VpeopleError {
    /// E_* 类别码（detailed-design §6.5/§16）。
    pub fn code(&self) -> &'static str {
        match self {
            VpeopleError::WorkspaceExists(_) => "E_WORKSPACE_EXISTS",
            VpeopleError::WorkspaceMissing(_) => "E_WORKSPACE_MISSING",
            VpeopleError::PersonMissing(_) => "E_PERSON_MISSING",
            VpeopleError::Usage(_) => "E_USAGE",
            VpeopleError::Db(_) => "E_DB",
            VpeopleError::Migrate(_) => "E_DB",
            VpeopleError::Io(_) => "E_IO",
            VpeopleError::Json(_) => "E_INVALID_INPUT",
        }
    }

    /// 退出码（detailed-design §14.2）：2 用法；3 输入校验；1 其他内部错误。
    pub fn exit_code(&self) -> i32 {
        match self {
            VpeopleError::Usage(_) => 2,
            VpeopleError::WorkspaceExists(_)
            | VpeopleError::WorkspaceMissing(_)
            | VpeopleError::PersonMissing(_) => 3,
            _ => 1,
        }
    }

    pub fn hint(&self) -> Option<&'static str> {
        match self {
            VpeopleError::WorkspaceExists(_) => Some("查看现有工作区：vp workspace status"),
            VpeopleError::WorkspaceMissing(_) => Some("初始化：vp workspace init"),
            _ => None,
        }
    }
}

pub type Result<T> = std::result::Result<T, VpeopleError>;
