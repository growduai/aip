//! 记忆提取命令的集成测试。
//!
//! 依据 `docs/kernel.md` §2.2.5：自动提取只产出待确认候选，
//! 写入长期记忆必须经人工确认。
//! 依据 `docs/kernel.md` §2.2.2：可独立核验的外部事实归知识库，不产候选。
//!
//! 跑在真实 SQLite 上：应用层只经由仓储接口访问数据
//! （`docs/kernel.md` §8.1 约束 5）。

mod common;

use chrono::Utc;
use vp_application::commands::memory::记忆命令;
use vp_application::commands::memory_extract::记忆提取命令;
use vp_domain::conversation::{Conversation, Message, MessageRole};
use vp_domain::memory::MemoryStatus;
use vp_domain::ports::{ConversationRepository, PersonRepository};
use vp_storage::repository::{
    SqliteConversationRepository, SqliteMemoryRepository, SqlitePersonRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建好一个带数字人的实例数据库。
macro_rules! 实例 {
    () => {{
        let dir = tempfile::tempdir().expect("创建临时目录");
        let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");

        SqlitePersonRepository::new(&conn)
            .upsert_person(&vp_domain::ports::VPerson {
                person_id: "v-people-growdu".into(),
                display_name: "Growdu".into(),
                positioning: "技术型数字人".into(),
                instance_id: "inst-001".into(),
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .expect("保存数字人");

        (dir, conn)
    }};
}

/// 开一段会话并写入给定消息。
fn 建会话(
    会话仓储: &SqliteConversationRepository,
    消息列表: &[(&str, MessageRole, &str)],
) -> String {
    let 会话 = Conversation::new("conv-1", "v-people-growdu").expect("会话参数应当合法");
    会话仓储
        .save_conversation(&会话)
        .expect("保存会话应当成功");

    for (下标, (标识, 角色, 正文)) in 消息列表.iter().enumerate() {
        let 消息 = Message::new(*标识, "conv-1", *角色, *正文, 下标 as i64)
            .expect("消息参数应当合法");
        会话仓储
            .append_message(&消息)
            .expect("追加消息应当成功");
    }

    会话.conversation_id
}

#[test]
fn 从会话提取产出待确认候选() {
    let (_dir, conn) = 实例!();
    let 会话仓储 = SqliteConversationRepository::new(&conn);
    let 记忆仓储 = SqliteMemoryRepository::new(&conn);

    建会话(
        &会话仓储,
        &[
            ("msg-1", MessageRole::User, "我喜欢先给结论再解释"),
            ("msg-2", MessageRole::Assistant, "记住我喜欢简洁的表达"),
        ],
    );

    let 候选 = 记忆提取命令::new(&会话仓储, &记忆仓储, "v-people-growdu")
        .从会话提取("conv-1")
        .expect("提取应当成功");

    assert_eq!(候选.len(), 1, "只有用户的消息算数：{候选:?}");
    assert_eq!(候选[0].rule, "偏好陈述");
    assert_eq!(候选[0].source_message_id, "msg-1");
    assert_eq!(候选[0].item.status, MemoryStatus::Candidate);
    assert_eq!(候选[0].item.confirmed_by, None);
    assert!(候选[0].item.confidence.is_some());
}

#[test]
fn 提取的候选要人工确认才进长期记忆() {
    let (_dir, conn) = 实例!();
    let 会话仓储 = SqliteConversationRepository::new(&conn);
    let 记忆仓储 = SqliteMemoryRepository::new(&conn);

    建会话(
        &会话仓储,
        &[("msg-1", MessageRole::User, "以后都用中文回答")],
    );

    let 候选 = 记忆提取命令::new(&会话仓储, &记忆仓储, "v-people-growdu")
        .从会话提取("conv-1")
        .expect("提取应当成功");
    assert_eq!(候选.len(), 1);

    // 提取只落候选；确认要走人工那条路。
    let 已确认 = 记忆命令::new(&记忆仓储, "v-people-growdu")
        .确认记忆(&候选[0].item.memory_id, Some("editor-1"))
        .expect("确认应当成功");

    assert_eq!(已确认.status, MemoryStatus::Confirmed);
    assert_eq!(已确认.confirmed_by.as_deref(), Some("editor-1"));
}

#[test]
fn 外部事实不进记忆() {
    let (_dir, conn) = 实例!();
    let 会话仓储 = SqliteConversationRepository::new(&conn);
    let 记忆仓储 = SqliteMemoryRepository::new(&conn);

    建会话(
        &会话仓储,
        &[
            ("msg-1", MessageRole::User, "PostgreSQL 的版本是 16"),
            ("msg-2", MessageRole::User, "官方文档说这个参数在 17 之后被废弃"),
        ],
    );

    let 候选 = 记忆提取命令::new(&会话仓储, &记忆仓储, "v-people-growdu")
        .从会话提取("conv-1")
        .expect("提取应当成功");

    assert!(候选.is_empty(), "外部事实归知识库：{候选:?}");
}

#[test]
fn 重复提取不堆重复候选() {
    let (_dir, conn) = 实例!();
    let 会话仓储 = SqliteConversationRepository::new(&conn);
    let 记忆仓储 = SqliteMemoryRepository::new(&conn);

    建会话(
        &会话仓储,
        &[("msg-1", MessageRole::User, "我喜欢先给结论再解释")],
    );

    let 命令 = 记忆提取命令::new(&会话仓储, &记忆仓储, "v-people-growdu");
    let 第一次 = 命令.从会话提取("conv-1").expect("第一次提取应当成功");
    let 第二次 = 命令.从会话提取("conv-1").expect("第二次提取应当成功");

    assert_eq!(第一次.len(), 1);
    assert_eq!(第二次.len(), 0);
}
