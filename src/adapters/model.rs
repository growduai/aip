//! 模型适配器（D4）：mock（离线开发/测试）、OpenAI 兼容（远程）、Ollama（本地）。
//! `for_profile` 按 profile.provider 构造适配器实例。

pub mod mock;
pub mod ollama;
pub mod openai;

use std::sync::Arc;

use crate::config::ModelProfile;
use crate::error::{Result, VpeopleError};
use crate::ports::chat_model::ChatModel;

pub const PROVIDERS: &[&str] = &["mock", "openai-compatible", "ollama"];

pub fn for_profile(profile: &ModelProfile) -> Result<Arc<dyn ChatModel>> {
    match profile.provider.as_str() {
        "mock" => Ok(Arc::new(mock::MockAdapter::new())),
        "openai-compatible" => {
            let endpoint = profile.endpoint.clone().ok_or_else(|| {
                VpeopleError::Usage(format!(
                    "profile {}（openai-compatible）缺少 endpoint（到 /v1 的 base）",
                    profile.id
                ))
            })?;
            Ok(Arc::new(openai::OpenAiAdapter::new(
                endpoint,
                profile.api_key.clone().filter(|s| !s.is_empty()),
                profile.extra_json.clone().filter(|s| !s.is_empty()),
            )))
        }
        "ollama" => Ok(Arc::new(ollama::OllamaAdapter::new(
            profile
                .endpoint
                .clone()
                .unwrap_or_else(|| ollama::DEFAULT_ENDPOINT.to_string()),
        ))),
        other => Err(VpeopleError::Usage(format!(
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
