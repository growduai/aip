//! 桌面端记忆命令的集成测试。
//!
//! 命令逻辑放在 `*_of(&AppState)` 里，可被直接调用：
//! Tauri 的 `State` 没有公开构造方式。

use std::sync::Mutex;

use v_people_desktop_lib::memory::{
    confirm_memory_of, expire_memory_of, list_memories_of, propose_memory_of,
    reject_memory_of, revise_memory_of, ProposeMemoryRequest,
};
use v_people_desktop_lib::AppState;
use vp_domain::memory::{MemoryKind, MemoryStatus};
use vp_memory_runtime::MemoryTriage;
use vp_storage::bootstrap::{database_path, ensure_instance};
use vp_storage::repository::{
    OwnedKnowledgeRepository, OwnedKnowledgeSearchRepository, OwnedMemoryRepository,
    OwnedPersonaRepository, OwnedPersonRepository, OwnedTaskRepository,
};

fn 状态(root: &std::path::Path) -> AppState {
    let instance = ensure_instance(root, "v-people").expect("初始化实例");
    let db_path = database_path(root);

    AppState {
        instance,
        people: Mutex::new(OwnedPersonRepository::open(&db_path).expect("打开数字人仓储")),
        persona: Mutex::new(OwnedPersonaRepository::open(&db_path).expect("打开人格仓储")),
        tasks: Mutex::new(OwnedTaskRepository::open(&db_path).expect("打开任务仓储")),
        knowledge: Mutex::new(OwnedKnowledgeRepository::open(&db_path).expect("打开知识仓储")),
        knowledge_search: Mutex::new(
            OwnedKnowledgeSearchRepository::open(&db_path).expect("打开知识检索仓储"),
        ),
        memory: Mutex::new(OwnedMemoryRepository::open(&db_path).expect("打开记忆仓储")),
    }
}

fn 候选请求() -> ProposeMemoryRequest {
    ProposeMemoryRequest {
        memory_type: MemoryKind::Preference,
        content: "用户偏好源码级分析".into(),
        confidence: Some(0.8),
        triage: MemoryTriage::Experience,
        source_kind: "conversation".into(),
        source_reference: Some("session-42".into()),
    }
}

#[test]
fn 候选生成后落在待确认态() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let item = propose_memory_of(&state, 候选请求()).expect("候选应当生成成功");

    assert_eq!(item.status, MemoryStatus::Candidate);
    assert_eq!(item.confirmed_by, None);

    let items = list_memories_of(&state).expect("列表应当读得到");
    assert_eq!(items.len(), 1);
}

#[test]
fn 确认之后记忆进入已确认态() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let item = propose_memory_of(&state, 候选请求()).expect("候选应当生成成功");
    let confirmed = confirm_memory_of(&state, item.memory_id.clone(), Some("editor-1".into()))
        .expect("确认应当成功");

    assert_eq!(confirmed.status, MemoryStatus::Confirmed);
    assert_eq!(confirmed.confirmed_by.as_deref(), Some("editor-1"));
}

#[test]
fn 空确认人被拒绝() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let item = propose_memory_of(&state, 候选请求()).expect("候选应当生成成功");

    assert!(confirm_memory_of(&state, item.memory_id.clone(), Some("  ".into())).is_err());
}

#[test]
fn 拒绝候选后列表里没有它() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let item = propose_memory_of(&state, 候选请求()).expect("候选应当生成成功");
    reject_memory_of(&state, item.memory_id.clone(), None).expect("拒绝应当成功");

    assert!(list_memories_of(&state).expect("列表应当读得到").is_empty());
}

#[test]
fn 修订与失效都能走通() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let item = propose_memory_of(&state, 候选请求()).expect("候选应当生成成功");
    confirm_memory_of(&state, item.memory_id.clone(), None).expect("确认应当成功");

    let revised = revise_memory_of(
        &state,
        item.memory_id.clone(),
        "用户偏好先给结论".into(),
        None,
    )
    .expect("修订应当成功");
    assert_eq!(revised.status, MemoryStatus::Candidate);
    assert_eq!(revised.confirmed_by, None);

    expire_memory_of(&state, item.memory_id.clone(), None).expect("失效应当成功");
    let items = list_memories_of(&state).expect("列表应当读得到");
    assert_eq!(items[0].status, MemoryStatus::Expired);
}

#[test]
fn 外部事实不进记忆() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());
    let mut request = 候选请求();
    request.triage = MemoryTriage::ExternalFact;

    assert!(propose_memory_of(&state, request).is_err());
    assert!(list_memories_of(&state).expect("列表应当读得到").is_empty());
}
