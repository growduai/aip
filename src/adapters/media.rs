//! 媒体适配器注册表（detailed-design §11.2，决策 D7 修订版 + X2 可插拔）：
//! 内置三件（minimax / glm / piper）是编译期适配器；**其它任何 id 以
//! `scope: external` 登记**（config/models.json + command），走
//! adapters/external.rs 的进程 + 文件信封——注册表对内置之外的供应商开放。

pub mod glm;
pub mod minimax;
pub mod piper;

use crate::adapters::external;
use crate::config::MediaProviderConfig;
use crate::error::{Result, AipError};
use crate::ports::media::{ImageAdapter, VideoAdapter, VoiceAdapter};

/// 内置适配器清单（external 供应商不在此列，见 vai aip.md §四.1）。
pub const BUILTIN_PROVIDERS: &[&str] = &["minimax", "glm", "piper"];

/// 兼容旧名（各处引用逐步迁走）。
pub const MEDIA_PROVIDERS: &[&str] = BUILTIN_PROVIDERS;

pub fn dispatch_hint() -> String {
    format!(
        "内置：{}；外部供应商以 scope=external 登记（aip media provider add --scope external --command …）",
        BUILTIN_PROVIDERS.join(", ")
    )
}

pub fn voice(cfg: &MediaProviderConfig) -> Result<Box<dyn VoiceAdapter>> {
    if external::is_external(cfg) {
        return Ok(Box::new(external::ExternalVoice(cfg.clone())));
    }
    match cfg.provider.as_str() {
        "minimax" => Ok(Box::new(minimax::MiniMaxAdapter::new(cfg.clone()))),
        "glm" => Ok(Box::new(glm::GlmAdapter::new(cfg.clone()))),
        "piper" => Ok(Box::new(piper::PiperAdapter::new(cfg.clone()))),
        other => Err(AipError::Usage(format!(
            "未知媒体供应商：{other}（{}）",
            dispatch_hint()
        ))),
    }
}

pub fn image(cfg: &MediaProviderConfig) -> Result<Box<dyn ImageAdapter>> {
    if external::is_external(cfg) {
        return Ok(Box::new(external::ExternalImage(cfg.clone())));
    }
    match cfg.provider.as_str() {
        "minimax" => Ok(Box::new(minimax::MiniMaxImage::new(cfg.clone()))),
        "glm" => Ok(Box::new(glm::GlmImage::new(cfg.clone()))),
        // Piper 只提供 TTS；image 通道返回显式不可用适配器（§11.4 不伪造）
        "piper" => Ok(Box::new(piper::PiperUnsupported)),
        other => Err(AipError::Usage(format!(
            "未知媒体供应商：{other}（{}）",
            dispatch_hint()
        ))),
    }
}

pub fn video(cfg: &MediaProviderConfig) -> Result<Box<dyn VideoAdapter>> {
    if external::is_external(cfg) {
        return Ok(Box::new(external::ExternalVideo(cfg.clone())));
    }
    match cfg.provider.as_str() {
        "minimax" => Ok(Box::new(minimax::MiniMaxVideo::new(cfg.clone()))),
        "glm" => Ok(Box::new(glm::GlmVideo::new(cfg.clone()))),
        "piper" => Ok(Box::new(piper::PiperUnsupported)),
        other => Err(AipError::Usage(format!(
            "未知媒体供应商：{other}（{}）",
            dispatch_hint()
        ))),
    }
}

/// 通道模型标识：从 provider.models JSON 取通道对应模型名。
pub fn model_for(cfg: &MediaProviderConfig, channel: &str) -> Option<String> {
    cfg.models
        .get(channel)
        .and_then(|m| m.as_str())
        .map(|s| s.to_string())
}
