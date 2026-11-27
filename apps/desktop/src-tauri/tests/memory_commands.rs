//! 桌面端记忆命令的集成测试。
//!
//! 命令逻辑放在 `*_of(&AppState)` 里，可被直接调用：
//! Tauri 的 `State` 没有公开构造方式。

use std::sync::Mutex;

use v_people_desktop_lib::memory::{
    confirm_memory_of, detect_memory_conflicts_of, expire_memory_of, list_memories_of,
    merge_memory_of, propose_memory_of, reject_memory_of, revise_memory_of,
    ProposeMemoryRequest,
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

/// 生成一条指定内容的候选。
fn 指定内容请求(类型: MemoryKind, 内容: &str) -> ProposeMemoryRequest {
    ProposeMemoryRequest {
        memory_type: 类型,
        content: 内容.into(),
        confidence: None,
        triage: MemoryTriage::Experience,
        source_kind: "conversation".into(),
        source_reference: None,
    }
}

#[test]
fn 互相矛盾的记忆会被挑出来并带上内容() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    propose_memory_of(&state, 指定内容请求(MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成成功");
    propose_memory_of(&state, 指定内容请求(MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成成功");

    let 冲突 = detect_memory_conflicts_of(&state).expect("冲突识别应当成功");

    assert_eq!(冲突.len(), 1);
    assert_eq!(冲突[0].kind, "polarity");
    let 内容: Vec<&str> = vec![冲突[0].left.content.as_str(), 冲突[0].right.content.as_str()];
    assert!(内容.contains(&"用户喜欢喝咖啡"));
    assert!(内容.contains(&"用户不喜欢喝咖啡"));
}

#[test]
fn 裁决保留一条之后冲突不再出现() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 一条 = propose_memory_of(&state, 指定内容请求(MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成成功");
    let 另一条 =
        propose_memory_of(&state, 指定内容请求(MemoryKind::Preference, "用户不喜欢喝咖啡"))
            .expect("候选应当生成成功");

    confirm_memory_of(&state, 一条.memory_id.clone(), None).expect("确认应当成功");
    confirm_memory_of(&state, 另一条.memory_id.clone(), None).expect("确认应当成功");

    merge_memory_of(
        &state,
        另一条.memory_id.clone(),
        一条.memory_id.clone(),
        None,
    )
    .expect("合并应当成功");

    let 冲突 = detect_memory_conflicts_of(&state).expect("冲突识别应当成功");
    assert!(冲突.is_empty(), "裁决之后不该再有冲突");
}

#[test]
fn 没有矛盾的记忆不报冲突() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    propose_memory_of(&state, 指定内容请求(MemoryKind::Preference, "用户偏好源码级分析"))
        .expect("候选应当生成成功");
    propose_memory_of(&state, 指定内容请求(MemoryKind::Preference, "用户偏好图表优先"))
        .expect("候选应当生成成功");

    let 冲突 = detect_memory_conflicts_of(&state).expect("冲突识别应当成功");
    assert!(冲突.is_empty());
}
