//! 记忆仓储的集成测试。
//!
//! 覆盖 P2-C4b：记忆条目、事件与来源的落库与读回。
//! 断言都对着真实 SQLite 库跑。

use chrono::Utc;
use vp_domain::memory::{
    MemoryEvent, MemoryEventType, MemoryItem, MemoryKind, MemoryStatus, Sensitivity,
};
use vp_domain::ports::{MemoryRepository, PersonRepository, VPerson};
use vp_storage::repository::{SqliteMemoryRepository, SqlitePersonRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

fn 数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    (dir, conn)
}

fn 数字人() -> VPerson {
    VPerson {
        person_id: "v-people-growdu".into(),
        display_name: "Growdu".into(),
        positioning: "技术型数字人".into(),
        instance_id: "inst-001".into(),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

fn 记忆(memory_id: &str, memory_type: MemoryKind) -> MemoryItem {
    MemoryItem::new(
        "v-people-growdu",
        memory_id,
        memory_type,
        "用户偏好源码级分析",
    )
    .expect("记忆参数应当合法")
}

fn 仓储<'a>(conn: &'a rusqlite::Connection) -> SqliteMemoryRepository<'a> {
    SqliteMemoryRepository::new(conn)
}

fn 建人(conn: &rusqlite::Connection) {
    SqlitePersonRepository::new(conn)
        .upsert_person(&数字人())
        .expect("写入数字人");
}

#[test]
fn 记忆保存后可以读回() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let mut item = 记忆("m-1", MemoryKind::Preference);
    item.confirm("editor-1").unwrap();
    item.confidence = Some(0.9);
    item.sensitivity = Sensitivity::High;

    仓储(&conn).save_item(&item).unwrap();

    let loaded = 仓储(&conn).load_item("m-1").unwrap().expect("应当读回记忆");
    assert_eq!(loaded.memory_id, item.memory_id);
    assert_eq!(loaded.person_id, item.person_id);
    assert_eq!(loaded.memory_type, item.memory_type);
    assert_eq!(loaded.content, item.content);
    assert_eq!(loaded.status, item.status);
    assert_eq!(loaded.confidence, item.confidence);
    assert_eq!(loaded.confirmed_by, item.confirmed_by);
    assert_eq!(loaded.confirmed_at, item.confirmed_at);
    assert_eq!(loaded.version, item.version);
    assert_eq!(loaded.sensitivity, item.sensitivity);
    assert_eq!(loaded.created_at, item.created_at);
    assert_eq!(loaded.updated_at, item.updated_at);
}

#[test]
fn 落库的状态列用的是文档里的字面量() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let mut item = 记忆("m-1", MemoryKind::Project);
    item.confirm("editor-1").unwrap();
    item.sensitivity = Sensitivity::High;
    仓储(&conn).save_item(&item).unwrap();

    let row: (String, String, String) = conn
        .query_row(
            "SELECT memory_type, status, sensitivity FROM memory_items WHERE memory_id = ?1",
            ["m-1"],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(row.0, "project");
    assert_eq!(row.1, "confirmed");
    assert_eq!(row.2, "high");
}

#[test]
fn 重复保存是覆盖而不是新增() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let mut item = 记忆("m-1", MemoryKind::Context);
    仓储(&conn).save_item(&item).unwrap();

    item.content = "改过的内容".into();
    item.status = MemoryStatus::Expired;
    仓储(&conn).save_item(&item).unwrap();

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM memory_items", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 1, "同一个 memory_id 不应产生两条记录");

    let loaded = 仓储(&conn).load_item("m-1").unwrap().unwrap();
    assert_eq!(loaded.content, "改过的内容");
    assert_eq!(loaded.status, MemoryStatus::Expired);
}

#[test]
fn 找不到的记忆读回为空() {
    let (_dir, conn) = 数据库();
    assert!(仓储(&conn).load_item("不存在的记忆").unwrap().is_none());
}

