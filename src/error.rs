//! 统一错误模型（detailed-design §16）：类别码 + 用户文案 + hint + 退出码。

#[derive(Debug, thiserror::Error)]
pub enum AipError {
    #[error("工作区已初始化：{0}（如需接管旧数据请使用 --adopt）")]
    WorkspaceExists(String),

    #[error("工作区未找到：{0}（先运行 `aip workspace init` 或用 --workspace 指定路径）")]
    WorkspaceMissing(String),

    #[error("Person 未找到：{0}")]
    PersonMissing(String),

    #[error("会话未找到：{0}")]
    ConversationMissing(String),

    #[error("文档未找到：{0}")]
    DocumentMissing(String),

    #[error("冲突：{0}")]
    Conflict(String),

    #[error("策略拒绝：{0}")]
    PolicyDenied(String),

    #[error("媒体通道错误 [{code}]：{message}")]
    Media { code: &'static str, message: String },

    #[error("配置缺失：{0}")]
    ConfigMissing(String),

    // —— 设计文档已引用的失败模式（detailed-design §5.2/§6.1/§13.3/§14.4）——
    #[error("分支已存在：{0}")]
    BranchExists(String),
    #[error("标签已存在：{0}")]
    TagExists(String),
    #[error("工作区有未提交变更：{0}")]
    DirtyWorktree(String),
    #[error("无发布人格契约：{0}")]
    NoPersona(String),
    #[error("导入包无效：{0}")]
    ImportInvalid(String),
    #[error("该流程需要交互确认（非 TTY 环境）：{0}")]
    InteractiveRequired(String),

    #[error("另一个写操作进行中（{0}）；请等待其结束后再试")]
    Busy(String),

    #[error("路径逃逸授权目录：{0}")]
    PathEscaped(String),

    #[error("格式不允许：{0}")]
    FormatNotAllowed(String),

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

    #[error("对象缺失：{0}")]
    ObjectMissing(String),

    #[error("对象校验失败（{hash}）：实际哈希 {actual}")]
    ObjectCorrupt { hash: String, actual: String },

    #[error("{0}")]
    Model(#[from] crate::ports::chat_model::ModelError),
}

impl AipError {
    /// E_* 类别码（detailed-design §6.5/§16）。
    pub fn code(&self) -> &'static str {
        match self {
            AipError::WorkspaceExists(_) => "E_WORKSPACE_EXISTS",
            AipError::WorkspaceMissing(_) => "E_WORKSPACE_MISSING",
            AipError::PersonMissing(_) => "E_PERSON_MISSING",
            AipError::ConversationMissing(_) => "E_CONVERSATION_MISSING",
            AipError::DocumentMissing(_) => "E_DOCUMENT_MISSING",
            AipError::Conflict(_) => "E_CONFLICT",
            AipError::PolicyDenied(_) => "E_POLICY_DENIED",
            AipError::BranchExists(_) => "E_BRANCH_EXISTS",
            AipError::TagExists(_) => "E_TAG_EXISTS",
            AipError::DirtyWorktree(_) => "E_DIRTY_WORKTREE",
            AipError::NoPersona(_) => "E_NO_PERSONA",
            AipError::ImportInvalid(_) => "E_IMPORT_INVALID",
            AipError::InteractiveRequired(_) => "E_INTERACTIVE_REQUIRED",
            // 退出码（§14.2）：状态冲突 7 / 交互与校验 3（其余见上方分支）
            AipError::Media { code, .. } => code,
            AipError::ConfigMissing(_) => "E_CONFIG_MISSING",
            AipError::Busy(_) => "E_BUSY",
            AipError::PathEscaped(_) => "E_PATH_ESCAPED",
            AipError::FormatNotAllowed(_) => "E_FORMAT_NOT_ALLOWED",
            AipError::ObjectMissing(_) => "E_OBJECT_MISSING",
            AipError::ObjectCorrupt { .. } => "E_OBJECT_CORRUPT",
            AipError::Model(ref m) => crate::ports::chat_model::error_code(m),
            AipError::Usage(_) => "E_USAGE",
            AipError::Db(_) => "E_DB",
            AipError::Migrate(_) => "E_DB",
            AipError::Io(_) => "E_IO",
            AipError::Json(_) => "E_INVALID_INPUT",
        }
    }

    /// 退出码（detailed-design §14.2）：2 用法；3 输入校验；1 其他内部错误。
    pub fn exit_code(&self) -> i32 {
        match self {
            AipError::Usage(_) => 2,
            AipError::WorkspaceExists(_)
            | AipError::WorkspaceMissing(_)
            | AipError::PersonMissing(_)
            | AipError::ConversationMissing(_)
            | AipError::DocumentMissing(_)
            | AipError::PathEscaped(_)
            | AipError::FormatNotAllowed(_) => 3,
            // 冲突（文档/合并/导入/分支标签）→ 7（§14.2）；策略拒绝 → 4；媒体依赖 → 5
            AipError::Conflict(_) => 7,
            AipError::PolicyDenied(_) => 4,
            AipError::Media { .. } => 5,
            AipError::BranchExists(_) | AipError::TagExists(_) => 7,
            AipError::ImportInvalid(_) => 7,
            // 依赖不可用（模型后端）→ 5；超时/结果未知/写者忙 → 6
            AipError::ConfigMissing(_) => 5,
            AipError::Busy(_) => 6,
            AipError::Model(ref m) => match m {
                crate::ports::chat_model::ModelError::Timeout => 6,
                _ => 5,
            },
            _ => 1,
        }
    }

    pub fn hint(&self) -> Option<&'static str> {
        match self {
            AipError::WorkspaceExists(_) => Some("查看现有工作区：aip workspace status"),
            AipError::WorkspaceMissing(_) => Some("初始化：aip workspace init"),
            _ => None,
        }
    }
}

pub type Result<T> = std::result::Result<T, AipError>;
