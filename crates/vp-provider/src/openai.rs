//! OpenAI 兼容协议：请求体、响应体，与本机推理服务的适配器。
//!
//! **本机推理服务走这一套**：Ollama / vLLM / LM Studio 都提供
//! `{基址}/chat/completions` 与 `{基址}/models` 两个入口，
//! 地址填到 `/v1` 这一层（比如 `http://127.0.0.1:11434/v1`）。
//!
//! **MiniMax 开放平台那一支也走这里**：同一套形状不抄两份——
//! 抄一份就等着两边慢慢长歪（`vp_provider::minimax` 的 OpenAI 分支
//! 直接用这里的请求体与响应体）。
//!
//! **本机服务默认没有密钥**：所以密钥是可选的。没有密钥就不发
//! 认证头，而不是发一个空的——凭空造一个凭据出去，只会让本机服务
//! 多问一句「你是谁」。
//!
//! **端点不通就说端点不通**：请求发不出去时错误信息里带着那个地址，
//! 不悄悄退回本机 mock——退回去了，界面上看着「跑通了」，其实
//! 根本没连上（`AGENTS.md` §9.1）。

use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use vp_domain::artifact::Modality;

use crate::adapter::{
    GenerationRequest, GenerationResponse, ModelAdapter, ModelDescriptor, ProviderError, Usage,
    拼输入, 取参数, 空内容的说法,
};

/// 本地供应方的标识。
///
/// **不与本机 mock 撞**：mock 的标识是 `local`（`vp_provider::mock`），
/// 那是「什么都没配时的兜底」；这里是「用户配好的本机推理服务」。
/// 两个都叫 `local` 的话，产物溯源里「用了哪个供应方」就分不清了。
pub const LOCAL_PROVIDER_ID: &str = "local-openai";

/// 请求超时。远程调用不能无限等。
const 默认超时: Duration = Duration::from_secs(120);

/// OpenAI 兼容的供应方。
///
/// **本机推理服务用它**：地址 + 模型标识就够了，不要密钥。
pub struct OpenAiProvider {
    /// HTTP 客户端。
    agent: ureq::Agent,
    /// 端点基址。例如 `http://127.0.0.1:11434/v1`。
    base_url: String,
    /// 密钥。本机服务通常是空的——空就是不发认证头。
    api_key: Option<String>,
    /// 模型标识。
    model_id: String,
}

impl fmt::Debug for OpenAiProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpenAiProvider")
            .field("base_url", &self.base_url)
            .field("model_id", &self.model_id)
            .field("api_key", &match self.api_key {
                Some(_) => "<隐藏>",
                None => "<本机服务，不要密钥>",
            })
            .finish()
    }
}

impl OpenAiProvider {
    /// 建一个供应方，**不要密钥**。
    ///
    /// 这是本机推理服务那一路：默认没有密钥，也不该凭空造一个。
    pub fn new(
        base_url: impl Into<String>,
        model_id: impl Into<String>,
    ) -> Result<Self, ProviderError> {
        Self::build(base_url.into(), None, model_id.into())
    }

    /// 建一个供应方，带密钥。
    ///
    /// 有些本机服务（如 vLLM）开了鉴权，这时才用得上。
    pub fn with_key(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model_id: impl Into<String>,
    ) -> Result<Self, ProviderError> {
        let 密钥 = api_key.into();
        if 密钥.trim().is_empty() {
            // 空密钥就是不要密钥——发一个空的认证头只会让人以为配过。
            return Self::build(base_url.into(), None, model_id.into());
        }
        Self::build(base_url.into(), Some(密钥), model_id.into())
    }

    /// 真正建一个供应方。
    fn build(
        base_url: String,
        api_key: Option<String>,
        model_id: String,
    ) -> Result<Self, ProviderError> {
        let base_url = base_url.trim().trim_end_matches('/').to_string();
        if base_url.is_empty() {
            return Err(ProviderError::InvalidRequest("缺少端点地址".into()));
        }

        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_global(Some(默认超时))
                // 自己看状态码：服务报错时正文里常有原因，
                // 直接读比拿一个「HTTP 401」有用得多。
                .http_status_as_error(false)
                .build(),
        );

