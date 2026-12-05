//! SQLite 仓储实现。
//!
//! 接口定义在 `vp_domain::ports`，本模块提供 SQLite 适配。

pub mod artifact;
pub mod conversation;
pub mod executor;
pub mod embedding;
pub mod feedback;
pub mod governance;
pub mod identity_asset;
pub mod instance;
pub mod knowledge;
pub mod memory;
pub mod persona;
pub mod person;
pub mod owned;
pub mod proposal;
pub mod search;
pub mod settings;
pub mod skill;
pub mod task;
pub mod tool;
pub mod user_tool;

pub use artifact::SqliteArtifactRepository;
pub use conversation::SqliteConversationRepository;
pub use embedding::SqliteEmbeddingRepository;
pub use feedback::SqliteFeedbackRepository;
pub use governance::{
    SqliteAuditRepository, SqliteEvaluationRepository, SqliteReleaseRepository,
};
pub use executor::SqliteApprovalRepository;
pub use identity_asset::FileIdentityAssetRepository;
pub use instance::{OwnedMaintenanceRepository, OwnedSetupRepository};
pub use knowledge::SqliteKnowledgeRepository;
pub use memory::SqliteMemoryRepository;
pub use owned::{
    OwnedApprovalRepository, OwnedArtifactRepository, OwnedAuditRepository,
    OwnedConversationRepository,
    OwnedEmbeddingRepository, OwnedEvaluationRepository, OwnedFeedbackRepository,
    OwnedKnowledgeRepository,
    OwnedKnowledgeSearchRepository, OwnedMemoryRepository, OwnedPersonaRepository,
    OwnedPersonRepository, OwnedProposalRepository, OwnedReleaseRepository,
    OwnedSettingsRepository, OwnedSkillRepository, OwnedTaskRepository, OwnedToolRepository,
    OwnedUserToolRepository,
};
pub use persona::SqlitePersonaRepository;
pub use person::SqlitePersonRepository;
pub use proposal::SqliteProposalRepository;
pub use search::SqliteKnowledgeSearchRepository;
pub use settings::SqliteSettingsRepository;
pub use skill::SqliteSkillRepository;
pub use tool::SqliteToolRepository;
pub use user_tool::SqliteUserToolRepository;
pub use task::SqliteTaskRepository;

use chrono::{DateTime, Utc};
use vp_domain::ports::RepositoryError;

/// 把 rusqlite 错误包装成仓储错误。
///
/// `RepositoryError` 定义在领域层，不应依赖具体数据库驱动，因此这里
/// 做显式转换而不是实现 `From`。
pub(crate) fn storage_err(error: rusqlite::Error) -> RepositoryError {
    RepositoryError::Storage(error.to_string())
}

/// 时间统一存 ISO-8601 UTC 字符串。
///
/// 使用纳秒精度：领域层用的是 `DateTime<Utc>`，若存储侧截断到微秒，
/// 读写往返就不再相等，会让「重启后数据仍在」这类断言失真。
pub(crate) fn format_time(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(chrono::SecondsFormat::Nanos, true)
}

/// 解析 ISO-8601 UTC 字符串。
pub(crate) fn parse_time(text: &str) -> Result<DateTime<Utc>, RepositoryError> {
    DateTime::parse_from_rfc3339(text)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|e| RepositoryError::InvalidData(format!("时间格式不合法：{text}（{e}）")))
}

/// 序列化 JSON 列。
pub(crate) fn to_json<T: serde::Serialize>(value: &T) -> Result<String, RepositoryError> {
    serde_json::to_string(value).map_err(|e| RepositoryError::InvalidData(e.to_string()))
}

/// 反序列化 JSON 列。
pub(crate) fn from_json<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, RepositoryError> {
    serde_json::from_str(text).map_err(|e| RepositoryError::InvalidData(e.to_string()))
}
