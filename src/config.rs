//! 配置文件结构（detailed-design §15.1）。密钥永远不在此层。

use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspaceConfig {
    pub schema_version: u32,
    #[serde(default)]
    pub default_chat_profile: Option<String>,
    #[serde(default = "default_log_level")]
    pub log_level: String,
}

fn default_log_level() -> String {
    "info".into()
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            default_chat_profile: None,
            log_level: default_log_level(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ModelsConfig {
    pub schema_version: u32,
    #[serde(default)]
    pub profiles: Vec<serde_json::Value>,
    #[serde(default)]
    pub default_chat_profile: Option<String>,
    /// 媒体供应商（决策 D7 修订）：可插拔的 TTS/图/视频后端配置
    #[serde(default)]
    pub media_providers: Vec<MediaProviderConfig>,
}

impl ModelsConfig {
    pub fn empty() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            profiles: vec![],
            default_chat_profile: None,
            media_providers: vec![],
        }
    }
}

/// 媒体供应商配置（D17：api_key 明文；D7 修订：provider 可插拔）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaProviderConfig {
    pub id: String,
    /// minimax | glm |（内置）；external 供应商 id 任意（scope 决定）
    pub provider: String,
    pub endpoint: String,
    #[serde(default)]
    pub api_key: Option<String>,
    /// 各通道模型标识 {"tts": "...", "image": "...", "video": "..."}
    #[serde(default)]
    pub models: serde_json::Value,
    /// builtin（缺省）| external——external 走进程 + 文件信封（vai aip.md §四.1）
    #[serde(default)]
    pub scope: Option<String>,
    /// external 必配：可执行文件路径（`<command> run --request R --result X`）
    #[serde(default)]
    pub command: Option<String>,
}

/// 模型 profile（§4.3 model_profiles 表的文件侧对应物）。
/// api_key 明文存放（决策 D17）；展示面必须脱敏，不入日志/导出包。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelProfile {
    pub id: String,
    pub provider: String,
    #[serde(default)]
    pub endpoint: Option<String>,
    pub model: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    /// 供应商私有请求参数（深度合并进请求体；如 GLM 的 thinking 开关）
    #[serde(default)]
    pub extra_json: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_config_roundtrip() {
        let c = WorkspaceConfig::default();
        let s = serde_json::to_string(&c).unwrap();
        let back: WorkspaceConfig = serde_json::from_str(&s).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn models_config_parses_configuration_manual_example() {
        // configuration.md §4 的 profile 结构必须可解析
        let s = r#"{
          "schema_version": 1,
          "profiles": [{
            "id": "primary-chat",
            "provider": "<adapter-id>",
            "endpoint": null,
            "model": "<model-id>",
            "capabilities": ["chat", "streaming", "tool_calls"],
            "credential_ref": "os-keychain:aip/primary-chat"
          }],
          "default_chat_profile": "primary-chat"
        }"#;
        let parsed: Result<ModelsConfig, _> = serde_json::from_str(s);
        assert!(parsed.is_ok());
    }
}