#[test]
fn 可以按类型与状态过滤() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    let repo = 仓储(&conn);

    let mut 已确认 = 记忆("m-confirmed", MemoryKind::Preference);
    已确认.confirm("editor-1").unwrap();
    repo.save_item(&已确认).unwrap();
    repo.save_item(&记忆("m-candidate", MemoryKind::Project)).unwrap();

    let filter = vp_domain::memory::MemoryFilter::new().with_type(MemoryKind::Preference);
    let items = repo.list_items("v-people-growdu", &filter).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].memory_id, "m-confirmed");

    let filter = vp_domain::memory::MemoryFilter::new().with_status(MemoryStatus::Candidate);
    let items = repo.list_items("v-people-growdu", &filter).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].memory_id, "m-candidate");

    let items = repo
        .list_items("v-people-growdu", &vp_domain::memory::MemoryFilter::new())
        .unwrap();
    assert_eq!(items.len(), 2);
}

#[test]
fn 记忆列表只包含自己的数字人() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    let repo = 仓储(&conn);
    repo.save_item(&记忆("m-1", MemoryKind::Context)).unwrap();

    let items = repo
        .list_items("v-people-other", &vp_domain::memory::MemoryFilter::new())
        .unwrap();
    assert!(items.is_empty());
}

#[test]
fn 事件可以追加并按时间读回() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    let repo = 仓储(&conn);
    repo.save_item(&记忆("m-1", MemoryKind::Reflection)).unwrap();

    repo.append_event(&MemoryEvent {
        event_id: "e-1".into(),
        memory_id: "m-1".into(),
        event_type: MemoryEventType::Created,
        payload: None,
        actor: Some("system".into()),
        occurred_at: Utc::now(),
    })
    .unwrap();
    repo.append_event(&MemoryEvent {
        event_id: "e-2".into(),
        memory_id: "m-1".into(),
        event_type: MemoryEventType::Confirmed,
        payload: Some("用户确认".into()),
        actor: Some("editor-1".into()),
        occurred_at: Utc::now(),
    })
    .unwrap();

    let events = repo.list_events("m-1").unwrap();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].event_id, "e-1");
    assert_eq!(events[0].event_type, MemoryEventType::Created);
    assert_eq!(events[1].event_type, MemoryEventType::Confirmed);
    assert_eq!(events[1].actor.as_deref(), Some("editor-1"));
}

#[test]
fn 来源可以读回() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    let repo = 仓储(&conn);
    repo.save_item(&记忆("m-1", MemoryKind::Interaction)).unwrap();

    repo.save_source(&vp_domain::memory::MemorySource {
        source_id: "s-1".into(),
        memory_id: "m-1".into(),
        kind: "conversation".into(),
        reference: Some("session-42".into()),
        occurred_at: Some(Utc::now()),
    })
    .unwrap();

    let sources = repo.list_sources("m-1").unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].source_id, "s-1");
    assert_eq!(sources[0].kind, "conversation");
    assert_eq!(sources[0].reference.as_deref(), Some("session-42"));
    assert!(sources[0].occurred_at.is_some());
}

#[test]
fn 删除记忆会连带清掉事件与来源() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    let repo = 仓储(&conn);
    repo.save_item(&记忆("m-1", MemoryKind::Context)).unwrap();
    repo.append_event(&MemoryEvent {
        event_id: "e-1".into(),
        memory_id: "m-1".into(),
        event_type: MemoryEventType::Created,
        payload: None,
        actor: None,
        occurred_at: Utc::now(),
    })
    .unwrap();
    repo.save_source(&vp_domain::memory::MemorySource {
        source_id: "s-1".into(),
        memory_id: "m-1".into(),
        kind: "conversation".into(),
        reference: None,
        occurred_at: None,
    })
    .unwrap();

    repo.delete_item("m-1").unwrap();

    assert!(repo.load_item("m-1").unwrap().is_none());
    assert!(repo.list_events("m-1").unwrap().is_empty());
    assert!(repo.list_sources("m-1").unwrap().is_empty());
}
