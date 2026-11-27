//! 桌面端知识命令的集成测试。
//!
//! 命令逻辑放在 `*_of(&AppState)` 里，可被直接调用：
//! Tauri 的 `State` 没有公开构造方式。

use std::sync::Mutex;

use v_people_desktop_lib::knowledge::{
    delete_knowledge_of, import_knowledge_of, list_knowledge_of, reindex_knowledge_of,
    review_knowledge_of, search_knowledge_of, ImportKnowledgeRequest,
};
use v_people_desktop_lib::AppState;
use vp_domain::knowledge::{KnowledgeLifecycle, VerificationStatus};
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

fn 导入请求() -> ImportKnowledgeRequest {
    ImportKnowledgeRequest {
        title: "Rust 所有权".into(),
        knowledge_type: "技术笔记".into(),
        content: "所有权是 Rust 的核心概念，内存管理与并发安全是另外两个主题。".into(),
        source_uri: "file:///notes/rust.md".into(),
        source_locator: Some("#所有权".into()),
        sensitivity: Default::default(),
        valid_from: None,
        valid_until: None,
        needs_human: None,
    }
}

#[test]
fn 导入后条目生效并出现在列表里() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let outcome = import_knowledge_of(&state, 导入请求()).expect("导入应当成功");
    assert_eq!(outcome.item.lifecycle, KnowledgeLifecycle::Active);
    assert_eq!(outcome.item.verification_status, VerificationStatus::Passed);
    assert!(outcome.chunk_count > 0, "应当切出片段");

    let items = list_knowledge_of(&state).expect("列表应当读得到");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Rust 所有权");
}

#[test]
fn 导入后可以检索到并带来源() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    import_knowledge_of(&state, 导入请求()).expect("导入应当成功");

    let hits = search_knowledge_of(&state, "所有权".into(), Some(5)).expect("检索应当成功");
    assert!(!hits.is_empty(), "应当检索到内容");
    assert_eq!(hits[0].source_uri, "file:///notes/rust.md");
    assert_eq!(hits[0].source_locator.as_deref(), Some("#所有权"));
}

#[test]
fn 删除条目后列表与检索都为空() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let outcome = import_knowledge_of(&state, 导入请求()).expect("导入应当成功");
    delete_knowledge_of(&state, outcome.item.knowledge_id.clone()).expect("删除应当成功");

    assert!(list_knowledge_of(&state).expect("列表应当读得到").is_empty());
    assert!(
        search_knowledge_of(&state, "所有权".into(), Some(5))
            .expect("检索应当成功")
            .is_empty()
    );
}

#[test]
fn 重建索引之后仍然检索得到() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    import_knowledge_of(&state, 导入请求()).expect("导入应当成功");
    reindex_knowledge_of(&state).expect("重建索引应当成功");

    assert!(
        !search_knowledge_of(&state, "所有权".into(), Some(5))
            .expect("检索应当成功")
            .is_empty()
    );
}

#[test]
fn 删除不存在的条目会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    assert!(delete_knowledge_of(&state, "k-不存在".into()).is_err());
}

#[test]
fn 空内容导入会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());
    let mut request = 导入请求();
    request.content = "   ".into();

    assert!(import_knowledge_of(&state, request).is_err());
}

#[test]
fn 待复核条目可以人工裁决() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let mut request = 导入请求();
    request.needs_human = Some(true);
    let outcome = import_knowledge_of(&state, request).expect("导入应当成功");
    assert_eq!(outcome.item.verification_status, VerificationStatus::Flagged);

    let reviewed = review_knowledge_of(
        &state,
        outcome.item.knowledge_id.clone(),
        true,
        Some("editor-1".into()),
    )
    .expect("裁决应当成功");

    assert_eq!(reviewed.lifecycle, KnowledgeLifecycle::Active);
    assert_eq!(reviewed.verification_status, VerificationStatus::Passed);
}

#[test]
fn 裁决不通过则条目驳回() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let mut request = 导入请求();
    request.needs_human = Some(true);
    let outcome = import_knowledge_of(&state, request).expect("导入应当成功");

    let reviewed = review_knowledge_of(&state, outcome.item.knowledge_id.clone(), false, None)
        .expect("裁决应当成功");

    assert_eq!(reviewed.lifecycle, KnowledgeLifecycle::Rejected);
}
