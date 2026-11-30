//! MiniMax 供应方适配器。
//!
//! 依据 `kernel.md` §8.1 约束 4：**Provider Adapter 不定义人格**。
//! 人格与提示模板由调用方拼好，适配器只负责按给定参数生成内容。
//!
//! # 两种协议形状
//!
//! MiniMax 有两个入口，**请求形状不一样**：
//!
//! | 入口 | 形状 | 请求 | 响应 |
//! |---|---|---|---|
//! | agent 网关 | Anthropic 兼容 | `POST {base}/messages`，`{model, max_tokens, system, messages}` | `content[]` 里的 text 段 |
//! | 开放平台 | OpenAI 兼容 | `POST {base}/chat/completions`，`{model, max_tokens, messages[]}` | `choices[0].message.content` |
//!
//! 公开平台是生产要用的那个；agent 网关是本机开发时能直接调通的那个。
//! 形状由调用方指定，适配器不猜——猜错会 404。
//!
//! **密钥只在内存里。** `Debug` 实现把密钥遮住，错误信息里也不带它：
//! 密钥一旦进了日志或 panic 消息，就等于发出去了一半。

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use vp_domain::artifact::Modality;

use crate::adapter::{
    GenerationRequest, GenerationResponse, ModelAdapter, ModelDescriptor, ProviderError, Usage,
};

/// 供应方标识。
pub const MINIMAX_PROVIDER_ID: &str = "minimax";

/// 默认模型标识。
///
/// 远程模型没有精确版本号，产物溯源里记的是供应方返回的模型标识
/// 与调用时间（`kernel.md` §2.3.3）。
pub const MINIMAX_DEFAULT_MODEL_ID: &str = "MiniMax-M3.1-Flash";

/// 请求超时。远程调用不能无限等。
const 默认超时: Duration = Duration::from_secs(120);

/// 协议形状。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 协议形状 {
    /// Anthropic 兼容：agent 网关那一面。
    Anthropic,
    /// OpenAI 兼容：开放平台那一面。
    OpenAi,
}

impl 协议形状 {
    /// 形状对应的路径后缀。
    pub fn 路径(self) -> &'static str {
        match self {
            协议形状::Anthropic => "/messages",
            协议形状::OpenAi => "/chat/completions",
        }
    }
}

/// MiniMax 供应方。
pub struct MiniMaxProvider {
    /// HTTP 客户端。
    agent: ureq::Agent,
    /// 端点基址。例如 `https://api.minimax.io/v1`。
    base_url: String,
    /// 密钥。只在内存里，绝不进日志。
    api_key: String,
    /// 模型标识。
    model_id: String,
    /// 协议形状。
    形状: 协议形状,
}

impl fmt::Debug for MiniMaxProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MiniMaxProvider")
            .field("base_url", &self.base_url)
            .field("model_id", &self.model_id)
            .field("shape", &self.形状)
            .field("api_key", &"<隐藏>")
            .finish()
    }
}

