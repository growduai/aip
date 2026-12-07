//! 记忆运行时的行为测试。
//!
//! 依据 `docs/kernel.md` §2.2.5：记忆的自动提取允许，自动写入必须经人工确认；
//! 依据 §2.2.2：可独立核验的外部事实不进记忆。

mod common;

use common::假记忆仓储;
use vp_domain::memory::{MemoryEventType, MemoryKind, MemoryStatus, MemorySource};
use vp_domain::ports::MemoryRepository;
use vp_memory_runtime::{MemoryError, MemoryProposal, MemoryRuntime, MemoryTriage};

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
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);

    let item = runtime.propose(候选()).expect("候选应当生成成功");

    assert_eq!(item.status, MemoryStatus::Candidate);
    assert_eq!(item.confirmed_by, None);
    assert_eq!(item.memory_type, MemoryKind::Preference);
    assert_eq!(item.confidence, Some(0.8));
    assert_eq!(repo.load_item(&item.memory_id).unwrap().unwrap().status, MemoryStatus::Candidate);
}

#[test]
fn 候选生成会记下创建事件与来源() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);

    let item = runtime.propose(候选()).expect("候选应当生成成功");

    let events = repo.事件列表();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event_type, MemoryEventType::Created);
    assert_eq!(events[0].actor.as_deref(), Some("auto"));

    let sources = repo.list_sources(&item.memory_id).unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].kind, "conversation");
}

#[test]
fn 外部事实被拒收不进记忆() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);
    let mut proposal = 候选();
    proposal.triage = MemoryTriage::ExternalFact;

    let error = runtime.propose(proposal).unwrap_err();

    assert!(matches!(error, MemoryError::BelongsToKnowledge));
    assert!(
        repo.list_items("v-people-growdu", &Default::default())
            .unwrap()
            .is_empty(),
        "外部事实不该留下记忆条目"
    );
}

#[test]
fn 人工确认后才进入长期记忆() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);
    let item = runtime.propose(候选()).unwrap();

    let confirmed = runtime
        .confirm(&item.memory_id, "editor-1")
        .expect("确认应当成功");

    assert_eq!(confirmed.status, MemoryStatus::Confirmed);
    assert_eq!(confirmed.confirmed_by.as_deref(), Some("editor-1"));
    assert!(confirmed.confirmed_at.is_some());

    let events = repo.事件列表();
    assert_eq!(events.len(), 2);
    assert_eq!(events[1].event_type, MemoryEventType::Confirmed);
    assert_eq!(events[1].actor.as_deref(), Some("editor-1"));
}

#[test]
fn 没有确认人不能确认() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);
    let item = runtime.propose(候选()).unwrap();

    assert!(runtime.confirm(&item.memory_id, "  ").is_err());
    assert_eq!(
        repo.load_item(&item.memory_id).unwrap().unwrap().status,
        MemoryStatus::Candidate
    );
}

#[test]
fn 确认不存在的记忆会报错() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);

    assert!(matches!(
        runtime.confirm("m-不存在", "editor-1"),
        Err(MemoryError::NotFound(_))
    ));
}

#[test]
fn 拒绝候选会删掉条目并留下删除事件() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);
    let item = runtime.propose(候选()).unwrap();

    runtime.reject(&item.memory_id, "editor-1").unwrap();

    assert!(repo.load_item(&item.memory_id).unwrap().is_none());
    let events = repo.事件列表();
    assert_eq!(events.last().unwrap().event_type, MemoryEventType::Deleted);
}

#[test]
fn 修订记忆会退回待确认并记修订事件() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);
    let item = runtime.propose(候选()).unwrap();
    runtime.confirm(&item.memory_id, "editor-1").unwrap();

    let revised = runtime
        .revise(&item.memory_id, "用户偏好先给结论", "editor-1")
        .unwrap();

    assert_eq!(revised.status, MemoryStatus::Candidate);
    assert_eq!(revised.confirmed_by, None);
    assert_eq!(revised.content, "用户偏好先给结论");
    let events = repo.事件列表();
    assert_eq!(events.last().unwrap().event_type, MemoryEventType::Revised);
}

#[test]
fn 失效与合并都留下事件() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);

    let first = runtime.propose(候选()).unwrap();
    runtime.confirm(&first.memory_id, "editor-1").unwrap();
    runtime.expire(&first.memory_id, "editor-1").unwrap();
    assert_eq!(
        repo.load_item(&first.memory_id).unwrap().unwrap().status,
        MemoryStatus::Expired
    );

    let second = runtime.propose(候选()).unwrap();
    runtime.confirm(&second.memory_id, "editor-1").unwrap();
    runtime.merge(&second.memory_id, &first.memory_id, "editor-1").unwrap();
    assert_eq!(
        repo.load_item(&second.memory_id).unwrap().unwrap().status,
        MemoryStatus::Superseded
    );

    let events = repo.事件列表();
    assert!(events
        .iter()
        .any(|event| event.event_type == MemoryEventType::Expired));
    assert!(events
        .iter()
        .any(|event| event.event_type == MemoryEventType::Merged));
}

#[test]
fn 上下文只取已确认的记忆() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);

    let 已确认 = runtime.propose(候选()).unwrap();
    runtime.confirm(&已确认.memory_id, "editor-1").unwrap();
    let 待确认 = runtime.propose(候选()).unwrap();

    let selected = runtime
        .select("v-people-growdu", &[], 10)
        .expect("选择应当成功");

    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].memory_id, 已确认.memory_id);
    assert_ne!(selected[0].memory_id, 待确认.memory_id);
}

#[test]
fn 上下文选择可按类型过滤并限制条数() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);

    let mut preference = 候选();
    preference.memory_type = MemoryKind::Preference;
    let preference = runtime.propose(preference).unwrap();
    runtime.confirm(&preference.memory_id, "editor-1").unwrap();

    let mut project = 候选();
    project.memory_type = MemoryKind::Project;
    let project = runtime.propose(project).unwrap();
    runtime.confirm(&project.memory_id, "editor-1").unwrap();

    let selected = runtime
        .select("v-people-growdu", &[MemoryKind::Project], 10)
        .expect("选择应当成功");
    assert_eq!(selected.len(), 1);
    assert_eq!(selected[0].memory_type, MemoryKind::Project);

    let selected = runtime
        .select("v-people-growdu", &[MemoryKind::Preference, MemoryKind::Project], 10)
        .expect("选择应当成功");
    assert_eq!(selected.len(), 2, "多类型过滤时两类都应当返回");

    let selected = runtime
        .select("v-people-growdu", &[MemoryKind::Preference, MemoryKind::Project], 1)
        .expect("选择应当成功");
    assert_eq!(selected.len(), 1, "限制条数后只返回一条");
}
