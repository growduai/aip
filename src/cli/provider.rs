use super::model::prompt;
use crate::{
    app::providers::{self, invalid},
    config::{MediaProviderConfig, ModelProfile},
    error::Result,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::path::Path;

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// 注册新配置。不带选项时交互输入
    Add(Box<Add>),
    List,
    /// 按 chat、tts、image 或 video 筛选
    Capabilities {
        #[arg(long)]
        channel: Option<String>,
    },
    /// 测试单个配置。对话服务可能发送短测试请求
    Test {
        id: String,
    },
}
#[derive(Debug, clap::Args, Default)]
pub struct Add {
    #[arg(long)]
    id: Option<String>,
    #[arg(long)]
    provider: Option<String>,
    #[arg(long)]
    endpoint: Option<String>,
    /// 对话模型
    #[arg(long)]
    model: Option<String>,
    #[arg(long)]
    tts: Option<String>,
    #[arg(long)]
    image: Option<String>,
    #[arg(long)]
    video: Option<String>,
    /// 外部媒体适配器的绝对路径
    #[arg(long)]
    command: Option<String>,
    /// 外部图像和视频模型可用的参考素材，以逗号分隔
    #[arg(long)]
    references: Option<String>,
    /// 外部图像适配器的扩展能力，逗号分隔 remove-background,describe
    #[arg(long)]
    image_ops: Option<String>,
    /// 从环境变量读取密钥，按工作区现有方式保存
    #[arg(long)]
    key_env: Option<String>,
}
fn ask(label: &str) -> Result<Option<String>> {
    let v = prompt(label, None)?;
    Ok((!v.is_empty()).then_some(v))
}
impl Add {
    fn interactive(&mut self) -> Result<()> {
        self.id = ask("配置 ID")?;
        self.provider =
            ask("适配器（ollama / openai-compatible / minimax / glm / piper / 外部名称）")?;
        self.endpoint = ask("服务地址（Piper 为程序路径）")?;
        if crate::adapters::model::PROVIDERS.contains(&self.provider.as_deref().unwrap_or("")) {
            self.model = ask("对话模型名")?;
        } else {
            self.command = ask("外部适配器绝对路径，内置留空")?;
            self.tts = ask("语音引擎，Piper 填 onnx 文件路径，不用留空")?;
            self.image = ask("图像模型，不用留空")?;
            self.video = ask("视频模型，不用留空")?;
            if self.command.is_some() {
                self.references = ask("支持的参考素材 portrait,brand,logo，不用留空")?;
            }
        }
        self.key_env = ask("密钥环境变量名，勿输入密钥本身，无需密钥留空")?;
        Ok(())
    }
}
pub async fn run(pool: &SqlitePool, root: &Path, cmd: Command, machine: bool) -> Result<Value> {
    match cmd {
        Command::Test { id } => providers::test(pool, root, &id).await,
        Command::List => Ok(json!(providers::list(pool, root).await?)),
        Command::Capabilities { channel } => {
            if channel
                .as_deref()
                .is_some_and(|c| !matches!(c, "chat" | "tts" | "image" | "video"))
            {
                return Err(invalid("请选择 chat、tts、image 或 video"));
            }
            let rows = providers::list(pool, root).await?;
            let mut choices = vec![];
            for row in rows {
                for k in ["chat", "tts", "image", "video"] {
                    if channel.as_deref().is_some_and(|v| v != k) || row["models"][k].is_null() {
                        continue;
                    }
                    let m = &row["models"][k];
                    choices.push(json!({"id":row["id"],"channel":k,"model":m,"image_ops":row["image_ops"],"references":row["references"][m.as_str().unwrap_or("")],"issues":row["issues"]}));
                }
            }
            Ok(json!(choices))
        }
        Command::Add(mut a) => {
            if !machine && a.id.is_none() && a.provider.is_none() {
                a.interactive()?
            }
            let id = a.id.ok_or_else(|| invalid("缺少 --id"))?;
            let provider = a
                .provider
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| invalid("缺少 --provider"))?;
            let api_key = a
                .key_env
                .map(|name| {
                    std::env::var(name)
                        .ok()
                        .filter(|v| !v.is_empty())
                        .ok_or_else(|| invalid("密钥环境变量未设置"))
                })
                .transpose()?;
            let _guard = crate::core::workspace::acquire_writer_lock(root)?;
            if let Some(model) = a.model {
                if a.tts.is_some()
                    || a.image.is_some()
                    || a.video.is_some()
                    || a.command.is_some()
                    || a.references.is_some()
                    || a.image_ops.is_some()
                {
                    return Err(invalid("对话和媒体请分开注册"));
                }
                return providers::add(
                    pool,
                    root,
                    Some(ModelProfile {
                        id,
                        provider,
                        endpoint: a.endpoint,
                        model,
                        api_key,
                        capabilities: vec!["chat".into()],
                        extra_json: None,
                    }),
                    None,
                )
                .await;
            }
            let mut models = json!({});
            if let Some(ops) = a.image_ops {
                let ops: Vec<_> = ops.split(',').map(str::trim).collect();
                if a.command.is_none()
                    || a.image.as_deref().is_none_or(|v| v.trim().is_empty())
                    || ops
                        .iter()
                        .any(|v| !matches!(*v, "remove-background" | "describe"))
                {
                    return Err(invalid(
                        "图像扩展需外部图像配置，支持 remove-background,describe",
                    ));
                }
                models["image_ops"] = json!(ops);
            }
            let refs = a
                .references
                .map(|s| {
                    s.split(',')
                        .map(|x| x.trim().to_owned())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            if !refs.is_empty()
                && (a.command.is_none()
                    || refs
                        .iter()
                        .any(|x| !matches!(x.as_str(), "portrait" | "brand" | "logo")))
            {
                return Err(invalid("仅外部适配器支持 portrait,brand,logo"));
            }
            for (key, v) in [("tts", a.tts), ("image", a.image), ("video", a.video)] {
                if let Some(m) = v.filter(|s| !s.trim().is_empty()) {
                    models[key] = json!(m);
                    if key != "tts" && !refs.is_empty() {
                        models["references"][&m] = json!(refs);
                    }
                }
            }
            if models == json!({}) {
                return Err(invalid("请指定 --model 或 --tts、--image、--video"));
            }
            if let Some(cmd) = &a.command {
                if !Path::new(cmd).is_absolute() || !providers::executable(cmd) {
                    return Err(invalid("外部程序需要可执行的绝对路径"));
                }
            }
            let scope = if a.command.is_some() {
                "external"
            } else {
                "builtin"
            };
            providers::add(
                pool,
                root,
                None,
                Some(MediaProviderConfig {
                    id,
                    provider,
                    endpoint: a.endpoint.unwrap_or_default(),
                    api_key,
                    models,
                    scope: Some(scope.into()),
                    command: a.command,
                }),
            )
            .await
        }
    }
}
