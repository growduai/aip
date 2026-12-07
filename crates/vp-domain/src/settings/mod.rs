//! 模型供应方配置、模型档案与能力配置的领域契约。
//!
//! 依据 `docs/kernel.md` §6.1 的「F. 能力和配置」与 `docs/ui.md` §4.8 的设置页：
//! 这一层描述用户配出来的「用什么模型、在哪儿跑、能做什么」。
//!
//! **密钥不落库**：`provider_configs` 只存系统钥匙串的引用
//! （`api_key_ref`），明文密钥既不进这张表，也不许混进 `config` 里——
//! 否则一次备份就会把密钥带走。

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 配置参数不合法。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    /// 缺少标识。
    #[error("配置缺少标识")]
    MissingId,

    /// 缺少显示名。
    #[error("配置缺少显示名")]
    MissingDisplayName,

    /// 缺少能力名。
    #[error("能力配置缺少能力名")]
    MissingCapability,

    /// 缺少供应方标识。
    #[error("模型档案缺少供应方标识")]
    MissingProviderId,

    /// 缺少模型标识。
    #[error("模型档案缺少模型标识")]
    MissingModelId,

    /// 温度超出范围。
    #[error("温度超出范围：{0}")]
    TemperatureOutOfRange(String),

    /// 上下文窗口不是正数。
    #[error("上下文窗口必须是正数：{0}")]
    ContextWindowInvalid(i64),

    /// 超时不是正数。
    #[error("超时必须是正数：{0}")]
    TimeoutInvalid(i64),

    /// 配置里混进了疑似密钥的明文。
    #[error("配置项「{0}」疑似密钥明文，密钥只能存引用（api_key_ref）")]
    SecretInConfig(String),
}

/// 能力名：知识核验分层。
pub const CAPABILITY_KNOWLEDGE_VERIFICATION: &str = "knowledge_verification";

/// 能力名：隐私。
pub const CAPABILITY_PRIVACY: &str = "privacy";

/// 核验分层开关：L0 确定性。恒开，不可关闭。
pub const SWITCH_L0_DETERMINISTIC: &str = "l0_deterministic";

/// 核验分层开关：L1 结构。恒开，不可关闭。
pub const SWITCH_L1_STRUCTURAL: &str = "l1_structural";

/// 核验分层开关：L2 语义。默认关闭，要开必须显式开。
pub const SWITCH_L2_SEMANTIC: &str = "l2_semantic";

/// 核验分层开关：L3 人工。触发式，不用单独开。
pub const SWITCH_L3_MANUAL: &str = "l3_manual";

/// 隐私开关：是否允许远程模型调用。
pub const SWITCH_ALLOW_REMOTE_CALLS: &str = "allow_remote_calls";

/// 隐私开关：是否允许发送知识片段。
pub const SWITCH_ALLOW_KNOWLEDGE_CHUNKS: &str = "allow_knowledge_chunks";

/// 隐私开关：是否允许发送记忆上下文。
pub const SWITCH_ALLOW_MEMORY_CONTEXT: &str = "allow_memory_context";

/// 隐私开关：敏感信息过滤。
pub const SWITCH_SENSITIVE_FILTER: &str = "sensitive_filter";

/// 这个开关键是不是恒开的核验分层。
///
/// L0 与 L1 是必开层：关掉它们等于把「可溯源」和「结构完整」
/// 这两道关口撤了（`docs/kernel.md` §2.7.4）。
pub fn 是恒开分层(键: &str) -> bool {
    matches!(键, SWITCH_L0_DETERMINISTIC | SWITCH_L1_STRUCTURAL)
}

/// 模型供应方的种类。
///
/// `docs/v-people-single-machine-architecture-v1.2.md` 附录列了六类服务：
/// LLM、Embedding、ASR、TTS、图像与视频。
///
/// 「本地」不是一类服务，而是部署位置——本机推理服务提供的也是 LLM，
/// 记在 `config` 的 `local` 项里。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderKind {
    /// 文本大模型。
    Llm,
    /// 向量嵌入。
    Embedding,
    /// 语音转写。
    Asr,
    /// 语音合成。
    Tts,
    /// 图像生成。
    Image,
    /// 视频生成。
    Video,
}

impl ProviderKind {
    /// 全部种类。
    pub fn all() -> Vec<ProviderKind> {
        vec![
            ProviderKind::Llm,
            ProviderKind::Embedding,
            ProviderKind::Asr,
            ProviderKind::Tts,
            ProviderKind::Image,
            ProviderKind::Video,
        ]
    }

