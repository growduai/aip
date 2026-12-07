//! 发布记录。
//!
//! 依据 `docs/kernel.md` §2.4.4：人格发布至少包含原人格版本、目标人格版本、
//! 变更内容、变更原因、反馈来源、评测结果、审批人或审批记录、
//! 发布时间和回滚目标。
//!
//! 数据库的 `releases` 表正好装这些：`kind` 说发布的是哪类东西，
//! `target_id` 是目标版本，`previous_release_id` 就是回滚目标。
//! 变更内容、变更原因与反馈来源留在对应的提案上——
//! 这里只记「发了哪一版、凭什么发的、回到哪一版」。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 发布对象的种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseKind {
    /// 人格版本。
    Persona,
    /// 知识版本。
    Knowledge,
    /// 技能版本。
    Skill,
}

impl ReleaseKind {
    /// 全部种类。
    pub fn all() -> [ReleaseKind; 3] {
        [
            ReleaseKind::Persona,
            ReleaseKind::Knowledge,
            ReleaseKind::Skill,
        ]
    }

    /// 种类的稳定标识，与数据库检查约束逐字对应。
    pub fn as_str(&self) -> &'static str {
        match self {
            ReleaseKind::Persona => "persona",
            ReleaseKind::Knowledge => "knowledge",
            ReleaseKind::Skill => "skill",
        }
    }

    /// 解析种类字符串。
    pub fn parse(text: &str) -> Result<Self, ReleaseKindParseError> {
        Self::all()
            .into_iter()
            .find(|k| k.as_str() == text)
            .ok_or_else(|| ReleaseKindParseError(text.to_string()))
    }
}

impl std::str::FromStr for ReleaseKind {
    type Err = ReleaseKindParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        ReleaseKind::parse(text)
    }
}

/// 种类字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的发布种类：{0}")]
pub struct ReleaseKindParseError(pub String);

/// 发布状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseStatus {
    /// 已发布。
    Published,
    /// 已回滚。
    RolledBack,
}

impl ReleaseStatus {
    /// 全部状态。
    pub fn all() -> [ReleaseStatus; 2] {
        [ReleaseStatus::Published, ReleaseStatus::RolledBack]
    }

    /// 状态的稳定标识。
    pub fn as_str(&self) -> &'static str {
        match self {
            ReleaseStatus::Published => "published",
            ReleaseStatus::RolledBack => "rolled_back",
        }
    }

    /// 解析状态字符串。
    pub fn parse(text: &str) -> Result<Self, ReleaseStatusParseError> {
        Self::all()
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| ReleaseStatusParseError(text.to_string()))
    }
}

impl std::str::FromStr for ReleaseStatus {
    type Err = ReleaseStatusParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        ReleaseStatus::parse(text)
    }
}

/// 状态字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的发布状态：{0}")]
pub struct ReleaseStatusParseError(pub String);

/// 发布记录参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReleaseRecordError {
    #[error("发布记录缺少 release_id")]
    EmptyReleaseId,

    #[error("发布记录缺少 person_id")]
    EmptyPersonId,

    #[error("发布记录缺少目标版本")]
    EmptyTargetId,
}

/// 一次发布的留痕。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseRecord {
    pub release_id: String,
    pub person_id: String,
    /// 发布的是哪类东西。
    pub kind: ReleaseKind,
    /// 发布对象标识（如人格发布版本标识）。
    pub target_id: String,
    /// 上一个版本：回滚目标。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_release_id: Option<String>,
    /// 绑定的评测记录。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evaluation_id: Option<String>,
    /// 审批人。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_by: Option<String>,
    pub status: ReleaseStatus,
    pub created_at: DateTime<Utc>,
}