        Ok(Self {
            agent,
            base_url,
            api_key,
            model_id,
        })
    }

    /// 端点基址。
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// 模型标识。
    pub fn model_id(&self) -> &str {
        &self.model_id
    }

    /// 读本机服务上的模型清单。
    ///
    /// **真的发请求**（`GET {基址}/models`）：界面上那串模型名
    /// 得是服务自己报的，不是编的。发不出去就报错——
    /// 「端点不通」这件事要说得出来。
    pub fn 模型列表(&self) -> Result<Vec<String>, ProviderError> {
        let 正文 = self.发get("/models")?;
        let 解析: 模型清单响应 = serde_json::from_str(&正文).map_err(|错误| {
            ProviderError::Failed(format!("模型清单解析失败：{错误}；原文：{正文}"))
        })?;
        Ok(解析
            .data
            .into_iter()
            .map(|条目| 条目.id)
            .filter(|标识| !标识.trim().is_empty())
            .collect())
    }

    /// 发一次 GET 并读回正文。
    fn 发get(&self, 路径: &str) -> Result<String, ProviderError> {
        let 地址 = format!("{}{}", self.base_url, 路径);
        let 请求 = self.agent.get(&地址);
        let 响应 = match &self.api_key {
            Some(密钥) => 请求
                .header("authorization", format!("Bearer {密钥}"))
                .call(),
            None => 请求.call(),
        }
        .map_err(|错误| {
            ProviderError::Failed(format!("连不上模型服务（{地址}）：{错误}"))
        })?;

        let 状态 = 响应.status().as_u16();
        let 正文 = 响应
            .into_body()
            .read_to_string()
            .map_err(|错误| ProviderError::Failed(format!("读回响应失败：{错误}")))?;

        if !(200..300).contains(&状态) {
            return Err(ProviderError::Failed(format!(
                "模型服务返回 HTTP {状态}：{正文}"
            )));
        }
        Ok(正文)
    }

    /// 发一次对话请求并读回正文。
    fn 发对话(&self, 体: &impl Serialize) -> Result<String, ProviderError> {
        let 地址 = format!("{}/chat/completions", self.base_url);
        let 请求 = self.agent.post(&地址).header("content-type", "application/json");
        let 响应 = match &self.api_key {
            Some(密钥) => 请求
                .header("authorization", format!("Bearer {密钥}"))
                .send_json(体),
            None => 请求.send_json(体),
        }
        .map_err(|错误| {
            ProviderError::Failed(format!("连不上模型服务（{地址}）：{错误}"))
        })?;

        let 状态 = 响应.status().as_u16();
        let 正文 = 响应
            .into_body()
            .read_to_string()
            .map_err(|错误| ProviderError::Failed(format!("读回响应失败：{错误}")))?;

        if !(200..300).contains(&状态) {
            return Err(ProviderError::Failed(format!(
                "模型服务返回 HTTP {状态}：{正文}"
            )));
        }
        Ok(正文)
    }

    /// 按 OpenAI 形状生成内容。
    fn 调用(&self, request: &GenerationRequest) -> Result<GenerationResponse, ProviderError> {
        let 正文 = self.发对话(&OpenAi请求体::new(&self.model_id, request))?;

        let 解析: OpenAi响应 = serde_json::from_str(&正文).map_err(|错误| {
            ProviderError::Failed(format!("响应解析失败：{错误}；原文：{正文}"))
        })?;

        // MiniMax 偶尔会把业务错误塞在 base_resp 里，HTTP 状态码照样是 200。
        // 本机服务没有这个字段，解析出来是空——不影响。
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
            return Err(ProviderError::Failed(空内容的说法(
                解析.choices.first().and_then(|选| 选.finish_reason.as_deref()),
                解析
                    .choices
                    .first()
                    .map(|选| 选.message.reasoning_content.len())
                    .unwrap_or(0),
                &正文,
            )));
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

impl ModelAdapter for OpenAiProvider {
    fn provider_id(&self) -> &str {
        LOCAL_PROVIDER_ID
    }

    fn models(&self) -> Vec<ModelDescriptor> {
        vec![ModelDescriptor {
            model_id: self.model_id.clone(),
            // 本机模型一般给得出准确的版本；给不出就留空。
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

/// OpenAI 形状的请求体。
///
/// 系统提示是**一条 role=system 的消息**，不是顶层字段——
/// OpenAI 的 chat completions 没有顶层 system。
#[derive(Debug, Serialize)]
pub(crate) struct OpenAi请求体 {
    model: String,
    max_tokens: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    messages: Vec<OpenAi消息>,
}

impl OpenAi请求体 {
    pub(crate) fn new(model_id: &str, request: &GenerationRequest) -> Self {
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
pub(crate) struct OpenAi消息 {
    role: String,
    content: String,
}

/// OpenAI 形状的响应。
#[derive(Debug, Deserialize)]
pub(crate) struct OpenAi响应 {
    #[serde(default)]
    pub(crate) choices: Vec<OpenAi选项>,
    #[serde(default)]
    pub(crate) model: Option<String>,
    #[serde(default)]
    pub(crate) usage: Option<OpenAi用量>,
    #[serde(default)]
    pub(crate) base_resp: Option<基础响应>,
}

/// 一个候选。
#[derive(Debug, Deserialize)]
pub(crate) struct OpenAi选项 {
    pub(crate) message: OpenAi消息体,
    /// 为什么停：`stop` 正常、`length` 被 max_tokens 截断。
    #[serde(default)]
    pub(crate) finish_reason: Option<String>,
}

/// 候选里的消息。
#[derive(Debug, Deserialize)]
pub(crate) struct OpenAi消息体 {
    #[serde(default)]
    pub(crate) content: String,
    /// 思考型模型（MiniMax-M3.1-Flash 等）把思考过程放这里，
    /// 它算在 max_tokens 里，但不算正文。
    #[serde(default)]
    pub(crate) reasoning_content: String,
}

/// OpenAI 形状的用量。
#[derive(Debug, Deserialize)]
pub(crate) struct OpenAi用量 {
    #[serde(default)]
    pub(crate) prompt_tokens: u32,
    #[serde(default)]
    pub(crate) completion_tokens: u32,
}

/// `base_resp`：MiniMax 把业务错误放在这里，HTTP 状态码照样是 200。
#[derive(Debug, Deserialize)]
pub(crate) struct 基础响应 {
    #[serde(default)]
    pub(crate) status_code: i64,
    #[serde(default)]
    pub(crate) status_msg: String,
}

/// 模型清单的响应。
///
/// **OpenAI 兼容的形状**：`{"object":"list","data":[{"id":"..."}]}`。
#[derive(Debug, Deserialize)]
struct 模型清单响应 {
    #[serde(default)]
    data: Vec<模型条目>,
}

/// 清单里的一个模型。
#[derive(Debug, Deserialize)]
struct 模型条目 {
    #[serde(default)]
    id: String,
}
