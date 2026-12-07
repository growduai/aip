//! 执行器：对外动作的批准。
//!
//! 依据 `docs/kernel.md` §2.9.1：有外部副作用的动作必须有人点头。
//! 点头这件事要留痕——批准过什么、谁批的、什么时候批的。
//!
//! **批准是一次性的**：批准「发这一篇」不等于「批准以后都发」。
//! 用掉的批准不能复用。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 一条批准。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutorApproval {
    /// 批准标识。
    pub approval_id: String,
    /// 属于哪个数字人。
    pub person_id: String,
    /// 批准了哪个通道。
    pub channel_id: String,
    /// 批准的是哪件事（产物标识、任务标识……）。
    pub subject_id: String,
    /// 谁批的。
    pub approved_by: String,
    /// 什么时候批的。
    pub approved_at: DateTime<Utc>,
    /// 什么时候用掉的。还没用掉是空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumed_at: Option<DateTime<Utc>>,
}

impl ExecutorApproval {
    /// 记一条批准。
    pub fn new(
        approval_id: impl Into<String>,
        person_id: impl Into<String>,
        channel_id: impl Into<String>,
        subject_id: impl Into<String>,
        approved_by: impl Into<String>,
        approved_at: DateTime<Utc>,
    ) -> Self {
        Self {
            approval_id: approval_id.into(),
            person_id: person_id.into(),
            channel_id: channel_id.into(),
            subject_id: subject_id.into(),
            approved_by: approved_by.into(),
            approved_at,
            consumed_at: None,
        }
    }

    /// 这条批准还在吗。
    pub fn 未用掉(&self) -> bool {
        self.consumed_at.is_none()
    }
}

/// 批准错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ApprovalError {
    /// 缺标识。
    #[error("批准缺少标识")]
    EmptyApprovalId,

    /// 缺主体。
    #[error("批准缺主体")]
    EmptySubjectId,

    /// 缺数字人。
    #[error("批准缺数字人")]
    EmptyPersonId,
}