impl ReleaseRecord {
    /// 记一次发布。
    pub fn new(
        release_id: impl Into<String>,
        person_id: impl Into<String>,
        kind: ReleaseKind,
        target_id: impl Into<String>,
    ) -> Result<Self, ReleaseRecordError> {
        let release_id = release_id.into();
        let person_id = person_id.into();
        let target_id = target_id.into();

        if release_id.trim().is_empty() {
            return Err(ReleaseRecordError::EmptyReleaseId);
        }
        if person_id.trim().is_empty() {
            return Err(ReleaseRecordError::EmptyPersonId);
        }
        if target_id.trim().is_empty() {
            return Err(ReleaseRecordError::EmptyTargetId);
        }

        Ok(Self {
            release_id,
            person_id,
            kind,
            target_id,
            previous_release_id: None,
            evaluation_id: None,
            approved_by: None,
            status: ReleaseStatus::Published,
            created_at: Utc::now(),
        })
    }

    /// 记下回滚目标。
    pub fn rolled_back_from(mut self, previous_release_id: impl Into<String>) -> Self {
        self.previous_release_id = Some(previous_release_id.into());
        self
    }

    /// 记下绑定的评测。
    pub fn with_evaluation(mut self, evaluation_id: impl Into<String>) -> Self {
        self.evaluation_id = Some(evaluation_id.into());
        self
    }

    /// 记下审批人。
    pub fn approved_by(mut self, approver: impl Into<String>) -> Self {
        self.approved_by = Some(approver.into());
        self
    }

    /// 标记为已回滚。
    pub fn mark_rolled_back(&mut self) {
        self.status = ReleaseStatus::RolledBack;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 种类标识与数据库检查约束逐字对应() {
        let 约束 = ["persona", "knowledge", "skill"];
        let 实际: Vec<&str> = ReleaseKind::all().iter().map(|k| k.as_str()).collect();
        assert_eq!(实际, 约束);
    }

    #[test]
    fn 种类与状态可以按字符串往返() {
        for kind in ReleaseKind::all() {
            assert_eq!(ReleaseKind::parse(kind.as_str()).unwrap(), kind);
        }
        for status in ReleaseStatus::all() {
            assert_eq!(ReleaseStatus::parse(status.as_str()).unwrap(), status);
        }
        assert!(ReleaseKind::parse("不存在的种类").is_err());
        assert!(ReleaseStatus::parse("不存在的状态").is_err());
    }

    #[test]
    fn 发布记录带得上回滚目标评测与审批人() {
        let record = ReleaseRecord::new("rel-1", "v-people-growdu", ReleaseKind::Persona, "rel-001")
            .unwrap()
            .rolled_back_from("rel-000")
            .with_evaluation("eval-1")
            .approved_by("human:owner");

        assert_eq!(record.kind, ReleaseKind::Persona);
        assert_eq!(record.target_id, "rel-001");
        assert_eq!(record.previous_release_id.as_deref(), Some("rel-000"));
        assert_eq!(record.evaluation_id.as_deref(), Some("eval-1"));
        assert_eq!(record.approved_by.as_deref(), Some("human:owner"));
        assert_eq!(record.status, ReleaseStatus::Published);
    }

    #[test]
    fn 回滚会改状态但保留回滚目标() {
        let mut record =
            ReleaseRecord::new("rel-1", "v-people-growdu", ReleaseKind::Persona, "rel-001")
                .unwrap()
                .rolled_back_from("rel-000");

        record.mark_rolled_back();

        assert_eq!(record.status, ReleaseStatus::RolledBack);
        assert_eq!(record.previous_release_id.as_deref(), Some("rel-000"));
    }

    #[test]
    fn 发布记录缺项时被拒绝() {
        assert_eq!(
            ReleaseRecord::new("", "p-1", ReleaseKind::Persona, "rel-001").unwrap_err(),
            ReleaseRecordError::EmptyReleaseId
        );
        assert_eq!(
            ReleaseRecord::new("rel-1", " ", ReleaseKind::Persona, "rel-001").unwrap_err(),
            ReleaseRecordError::EmptyPersonId
        );
        assert_eq!(
            ReleaseRecord::new("rel-1", "p-1", ReleaseKind::Persona, "  ").unwrap_err(),
            ReleaseRecordError::EmptyTargetId
        );
    }
}
