//! 模型适配器接口。
//!
//! 依据 `docs/kernel.md` §2.3.3：任务开始时要固定模型供应方、模型标识、
//! 模型版本与模型参数。这里把这些字段做成请求与响应的一部分，
//! 让「用了哪个模型」成为可记录的事实，而不是散落在调用点的字符串。

use std::collections::BTreeMap;

use vp_domain::artifact::Modality;

/// 适配器错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProviderError {
    #[error("供应方不支持该模态：{0}")]
    UnsupportedModality(String),

    #[error("请求不合法：{0}")]
    InvalidRequest(String),

    #[error("供应方调用失败：{0}")]
    Failed(String),
}

/// 一次生成请求。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationRequest {
    /// 模型供应方标识，例如 `local`。
    pub provider_id: String,
    /// 模型标识，例如 `mock-text`。
    pub model_id: String,
    /// 系统提示：人格与提示模板已经由调用方拼好。
    pub system_prompt: String,
    /// 用户输入。
    pub user_prompt: String,
    /// 附加上下文：检索到的知识片段、历史消息等。
    pub context: Vec<String>,
    /// 目标模态。
    pub modality: Modality,
    /// 模型参数，例如温度、最大长度。
    pub parameters: BTreeMap<String, String>,
}

impl GenerationRequest {
    /// 校验请求是否可以提交。
    ///
    /// 用户输入不能为空：适配器不替调用方编内容。
    pub fn validate(&self) -> Result<(), ProviderError> {
        if self.provider_id.trim().is_empty() {
            return Err(ProviderError::InvalidRequest("缺少供应方标识".into()));
        }
        if self.model_id.trim().is_empty() {
            return Err(ProviderError::InvalidRequest("缺少模型标识".into()));
        }
        if self.user_prompt.trim().is_empty() {
            return Err(ProviderError::InvalidRequest("缺少用户输入".into()));
        }
        Ok(())
    }
}

/// 模型用量。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    pub input_tokens: u32,
    pub output_tokens: u32,
}

/// 一次生成的结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenerationResponse {
    /// 生成内容。文本模态下是正文。
    pub content: String,
    /// 供应方返回的模型标识。
    ///
    /// 远程模型通常没有精确版本标识，这时记供应方返回的标识与调用时间，
    /// 并明确其可复现性限制（`docs/kernel.md` §2.3.3）。
    pub model_version: Option<String>,
    /// 用量。
    pub usage: Option<Usage>,
}

/// 一个模型的描述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDescriptor {
    pub model_id: String,
    /// 精确的模型版本。本地模型可以给准，远程模型给 `None`。
    pub model_version: Option<String>,
    /// 支持的模态。
    pub modalities: Vec<Modality>,
}

/// 把请求里的用户输入与上下文拼成一段。
///
/// **两种协议形状都用它**：拼法一样，就不必各写一份。
pub fn 拼输入(request: &GenerationRequest) -> String {
    let mut 上下文 = request.user_prompt.clone();
    if !request.context.is_empty() {
        上下文.push('\n');
        上下文.push_str(&request.context.join("\n"));
    }
    上下文
}

/// 取参数：长度上限与温度。
///
/// **长度上限要给思考留出余量**：MiniMax-M3.1-Flash 是思考型模型，
/// 思考过程（`reasoning_content`）算在 `max_tokens` 里。给 2048 时，
/// 稍复杂的问题就会把预算全花在思考上，正文被截断成空
/// （`finish_reason=length`），供应方看起来像「什么都没说」。
/// 实测：同样一题 2048 截断、8192 能答完（思考 ~2500 + 正文 ~600）。
pub fn 取参数(request: &GenerationRequest) -> (u64, Option<f64>) {
    let 参数 = &request.parameters;
    let 最大长度 = 参数
        .get("max_tokens")
        .and_then(|值| 值.parse::<u64>().ok())
        .unwrap_or(8192);
    let 温度 = 参数.get("temperature").and_then(|值| 值.parse::<f64>().ok());
    (最大长度, 温度)
}

/// 空内容时给一句能据此行动的话，而不是「空内容」三个字。
///
/// 思考型模型被 max_tokens 截断是最常见的一种：正文空，但思考过程很长。
/// 这种情况要直说「调大 max_tokens」，否则排查的人只能盯着空错误发呆。
pub fn 空内容的说法(finish_reason: Option<&str>, 思考长度: usize, 原文: &str) -> String {
    let 结束 = finish_reason.unwrap_or("（供应方没给）");
    let 原因 = if 思考长度 > 0 {
        format!(
            "模型把长度预算花在思考过程上就截断了（思考 {思考长度} 字），没来得及给最终答案；\
             调大 max_tokens 再试"
        )
    } else {
        "供应方没给出正文".to_string()
    };
    format!(
        "供应方返回了空内容（finish_reason={结束}）：{原因}。原文前 800 字：{}",
        原文.chars().take(800).collect::<String>()
    )
}

/// 模型适配器。
///
/// 适配器只做一件事：按请求生成内容。
/// 它不定义人格，也不决定该检索什么、该怎么写。
///
/// 要求 `Debug`：供应方会被打印进诊断信息，而密钥必须被遮住——
/// 实现者自己决定打印什么（`vp_provider::minimax` 就遮了）。
pub trait ModelAdapter: Send + Sync + std::fmt::Debug {
    /// 供应方标识。
    fn provider_id(&self) -> &str;

    /// 列出这个供应方提供的模型。
    fn models(&self) -> Vec<ModelDescriptor>;

    /// 是否支持某个模态。
    fn supports(&self, modality: Modality) -> bool;

    /// 按请求生成内容。
    fn generate(&self, request: &GenerationRequest) -> Result<GenerationResponse, ProviderError>;
}
