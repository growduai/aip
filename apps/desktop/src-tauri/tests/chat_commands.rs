//! 桌面端对话命令的集成测试。
//!
//! 命令逻辑放在 `*_of(&AppState)` 里，可被直接调用：
//! Tauri 的 `State` 没有公开构造方式。
//!
//! 覆盖 P3-C13：一次发送要走完「记用户消息 → 建任务并冻结执行上下文 →
//! 跑智能体 → 记数字人回复」这一整条链路，跑在真实 SQLite 上。

mod common;

use v_people_desktop_lib::chat::{
    create_conversation_of, list_conversations_of, list_messages_of, send_message_of,
};
use v_people_desktop_lib::knowledge::import_knowledge_of;
use v_people_desktop_lib::AppState;
use vp_domain::conversation::MessageRole;
use vp_domain::task::TaskStatus;

/// 导入一条知识，让检索步骤能命中。
///
/// 返回知识条目标识：标识由知识运行时生成，调用方不自己编。
fn 导入知识(state: &AppState) -> String {
    let outcome = import_knowledge_of(
        state,
        v_people_desktop_lib::knowledge::ImportKnowledgeRequest {
            title: "逻辑解码".into(),
            knowledge_type: "技术笔记".into(),
            content: "逻辑解码把字节流还原成源程序，是数据库内核的执行入口。".into(),
            source_uri: "file:///notes/logical-decode.md".into(),
            source_locator: None,
            sensitivity: Default::default(),
            valid_from: None,
            valid_until: None,
            needs_human: None,
            // 语义核验（L2）默认关着：`None` 是「跟随全局默认」
            // （`docs/kernel.md` §2.7.4）。
            enable_semantic_verification: None,
        },
    )
    .expect("导入知识应当成功");
    outcome.item.knowledge_id
}

#[test]
fn 开一段对话后会话出现在列表里() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    assert!(conversation.title.is_none());

    let 会话列表 = list_conversations_of(&state).expect("列出会话");
    assert_eq!(会话列表.len(), 1);
    assert_eq!(会话列表[0].conversation_id, conversation.conversation_id);
}

#[test]
fn 发一条消息会得到数字人回复并记下两条消息() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    let 结局 = send_message_of(&state, conversation.conversation_id.clone(), "逻辑解码怎么用？".into())
        .expect("发送应当成功");

    assert_eq!(结局.user_message.role, MessageRole::User);
    assert_eq!(结局.user_message.content, "逻辑解码怎么用？");
    assert_eq!(结局.assistant_message.role, MessageRole::Assistant);
    assert!(!结局.assistant_message.content.is_empty(), "数字人得有回复");

    let 消息列表 = list_messages_of(&state, conversation.conversation_id).expect("读取消息");
    assert_eq!(消息列表.len(), 2);
    assert_eq!(消息列表[0].seq, 0);
    assert_eq!(消息列表[1].seq, 1);
}

#[test]
fn 对话会建出任务并冻结执行上下文() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    let 结局 = send_message_of(&state, conversation.conversation_id.clone(), "逻辑解码怎么用？".into())
        .expect("发送应当成功");

    assert_eq!(结局.task.task_type, "chat");
    assert_eq!(结局.task.status, TaskStatus::Completed);

    let 详情 = v_people_desktop_lib::task::get_task_detail_of(&state, 结局.task.task_id.clone())
        .expect("读取任务详情");
    assert_eq!(详情.steps.len(), 2, "对话要走检索与生成两步");
    assert_eq!(
        详情.steps.iter().map(|s| s.seq).collect::<Vec<_>>(),
        vec![0, 1],
        "步骤要按序号排列"
    );

    let 上下文 = 详情.context.expect("执行上下文应当已经落库");
    assert_eq!(上下文.provider_id, "local");
    assert_eq!(上下文.model_id, "mock-text");
    assert_eq!(上下文.prompt_template_version, "chat-v1");
    assert!(
        !上下文.persona_release_id.is_empty(),
        "执行上下文要固定住人格版本"
    );
}

#[test]
fn 引用到的知识会跟着回答一起记下() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());
    let knowledge_id = 导入知识(&state);

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    let 结局 = send_message_of(&state, conversation.conversation_id.clone(), "逻辑解码".into())
        .expect("发送应当成功");

    assert!(
        !结局.assistant_message.citations.is_empty(),
        "回答引用到的知识要跟着记下来"
    );
    assert_eq!(结局.assistant_message.citations[0].knowledge_id, knowledge_id);
}

#[test]
fn 第一条消息会定下会话标题() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    send_message_of(&state, conversation.conversation_id.clone(), "逻辑解码怎么用？".into())
        .expect("发送应当成功");

    let 会话列表 = list_conversations_of(&state).expect("列出会话");
    assert_eq!(会话列表[0].title.as_deref(), Some("逻辑解码怎么用？"));
}

