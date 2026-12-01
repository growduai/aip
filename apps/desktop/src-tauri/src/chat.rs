//! 对话命令：把前端意图翻译成编排层调用。
//!
//! 依据 `ui.md` §4.2：对话页是多轮会话，每条数字人回复要能显示引用来源。
//!
//! 对话相关的 JSON 字段沿用领域模型的 snake_case，
//! 与 `vp_domain::conversation` 的序列化结果逐字对应。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use serde::Serialize;
use tauri::State;
use vp_application::services::chat::ChatService;
use vp_domain::conversation::{Conversation, Message};
use vp_domain::task::Task;

use crate::execution::{组装环境, 锁执行仓储, 人格运行时};
use crate::AppState;

/// 一轮对话的结果。
#[derive(Debug, Clone, Serialize)]
pub struct ChatTurn {
    /// 这一轮所属的会话。
    pub conversation: Conversation,
    /// 用户这一条。
    pub user_message: Message,
    /// 数字人这一条，带引用来源。
    pub assistant_message: Message,
    /// 这一轮跑出来的任务。
    pub task: Task,
}

/// 列出当前数字人的会话。
#[tauri::command]
pub fn list_conversations(state: State<'_, AppState>) -> Result<Vec<Conversation>, String> {
    list_conversations_of(&state)
}

/// 列出当前数字人的会话。
pub fn list_conversations_of(state: &AppState) -> Result<Vec<Conversation>, String> {
    let 仓储 = 锁执行仓储(state)?;
    let 人格 = 人格运行时(&仓储);
    let 环境 = 组装环境(&仓储, &人格, state);
    let 服务 = ChatService::new(&环境)
        .with_skills(&*仓储.skills)
        .with_memory(&*仓储.memory)
        .with_audit(&*仓储.audits);
    let person_id = state.instance.person_id.clone();

    服务.conversations(&person_id).map_err(to_string)
}

/// 开一段对话。
#[tauri::command]
pub fn create_conversation(
    state: State<'_, AppState>,
    title: Option<String>,
) -> Result<Conversation, String> {
    create_conversation_of(&state, title)
}

/// 开一段对话。
pub fn create_conversation_of(
    state: &AppState,
    title: Option<String>,
) -> Result<Conversation, String> {
    let 仓储 = 锁执行仓储(state)?;
    let 人格 = 人格运行时(&仓储);
    let 环境 = 组装环境(&仓储, &人格, state);
    let 服务 = ChatService::new(&环境)
        .with_skills(&*仓储.skills)
        .with_memory(&*仓储.memory)
        .with_audit(&*仓储.audits);
    let person_id = state.instance.person_id.clone();

    服务
        .create_conversation(&person_id, title.as_deref())
        .map_err(to_string)
}

/// 读出某个会话的消息。
#[tauri::command]
pub fn list_messages(
    state: State<'_, AppState>,
    conversation_id: String,
) -> Result<Vec<Message>, String> {
    list_messages_of(&state, conversation_id)
}

/// 读出某个会话的消息。
pub fn list_messages_of(
    state: &AppState,
    conversation_id: String,
) -> Result<Vec<Message>, String> {
    let 仓储 = 锁执行仓储(state)?;
    let 人格 = 人格运行时(&仓储);
    let 环境 = 组装环境(&仓储, &人格, state);
    let 服务 = ChatService::new(&环境)
        .with_skills(&*仓储.skills)
        .with_memory(&*仓储.memory)
        .with_audit(&*仓储.audits);

    服务.messages(&conversation_id).map_err(to_string)
}

/// 发一条消息。
#[tauri::command]
pub fn send_message(
    state: State<'_, AppState>,
    conversation_id: String,
    content: String,
    skill_id: Option<String>,
) -> Result<ChatTurn, String> {
    send_message_with_skill_of(&state, conversation_id, content, skill_id)
}

/// 发一条消息。
///
/// 一次发送会走完「记用户消息 → 建任务并冻结执行上下文 → 跑智能体 →
/// 记数字人回复」这一整条链路，因此前端只要等这一个调用返回。
pub fn send_message_of(
    state: &AppState,
    conversation_id: String,
    content: String,
) -> Result<ChatTurn, String> {
    send_message_with_skill_of(state, conversation_id, content, None)
}

/// 发一条消息，并指定用哪个技能。
///
/// 指定了就用他指定的——用户点了哪个技能，就用哪个，不再按任务类型猜。
pub fn send_message_with_skill_of(
    state: &AppState,
    conversation_id: String,
    content: String,
    skill_id: Option<String>,
) -> Result<ChatTurn, String> {
    let 仓储 = 锁执行仓储(state)?;
    let 人格 = 人格运行时(&仓储);
    let 环境 = 组装环境(&仓储, &人格, state);
    let 服务 = ChatService::new(&环境)
        .with_skills(&*仓储.skills)
        .with_memory(&*仓储.memory)
        .with_audit(&*仓储.audits)
        .with_skill(skill_id);

    let 结局 = 服务
        .send_message(&conversation_id, &content)
        .map_err(to_string)?;

    Ok(ChatTurn {
        conversation: 结局.conversation,
        user_message: 结局.user_message,
        assistant_message: 结局.assistant_message,
        task: 结局.task,
    })
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(error: E) -> String {
    error.to_string()
}
