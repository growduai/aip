//! ChatModel 端口（detailed-design §6.4）。
//! 流式以回调 sink 形式实现（ModelStream 的 M0 形态）：适配器逐段调 sink，
//! 最终返回结束原因；语义与设计一致（流式增量 + 结束原因），实现形态更简（D15）。

use async_trait::async_trait;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    System,
    User,
    Assistant,
}

impl Role {
    pub fn as_str(&self) -> &'static str {
        match self {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct ModelRequest {
    /// profile 解析后的模型标识
    pub model_ref: String,
    pub messages: Vec<ChatMessage>,
    pub max_output_tokens: u32,
    pub temperature: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinishReason {
    Stop,
    Length,
    Cancelled,
}

#[derive(Debug, Clone, Copy)]
pub struct ModelCapabilities {
    pub chat: bool,
    pub streaming: bool,
    /// false 时走宿主约束解析（§6.4，后续里程碑）
    pub tool_calls: bool,
    pub context_window: u32,
    pub multimodal_input: bool,
}

#[derive(Debug, Clone, thiserror::Error)]
pub enum ModelError {
    #[error("模型配置缺失：{0}")]
    ConfigMissing(String),
    #[error("认证失败（检查凭据库，勿回显密钥）")]
    AuthFailed,
    #[error("模型后端不可用：{0}")]
    BackendUnavailable(String),
    #[error("触发限流")]
    RateLimit,
    #[error("上下文超限")]
    ContextOverflow,
    #[error("请求超时")]
    Timeout,
    #[error("模型响应格式无效：{0}")]
    InvalidResponse(String),
    #[error("已取消")]
    Cancelled,
    #[error("瞬时网络错误：{0}")]
    Transient(String),
}

#[async_trait]
pub trait ChatModel: Send + Sync {
    /// 流式补全：增量（所有权 String）经 sink 回调；返回结束原因。
    /// 回调取所有权以规避 async trait 的借用生命周期问题（D15 简单形态）。
    async fn complete(
        &self,
        req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> Result<FinishReason, ModelError>;

    fn capabilities(&self) -> ModelCapabilities;
}

/// 错误类别码（detailed-design §6.5）。
pub fn error_code(e: &ModelError) -> &'static str {
    match e {
        ModelError::ConfigMissing(_) => "E_CONFIG_MISSING",
        ModelError::AuthFailed => "E_AUTH_FAILED",
        ModelError::BackendUnavailable(_) => "E_BACKEND_UNAVAILABLE",
        ModelError::RateLimit => "E_RATE_LIMIT",
        ModelError::ContextOverflow => "E_CONTEXT_OVERFLOW",
        ModelError::Timeout => "E_TIMEOUT",
        ModelError::InvalidResponse(_) => "E_INVALID_RESPONSE",
        ModelError::Cancelled => "E_CANCELLED",
        ModelError::Transient(_) => "E_TRANSIENT",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_cover_all_variants() {
        let all = vec![
            ModelError::ConfigMissing("x".into()),
            ModelError::AuthFailed,
            ModelError::BackendUnavailable("x".into()),
            ModelError::RateLimit,
            ModelError::ContextOverflow,
            ModelError::Timeout,
            ModelError::InvalidResponse("x".into()),
            ModelError::Cancelled,
            ModelError::Transient("x".into()),
        ];
        for e in all {
            assert!(error_code(&e).starts_with("E_"));
        }
    }
}
