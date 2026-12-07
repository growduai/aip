//! 审计事件。
//!
//! 依据 `docs/kernel.md` §4.6：治理运行时负责审计记录。
//! 治理动作——反馈纠正、提案审批、发布与回滚——都要留痕：
//! 谁在什么时候动了什么、为什么。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 审计事件参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AuditError {
    #[error("审计事件缺少 audit_id")]
    EmptyAuditId,

    #[error("审计事件缺少动作")]
    EmptyAction,
}

/// 审计动作：执行器调了一个通道。
///
/// **配额从这里数**（`docs/kernel.md` §2.9.1）：执行器每调一次通道就留一条
/// 这个动作的事件，工具配额数的就是它。
///
/// **定在领域层**：留痕的地方与数配额的地方都得认这一个名字——
/// 两处各写一个字串，早晚会漂。
pub const 通道调用动作: &str = "executor.channel_called";

/// 一条审计记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditEvent {
    pub audit_id: String,
    /// 属于哪个数字人。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<String>,
    /// 做了什么。
    pub action: String,
    /// 动的是谁：提案标识、发布版本标识等。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
    /// 为什么做、细节是什么。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// 谁做的。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    pub occurred_at: DateTime<Utc>,
}

impl AuditEvent {
    /// 记一条审计。
    pub fn new(
        audit_id: impl Into<String>,
        action: impl Into<String>,
    ) -> Result<Self, AuditError> {
        let audit_id = audit_id.into();
        let action = action.into();

        if audit_id.trim().is_empty() {
            return Err(AuditError::EmptyAuditId);
        }
        if action.trim().is_empty() {
            return Err(AuditError::EmptyAction);
        }

        Ok(Self {
            audit_id,
            person_id: None,
            action,
            target: None,
            detail: None,
            actor: None,
            occurred_at: Utc::now(),
        })
    }

    /// 记下属于哪个数字人。
    pub fn for_person(mut self, person_id: impl Into<String>) -> Self {
        self.person_id = Some(person_id.into());
        self
    }

    /// 记下动的是谁。
    pub fn on(mut self, target: impl Into<String>) -> Self {
        self.target = Some(target.into());
        self
    }

    /// 记下细节。
    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// 记下谁做的。
    pub fn by(mut self, actor: impl Into<String>) -> Self {
        self.actor = Some(actor.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 审计事件能记下人目标与细节() {
        let event = AuditEvent::new("a-1", "proposal.approved")
            .unwrap()
            .for_person("v-people-growdu")
            .on("p-1")
            .with_detail("评测通过，人工批准")
            .by("human:owner");

        assert_eq!(event.action, "proposal.approved");
        assert_eq!(event.person_id.as_deref(), Some("v-people-growdu"));
        assert_eq!(event.target.as_deref(), Some("p-1"));
        assert_eq!(event.actor.as_deref(), Some("human:owner"));
        assert_eq!(event.detail.as_deref(), Some("评测通过，人工批准"));
    }

    #[test]
    fn 审计事件缺项时被拒绝() {
        assert_eq!(
            AuditEvent::new("", "proposal.approved").unwrap_err(),
            AuditError::EmptyAuditId
        );
        assert_eq!(
            AuditEvent::new("a-1", "  ").unwrap_err(),
            AuditError::EmptyAction
        );
    }
}
