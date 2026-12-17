//! CLI 外壳（detailed-design §14）：每命令 = 一个用例的薄壳；
//! `--json` 信封 + 退出码是唯一机器界面。

pub mod chat;
pub mod person;
pub mod workspace;

use clap::{Parser, Subcommand};
use serde_json::json;

use crate::core::workspace as ws;
use crate::error::{Result, VpeopleError};

#[derive(Parser, Debug)]
#[command(name = "vp", version, about = "v-people：本地数字人工作区 CLI")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Cmd,
    #[arg(long, global = true, value_name = "PATH", help = "工作区路径")]
    pub workspace: Option<std::path::PathBuf>,
    #[arg(long, global = true, help = "输出版本化 JSON 信封")]
    pub json: bool,
}

#[derive(Subcommand, Debug)]
pub enum Cmd {
    /// 工作区初始化、状态、备份
    Workspace {
        #[command(subcommand)]
        command: WorkspaceCmd,
    },
    /// 管理数字人
    Person {
        #[command(subcommand)]
        command: PersonCmd,
    },
    /// 与数字人自然语言对话
    Chat {
        /// Person ID 或精确显示名
        person: String,
        #[arg(long, value_name = "ID", help = "恢复指定会话")]
        conversation: Option<String>,
        #[arg(long, value_name = "TEXT", help = "单轮模式（脚本化）")]
        message: Option<String>,
        #[arg(long, value_name = "PROFILE", default_value = "mock", help = "模型 profile（M0 仅 mock）")]
        model: String,
        #[arg(long, help = "强制本地后端（M0 未实现，会报错）")]
        offline: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum PersonCmd {
    /// 创建数字人（交互输入，或 --name/--bio 非交互）
    Create {
        #[arg(long, value_name = "NAME")]
        name: Option<String>,
        #[arg(long, value_name = "TEXT")]
        bio: Option<String>,
    },
    /// 列出全部数字人
    List,
    /// 显示某个数字人
    Show { id: String },
}

#[derive(Subcommand, Debug)]
pub enum WorkspaceCmd {
    /// 初始化工作区（不联网、不建 Person、不索密钥）
    Init {
        #[arg(long, value_name = "DIR", help = "工作区目录（默认当前目录）")]
        path: Option<std::path::PathBuf>,
        #[arg(long, help = "接管已有工作区：只补目录与迁移，不覆盖配置")]
        adopt: bool,
    },
    /// 显示工作区状态与健康摘要
    Status,
}

pub async fn run() -> i32 {
    let cli = Cli::parse();
    let json = cli.json;
    match dispatch(cli).await {
        Ok(()) => 0,
        Err(e) => {
            print_error(&e, json);
            e.exit_code()
        }
    }
}

async fn dispatch(cli: Cli) -> Result<()> {
    match cli.command {
        Cmd::Workspace { command: ws_cmd } => match ws_cmd {
            WorkspaceCmd::Init { path, adopt } => {
                let explicit = path.as_deref().or(cli.workspace.as_deref());
                let root = ws::resolve(explicit);
                let out = crate::app::workspace::init(&root, adopt).await?;
                workspace::print_init(&out, cli.json);
                Ok(())
            }
            WorkspaceCmd::Status => {
                let root = ws::resolve(cli.workspace.as_deref());
                let out = crate::app::workspace::status(&root).await?;
                workspace::print_status(&out, cli.json);
                Ok(())
            }
        },
        Cmd::Person { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let people_root = root.join("people");
            let res = match command {
                PersonCmd::Create { name, bio } => {
                    let (name, bio) = person::prompt_name_bio(name, bio)?;
                    let p = crate::app::person::create(&pool, &people_root, &name, &bio).await?;
                    person::print_create(&p, cli.json);
                    Ok(())
                }
                PersonCmd::List => {
                    let ps = crate::app::person::list(&pool).await?;
                    person::print_list(&ps, cli.json);
                    Ok(())
                }
                PersonCmd::Show { id } => {
                    let p = crate::app::person::get(&pool, &id).await?;
                    person::print_show(&p, cli.json);
                    Ok(())
                }
            };
            pool.close().await;
            res
        }
        Cmd::Chat { person, conversation, message, model, offline } => {
            if offline {
                return Err(VpeopleError::Usage(
                    "本地后端适配器（Ollama）尚未实现；M0 仅支持 mock 适配器".into(),
                ));
            }
            if model != "mock" {
                return Err(VpeopleError::Usage(
                    "模型 profile 体系尚未实现；M0 仅支持 --model mock".into(),
                ));
            }
            let root = ws::resolve(cli.workspace.as_deref());
            chat::run_chat(&root, person, conversation, message, cli.json).await
        }
    }
}

pub fn print_ok(data: serde_json::Value, json: bool) {
    if json {
        println!("{}", json!({"schema_version": 1, "ok": true, "data": data}));
    }
}

fn print_error(e: &VpeopleError, json: bool) {
    if json {
        eprintln!(
            "{}",
            json!({
                "schema_version": 1, "ok": false,
                "error": {"code": e.code(), "message": e.to_string(), "hint": e.hint()}
            })
        );
    } else {
        eprintln!("错误 [{}]: {e}", e.code());
        if let Some(h) = e.hint() {
            eprintln!("提示：{h}");
        }
    }
}
