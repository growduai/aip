//! 对话命令：Tauri 适配层。
//!
//! 业务规则在 `vp_application::commands::chat`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。
//!
//! 每个命令分两层：带 `#[tauri::command]` 的薄壳只负责取状态，
//! 真正的逻辑在 `*_of(&AppState)` 里——后者可以被测试直接调用
//! （Tauri 的 `State` 没有公开构造方式）。

use tauri::State;
use vp_application::commands::chat::对话命令;
use vp_domain::conversation::{Conversation, Message};

use crate::execution::{组装环境, 锁执行仓储, 人格运行时};
use crate::AppState;

/// 一轮对话的结果从命令层来——它就是前后端之间的词汇。
pub use vp_application::commands::chat::ChatTurn;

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

    对话命令::new(
        &环境,
        &*仓储.skills,
        &*仓储.memory,
        &*仓储.audits,
        &state.instance.person_id,
    )
    .列出会话()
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

    对话命令::new(
        &环境,
        &*仓储.skills,
        &*仓储.memory,
        &*仓储.audits,
        &state.instance.person_id,
    )
    .开一段对话(title)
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

    对话命令::new(
        &环境,
        &*仓储.skills,
        &*仓储.memory,
        &*仓储.audits,
        &state.instance.person_id,
    )
    .读出消息(conversation_id)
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

    对话命令::new(
        &环境,
        &*仓储.skills,
        &*仓储.memory,
        &*仓储.audits,
        &state.instance.person_id,
    )
    .发一条消息(conversation_id, content, skill_id)
}
