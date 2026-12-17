//! ChatTurn 用例（detailed-design §6.1 回合管线的 M0 子集）：
//! 策略快照冻结 → Run 创建 → 用户消息落库 → 上下文装配（persona 占位 + 最近 8 轮，
//! 含本轮）→ 模型流式调用 → 助手消息落库 → Run 收尾。
//! 候选检测、工具循环、知识/记忆装配随后续里程碑接入。

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde::Serialize;
use sqlx::SqlitePool;

use crate::adapters::objects;
use crate::error::Result;
use crate::ids;
use crate::ports::chat_model::{ChatMessage, ChatModel, FinishReason, Role};
use crate::services::conversation::{self, Conversation};

/// M0 时期 Person 尚无版本时间线，用显式哨兵而非伪造 revision。
pub const UNVERSIONED: &str = "unversioned";

/// M0 统一的最小策略快照：会话创建与每回合共用同一 JSON（哈希一致）。
pub fn m0_policy_json() -> serde_json::Value {
    serde_json::json!({
        "schema_version": 1,
        "remote_allowed": true,
        "auto_level_max": "A0",
        "notes": "M0 最小策略快照；工具/授权门随后续里程碑接入"
    })
}

/// M0 阶段的隐私快照哈希（创建会话时使用）。
pub fn m0_policy_hash() -> String {
    ids::sha256_hex(m0_policy_json().to_string().as_bytes())
}

#[derive(Debug, Serialize)]
pub struct TurnOutput {
    pub run_id: String,
    pub conversation_id: String,
    pub message_seq: i64,
    pub reply: String,
    pub finish: String,
}

fn finish_str(f: FinishReason) -> &'static str {
    match f {
        FinishReason::Stop => "stop",
        FinishReason::Length => "length",
        FinishReason::Cancelled => "cancelled",
    }
}

/// 单回合执行。`sink` 收到增量时由 CLI 负责流式渲染；回复同时被缓冲用于持久化。
#[allow(clippy::too_many_arguments)]
pub async fn chat_turn(
    root: &Path,
    pool: &SqlitePool,
    adapter: &Arc<dyn ChatModel>,
    model_ref: &str,
    conv: &Conversation,
    input: &str,
    sink: &mut (dyn FnMut(String) + Send),
) -> Result<TurnOutput> {
    let run_id = ids::new_id();
    let trace_id = ids::new_id();
    let started = ids::now_iso();

    // 1. 策略快照（M0 最小字段）冻结为对象，哈希入 runs（§3.12）
    let policy_hash = objects::put_object(
        root,
        pool,
        m0_policy_json().to_string().as_bytes(),
        "application/json",
        "policy_snapshot",
    )
    .await?;

    // 2. Run 行（running）
    sqlx::query(
        "INSERT INTO runs (run_id, trace_id, conversation_id, task_id, person_id, person_revision, \
         presentation_revision, model_profile, policy_snapshot_hash, status, usage_json, started_at) \
         VALUES (?, ?, ?, NULL, ?, ?, '', ?, ?, 'running', '{}', ?)",
    )
    .bind(&run_id)
    .bind(&trace_id)
    .bind(&conv.conversation_id)
    .bind(&conv.person_id)
    .bind(UNVERSIONED)
    .bind(&conv.model_profile)
    .bind(&policy_hash)
    .bind(&started)
    .execute(pool)
    .await?;

    // 3. 用户消息落库（recent 装配会自然包含本轮输入）
    let _user_seq =
        conversation::append_message(pool, &conv.conversation_id, "user", Some(input), None, Some(&run_id))
            .await?;

    // 4. 上下文装配（§6.2 顺序的 M0 子集）
    let mut messages: Vec<ChatMessage> = vec![ChatMessage {
        role: Role::System,
        content: "(persona: 该 Person 尚未发布人格契约)".into(),
    }];
    for m in conversation::recent_messages(pool, &conv.conversation_id, 8).await? {
        let role = if m.role == "user" { Role::User } else { Role::Assistant };
        if let Some(text) = &m.content_text {
            messages.push(ChatMessage { role, content: text.clone() });
        }
    }

    // 5. 模型流式调用（M0 无工具循环；§6.3 限额随后续接入）
    let req = crate::ports::chat_model::ModelRequest {
        model_ref: model_ref.to_string(),
        messages,
        max_output_tokens: 1024,
        temperature: 0.2,
    };
    let buffer = Arc::new(Mutex::new(String::new()));
    let buf_sink = buffer.clone();
    let mut inner_sink = move |delta: String| {
        buf_sink.lock().unwrap().push_str(&delta);
        sink(delta);
    };
    let t0 = std::time::Instant::now();
    let call = adapter.complete(&req, &mut inner_sink).await;
    let elapsed_ms = t0.elapsed().as_millis() as u64;

    match call {
        Ok(finish) => {
            let reply = buffer.lock().unwrap().clone();
            let reply_seq = conversation::append_message(
                pool,
                &conv.conversation_id,
                "assistant",
                Some(&reply),
                None,
                Some(&run_id),
            )
            .await?;
            let usage = serde_json::json!({
                "elapsed_ms": elapsed_ms,
                "reply_chars": reply.chars().count(),
            })
            .to_string();
            sqlx::query("UPDATE runs SET status='succeeded', ended_at=?, usage_json=? WHERE run_id=?")
                .bind(ids::now_iso())
                .bind(&usage)
                .bind(&run_id)
                .execute(pool)
                .await?;
            crate::services::audit::record(
                pool,
                Some(&trace_id),
                Some(&conv.person_id),
                "system:chat",
                "chat.turn_completed",
                serde_json::json!({"run_id": run_id, "conversation_id": conv.conversation_id}),
            )
            .await?;
            Ok(TurnOutput {
                run_id,
                conversation_id: conv.conversation_id.clone(),
                message_seq: reply_seq,
                reply,
                finish: finish_str(finish).to_string(),
            })
        }
        Err(e) => {
            let code = crate::ports::chat_model::error_code(&e);
            sqlx::query("UPDATE runs SET status='failed', error_class=?, ended_at=? WHERE run_id=?")
                .bind(code)
                .bind(ids::now_iso())
                .bind(&run_id)
                .execute(pool)
                .await?;
            crate::services::audit::record(
                pool,
                Some(&trace_id),
                Some(&conv.person_id),
                "system:chat",
                "chat.turn_failed",
                serde_json::json!({"run_id": run_id, "error_class": code}),
            )
            .await?;
            Err(crate::error::VpeopleError::Model(e))
        }
    }
}
