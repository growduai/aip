//! 会话与消息仓储的集成测试。
//!
//! 覆盖 P3-C7b：多轮对话的落库与读回。
//! docs/ui.md §4.2：对话页是多轮会话，每条数字人回复要能显示引用来源，
//! 所以消息的引用必须原样存回来。

use chrono::Utc;
use vp_domain::artifact::KnowledgeClaimRef;
use vp_domain::conversation::{Conversation, Message, MessageRole};
use vp_domain::ports::{ConversationRepository, PersonRepository, VPerson};
use vp_storage::repository::{SqliteConversationRepository, SqlitePersonRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

const 人: &str = "v-people-growdu";

fn 数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");

    // conversations.person_id 有外键，先把数字人建出来。
    SqlitePersonRepository::new(&conn)
        .upsert_person(&VPerson {
            person_id: 人.into(),
            display_name: "Growdu".into(),
            positioning: "技术型数字人".into(),
            instance_id: "inst-001".into(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .expect("保存数字人");

    (dir, conn)
}

fn 会话(id: &str) -> Conversation {
    Conversation::new(id, 人).expect("会话参数应当合法")
}

#[test]
fn 会话可以存取() {
    let (_dir, conn) = 数据库();
    let repo = SqliteConversationRepository::new(&conn);

    let mut conversation = 会话("c-001");
    conversation.set_title("关于逻辑解码");
    repo.save_conversation(&conversation).expect("保存会话应当成功");

    let 读回 = repo
        .load_conversation("c-001")
        .expect("读取应当成功")
        .expect("会话还在");
    assert_eq!(读回.conversation_id, "c-001");
    assert_eq!(读回.person_id, 人);
    assert_eq!(读回.title.as_deref(), Some("关于逻辑解码"));
}

#[test]
fn 找不到的会话读回为空() {
    let (_dir, conn) = 数据库();
    let repo = SqliteConversationRepository::new(&conn);

    assert!(repo
        .load_conversation("不存在")
        .expect("读取应当成功")
        .is_none());
}

#[test]
fn 会话覆盖保存() {
    let (_dir, conn) = 数据库();
    let repo = SqliteConversationRepository::new(&conn);

    repo.save_conversation(&会话("c-001")).expect("保存会话应当成功");

    let mut 新的 = 会话("c-001");
    新的.set_title("改过的标题");
    repo.save_conversation(&新的).expect("覆盖保存应当成功");

    let 读回 = repo
        .load_conversation("c-001")
        .expect("读取应当成功")
        .expect("会话还在");
    assert_eq!(读回.title.as_deref(), Some("改过的标题"));
}

#[test]
fn 会话按数字人列出() {
    let (_dir, conn) = 数据库();
    let repo = SqliteConversationRepository::new(&conn);

    SqlitePersonRepository::new(&conn)
        .upsert_person(&VPerson {
            person_id: "v-people-别人".into(),
            display_name: "别人".into(),
            positioning: "另一个数字人".into(),
            instance_id: "inst-001".into(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .expect("保存另一个数字人");

    repo.save_conversation(&会话("c-001")).expect("保存会话应当成功");
    repo.save_conversation(&会话("c-002")).expect("保存会话应当成功");

    let 别人的 = Conversation::new("c-other", "v-people-别人").expect("会话参数应当合法");
    repo.save_conversation(&别人的).expect("保存会话应当成功");

    let 全部 = repo.list_conversations(人).expect("列出应当成功");
    assert_eq!(全部.len(), 2);
    assert!(全部.iter().all(|c| c.person_id == 人));
}

#[test]
fn 消息可以存取() {
    let (_dir, conn) = 数据库();
    let repo = SqliteConversationRepository::new(&conn);

    repo.save_conversation(&会话("c-001")).expect("保存会话应当成功");

    let message = Message::new("m-001", "c-001", MessageRole::User, "逻辑解码怎么用？", 0)
        .expect("消息参数应当合法");
    repo.append_message(&message).expect("追加消息应当成功");

    let 读回 = repo
        .list_messages("c-001")
        .expect("读取应当成功")
        .into_iter()
        .next()
        .expect("消息还在");
    assert_eq!(读回.message_id, "m-001");
    assert_eq!(读回.conversation_id, "c-001");
    assert_eq!(读回.role, MessageRole::User);
    assert_eq!(读回.content, "逻辑解码怎么用？");
    assert_eq!(读回.seq, 0);
}

#[test]
fn 消息按会话内顺序排列() {
    let (_dir, conn) = 数据库();
    let repo = SqliteConversationRepository::new(&conn);

    repo.save_conversation(&会话("c-001")).expect("保存会话应当成功");

    for (id, role, seq) in [
        ("m-002", MessageRole::Assistant, 1),
        ("m-000", MessageRole::User, 0),
        ("m-001", MessageRole::User, 0),
    ] {
        let message = Message::new(id, "c-001", role, "内容", seq).expect("消息参数应当合法");
        repo.append_message(&message).expect("追加消息应当成功");
    }

    let 列表 = repo.list_messages("c-001").expect("读取应当成功");
    assert_eq!(列表.len(), 3);
    assert_eq!(列表[0].seq, 0);
    assert_eq!(列表[1].seq, 0);
    assert_eq!(列表[2].seq, 1);
}

#[test]
fn 消息引用来源会往返() {
    let (_dir, conn) = 数据库();
    let repo = SqliteConversationRepository::new(&conn);

    repo.save_conversation(&会话("c-001")).expect("保存会话应当成功");

    let message = Message::new("m-001", "c-001", MessageRole::Assistant, "回答", 0)
        .expect("消息参数应当合法")
        .with_citations(vec![
            KnowledgeClaimRef {
                knowledge_id: "k-001".into(),
                chunk_id: Some("c-000".into()),
                source_uri: Some("file:///notes/rust.md".into()),
            },
            KnowledgeClaimRef {
                knowledge_id: "k-002".into(),
                chunk_id: None,
                source_uri: None,
            },
        ]);
    repo.append_message(&message).expect("追加消息应当成功");

    let 列表 = repo.list_messages("c-001").expect("读取应当成功");
    assert_eq!(列表[0].citations.len(), 2);
    assert_eq!(列表[0].citations[0].knowledge_id, "k-001");
    assert_eq!(列表[0].citations[0].chunk_id.as_deref(), Some("c-000"));
    assert_eq!(列表[0].citations[1].knowledge_id, "k-002");
}

#[test]
fn 最后一条消息是序号最大的那条() {
    let (_dir, conn) = 数据库();
    let repo = SqliteConversationRepository::new(&conn);

    repo.save_conversation(&会话("c-001")).expect("保存会话应当成功");

    for (id, content, seq) in [
        ("m-001", "第一句", 0),
        ("m-002", "第二句", 1),
        ("m-003", "第三句", 2),
    ] {
        let message = Message::new(id, "c-001", MessageRole::User, content, seq)
            .expect("消息参数应当合法");
        repo.append_message(&message).expect("追加消息应当成功");
    }

    let 最后 = repo
        .last_message("c-001")
        .expect("读取应当成功")
        .expect("应当有消息");
    assert_eq!(最后.message_id, "m-003");
    assert_eq!(最后.content, "第三句");
}

#[test]
fn 没有消息时最后一条为空() {
    let (_dir, conn) = 数据库();
    let repo = SqliteConversationRepository::new(&conn);

    repo.save_conversation(&会话("c-001")).expect("保存会话应当成功");

    assert!(repo
        .last_message("c-001")
        .expect("读取应当成功")
        .is_none());
}

#[test]
fn 消息覆盖保存() {
    let (_dir, conn) = 数据库();
    let repo = SqliteConversationRepository::new(&conn);

    repo.save_conversation(&会话("c-001")).expect("保存会话应当成功");

    let message = Message::new("m-001", "c-001", MessageRole::Assistant, "初稿", 0)
        .expect("消息参数应当合法");
    repo.append_message(&message).expect("追加消息应当成功");

    let message = Message::new("m-001", "c-001", MessageRole::Assistant, "改稿", 0)
        .expect("消息参数应当合法");
    repo.append_message(&message).expect("覆盖保存应当成功");

    let 列表 = repo.list_messages("c-001").expect("读取应当成功");
    assert_eq!(列表.len(), 1, "同一条消息只应有一条");
    assert_eq!(列表[0].content, "改稿");
}

#[test]
fn 消息不能挂在不存在的会话上() {
    let (_dir, conn) = 数据库();
    let repo = SqliteConversationRepository::new(&conn);

    let message = Message::new("m-001", "不存在的会话", MessageRole::User, "内容", 0)
        .expect("消息参数应当合法");
    let 结果 = repo.append_message(&message);
    assert!(结果.is_err(), "外键不满足时应当报错");
}
