//! `vp chat`：REPL 与单轮模式（detailed-design §6.1/§7/runtime.md §7）。
//! 本地控制指令 `:help/:new/:resume/:quit` 由 CLI 处理，不发送给模型。

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use crate::adapters::model::mock::MockAdapter;
use crate::app::{self, chat};
use crate::cli::print_ok;
use crate::error::{Result, VpeopleError};
use crate::ports::chat_model::ChatModel;
use crate::services::conversation;

fn streaming_sink() -> impl FnMut(String) + Send {
    |delta: String| {
        print!("{delta}");
        let _ = std::io::stdout().flush();
    }
}

pub async fn run_chat(
    root: &Path,
    person_spec: String,
    conversation_id: Option<String>,
    single_message: Option<String>,
    json: bool,
) -> Result<()> {
    let pool = app::open_workspace(root).await?;
    let p = app::person::resolve(&pool, &person_spec).await?;
    let adapter: Arc<dyn ChatModel> = Arc::new(MockAdapter::new());
    let model_ref = "mock";

    let conv = match conversation_id {
        Some(id) => {
            let c = conversation::get(&pool, &id)
                .await?
                .ok_or_else(|| VpeopleError::ConversationMissing(id.clone()))?;
            if c.person_id != p.person_id {
                return Err(VpeopleError::Usage(
                    "会话不属于该 Person（跨 Person 数据隔离）".into(),
                ));
            }
            c
        }
        None => conversation::create(&pool, &p.person_id, model_ref, &chat::m0_policy_hash()).await?,
    };

    let result = match single_message {
        Some(msg) => {
            let mut sink = streaming_sink();
            let out = chat::chat_turn(root, &pool, &adapter, model_ref, &conv, &msg, &mut sink).await?;
            println!();
            if json {
                print_ok(serde_json::to_value(&out).expect("serialize"), true);
            } else {
                println!("Run：{}", out.run_id);
            }
            Ok(())
        }
        None => repl_loop(root, &pool, &adapter, model_ref, &p.display_name, conv, json).await,
    };
    pool.close().await;
    result
}

async fn repl_loop(
    root: &Path,
    pool: &sqlx::SqlitePool,
    adapter: &Arc<dyn ChatModel>,
    model_ref: &str,
    person_name: &str,
    mut conv: conversation::Conversation,
    json: bool,
) -> Result<()> {
    println!(
        "已连接 {}（适配器 mock）。输入内容开始对话；:help 查看指令，:quit 退出。",
        person_name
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
                    conv = conversation::create(pool, &conv.person_id, model_ref, &chat::m0_policy_hash()).await?;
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
                // 对话继续；失败详情经 runs 表可查（后续 vp conversation show）
            }
        }
    }
    println!(
        "对话结束。会话 ID：{}（恢复：--conversation {}）",
        conv.conversation_id, conv.conversation_id
    );
    Ok(())
}
