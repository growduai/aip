//! 记忆命令层的集成测试。
//!
//! 覆盖 `delete_memory`：删除落在「已失效」状态上并留一条删除事件，
//! **条目行不删**——硬删会把记忆事件与来源级联清掉，
//! 留不下「谁在什么时候删的」。
//!
//! 应用层只经由仓储接口访问数据，不直接依赖数据库驱动
//! （`docs/kernel.md` §8.1 约束 5）。

use chrono::Utc;
use vp_application::commands::memory::{ProposeMemoryRequest, 记忆命令};
use vp_domain::memory::{MemoryEventType, MemoryKind, MemoryStatus};
use vp_domain::ports::{MemoryRepository, PersonRepository};
use vp_storage::repository::{SqliteMemoryRepository, SqlitePersonRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建好一个带数字人的实例数据库。
macro_rules! 数据库 {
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

/// 一条待确认候选。
fn 候选() -> ProposeMemoryRequest {
    ProposeMemoryRequest {
        memory_type: MemoryKind::Preference,
        content: "用户偏好源码级分析".into(),
        confidence: Some(0.8),
        triage: Default::default(),
        source_kind: "conversation".into(),
        source_reference: Some("session-42".into()),
    }
}

#[test]
fn 删除记忆后落到已失效并留下删除事件() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let 命令 = 记忆命令::new(&memory, "v-people-growdu");

    let 候选 = 命令.提议记忆(候选()).expect("候选应当生成成功");
    let 删除后 = 命令
        .删除记忆(&候选.memory_id, Some("editor-1"))
        .expect("删除应当成功");

    assert_eq!(删除后.status, MemoryStatus::Expired);
    // 条目行还在：硬删会把事件与来源一起级联清掉。
    assert!(memory.load_item(&候选.memory_id).unwrap().is_some());

    let 事件 = memory.list_events(&候选.memory_id).unwrap();
    assert_eq!(事件.last().unwrap().event_type, MemoryEventType::Deleted);
    assert_eq!(事件.last().unwrap().actor.as_deref(), Some("editor-1"));
}

#[test]
fn 删除事件与标记失效的事件不是一回事() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let 命令 = 记忆命令::new(&memory, "v-people-growdu");

    let 候选 = 命令.提议记忆(候选()).expect("候选应当生成成功");
    命令.删除记忆(&候选.memory_id, Some("editor-1")).unwrap();

    let 事件 = memory.list_events(&候选.memory_id).unwrap();
    // 事件类型记 deleted：记忆事件里能看出这条是用户主动删的。
    assert!(!事件
        .iter()
        .any(|事件| 事件.event_type == MemoryEventType::Expired));
}

#[test]
fn 已确认的记忆删掉也落到已失效() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let 命令 = 记忆命令::new(&memory, "v-people-growdu");

    let 候选 = 命令.提议记忆(候选()).expect("候选应当生成成功");
    命令
        .确认记忆(&候选.memory_id, Some("editor-1"))
        .expect("确认应当成功");
    let 删除后 = 命令
        .删除记忆(&候选.memory_id, Some("editor-1"))
        .expect("删除应当成功");

    assert_eq!(删除后.status, MemoryStatus::Expired);
}

#[test]
fn 删过的记忆再删一次不算错() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let 命令 = 记忆命令::new(&memory, "v-people-growdu");

    let 候选 = 命令.提议记忆(候选()).expect("候选应当生成成功");
    命令.删除记忆(&候选.memory_id, Some("editor-1")).unwrap();
    let 再删 = 命令
        .删除记忆(&候选.memory_id, Some("editor-1"))
        .expect("再删一次不该红");

    assert_eq!(再删.status, MemoryStatus::Expired);
    // 再删一次不会再记一条事件：重复的删除事件没有信息量。
    let 事件 = memory.list_events(&候选.memory_id).unwrap();
    assert_eq!(
        事件
            .iter()
            .filter(|事件| 事件.event_type == MemoryEventType::Deleted)
            .count(),
        1
    );
}

#[test]
fn 删不存在的记忆会报错() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let 命令 = 记忆命令::new(&memory, "v-people-growdu");

    assert!(命令.删除记忆("m-不存在", Some("editor-1")).is_err());
}

#[test]
fn 删除不给出操作人时用默认操作人() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let 命令 = 记忆命令::new(&memory, "v-people-growdu");

    let 候选 = 命令.提议记忆(候选()).expect("候选应当生成成功");
    命令.删除记忆(&候选.memory_id, None).expect("删除应当成功");

    let 事件 = memory.list_events(&候选.memory_id).unwrap();
    assert_eq!(事件.last().unwrap().actor.as_deref(), Some("user"));
}
