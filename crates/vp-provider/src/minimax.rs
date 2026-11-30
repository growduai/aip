//! MiniMax 供应方适配器。
//!
//! 依据 `kernel.md` §8.1 约束 4：**Provider Adapter 不定义人格**。
//! 人格与提示模板由调用方拼好，适配器只负责按给定参数生成内容。
//!
//! 走 MiniMax 的 Anthropic 兼容端点：`POST {base_url}/messages`。
//! 请求体是 `{model, max_tokens, system, messages}`，响应取 `content[]`
//! 里的 text 段——这套形状与 Anthropic 的 Messages API 一致，
//! 所以适配器不用关心供应方内部怎么实现。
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

/// MiniMax 供应方。
pub struct MiniMaxProvider {
    /// HTTP 客户端。
    agent: ureq::Agent,
    /// 端点基址，例如 `https://agent.minimax.cn/mavis/api/v1/llm/v1`。
    base_url: String,
    /// 密钥。只在内存里，绝不进日志。
    api_key: String,
    /// 模型标识。
    model_id: String,
}

impl fmt::Debug for MiniMaxProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MiniMaxProvider")
            .field("base_url", &self.base_url)
            .field("model_id", &self.model_id)
            .field("api_key", &"<隐藏>")
            .finish()
    }
}

impl MiniMaxProvider {
    /// 建一个供应方。
    ///
    /// 端点与密钥都由调用方给：适配器不读环境变量，也不读钥匙串——
    /// 「密钥从哪来」是组合根的事（`kernel.md` §8.1）。
    pub fn new(
        base_url: impl Into<String>,
        api_key: impl Into<String>,
        model_id: impl Into<String>,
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
        })
    }

    /// 请求体。
    fn 请求体(&self, request: &GenerationRequest) -> 请求体 {
        let mut 上下文 = request.user_prompt.clone();
        if !request.context.is_empty() {
            上下文.push('\n');
            上下文.push_str(&request.context.join("\n"));
        }

        let 参数 = &request.parameters;
        let 最大长度 = 参数
            .get("max_tokens")
            .and_then(|值| 值.parse::<u64>().ok())
            .unwrap_or(2048);
        let 温度 = 参数.get("temperature").and_then(|值| 值.parse::<f64>().ok());

        请求体 {
            model: self.model_id.clone(),
            max_tokens: 最大长度,
            system: (!request.system_prompt.trim().is_empty()).then(|| request.system_prompt.clone()),
            temperature: 温度,
            messages: vec![消息 {
                role: "user".into(),
                content: 上下文,
            }],
        }
    }

    /// 发一次请求，返回解析后的响应。
    fn 调用(&self, 请求: &请求体) -> Result<响应, ProviderError> {
        let 响应 = self
            .agent
            .post(&format!("{}/messages", self.base_url))
            .header("content-type", "application/json")
            .header("x-api-key", &self.api_key)
            .header("authorization", format!("Bearer {}", self.api_key))
            .header("anthropic-version", "2023-06-01")
            .send_json(请求)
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

        serde_json::from_str::<响应>(&正文)
            .map_err(|错误| ProviderError::Failed(format!("响应解析失败：{错误}；原文：{正文}")))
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

        let 响应 = self.调用(&self.请求体(request))?;

        let 正文 = 响应
            .content
            .iter()
            .filter(|段| 段.kind == "text")
            .map(|段| 段.text.clone())
            .collect::<Vec<_>>()
            .join("");
        if 正文.trim().is_empty() {
            return Err(ProviderError::Failed("供应方返回了空内容".into()));
        }

        Ok(GenerationResponse {
            content: 正文,
            model_version: Some(响应.model.unwrap_or_else(|| self.model_id.clone())),
            usage: 响应.usage.map(|u| Usage {
                input_tokens: u.input_tokens,
                output_tokens: u.output_tokens,
            }),
        })
    }
}

/// 请求体。
#[derive(Debug, Serialize)]
struct 请求体 {
    model: String,
    max_tokens: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f64>,
    messages: Vec<消息>,
}

/// 一条消息。
#[derive(Debug, Serialize)]
struct 消息 {
    role: String,
    content: String,
}

/// 响应。
#[derive(Debug, Deserialize)]
struct 响应 {
    #[serde(default)]
    content: Vec<内容段>,
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    usage: Option<用量>,
}

/// 响应里的一段内容。
#[derive(Debug, Deserialize)]
struct 内容段 {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    text: String,
}

/// 用量。
#[derive(Debug, Deserialize)]
struct 用量 {
    #[serde(default)]
    input_tokens: u32,
    #[serde(default)]
    output_tokens: u32,
}

/// 把参数表转成请求体用的小工具（测试与调用方共用）。
pub fn 参数(键: &str, 值: &str) -> BTreeMap<String, String> {
    let mut 表 = BTreeMap::new();
    表.insert(键.to_string(), 值.to_string());
    表
}
