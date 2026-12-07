//! 会话与消息。
//!
//! 依据 `docs/ui.md` §4.2：对话页是多轮会话与上下文面板，
//! 每条数字人回复要能显示引用来源。
//!
//! 消息的引用直接复用产物的知识引用结构：回答引用了哪几条知识条目与切片，
//! 与产物溯源里的 claim_refs 是同一件事，不该有两套说法。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::artifact::KnowledgeClaimRef;

/// 消息角色。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    /// 用户。
    User,
    /// 数字人。
    Assistant,
    /// 系统。
    System,
    /// 工具。
    Tool,
}

/// 角色字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的消息角色：{0}")]
pub struct MessageRoleParseError(pub String);

impl MessageRole {
    /// 全部角色。
    pub fn all() -> [MessageRole; 4] {
        [
            MessageRole::User,
            MessageRole::Assistant,
            MessageRole::System,
            MessageRole::Tool,
        ]
    }

    /// 角色的稳定标识，用于持久化与数据库检查约束。
    pub fn as_str(&self) -> &'static str {
        match self {
            MessageRole::User => "user",
            MessageRole::Assistant => "assistant",
            MessageRole::System => "system",
            MessageRole::Tool => "tool",
        }
    }

    /// 解析角色字符串。
    pub fn parse(text: &str) -> Result<Self, MessageRoleParseError> {
        MessageRole::all()
            .into_iter()
            .find(|r| r.as_str() == text)
            .ok_or_else(|| MessageRoleParseError(text.to_string()))
    }
}

impl std::str::FromStr for MessageRole {
    type Err = MessageRoleParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        MessageRole::parse(text)
    }
}

/// 会话参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ConversationError {
    #[error("会话缺少 conversation_id")]
    EmptyConversationId,

    #[error("会话缺少 person_id")]
    EmptyPersonId,
}

/// 消息参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MessageError {
    #[error("消息缺少 message_id")]
    EmptyMessageId,

    #[error("消息缺少 conversation_id")]
    EmptyConversationId,

    #[error("消息内容为空")]
    EmptyContent,

    #[error("消息序号不能为负")]
    NegativeSeq,
}

/// 一段对话。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Conversation {
    pub conversation_id: String,
    pub person_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Conversation {
    /// 开一段对话。
    pub fn new(
        conversation_id: impl Into<String>,
        person_id: impl Into<String>,
    ) -> Result<Self, ConversationError> {
        let conversation_id = conversation_id.into();
        let person_id = person_id.into();

        if conversation_id.trim().is_empty() {
            return Err(ConversationError::EmptyConversationId);
        }
        if person_id.trim().is_empty() {
            return Err(ConversationError::EmptyPersonId);
        }

        let now = Utc::now();
        Ok(Self {
            conversation_id,
            person_id,
            title: None,
            created_at: now,
            updated_at: now,
        })
    }

    /// 起个标题。
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = Some(title.into());
        self.updated_at = Utc::now();
    }
}

/// 一条消息。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub message_id: String,
    pub conversation_id: String,
    pub role: MessageRole,
    pub content: String,
    /// 引用了哪几条知识条目。
    #[serde(default)]
    pub citations: Vec<KnowledgeClaimRef>,
    /// 产生这条消息的任务。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    /// 会话内的顺序号。
    pub seq: i64,
    pub created_at: DateTime<Utc>,
}

impl Message {
    /// 追加一条消息。
    pub fn new(
        message_id: impl Into<String>,
        conversation_id: impl Into<String>,
        role: MessageRole,
        content: impl Into<String>,
        seq: i64,
    ) -> Result<Self, MessageError> {
        let message_id = message_id.into();
        let conversation_id = conversation_id.into();
        let content = content.into();

        if message_id.trim().is_empty() {
            return Err(MessageError::EmptyMessageId);
        }
        if conversation_id.trim().is_empty() {
            return Err(MessageError::EmptyConversationId);
        }
        if content.trim().is_empty() {
            return Err(MessageError::EmptyContent);
        }
        if seq < 0 {
            return Err(MessageError::NegativeSeq);
        }

        Ok(Self {
            message_id,
            conversation_id,
            role,
            content,
            citations: Vec::new(),
            task_id: None,
            seq,
            created_at: Utc::now(),
        })
    }

    /// 记录引用来源。
    pub fn with_citations(mut self, citations: Vec<KnowledgeClaimRef>) -> Self {
        self.citations = citations;
        self
    }

    /// 记下产生这条消息的任务。
    ///
    /// 消息要指回它的任务：对这条回复提的反馈，
    /// 得能追到是哪一次执行产出的（`docs/kernel.md` §2.4.2）。
    pub fn with_task_id(mut self, task_id: impl Into<String>) -> Self {
        self.task_id = Some(task_id.into());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 角色标识与数据库检查约束一致() {
        let 允许 = ["user", "assistant", "system", "tool"];
        for role in MessageRole::all() {
            assert!(允许.contains(&role.as_str()), "{} 不在数据库枚举内", role.as_str());
        }
    }

    #[test]
    fn 角色可以按字符串往返() {
        for role in MessageRole::all() {
            assert_eq!(MessageRole::parse(role.as_str()).unwrap(), role);
        }
        assert!(MessageRole::parse("robot").is_err());
    }

    #[test]
    fn 会话缺项时被拒绝() {
        assert_eq!(
            Conversation::new("", "p-1").unwrap_err(),
            ConversationError::EmptyConversationId
        );
        assert_eq!(
            Conversation::new("c-1", " ").unwrap_err(),
            ConversationError::EmptyPersonId
        );
    }

    #[test]
    fn 会话可以起标题() {
        let mut conversation = Conversation::new("c-1", "p-1").unwrap();
        assert_eq!(conversation.title, None);
        conversation.set_title("关于逻辑解码");
        assert_eq!(conversation.title.as_deref(), Some("关于逻辑解码"));
    }

    #[test]
    fn 消息内容为空时被拒绝() {
        assert_eq!(
            Message::new("m-1", "c-1", MessageRole::User, "  ", 0).unwrap_err(),
            MessageError::EmptyContent
        );
    }

    #[test]
    fn 消息序号不能为负() {
        assert_eq!(
            Message::new("m-1", "c-1", MessageRole::User, "你好", -1).unwrap_err(),
            MessageError::NegativeSeq
        );
    }

    #[test]
    fn 消息可以带引用来源() {
        let message = Message::new("m-1", "c-1", MessageRole::Assistant, "回答", 0)
            .unwrap()
            .with_citations(vec![KnowledgeClaimRef {
                knowledge_id: "k-1".into(),
                chunk_id: Some("c-0".into()),
                source_uri: Some("file:///notes/rust.md".into()),
            }]);

        assert_eq!(message.citations.len(), 1);
        assert_eq!(message.citations[0].knowledge_id, "k-1");
    }

    #[test]
    fn 消息可以关联任务() {
        let mut message = Message::new("m-1", "c-1", MessageRole::Assistant, "回答", 0).unwrap();
        assert_eq!(message.task_id, None);
        message.task_id = Some("t-1".into());
        assert_eq!(message.task_id.as_deref(), Some("t-1"));
    }
}