    /// 稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            ProviderKind::Llm => "llm",
            ProviderKind::Embedding => "embedding",
            ProviderKind::Asr => "asr",
            ProviderKind::Tts => "tts",
            ProviderKind::Image => "image",
            ProviderKind::Video => "video",
        }
    }

    /// 从持久化字符串解析。
    ///
    /// 解析不了就是解析不了，不猜——猜错了会让库里躺着一条
    /// 谁也认不出的配置。
    pub fn parse(text: &str) -> Option<ProviderKind> {
        ProviderKind::all()
            .into_iter()
            .find(|kind| kind.as_str() == text)
    }

    /// 这个种类是不是生成文本的。
    ///
    /// 创作任务用的是文本模型；图像与视频模型是另一次表达。
    pub fn 是文本模型(&self) -> bool {
        matches!(self, ProviderKind::Llm)
    }
}

/// 一个模型供应方的配置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderConfig {
    /// 供应方标识。
    pub provider_id: String,
    /// 显示名。
    pub display_name: String,
    /// 服务种类。
    pub kind: ProviderKind,
    /// 接口地址。本地推理服务填它自己的地址。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// 密钥的引用：系统钥匙串里的那把钥匙，不是密钥本身。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key_ref: Option<String>,
    /// 启用没有。
    pub enabled: bool,
    /// 附加配置。
    pub config: BTreeMap<String, String>,
    /// 创建时刻。
    pub created_at: DateTime<Utc>,
    /// 更新时刻。
    pub updated_at: DateTime<Utc>,
}

impl ProviderConfig {
    /// 建一个供应方配置。
    pub fn new(
        provider_id: impl Into<String>,
        display_name: impl Into<String>,
        kind: ProviderKind,
    ) -> Result<Self, SettingsError> {
        let provider_id = provider_id.into();
        let display_name = display_name.into();

        if provider_id.trim().is_empty() {
            return Err(SettingsError::MissingId);
        }
        if display_name.trim().is_empty() {
            return Err(SettingsError::MissingDisplayName);
        }

        let now = Utc::now();
        Ok(Self {
            provider_id,
            display_name,
            kind,
            endpoint: None,
            api_key_ref: None,
            enabled: true,
            config: BTreeMap::new(),
            created_at: now,
            updated_at: now,
        })
    }

    /// 校验这个配置合不合格。
    ///
    /// 保存前必须过这一关：明文密钥混进 `config` 会被挡下来。
    pub fn 校验(&self) -> Result<(), SettingsError> {
        if self.provider_id.trim().is_empty() {
            return Err(SettingsError::MissingId);
        }
        if self.display_name.trim().is_empty() {
            return Err(SettingsError::MissingDisplayName);
        }
        for (键, 值) in &self.config {
            if 像密钥的键(键) && !值.trim().is_empty() {
                return Err(SettingsError::SecretInConfig(键.clone()));
            }
        }
        Ok(())
    }

    /// 这个供应方是不是跑在本机的。
    ///
    /// 本机推理服务（Ollama 之类）填 `config` 的 `local` 项。
    pub fn 是本地(&self) -> bool {
        开关值(self.config.get("local"))
    }

    /// 剔掉像密钥的项之后的附加配置。
    ///
    /// 明文密钥混进 `config` 会被 `校验` 挡下来，但仓储层可以被绕过
    /// 直接写——往界面递配置时这一道门再挡一次（`docs/kernel.md` §11.2）。
    pub fn 非密配置(&self) -> BTreeMap<String, String> {
        self.config
            .iter()
            .filter(|(键, _)| !像密钥的键(键))
            .map(|(键, 值)| (键.clone(), 值.clone()))
            .collect()
    }

    /// 启用这个供应方。
    pub fn enable(&mut self) {
        self.enabled = true;
        self.updated_at = Utc::now();
    }

    /// 停用这个供应方。
    pub fn disable(&mut self) {
        self.enabled = false;
        self.updated_at = Utc::now();
    }
}

/// 一个模型档案。
///
/// 它说的是「用哪个供应方的哪个模型，按什么参数跑」。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelProfile {
    /// 档案标识。
    pub model_profile_id: String,
    /// 供应方标识。
    pub provider_id: String,
    /// 模型标识。
    pub model_id: String,
    /// 模型版本。供应方给不准就留空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_version: Option<String>,
    /// 温度。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    /// 上下文窗口。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<i64>,
    /// 超时（毫秒）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout_ms: Option<i64>,
    /// 创建时刻。
    pub created_at: DateTime<Utc>,
    /// 更新时刻。
    pub updated_at: DateTime<Utc>,
}

