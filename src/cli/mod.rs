//! CLI 外壳（detailed-design §14）：每命令 = 一个用例的薄壳；
//! `--json` 信封 + 退出码是唯一机器界面。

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