#[test]
fn 空消息会被拒绝() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    assert!(send_message_of(&state, conversation.conversation_id, "   ".into()).is_err());
}

#[test]
fn 对不存在的会话发消息会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(send_message_of(&state, "不存在的会话".into(), "你好".into()).is_err());
}

#[test]
fn 没有发布人格时发消息会报错() {
    // 人格上下文只能经人格运行时拿（docs/kernel.md §4.2）：
    // 没有生效的人格版本，这一步就该失败，而不是悄悄用空白人格。
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::无人格状态(root.path());

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    assert!(send_message_of(&state, conversation.conversation_id, "你好".into()).is_err());
}

/// 壳里实际注册的对话命令。
///
/// 契约文件 `apps/desktop/contract/chat.json` 里的命令名必须落在这个集合内，
/// 且这个集合里的每个命令都要写进契约文件——两边对不齐，前端就会调不到。
const REGISTERED_COMMANDS: &[&str] = &[
    "list_conversations",
    "create_conversation",
    "list_messages",
    "send_message",
];

fn contract_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../contract/chat.json")
}

#[test]
fn 契约文件里的命令与注册的命令一一对应() {
    let raw = std::fs::read_to_string(contract_path()).expect("读取对话契约文件失败");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("解析对话契约文件失败");
    let commands = value["commands"].as_object().expect("契约里必须有 commands");

    for (key, name) in commands {
        let name = name.as_str().expect("命令名必须是字符串");
        assert!(
            REGISTERED_COMMANDS.contains(&name),
            "契约里的 {key} 指向未注册的命令 {name}"
        );
    }

    for name in REGISTERED_COMMANDS {
        assert!(
            commands.values().any(|value| value.as_str() == Some(*name)),
            "已注册的命令 {name} 没有写进契约文件"
        );
    }
}

#[test]
fn 对话会检索到相关长期记忆并记进执行上下文() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    // 先落一条已确认的记忆，内容与这次提问相关。
    let 候选 = v_people_desktop_lib::memory::propose_memory_of(
        &state,
        v_people_desktop_lib::memory::ProposeMemoryRequest {
            memory_type: vp_domain::memory::MemoryKind::Experience,
            content: "用户长期研究 PostgreSQL 内核，尤其关注逻辑解码与执行器实现".into(),
            confidence: Some(0.9),
            triage: vp_memory_runtime::MemoryTriage::Experience,
            source_kind: "conversation".into(),
            source_reference: None,
        },
    )
    .expect("提记忆候选应当成功");
    v_people_desktop_lib::memory::confirm_memory_of(&state, 候选.memory_id.clone(), None)
        .expect("确认记忆应当成功");

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    let 结局 = send_message_of(
        &state,
        conversation.conversation_id.clone(),
        "PostgreSQL 的逻辑解码怎么实现？".into(),
    )
    .expect("发送应当成功");

    let 详情 = v_people_desktop_lib::task::get_task_detail_of(&state, 结局.task.task_id.clone())
        .expect("读取任务详情");
    let 上下文 = 详情.context.expect("执行上下文应当已经落库");

    assert_eq!(
        上下文.memory_selection.len(),
        1,
        "相关记忆要进执行上下文"
    );
    assert_eq!(上下文.memory_selection[0].memory_id, 候选.memory_id);

    // 记忆正文还得让模型看得见：它跟着进这一步的输入。
    let 步骤载荷 = 详情.steps[0]
        .payload
        .clone()
        .expect("步骤要有输入");
    assert!(
        步骤载荷.contains("逻辑解码与执行器实现"),
        "记忆正文要进提示：{步骤载荷}"
    );
}

#[test]
fn 提问不相关时不会硬塞记忆() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 候选 = v_people_desktop_lib::memory::propose_memory_of(
        &state,
        v_people_desktop_lib::memory::ProposeMemoryRequest {
            memory_type: vp_domain::memory::MemoryKind::Experience,
            content: "用户长期研究 PostgreSQL 内核".into(),
            confidence: Some(0.9),
            triage: vp_memory_runtime::MemoryTriage::Experience,
            source_kind: "conversation".into(),
            source_reference: None,
        },
    )
    .expect("提记忆候选应当成功");
    v_people_desktop_lib::memory::confirm_memory_of(&state, 候选.memory_id.clone(), None)
        .expect("确认记忆应当成功");

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    let 结局 = send_message_of(&state, conversation.conversation_id.clone(), "今天天气怎么样？".into())
        .expect("发送应当成功");

    let 详情 = v_people_desktop_lib::task::get_task_detail_of(&state, 结局.task.task_id.clone())
        .expect("读取任务详情");
    let 上下文 = 详情.context.expect("执行上下文应当已经落库");

    assert!(
        上下文.memory_selection.is_empty(),
        "不相关就不该带记忆进上下文"
    );
}