impl MiniMaxProvider {
    /// 建一个供应方（Anthropic 兼容形状）。
    ///
    /// 端点与密钥都由调用方给：适配器不读环境变量，也不读钥匙串——
    /// 「密钥从哪来」是组合根的事（`kernel.md` §8.1）。
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model_id: impl Into<String>,
    ) -> Result<Self, ProviderError> {
        Self::with_shape(base_url, api_key, model_id, 协议形状::Anthropic)
    }

    /// 建一个供应方，指定协议形状。
    pub fn with_shape(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model_id: impl Into<String>,
        形状: 协议形状,
    ) -> Result<Self, ProviderError> {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        if base_url.is_empty() {
            return Err(ProviderError::InvalidRequest("缺少端点地址".into()));
        }
        let api_key = api_key.into();
        if api_key.trim().is_empty() {
            return Err(ProviderError::InvalidRequest("缺少密钥".into()));
        }

        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_global(Some(默认超时))
                // 自己看状态码：供应方报错时正文里常有原因，
                // 直接读比拿一个「HTTP 401」有用得多。
                .http_status_as_error(false)
                .build(),
        );

        Ok(Self {
            agent,
            base_url,
            api_key,
            model_id: model_id.into(),
            形状,
        })
    }

    /// 当前的协议形状。
    pub fn shape(&self) -> 协议形状 {
        self.形状
    }

    /// 发一次请求并读回正文。
    fn 发请求(&self, 体: &impl Serialize) -> Result<String, ProviderError> {
        let 响应 = self
            .agent
            .post(&format!("{}{}", self.base_url, self.形状.路径()))
            .header("content-type", "application/json")
            .header("x-api-key", &self.api_key)
            .header("authorization", format!("Bearer {}", self.api_key))
            .header("anthropic-version", "2023-06-01")
            .send_json(体)
            .map_err(|错误| ProviderError::Failed(错误.to_string()))?;

        let 状态 = 响应.status().as_u16();
        let 正文 = 响应
            .into_body()
            .read_to_string()
            .map_err(|错误| ProviderError::Failed(错误.to_string()))?;

        if !(200..300).contains(&状态) {
            return Err(ProviderError::Failed(format!(
                "供应方返回 HTTP {状态}：{正文}"
            )));
        }
        Ok(正文)
    }

    /// 按形状生成内容。
    fn 调用(&self, request: &GenerationRequest) -> Result<GenerationResponse, ProviderError> {
        match self.形状 {
            协议形状::Anthropic => self.调用_anthropic(request),
            协议形状::OpenAi => self.调用_openai(request),
        }
    }

    /// Anthropic 兼容形状。
    fn 调用_anthropic(
        &self,
        request: &GenerationRequest,
    ) -> Result<GenerationResponse, ProviderError> {
        let 正文 = self.发请求(&Anthropic请求体::new(
            &self.model_id,
            request,
            &self.形状,
        ))?;

        let 解析: Anthropic响应 = serde_json::from_str(&正文).map_err(|错误| {
            ProviderError::Failed(format!("响应解析失败：{错误}；原文：{正文}"))
        })?;

        let 内容 = 解析
            .content
            .iter()
            .filter(|段| 段.kind == "text")
            .map(|段| 段.text.clone())
            .collect::<Vec<_>>()
            .join("");
        if 内容.trim().is_empty() {
            return Err(ProviderError::Failed("供应方返回了空内容".into()));
        }

        Ok(GenerationResponse {
            content: 内容,
            model_version: Some(解析.model.unwrap_or_else(|| self.model_id.clone())),
            usage: 解析.usage.map(|u| Usage {
                input_tokens: u.input_tokens,
                output_tokens: u.output_tokens,
            }),
        })
    }

    /// OpenAI 兼容形状。
    fn 调用_openai(&self, request: &GenerationRequest) -> Result<GenerationResponse, ProviderError> {
        let 正文 = self.发请求(&OpenAi请求体::new(&self.model_id, request))?;

        let 解析: OpenAi响应 = serde_json::from_str(&正文).map_err(|错误| {
            ProviderError::Failed(format!("响应解析失败：{错误}；原文：{正文}"))
        })?;

        // MiniMax 偶尔会把业务错误塞在 base_resp 里，HTTP 状态码照样是 200。
        if let Some(base) = &解析.base_resp {
            if base.status_code != 0 {
                return Err(ProviderError::Failed(format!(
                    "供应方报错（{}）：{}",
                    base.status_code, base.status_msg
                )));
            }
        }

        let 内容 = 解析
            .choices
            .first()
            .map(|选| 选.message.content.clone())
            .unwrap_or_default();
        if 内容.trim().is_empty() {
            return Err(ProviderError::Failed("供应方返回了空内容".into()));
        }

        Ok(GenerationResponse {
            content: 内容,
            model_version: Some(解析.model.unwrap_or_else(|| self.model_id.clone())),
            usage: 解析.usage.map(|u| Usage {
                input_tokens: u.prompt_tokens,
                output_tokens: u.completion_tokens,
            }),
        })
    }
}

impl ModelAdapter for MiniMaxProvider {
    fn provider_id(&self) -> &str {
        MINIMAX_PROVIDER_ID
    }

    fn models(&self) -> Vec<ModelDescriptor> {
        vec![ModelDescriptor {
            model_id: self.model_id.clone(),
            // 远程模型没有精确版本号：记供应方返回的标识与调用时间。
            model_version: None,
            modalities: vec![Modality::Text],
        }]
    }

    fn supports(&self, modality: Modality) -> bool {
        modality == Modality::Text
    }

    fn generate(&self, request: &GenerationRequest) -> Result<GenerationResponse, ProviderError> {
        request.validate()?;

        if !self.supports(request.modality) {
            return Err(ProviderError::UnsupportedModality(format!(
                "{} 不支持 {:?} 模态",
                self.provider_id(),
                request.modality
            )));
        }

        self.调用(request)
    }
}

