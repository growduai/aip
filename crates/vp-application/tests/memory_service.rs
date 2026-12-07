//! 记忆编排服务的集成测试。
//!
//! 覆盖 P2-C5a：候选提取、人工确认与治理动作跑在真实 SQLite 上。
//! 应用层只经由仓储接口访问数据，不直接依赖数据库驱动
//! （`docs/kernel.md` §8.1 约束 5）。

use chrono::Utc;
use vp_application::services::memory::{MemoryError, MemoryService};
use vp_domain::memory::{MemoryFilter, MemoryKind, MemorySource, MemoryStatus};
use vp_domain::ports::{MemoryRepository, PersonRepository};
use vp_memory_runtime::{MemoryProposal, MemoryTriage};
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

fn 候选() -> MemoryProposal {
    MemoryProposal {
        person_id: "v-people-growdu".into(),
        memory_type: MemoryKind::Preference,
        content: "用户偏好源码级分析".into(),
        confidence: Some(0.8),
        triage: MemoryTriage::Experience,
        source: MemorySource {
            source_id: "s-1".into(),
            memory_id: String::new(),
            kind: "conversation".into(),
            reference: Some("session-42".into()),
            occurred_at: None,
        },
    }
}

#[test]
fn 候选生成后落在待确认态() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let service = MemoryService::new(&memory);

    let item = service.propose(候选()).expect("候选应当生成成功");

    assert_eq!(item.status, MemoryStatus::Candidate);
    assert_eq!(item.confirmed_by, None);
}

#[test]
fn 人工确认后才进入长期记忆() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let service = MemoryService::new(&memory);

    let item = service.propose(候选()).expect("候选应当生成成功");
    let confirmed = service
        .confirm(&item.memory_id, "editor-1")
        .expect("确认应当成功");

    assert_eq!(confirmed.status, MemoryStatus::Confirmed);
    assert_eq!(confirmed.confirmed_by.as_deref(), Some("editor-1"));
}

#[test]
fn 没有确认人不能确认() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let service = MemoryService::new(&memory);

    let item = service.propose(候选()).expect("候选应当生成成功");

    assert!(service.confirm(&item.memory_id, "  ").is_err());
    assert_eq!(
        memory.load_item(&item.memory_id).unwrap().unwrap().status,
        MemoryStatus::Candidate
    );
}

#[test]
fn 外部事实不进记忆() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let service = MemoryService::new(&memory);
    let mut proposal = 候选();
    proposal.triage = MemoryTriage::ExternalFact;

    assert!(matches!(
        service.propose(proposal),
        Err(MemoryError::Runtime(_))
    ));
    assert!(memory
        .list_items("v-people-growdu", &MemoryFilter::new())
        .unwrap()
        .is_empty());
}

#[test]
fn 治理动作都留下事件与来源() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let service = MemoryService::new(&memory);

    let item = service.propose(候选()).expect("候选应当生成成功");
    service.confirm(&item.memory_id, "editor-1").unwrap();
    service.revise(&item.memory_id, "用户偏好先给结论", "editor-1").unwrap();
    service.expire(&item.memory_id, "editor-1").unwrap();

    let events = service.events(&item.memory_id).expect("事件应当读得到");
    let types: Vec<&str> = events
        .iter()
        .map(|event| event.event_type.as_str())
        .collect();
    assert!(types.contains(&"created"));
    assert!(types.contains(&"confirmed"));
    assert!(types.contains(&"revised"));
    assert!(types.contains(&"expired"));

    let sources = service.sources(&item.memory_id).expect("来源应当读得到");
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].kind, "conversation");
}

#[test]
fn 上下文只取已确认的记忆() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let service = MemoryService::new(&memory);

    let 已确认 = service.propose(候选()).expect("候选应当生成成功");
    service.confirm(&已确认.memory_id, "editor-1").unwrap();
    let 待确认 = service.propose(候选()).expect("候选应当生成成功");

    let selected = service
        .select("v-people-growdu", &[], 10)
        .expect("选择应当成功");

    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].memory_id, 已确认.memory_id);
    assert_ne!(selected[0].memory_id, 待确认.memory_id);
}

#[test]
fn 拒绝候选会删掉条目() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let service = MemoryService::new(&memory);

    let item = service.propose(候选()).expect("候选应当生成成功");
    service.reject(&item.memory_id, "editor-1").unwrap();

    assert!(memory.load_item(&item.memory_id).unwrap().is_none());
}

/// 生成一条指定内容的候选。
fn 指定内容候选(编号: usize, 类型: MemoryKind, 内容: &str) -> MemoryProposal {
    MemoryProposal {
        person_id: "v-people-growdu".into(),
        memory_type: 类型,
        content: 内容.into(),
        confidence: None,
        triage: MemoryTriage::Experience,
        source: MemorySource {
            source_id: format!("s-{编号}"),
            memory_id: String::new(),
            kind: "conversation".into(),
            reference: None,
            occurred_at: None,
        },
    }
}

#[test]
fn 互相矛盾的记忆会被挑出来() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let service = MemoryService::new(&memory);

    service
        .propose(指定内容候选(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成成功");
    service
        .propose(指定内容候选(
            2,
            MemoryKind::Preference,
            "用户不喜欢喝咖啡",
        ))
        .expect("候选应当生成成功");

    let 冲突 = service
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert_eq!(冲突.len(), 1);
    assert_eq!(冲突[0].kind, vp_memory_runtime::ConflictKind::Polarity);
}

#[test]
fn 裁决保留一条之后冲突消失() {
    let (_dir, conn) = 数据库!();
    let memory = SqliteMemoryRepository::new(&conn);
    let service = MemoryService::new(&memory);

    let 一条 = service
        .propose(指定内容候选(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成成功");
    let 另一条 = service
        .propose(指定内容候选(
            2,
            MemoryKind::Preference,
            "用户不喜欢喝咖啡",
        ))
        .expect("候选应当生成成功");

    service
        .confirm(&一条.memory_id, "editor-1")
        .expect("确认应当成功");
    service
        .confirm(&另一条.memory_id, "editor-1")
        .expect("确认应当成功");

    service
        .merge(&另一条.memory_id, &一条.memory_id, "editor-1")
        .expect("合并应当成功");

    let 冲突 = service
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");
    assert!(冲突.is_empty(), "裁决之后不该再有冲突");

    let 保留 = service
        .list(
            "v-people-growdu",
            &MemoryFilter::new().with_status(MemoryStatus::Confirmed),
        )
        .expect("列出应当成功");
    assert_eq!(保留.len(), 1, "只留下被保留的那条");
    assert_eq!(保留[0].memory_id, 一条.memory_id);
}
