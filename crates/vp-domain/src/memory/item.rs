//! 记忆条目、事件与来源。
//!
//! 依据 `docs/kernel.md` §2.2.4 与 §2.2.5：记忆的自动提取允许，自动写入必须经人工确认，
//! 因此「确认」这一步必须留下确认人；修订已确认的记忆要重新确认。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::knowledge::Sensitivity;

use super::kind::MemoryKind;
use super::status::MemoryStatus;

/// 记忆条目错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MemoryItemError {
    #[error("记忆缺少 memory_id")]
    EmptyMemoryId,

    #[error("记忆缺少 person_id")]
    EmptyPersonId,

    #[error("记忆内容为空")]
    EmptyContent,

    #[error("确认记忆必须有人工确认人")]
    MissingConfirmer,

    #[error("记忆当前状态是 {current:?}，不接受该操作")]
    UnexpectedStatus { current: MemoryStatus },

    #[error("记忆状态不能从 {from:?} 转移到 {to:?}")]
    Transition { from: MemoryStatus, to: MemoryStatus },
}

/// 记忆条目。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemoryItem {
    pub memory_id: String,
    pub person_id: String,
    /// 记忆类型（六类之一）。
    #[serde(rename = "type")]
    pub memory_type: MemoryKind,
    pub content: String,
    pub status: MemoryStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    /// 人工确认人；未确认时为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confirmed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub version: u32,
    pub sensitivity: Sensitivity,
}

impl MemoryItem {
    /// 新建一条记忆候选，初始为待确认。
    pub fn new(
        person_id: impl Into<String>,
        memory_id: impl Into<String>,
        memory_type: MemoryKind,
        content: impl Into<String>,
    ) -> Result<Self, MemoryItemError> {
        let person_id = person_id.into();
        let memory_id = memory_id.into();
        let content = content.into();

        if memory_id.trim().is_empty() {
            return Err(MemoryItemError::EmptyMemoryId);
        }
        if person_id.trim().is_empty() {
            return Err(MemoryItemError::EmptyPersonId);
        }
        if content.trim().is_empty() {
            return Err(MemoryItemError::EmptyContent);
        }

        let now = Utc::now();
        Ok(Self {
            memory_id,
            person_id,
            memory_type,
            content,
            status: MemoryStatus::Candidate,
            confidence: None,
            confirmed_by: None,
            confirmed_at: None,
            created_at: now,
            updated_at: now,
            version: 1,
            sensitivity: Sensitivity::Normal,
        })
    }

    /// 人工确认这条记忆。
    ///
    /// 自动提取的记忆必须经过这一步才能进入长期记忆；确认人不能为空。
    pub fn confirm(&mut self, confirmed_by: &str) -> Result<(), MemoryItemError> {
        if confirmed_by.trim().is_empty() {
            return Err(MemoryItemError::MissingConfirmer);
        }
        if self.status != MemoryStatus::Candidate {
            return Err(MemoryItemError::UnexpectedStatus {
                current: self.status,
            });
        }

        self.status = MemoryStatus::Confirmed;
        self.confirmed_by = Some(confirmed_by.to_string());
        self.confirmed_at = Some(Utc::now());
        self.updated_at = Utc::now();
        Ok(())
    }

    /// 修订记忆内容。
    ///
    /// 已确认的记忆被修订后要重新确认：新内容没有经过人工确认，
    /// 不能直接留在长期记忆里。
    pub fn revise(&mut self, content: &str) -> Result<(), MemoryItemError> {
        if content.trim().is_empty() {
            return Err(MemoryItemError::EmptyContent);
        }
        if self.status.is_terminal() {
            return Err(MemoryItemError::UnexpectedStatus {
                current: self.status,
            });
        }

        self.content = content.to_string();
        self.version += 1;
        self.updated_at = Utc::now();

        if self.status == MemoryStatus::Confirmed {
            self.status = MemoryStatus::Candidate;
            self.confirmed_by = None;
            self.confirmed_at = None;
        }
        Ok(())
    }