/// 把请求里的用户输入与上下文拼成一段。
fn 拼输入(request: &GenerationRequest) -> String {
    let mut 上下文 = request.user_prompt.clone();
    if !request.context.is_empty() {
        上下文.push('\n');
        上下文.push_str(&request.context.join("\n"));
    }
    上下文
}

/// 最大长度与温度。
fn 取参数(request: &GenerationRequest) -> (u64, Option<f64>) {
    let 参数 = &request.parameters;
    let 最大长度 = 参数
        .get("max_tokens")
        .and_then(|值| 值.parse::<u64>().ok())
        .unwrap_or(2048);
    let 温度 = 参数.get("temperature").and_then(|值| 值.parse::<f64>().ok());
    (最大长度, 温度)
}

/// Anthropic 形状的请求体。
#[derive(Debug, Serialize)]
struct Anthropic请求体 {
    model: String,
    max_tokens: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    messages: Vec<Anthropic消息>,
}

impl Anthropic请求体 {
    fn new(model_id: &str, request: &GenerationRequest, _形状: &协议形状) -> Self {
        let (最大长度, 温度) = 取参数(request);
        Self {
            model: model_id.to_string(),
            max_tokens: 最大长度,
            system: (!request.system_prompt.trim().is_empty()).then(|| request.system_prompt.clone()),
            temperature: 温度,
            messages: vec![Anthropic消息 {
                role: "user".into(),
                content: 拼输入(request),
            }],
        }
    }
}

/// Anthropic 形状的一条消息。
#[derive(Debug, Serialize)]
struct Anthropic消息 {
    role: String,
    content: String,
}

/// Anthropic 形状的响应。
#[derive(Debug, Deserialize)]
struct Anthropic响应 {
    #[serde(default)]
    content: Vec<内容段>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    usage: Option<Anthropic用量>,
}

/// 响应里的一段内容。
#[derive(Debug, Deserialize)]
struct 内容段 {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    text: String,
}

/// Anthropic 形状的用量。
#[derive(Debug, Deserialize)]
struct Anthropic用量 {
    #[serde(default)]
    input_tokens: u32,
    #[serde(default)]
    output_tokens: u32,
}

/// OpenAI 形状的请求体。
///
/// 系统提示是**一条 role=system 的消息**，不是顶层字段——
/// OpenAI 的 chat completions 没有顶层 system。
#[derive(Debug, Serialize)]
struct OpenAi请求体 {
    model: String,
    max_tokens: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    messages: Vec<OpenAi消息>,
}

impl OpenAi请求体 {
    fn new(model_id: &str, request: &GenerationRequest) -> Self {
        let (最大长度, 温度) = 取参数(request);
        let mut messages = Vec::new();
        if !request.system_prompt.trim().is_empty() {
            messages.push(OpenAi消息 {
                role: "system".into(),
                content: request.system_prompt.clone(),
            });
        }
        messages.push(OpenAi消息 {
            role: "user".into(),
            content: 拼输入(request),
        });
        Self {
            model: model_id.to_string(),
            max_tokens: 最大长度,
            temperature: 温度,
            messages,
        }
    }
}

/// OpenAI 形状的一条消息。
#[derive(Debug, Serialize)]
struct OpenAi消息 {
    role: String,
    content: String,
}

/// OpenAI 形状的响应。
#[derive(Debug, Deserialize)]
struct OpenAi响应 {
    #[serde(default)]
    choices: Vec<OpenAi选项>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    usage: Option<OpenAi用量>,
    #[serde(default)]
    base_resp: Option<基础响应>,
}

/// 一个候选。
#[derive(Debug, Deserialize)]
struct OpenAi选项 {
    message: OpenAi消息体,
}

/// 候选里的消息。
#[derive(Debug, Deserialize)]
struct OpenAi消息体 {
    #[serde(default)]
    content: String,
}

/// OpenAI 形状的用量。
#[derive(Debug, Deserialize)]
struct OpenAi用量 {
    #[serde(default)]
    prompt_tokens: u32,
    #[serde(default)]
    completion_tokens: u32,
}

/// `base_resp`：MiniMax 把业务错误放在这里，HTTP 状态码照样是 200。
#[derive(Debug, Deserialize)]
struct 基础响应 {
    #[serde(default)]
    status_code: i64,
    #[serde(default)]
    status_msg: String,
}

/// 把参数表转成请求体用的小工具（测试与调用方共用）。
pub fn 参数(键: &str, 值: &str) -> BTreeMap<String, String> {
    let mut 表 = BTreeMap::new();
    表.insert(键.to_string(), 值.to_string());
    表
}
