//! 媒体适配器注册表（detailed-design §11.2，决策 D7 修订版）：
//! provider 名 → 各通道适配器实例。新供应商 = 新模块 + 此处一行注册。

pub mod glm;
pub mod minimax;
pub mod piper;

use crate::config::MediaProviderConfig;
use crate::error::{Result, VpeopleError};
use crate::ports::media::{ImageAdapter, VideoAdapter, VoiceAdapter};

pub const MEDIA_PROVIDERS: &[&str] = &["minimax", "glm", "piper"];

pub fn voice(cfg: &MediaProviderConfig) -> Result<Box<dyn VoiceAdapter>> {
    match cfg.provider.as_str() {
        "minimax" => Ok(Box::new(minimax::MiniMaxAdapter::new(cfg.clone()))),
        "glm" => Ok(Box::new(glm::GlmAdapter::new(cfg.clone()))),
        "piper" => Ok(Box::new(piper::PiperAdapter::new(cfg.clone()))),
        other => Err(VpeopleError::Usage(format!(
            "未知媒体供应商：{other}（支持：{}）",
            MEDIA_PROVIDERS.join(", ")
        ))),
    }
}

pub fn image(cfg: &MediaProviderConfig) -> Result<Box<dyn ImageAdapter>> {
    match cfg.provider.as_str() {
        "minimax" => Ok(Box::new(minimax::MiniMaxImage::new(cfg.clone()))),
        "glm" => Ok(Box::new(glm::GlmImage::new(cfg.clone()))),
        // Piper 只提供 TTS；image 通道返回显式不可用适配器（§11.4 不伪造）
        "piper" => Ok(Box::new(piper::PiperUnsupported)),
        other => Err(VpeopleError::Usage(format!("未知媒体供应商：{other}"))),
    }
}

pub fn video(cfg: &MediaProviderConfig) -> Result<Box<dyn VideoAdapter>> {
    match cfg.provider.as_str() {
        "minimax" => Ok(Box::new(minimax::MiniMaxVideo::new(cfg.clone()))),
        "glm" => Ok(Box::new(glm::GlmVideo::new(cfg.clone()))),
        "piper" => Ok(Box::new(piper::PiperUnsupported)),
        other => Err(VpeopleError::Usage(format!("未知媒体供应商：{other}"))),
    }
}

/// 通道模型标识：从 provider.models JSON 取通道对应模型名。
pub fn model_for(cfg: &MediaProviderConfig, channel: &str) -> Option<String> {
    cfg.models
        .get(channel)
        .and_then(|m| m.as_str())
        .map(|s| s.to_string())
}
