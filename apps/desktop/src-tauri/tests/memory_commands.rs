//! 桌面端记忆命令的集成测试。
//!
//! 命令逻辑放在 `*_of(&AppState)` 里，可被直接调用：
//! Tauri 的 `State` 没有公开构造方式。

use v_people_desktop_lib::chat::{create_conversation_of, send_message_of};
use v_people_desktop_lib::memory::{
    confirm_memory_of, delete_memory_of, detect_memory_conflicts_of, expire_memory_of,
    extract_memory_candidates_of, list_memories_of, list_memory_events_of, merge_memory_of,
    propose_memory_of, reject_memory_of, revise_memory_of, ProposeMemoryRequest,
};
mod common;

use v_people_desktop_lib::AppState;
use vp_domain::memory::{MemoryEventType, MemoryKind, MemoryStatus};
use vp_memory_runtime::MemoryTriage;

fn 状态(root: &std::path::Path) -> AppState {
    // 测试固定用本地供应方：真去调远程接口，余额不足就红，余额够就飘。
    common::本地化(AppState::open(root, "v-people").expect("初始化实例"))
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
fn 删除记忆后落到已失效并留下删除事件() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let item = propose_memory_of(&state, 候选请求()).expect("候选应当生成成功");
    let 删除后 = delete_memory_of(&state, item.memory_id.clone(), Some("editor-1".into()))
        .expect("删除应当成功");

    assert_eq!(删除后.status, MemoryStatus::Expired);

    // 删除要能被事件记录：条目行留着，事件也在。
    let 事件 = list_memory_events_of(&state, item.memory_id.clone()).expect("事件应当读得到");
    assert!(
        事件.iter().any(|事件| 事件.event_type == MemoryEventType::Deleted),
        "删除应当留下一条 deleted 事件"
    );
    assert_eq!(事件.last().unwrap().actor.as_deref(), Some("editor-1"));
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

#[test]
fn 从会话提取记忆候选() {
    let root = tempfile::tempdir().expect("创建临时目录");
    // 这里要能发消息，所以用带人格的夹具。
    let state = common::状态(root.path());

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    send_message_of(
        &state,
        conversation.conversation_id.clone(),
        "我喜欢先给结论再解释".into(),
    )
    .expect("发送应当成功");

    let 候选 = extract_memory_candidates_of(&state, conversation.conversation_id.clone())
        .expect("提取应当成功");

    assert_eq!(候选.len(), 1);
    assert_eq!(候选[0].rule, "偏好陈述");
    // 自动提取只落候选，不自动写进长期记忆（docs/kernel.md §2.2.5）。
    assert_eq!(候选[0].item.status, MemoryStatus::Candidate);
    assert_eq!(候选[0].item.confirmed_by, None);

    let 记忆列表 = list_memories_of(&state).expect("列表应当读得到");
    assert_eq!(记忆列表.len(), 1);
    assert_eq!(记忆列表[0].status, MemoryStatus::Candidate);
}

#[test]
fn 外部事实不进提取() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    send_message_of(
        &state,
        conversation.conversation_id.clone(),
        "PostgreSQL 的版本是 16".into(),
    )
    .expect("发送应当成功");

    let 候选 = extract_memory_candidates_of(&state, conversation.conversation_id.clone())
        .expect("提取应当成功");

    assert!(候选.is_empty(), "外部事实归知识库，不该产候选");
    assert!(list_memories_of(&state).expect("列表应当读得到").is_empty());
}
