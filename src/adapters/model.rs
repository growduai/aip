//! 模型适配器（D4）：mock（离线开发/测试）、OpenAI 兼容（远程）、Ollama（本地）。
//! `for_profile` 按 profile.provider 构造适配器实例。

pub mod mock;
pub mod ollama;
pub mod openai;

use std::sync::Arc;

use crate::config::ModelProfile;
use crate::error::{AipError, Result};
use crate::ports::chat_model::ChatModel;

pub const PROVIDERS: &[&str] = &["mock", "openai-compatible", "ollama"];

pub fn credential(profile: &ModelProfile) -> Result<Option<String>> {
    if profile.api_key.as_deref() != Some("keychain:MINIMAX_API_KEY") {
        return Ok(profile.api_key.clone().filter(|k| !k.is_empty()));
    }
    if !matches!(
        profile.endpoint.as_deref(),
        Some("https://api.minimaxi.com/v1" | "https://api.minimax.cn/v1")
    ) {
        return Err(AipError::Usage("MiniMax 凭据仅供指定服务使用".into()));
    }
    let output = std::process::Command::new("/usr/bin/security")
        .args([
            "find-generic-password",
            "-s",
            "MINIMAX_API_KEY",
            "-a",
            &std::env::var("USER").unwrap_or_default(),
            "-w",
        ])
        .output()?;
    let value = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !output.status.success() || value.is_empty() {
        return Err(AipError::ConfigMissing(
            "无法读取 MiniMax 钥匙串凭据".into(),
        ));
    }
    Ok(Some(value))
}

pub fn for_profile(profile: &ModelProfile) -> Result<Arc<dyn ChatModel>> {
    match profile.provider.as_str() {
        "mock" => Ok(Arc::new(mock::MockAdapter::new())),
        "openai-compatible" => {
            let endpoint = profile.endpoint.clone().ok_or_else(|| {
                AipError::Usage(format!(
                    "profile {}（openai-compatible）缺少 endpoint（到 /v1 的 base）",
                    profile.id
                ))
            })?;
            Ok(Arc::new(openai::OpenAiAdapter::new(
                endpoint,
                credential(profile)?,
                profile.extra_json.clone().filter(|s| !s.is_empty()),
            )))
        }
        "ollama" => Ok(Arc::new(ollama::OllamaAdapter::new(
            profile
                .endpoint
                .clone()
                .unwrap_or_else(|| ollama::DEFAULT_ENDPOINT.to_string()),
        ))),
        other => Err(AipError::Usage(format!(
            "未知 provider：{other}（支持：{}）",
            PROVIDERS.join(", ")
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_builds_known_providers_and_rejects_unknown() {
        let p = |provider: &str, endpoint: Option<&str>| ModelProfile {
            id: "t".into(),
            provider: provider.into(),
            endpoint: endpoint.map(|s| s.into()),
            model: "m".into(),
            capabilities: vec![],
            api_key: None,
            extra_json: None,
        };
        for (provider, endpoint) in [
            ("mock", None),
            ("ollama", None),
            ("openai-compatible", Some("http://x/v1")),
        ] {
            assert!(for_profile(&p(provider, endpoint)).is_ok());
        }
        let err = match for_profile(&p("nope", None)) {
            Err(e) => e,
            Ok(_) => panic!("unknown provider must fail"),
        };
        assert_eq!(err.code(), "E_USAGE");
    }
}
