//! 媒体通道端口（detailed-design §11.1，决策 D7 修订版）。
//! 三通道可插拔：供应商（MiniMax/GLM/Piper…）只作为适配器实现存在，
//! presentation 配置按通道绑定 provider@model；供应商永不进领域层。

use async_trait::async_trait;

/// 生成产物的引用：适配器可能内联返回内容（TTS 字节），URL 型由编排层下载。
#[derive(Debug, Clone)]
pub struct MediaObjectRef {
    pub hash: String,
    pub media_type: String,
    /// 供应商侧标识（任务 ID / 下载 URL）
    pub provider_ref: String,
    /// 适配器内联返回的字节（TTS）；URL 型为 None，由编排层下载
    pub bytes: Option<Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct VoiceRequest {
    pub text: String,
    pub voice_model: String,
    pub params: serde_json::Value,
    /// 远程发送许可（§11.4 就绪规则；编排层已检，适配器再收一次以便测试）
    pub remote_allowed: bool,
}

#[derive(Debug, Clone)]
pub struct ImageRequest {
    pub prompt: String,
    pub image_model: String,
    pub params: serde_json::Value,
    pub remote_allowed: bool,
}

#[derive(Debug, Clone)]
pub struct VideoRequest {
    pub prompt: String,
    pub video_model: String,
    pub params: serde_json::Value,
    pub remote_allowed: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("通道未配置：{0}")]
    NotConfigured(String),
    #[error("远程发送未授权")]
    RemoteSendNotAllowed,
    #[error("不支持的格式：{0}")]
    UnsupportedFormat(String),
    #[error("配额不足")]
    QuotaExceeded,
    #[error("内容被拒绝：{0}")]
    ContentRejected(String),
    #[error("生成超时")]
    Timeout,
    #[error("上游认证失败")]
    UpstreamAuthFailed,
    #[error("生成结果校验失败：{0}")]
    GenerationValidationFailed(String),
    #[error("供应商错误：{0}")]
    Upstream(String),
    #[error("瞬时错误：{0}")]
    Transient(String),
}

pub fn error_code(e: &MediaError) -> &'static str {
    match e {
        MediaError::NotConfigured(_) => "E_CHANNEL_NOT_READY",
        MediaError::RemoteSendNotAllowed => "E_REMOTE_SEND_NOT_ALLOWED",
        MediaError::UnsupportedFormat(_) => "E_FORMAT_NOT_ALLOWED",
        MediaError::QuotaExceeded => "E_QUOTA_EXCEEDED",
        MediaError::ContentRejected(_) => "E_CONTENT_REJECTED",
        MediaError::Timeout => "E_TIMEOUT",
        MediaError::UpstreamAuthFailed => "E_AUTH_FAILED",
        MediaError::GenerationValidationFailed(_) => "E_GENERATION_INVALID",
        MediaError::Upstream(_) => "E_UPSTREAM",
        MediaError::Transient(_) => "E_TRANSIENT",
    }
}

#[derive(Debug, Clone)]
pub struct TranscriptRequest {
    /// 音频文件路径（wav/mp3；格式不符由适配器报 UnsupportedFormat）
    pub audio_path: String,
    pub asr_model: String,
    pub remote_allowed: bool,
}

#[derive(Debug, Clone)]
pub struct Transcript {
    pub text: String,
    pub asr_model: String,
    /// 供应商侧标识（任务/请求 ID，供溯源）
    pub provider_ref: String,
}

/// 声音通道（TTS；ASR 为可选能力——默认未实现，供应商适配器按需覆盖）。
#[async_trait]
pub trait VoiceAdapter: Send + Sync {
    async fn synthesize(
        &self,
        req: &VoiceRequest,
    ) -> std::result::Result<MediaObjectRef, MediaError>;

    async fn transcribe(
        &self,
        _req: &TranscriptRequest,
    ) -> std::result::Result<Transcript, MediaError> {
        Err(MediaError::NotConfigured("该声音适配器不支持 ASR".into()))
    }
}

/// 图片通道。
#[async_trait]
pub trait ImageAdapter: Send + Sync {
    async fn generate(&self, req: &ImageRequest)
        -> std::result::Result<MediaObjectRef, MediaError>;
}

/// 视频通道。生成式视频通常是异步任务：generate 提交，wait 完成取回。
#[async_trait]
pub trait VideoAdapter: Send + Sync {
    /// 提交生成任务，返回 provider_ref（任务 ID）。
    async fn generate(&self, req: &VideoRequest)
        -> std::result::Result<MediaObjectRef, MediaError>;
    /// 轮询任务状态；completed → 返回结果（含 URL/内容引用）。
    async fn wait(
        &self,
        provider_ref: &str,
        timeout_secs: u64,
    ) -> std::result::Result<MediaObjectRef, MediaError>;
    /// 将 provider_ref 解析为可下载 URL（如 MiniMax file_id → files/retrieve）。
    async fn resolve_url(&self, provider_ref: &str) -> std::result::Result<String, MediaError> {
        Ok(provider_ref.trim_start_matches("url:").to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_error_codes_cover_all() {
        let all = vec![
            MediaError::NotConfigured("x".into()),
            MediaError::RemoteSendNotAllowed,
            MediaError::UnsupportedFormat("x".into()),
            MediaError::QuotaExceeded,
            MediaError::ContentRejected("x".into()),
            MediaError::Timeout,
            MediaError::UpstreamAuthFailed,
            MediaError::GenerationValidationFailed("x".into()),
            MediaError::Upstream("x".into()),
            MediaError::Transient("x".into()),
        ];
        for e in all {
            assert!(error_code(&e).starts_with("E_"));
        }
    }
}