    /// 标记为已失效。
    pub fn mark_expired(&mut self) -> Result<(), MemoryItemError> {
        self.transition_to(MemoryStatus::Expired)
    }

    /// 标记为已被合并。
    pub fn supersede(&mut self) -> Result<(), MemoryItemError> {
        self.transition_to(MemoryStatus::Superseded)
    }

    /// 推进到下一个状态。
    pub fn transition_to(&mut self, next: MemoryStatus) -> Result<(), MemoryItemError> {
        if !self.status.can_transition_to(next) {
            return Err(MemoryItemError::Transition {
                from: self.status,
                to: next,
            });
        }
        self.status = next;
        self.updated_at = Utc::now();
        Ok(())
    }
}

/// 记忆事件类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryEventType {
    Created,
    Confirmed,
    Revised,
    Merged,
    Expired,
    Deleted,
}

impl MemoryEventType {
    /// 全部事件类型。
    pub fn all() -> [MemoryEventType; 6] {
        [
            MemoryEventType::Created,
            MemoryEventType::Confirmed,
            MemoryEventType::Revised,
            MemoryEventType::Merged,
            MemoryEventType::Expired,
            MemoryEventType::Deleted,
        ]
    }

    /// 类型的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            MemoryEventType::Created => "created",
            MemoryEventType::Confirmed => "confirmed",
            MemoryEventType::Revised => "revised",
            MemoryEventType::Merged => "merged",
            MemoryEventType::Expired => "expired",
            MemoryEventType::Deleted => "deleted",
        }
    }
}

/// 记忆事件。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryEvent {
    pub event_id: String,
    pub memory_id: String,
    pub event_type: MemoryEventType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    pub occurred_at: DateTime<Utc>,
}

/// 记忆来源。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemorySource {
    pub source_id: String,
    pub memory_id: String,
    /// 来源类别：对话、反馈、任务等。
    pub kind: String,
    /// 来源内的具体指向。
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occurred_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 候选() -> MemoryItem {
        MemoryItem::new(
            "person-1",
            "m-1",
            MemoryKind::Preference,
            "用户偏好源码级分析",
        )
        .expect("记忆参数应当合法")
    }

    #[test]
    fn 新建记忆落在待确认态() {
        let item = 候选();
        assert_eq!(item.status, MemoryStatus::Candidate);
        assert_eq!(item.confirmed_by, None);
        assert_eq!(item.confirmed_at, None);
        assert_eq!(item.version, 1);
        assert_eq!(item.confidence, None);
    }

    #[test]
    fn 确认后留下确认人与确认时间() {
        let mut item = 候选();
        item.confirm("editor-1").unwrap();

        assert_eq!(item.status, MemoryStatus::Confirmed);
        assert_eq!(item.confirmed_by.as_deref(), Some("editor-1"));
        assert!(item.confirmed_at.is_some());
    }

    #[test]
    fn 没有确认人不许确认() {
        let mut item = 候选();
        assert_eq!(item.confirm("  ").unwrap_err(), MemoryItemError::MissingConfirmer);
        assert_eq!(item.status, MemoryStatus::Candidate);
    }

    #[test]
    fn 修订已确认的记忆要重新确认() {
        let mut item = 候选();
        item.confirm("editor-1").unwrap();

        item.revise("用户偏好先给结论").unwrap();

        assert_eq!(item.status, MemoryStatus::Candidate);
        assert_eq!(item.confirmed_by, None);
        assert_eq!(item.version, 2);
    }

    #[test]
    fn 终态记忆不能再修订() {
        let mut item = 候选();
        item.mark_expired().unwrap();

        assert!(item.revise("改一下").is_err());
        assert_eq!(item.status, MemoryStatus::Expired);
    }

    #[test]
    fn 事件类型标识与数据库检查约束一致() {
        let allowed = ["created", "confirmed", "revised", "merged", "expired", "deleted"];
        for event_type in MemoryEventType::all() {
            assert!(
                allowed.contains(&event_type.as_str()),
                "{} 不在数据库枚举内",
                event_type.as_str()
            );
        }
    }
}
