//! `aip chat`：REPL 与单轮模式（detailed-design §6.1/§7/runtime.md §7）。
//! 本地控制指令 `:help/:new/:resume/:quit` 由 CLI 处理，不发送给模型。

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use crate::adapters::model::mock::MockAdapter;
use crate::app::{self, chat};
use crate::cli::print_ok;
use crate::error::{AipError, Result};
use crate::ports::chat_model::ChatModel;
use crate::services::conversation;

fn streaming_sink() -> impl FnMut(String) + Send {
    |delta: String| {
        print!("{delta}");
        let _ = std::io::stdout().flush();
    }
}

pub fn print_conversations(cs: &[conversation::Conversation], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                cs.iter()
                    .map(|c| serde_json::to_value(c).expect("serialize"))
                    .collect(),
            ),
            true,
        );
        return;
    }
    if cs.is_empty() {
        println!("（没有活跃会话）");
        return;
    }
    println!(
        "{:<38}  {:<38}  {:<16}  更新于",
        "会话 ID", "Person", "模型"
    );
    for c in cs {
        println!(
            "{:<38}  {:<38}  {:<16}  {}",
            c.conversation_id, c.person_id, c.model_profile, c.updated_at
        );
    }
}

pub fn print_messages(msgs: &[conversation::Message], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                msgs.iter()
                    .map(|m| serde_json::to_value(m).expect("serialize"))
                    .collect(),
            ),
            true,
        );
        return;
    }
    if msgs.is_empty() {
        println!("（会话无消息）");
        return;
    }
    for m in msgs {
        let content = m.content_text.as_deref().unwrap_or("(外置正文)");
        println!("[{:>3}] {:<9} {}", m.seq, m.role, content);
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn run_chat(
    root: &Path,
    person_spec: String,
    conversation_id: Option<String>,
    single_message: Option<String>,
    model_arg: &str,
    offline: bool,
    audio: Option<String>,
    json: bool,
) -> Result<()> {
    let pool = app::open_workspace(root).await?;
    let p = app::person::resolve(&pool, &person_spec).await?;
    // 对话回合是写操作：全程持有工作区写锁（D9）
    let _guard = crate::core::workspace::acquire_writer_lock(root)?;

    // 适配器解析（§15.1 优先级：CLI > profile > 默认 mock）
    let binding = app::presentation::chat_profile(&pool, &p.person_id).await?;
    let model_arg = if model_arg.is_empty() {
        binding.as_deref().unwrap_or("mock")
    } else {
        model_arg
    };
    if offline && model_arg == "mock" {
        return Err(AipError::Usage(
            "--offline 需要本地后端：先 aip model configure --provider ollama，再 --model <profile>"
                .into(),
        ));
    }
    let (adapter, model_ref): (Arc<dyn ChatModel>, String) = if offline || model_arg != "mock" {
        let prof = app::model::get(&pool, model_arg).await?;
        if offline && prof.provider != "ollama" {
            return Err(AipError::Usage(
                "--offline 需要 provider=ollama 的本地 profile（无本地模型时明确报错，§15.1）"
                    .into(),
            ));
        }
        let a = crate::adapters::model::for_profile(&prof)?;
        let m = prof.model.clone();
        (a, m)
    } else {
        (Arc::new(MockAdapter::new()), "mock".to_string())
    };
    let model_profile_id = model_arg.to_string();

    let conv = match conversation_id {
        Some(id) => {
            let c = conversation::get(&pool, &id)
                .await?
                .ok_or_else(|| AipError::ConversationMissing(id.clone()))?;
            if c.person_id != p.person_id {
                return Err(AipError::Usage(
                    "会话不属于该 Person（跨 Person 数据隔离）".into(),
                ));
            }
            c
        }
        None => {
            conversation::create(
                &pool,
                &p.person_id,
                &model_profile_id,
                &chat::m0_policy_hash(),
            )
            .await?
        }
    };

    // 语音提问：ASR 转写为文本后进入同一 ChatTurn（§11.4）
    let single_message = match (single_message, audio) {
        (Some(m), None) => Some(m),
        (None, Some(a)) => {
            let provider_id =
                crate::app::presentation::media_provider(&pool, &p.person_id, "voice")
                    .await?
                    .ok_or_else(|| {
                        AipError::ConfigMissing(
                    "voice 通道未绑定 ASR 供应商（aip presentation configure --channel voice）"
                        .into(),
                )
                    })?;
            let text = crate::app::media::transcribe_audio(
                &pool,
                root,
                "voice",
                Some(&provider_id),
                &a,
                None,
            )
            .await?;
            if !json {
                println!("[语音转写] {text}");
            }
            Some(text)
        }
        (Some(_), Some(_)) => {
            return Err(AipError::Usage("--message 与 --audio 不可同时使用".into()));
        }
        (None, None) => None,
    };

    let result = match single_message {
        Some(msg) => {
            let mut sink = streaming_sink();
            let out =
                chat::chat_turn(root, &pool, &adapter, &model_ref, &conv, &msg, &mut sink).await?;
            println!();
            if json {
                print_ok(serde_json::to_value(&out).expect("serialize"), true);
            } else {
                println!("Run：{}", out.run_id);
            }
            Ok(())
        }
        None => {
            repl_loop(
                root,
                &pool,
                &adapter,
                &model_ref,
                &model_profile_id,
                &p.display_name,
                conv,
                json,
            )
            .await
        }
    };
    pool.close().await;
    result
}

async fn repl_loop(
    root: &Path,
    pool: &sqlx::SqlitePool,
    adapter: &Arc<dyn ChatModel>,
    model_ref: &str,
    model_profile_id: &str,
    person_name: &str,
    mut conv: conversation::Conversation,
    json: bool,
) -> Result<()> {
    println!(
        "已连接 {}（模型 {}）。输入内容开始对话；:help 查看指令，:quit 退出。",
        person_name, model_ref
    );
    println!("会话 ID：{}", conv.conversation_id);
    loop {
        print!("> ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).unwrap_or(0) == 0 {
            break; // EOF / Ctrl-D
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(cmd) = line.strip_prefix(':') {
            let mut parts = cmd.split_whitespace();
            match parts.next() {
                Some("quit") | Some("exit") => break,
                Some("help") => println!(":help :new :resume <会话ID> :quit（:model/:privacy 随模型 profile 与隐私策略里程碑开放）"),
                Some("new") => {
                    conv = conversation::create(pool, &conv.person_id, model_profile_id, &chat::m0_policy_hash()).await?;
                    println!("新会话：{}", conv.conversation_id);
                }
                Some("resume") => {
                    let id = match parts.next() {
                        Some(id) => id,
                        None => {
                            println!("用法：:resume <会话ID>");
                            continue;
                        }
                    };
                    match conversation::get(pool, id).await? {
                        Some(c) if c.person_id == conv.person_id => {
                            conv = c;
                            println!("已切换会话：{}", conv.conversation_id);
                        }
                        Some(_) => println!("会话不属于该 Person，拒绝切换"),
                        None => println!("会话未找到：{id}"),
                    }
                }
                other => println!("未知指令 :{}（:help 查看）", other.unwrap_or("")),
            }
            continue;
        }
        let mut sink = streaming_sink();
        match chat::chat_turn(root, pool, adapter, model_ref, &conv, line, &mut sink).await {
            Ok(out) => {
                println!();
                if !json {
                    println!("[Run {}]", out.run_id);
                }
            }
            Err(e) => {
                println!();
                eprintln!("回合失败 [{}]: {e}", e.code());
                // 对话继续；失败详情经 runs 表可查（后续 aip conversation show）
            }
        }
    }
    println!(
        "对话结束。会话 ID：{}（恢复：--conversation {}）",
        conv.conversation_id, conv.conversation_id
    );
    Ok(())
}