impl ModelProfile {
    /// 建一个模型档案。
    pub fn new(
        model_profile_id: impl Into<String>,
        provider_id: impl Into<String>,
        model_id: impl Into<String>,
    ) -> Result<Self, SettingsError> {
        let model_profile_id = model_profile_id.into();
        let provider_id = provider_id.into();
        let model_id = model_id.into();

        if model_profile_id.trim().is_empty() {
            return Err(SettingsError::MissingId);
        }
        if provider_id.trim().is_empty() {
            return Err(SettingsError::MissingProviderId);
        }
        if model_id.trim().is_empty() {
            return Err(SettingsError::MissingModelId);
        }

        let now = Utc::now();
        Ok(Self {
            model_profile_id,
            provider_id,
            model_id,
            model_version: None,
            temperature: None,
            context_window: None,
            timeout_ms: None,
            created_at: now,
            updated_at: now,
        })
    }

    /// 校验这个档案合不合格。
    pub fn 校验(&self) -> Result<(), SettingsError> {
        if self.model_profile_id.trim().is_empty() {
            return Err(SettingsError::MissingId);
        }
        if self.provider_id.trim().is_empty() {
            return Err(SettingsError::MissingProviderId);
        }
        if self.model_id.trim().is_empty() {
            return Err(SettingsError::MissingModelId);
        }
        if let Some(温度) = self.temperature {
            if !(0.0..=2.0).contains(&温度) {
                return Err(SettingsError::TemperatureOutOfRange(温度.to_string()));
            }
        }
        if let Some(窗口) = self.context_window {
            if 窗口 <= 0 {
                return Err(SettingsError::ContextWindowInvalid(窗口));
            }
        }
        if let Some(超时) = self.timeout_ms {
            if 超时 <= 0 {
                return Err(SettingsError::TimeoutInvalid(超时));
            }
        }
        Ok(())
    }
}

/// 一项能力配置。
///
/// `capability` 是能力名（`knowledge_verification`、`privacy`……），
/// `config` 是这一项能力的参数。开关统一存成 `"true"` / `"false"`。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityConfig {
    /// 配置标识。
    pub capability_config_id: String,
    /// 属于哪个数字人。空表示全局。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub person_id: Option<String>,
    /// 能力名。
    pub capability: String,
    /// 参数。
    pub config: BTreeMap<String, String>,
    /// 创建时刻。
    pub created_at: DateTime<Utc>,
    /// 更新时刻。
    pub updated_at: DateTime<Utc>,
}

impl CapabilityConfig {
    /// 建一项能力配置。
    pub fn new(
        capability_config_id: impl Into<String>,
        capability: impl Into<String>,
    ) -> Result<Self, SettingsError> {
        let capability_config_id = capability_config_id.into();
        let capability = capability.into();

        if capability_config_id.trim().is_empty() {
            return Err(SettingsError::MissingId);
        }
        if capability.trim().is_empty() {
            return Err(SettingsError::MissingCapability);
        }

        let now = Utc::now();
        Ok(Self {
            capability_config_id,
            person_id: None,
            capability,
            config: BTreeMap::new(),
            created_at: now,
            updated_at: now,
        })
    }

    /// 校验这项配置合不合格。
    pub fn 校验(&self) -> Result<(), SettingsError> {
        if self.capability_config_id.trim().is_empty() {
            return Err(SettingsError::MissingId);
        }
        if self.capability.trim().is_empty() {
            return Err(SettingsError::MissingCapability);
        }
        Ok(())
    }

    /// 读一个开关。没配就是关——**默认关**是这里的安全底线。
    pub fn 开关(&self, 键: &str) -> bool {
        开关值(self.config.get(键))
    }

    /// 设一个开关。
    pub fn 设开关(&mut self, 键: &str, 值: bool) {
        self.config.insert(键.to_string(), 值.to_string());
        self.updated_at = Utc::now();
    }

    /// 读一段文本配置。
    pub fn 文本(&self, 键: &str) -> Option<&str> {
        self.config.get(键).map(|值| 值.as_str())
    }

    /// 设一段文本配置。
    pub fn 设文本(&mut self, 键: &str, 值: &str) {
        self.config.insert(键.to_string(), 值.to_string());
        self.updated_at = Utc::now();
    }
}

/// 开关值的读法：`true` / `1` / `on` / `yes` 都算开。
fn 开关值(值: Option<&String>) -> bool {
    match 值 {
        None => false,
        Some(值) => matches!(
            值.trim().to_ascii_lowercase().as_str(),
            "true" | "1" | "on" | "yes"
        ),
    }
}

/// 这个配置项的名字像不像一把密钥。
///
/// 判据是名字里出现 api_key / secret / token / password 这类词。
/// 密钥只能存引用（`api_key_ref`），明文落进 `config` 会被挡下来。
fn 像密钥的键(键: &str) -> bool {
    let 小写 = 键.trim().to_ascii_lowercase().replace(['-', ' '], "_");
    ["api_key", "apikey", "secret", "token", "password", "passwd"]
        .iter()
        .any(|词| 小写.contains(词))
}
