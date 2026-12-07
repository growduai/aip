//! 会话与消息的契约测试。
//!
//! 对应 `docs/ui.md` §4.2：对话页是多轮会话，回答要能显示引用来源。

use vp_domain::artifact::KnowledgeClaimRef;
use vp_domain::conversation::{
    Conversation, ConversationError, Message, MessageError, MessageRole,
};

#[test]
fn 会话要有标识与归属数字人() {
    let conversation = Conversation::new("c-1", "v-people-growdu").expect("会话参数应当合法");
    assert_eq!(conversation.conversation_id, "c-1");
    assert_eq!(conversation.person_id, "v-people-growdu");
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
fn 角色标识与数据库检查约束逐字一致() {
    let 允许 = ["user", "assistant", "system", "tool"];
    for role in MessageRole::all() {
        assert!(
            允许.contains(&role.as_str()),
            "{} 不在数据库枚举内",
            role.as_str()
        );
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
fn 消息内容不能为空() {
    assert_eq!(
        Message::new("m-1", "c-1", MessageRole::User, "   ", 0).unwrap_err(),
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
fn 回答可以带引用来源() {
    let message = Message::new("m-1", "c-1", MessageRole::Assistant, "答案是逻辑解码。", 0)
        .expect("消息参数应当合法")
        .with_citations(vec![KnowledgeClaimRef {
            knowledge_id: "k-1".into(),
            chunk_id: Some("c-0".into()),
            source_uri: Some("file:///notes/rust.md".into()),
        }]);

    assert_eq!(message.citations.len(), 1);
    assert_eq!(message.citations[0].knowledge_id, "k-1");
    assert_eq!(message.citations[0].source_uri.as_deref(), Some("file:///notes/rust.md"));
}

#[test]
fn 消息可以关联产生它的任务() {
    let mut message = Message::new("m-1", "c-1", MessageRole::Assistant, "回答", 0).unwrap();
    assert_eq!(message.task_id, None);
    message.task_id = Some("t-1".into());
    assert_eq!(message.task_id.as_deref(), Some("t-1"));
}

#[test]
fn 消息可以序列化往返() {
    let message = Message::new("m-1", "c-1", MessageRole::User, "你好", 3).unwrap();
    let json = serde_json::to_string(&message).expect("消息应当可以序列化");
    let 读回: Message = serde_json::from_str(&json).expect("消息应当可以反序列化");
    assert_eq!(读回, message);
    assert_eq!(读回.role, MessageRole::User);
    assert_eq!(读回.seq, 3);
}
