//! 语音合成适配器。
//!
//! 依据 `kernel.md` §8.1 约束 4：**Provider Adapter 不定义人格**。
//! 音色、口径、语速是调用方给的，适配器只负责把文本变成音频字节。
//!
//! **不塞进 `ModelAdapter`**：`GenerationResponse.content` 是 `String`，
//! 装不下音频字节。
//!
//! **协议实测可用**：MiniMax 的 `t2a_v2` 原样接受 aim 的音色 id
//! （`Chinese (Mandarin)_Radio_Host`），返回的 `data` 是**十六进制**的音频。

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::adapter::ProviderError;

/// 请求超时。配音比对话慢，但也不能无限等。
const 默认超时: Duration = Duration::from_secs(120);

/// 供应方标识。
pub const MINIMAX_TTS_PROVIDER_ID: &str = "minimax";

/// 缺省的引擎基址。
const 缺省基址: &str = "https://api.minimaxi.com/v1";

/// 缺省的模型标识。
const 缺省模型: &str = "speech-02-hd";

/// 一次配音请求。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct 配音请求 {
    /// 要念的文本。
    pub text: String,
    /// 音色标识。aim 的 `voice.voice_id` 原样传进来。
    pub voice_id: String,
    #[serde(default)]
    pub pitch: Option<f64>,
    #[serde(default)]
    pub speed: Option<f64>,
    #[serde(default)]
    pub emotion: Option<String>,
    /// 多音字替换表：**送进引擎前**做等音替换，口播稿本身不改。
    #[serde(default)]
    pub pronunciation: BTreeMap<String, String>,
}

impl 配音请求 {
    /// 建一次配音请求。
    pub fn new(text: impl Into<String>, voice_id: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            voice_id: voice_id.into(),
            pitch: None,
            speed: None,
            emotion: None,
            pronunciation: BTreeMap::new(),
        }
    }

    /// 替换后的文本。**口播稿本身不改**——aiv 那份脚本也是这么做的。
    pub fn 替换后的文本(&self) -> String {
        let mut 文本 = self.text.clone();
        for (从, 到) in &self.pronunciation {
            文本 = 文本.replace(从.as_str(), 到.as_str());
        }
        文本
    }
}

/// 一次配音的结果。
#[derive(Debug, Clone, PartialEq)]
pub struct 配音结果 {
    /// 音频字节（mp3）。
    pub audio: Vec<u8>,
    /// 供应方返回的模型标识。
    pub model_version: Option<String>,
}

/// 音色供应方的配置。
///
/// **密钥从环境变量读**（`MINIMAX_TTS_API_KEY` / `MINIMAX_TTS_BASE_URL` /
/// `MINIMAX_TTS_MODEL`）——不进数据库、不进日志、不进错误信息。
///
/// 拆成显式配置是为了让测试不碰环境变量：环境变量是进程全局的，
/// `cargo test` 的用例是并发的，改它会互相干扰。
#[derive(Clone, Default, PartialEq)]
pub struct 音色配置 {
    /// API 密钥。`None` 或全是空白 = 没配。
    pub 密钥: Option<String>,
    /// 引擎基址。缺省 `https://api.minimaxi.com/v1`。
    pub 基址: Option<String>,
    /// 模型标识。缺省 `speech-02-hd`。
    pub 模型: Option<String>,
}

/// `音色配置` 的 `Debug` **手写**：derive 出来的会把密钥原样打出来，
/// 那是泄露——诊断信息往往会被贴进工单、贴进聊天窗口。
impl fmt::Debug for 音色配置 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("音色配置")
            .field("密钥", &self.密钥.as_ref().map(|_| "***").unwrap_or("<没配>"))
            .field("基址", &self.基址)
            .field("模型", &self.模型)
            .finish()
    }
}

impl 音色配置 {
    /// 从环境变量读配置。读不到就是 `None`——**不猜默认值**。
    pub fn 从环境() -> Self {
        Self {
            密钥: std::env::var("MINIMAX_TTS_API_KEY").ok(),
            基址: std::env::var("MINIMAX_TTS_BASE_URL").ok(),
            模型: std::env::var("MINIMAX_TTS_MODEL").ok(),
        }
    }
}

/// 语音合成适配器。
pub trait TtsAdapter: Send + Sync + fmt::Debug {
    /// 供应方标识。
    fn provider_id(&self) -> &str;
    /// 模型标识。
    fn model_id(&self) -> &str;
    /// 把文本变成音频。
    fn synthesize(&self, 请求: &配音请求) -> Result<配音结果, ProviderError>;
}

/// MiniMax 语音合成。
///
/// 端点：`POST {base}/t2a_v2`，请求体 `{model, text, stream: false, voice_setting: {...}}`，
/// 响应 `{"data": "<十六进制音频>", ...}`。
pub struct MiniMaxTts {
    agent: ureq::Agent,
    base_url: String,
    api_key: String,
    model_id: String,
}

/// 密钥遮住：照 `MiniMaxProvider` 的写法。
impl fmt::Debug for MiniMaxTts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MiniMaxTts")
            .field("base_url", &self.base_url)
            .field("model_id", &self.model_id)
            .field("api_key", &"<隐藏>")
            .finish()
    }
}

impl MiniMaxTts {
    /// 造一个 MiniMax 客户端。
    ///
    /// **不发请求、也不校验密钥格式**——它只把基址、密钥、模型记下来。
    /// （否则「配了密钥就有音色供应方」那条测试会依赖网络。）
    pub fn new(基址: String, 密钥: String, 模型: String) -> Result<Self, ProviderError> {
        let 基址 = 基址.trim_end_matches('/').to_string();
        if 基址.trim().is_empty() {
            return Err(ProviderError::InvalidRequest("缺少端点地址".into()));
        }
        // 密钥与模型**不在这儿校验**：这里只把东西记下来，
        // 「算不算配了」由 `选音色供应方按` 一处说了算——
        // 判据分散在两处时，注入缺陷抓不住「没配就返回 None」这条。
        let 模型 = 模型.trim().to_string();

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
            base_url: 基址,
            api_key: 密钥,
            model_id: 模型,
        })
    }

    /// 发一次请求并读回正文。
    ///
    /// **错误信息里不带请求体**：请求体里有口播稿全文，
    /// 稿子不是能随便往日志里塞的东西（`AGENTS.md` §5.4）。
    fn 发请求(&self, 体: &impl Serialize) -> Result<String, ProviderError> {
        let 响应 = self
            .agent
            .post(&format!("{}/t2a_v2", self.base_url))
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {}", self.api_key))
            .send_json(体)
            .map_err(|错误| ProviderError::Failed(错误.to_string()))?;

        let 状态 = 响应.status().as_u16();
        let 正文 = 响应
            .into_body()
            .read_to_string()
            .map_err(|错误| ProviderError::Failed(错误.to_string()))?;

        if !(200..300).contains(&状态) {
            // 正文只截一段：成功时它是音频的十六进制，全量进日志会把日志撑爆。
            let 片段: String = 正文.chars().take(200).collect();
            return Err(ProviderError::Failed(format!(
                "供应方返回 HTTP {状态}：{片段}"
            )));
        }
        Ok(正文)
    }
}

impl TtsAdapter for MiniMaxTts {
    fn provider_id(&self) -> &str {
        MINIMAX_TTS_PROVIDER_ID
    }

    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn synthesize(&self, 请求: &配音请求) -> Result<配音结果, ProviderError> {
        let 文本 = 请求.替换后的文本();
        if 文本.trim().is_empty() {
            return Err(ProviderError::InvalidRequest("口播稿是空的".into()));
        }
        if 请求.voice_id.trim().is_empty() {
            return Err(ProviderError::InvalidRequest("缺少音色标识".into()));
        }

        let 体 = 请求体 {
            model: self.model_id.clone(),
            text: 文本,
            流式: false,
            voice_setting: 音色设置 {
                voice_id: 请求.voice_id.clone(),
                pitch: 请求.pitch,
                speed: 请求.speed,
                emotion: 请求.emotion.clone(),
            },
        };

        let 正文 = self.发请求(&体)?;

        // 解析失败不把原文塞进错误：正文里可能是音频的十六进制。
        let 解析: 响应体 = serde_json::from_str(&正文)
            .map_err(|错误| ProviderError::Failed(format!("响应解析失败：{错误}")))?;

        // MiniMax 偶尔会把业务错误塞在 base_resp 里，HTTP 状态码照样是 200。
        if let Some(base) = &解析.base_resp {
            if base.status_code != 0 {
                return Err(ProviderError::Failed(format!(
                    "供应方报错（{}）：{}",
                    base.status_code, base.status_msg
                )));
            }
        }

        let 字节 = 解十六进制(&解析.data)?;
        if 字节.is_empty() {
            // 空音频比没有更糟：下游会拿到一个 0 字节的片子却以为配音成功。
            return Err(ProviderError::Failed("供应方没返回音频".into()));
        }

        Ok(配音结果 {
            audio: 字节,
            model_version: Some(解析.model.unwrap_or_else(|| self.model_id.clone())),
        })
    }
}

/// 请求体。
#[derive(Debug, Serialize)]
struct 请求体 {
    model: String,
    text: String,
    #[serde(rename = "stream")]
    流式: bool,
    #[serde(rename = "voice_setting")]
    voice_setting: 音色设置,
}

/// 音色设置。
#[derive(Debug, Serialize)]
struct 音色设置 {
    #[serde(rename = "voice_id")]
    voice_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pitch: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    speed: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    emotion: Option<String>,
}

/// 响应体。
#[derive(Debug, Deserialize)]
struct 响应体 {
    #[serde(default)]
    data: String,
    #[serde(default)]
    model: Option<String>,
    #[serde(default, rename = "base_resp")]
    base_resp: Option<基础响应>,
}

/// `base_resp`：MiniMax 把业务错误放在这里，HTTP 状态码照样是 200。
#[derive(Debug, Deserialize)]
struct 基础响应 {
    #[serde(default)]
    status_code: i64,
    #[serde(default)]
    status_msg: String,
}

/// 解十六进制。解不了就报错——音频字节错了比没有更糟。
pub fn 解十六进制(文本: &str) -> Result<Vec<u8>, ProviderError> {
    let 清理: String = 文本.chars().filter(|c| !c.is_whitespace()).collect();
    if !清理.len().is_multiple_of(2) {
        return Err(ProviderError::Failed("音频数据长度不是偶数".into()));
    }
    let 字节 = 清理.as_bytes();
    let mut 出 = Vec::with_capacity(字节.len() / 2);
    for 一对 in 字节.chunks(2) {
        let 高 = (一对[0] as char).to_digit(16);
        let 低 = (一对[1] as char).to_digit(16);
        match (高, 低) {
            (Some(高), Some(低)) => 出.push(((高 << 4) | 低) as u8),
            _ => return Err(ProviderError::Failed("音频数据不是十六进制".into())),
        }
    }
    Ok(出)
}

/// 选一个音色供应方。
///
/// **没配就返回 `None`**——不拿假音色充数（`AGENTS.md` §9.1）。
/// 调用方看到 `None` 要显示「未启用（未配置音色）」，不是编一条路径出来。
///
/// 密钥从环境变量读，**不进数据库、不进日志、不进错误信息**。
pub fn 选音色供应方() -> Option<Box<dyn TtsAdapter>> {
    选音色供应方按(音色配置::从环境())
}

/// 按**显式配置**选供应方。
///
/// **测试走这个入口**，不碰环境变量——环境变量是进程全局的，
/// `cargo test` 的用例是并发的，改它会互相干扰。
///
/// 密钥是 `None` 或全是空白 = 没配 = `None`。
pub fn 选音色供应方按(配置: 音色配置) -> Option<Box<dyn TtsAdapter>> {
    let 密钥 = 配置.密钥?;
    if 密钥.trim().is_empty() {
        return None;
    }
    // 空串等于没配：环境变量被写成空串时不该把供应方配没。
    let 基址 = 配置
        .基址
        .filter(|值| !值.trim().is_empty())
        .unwrap_or_else(|| 缺省基址.to_string());
    let 模型 = 配置
        .模型
        .filter(|值| !值.trim().is_empty())
        .unwrap_or_else(|| 缺省模型.to_string());
    MiniMaxTts::new(基址, 密钥, 模型)
        .ok()
        .map(|t| Box::new(t) as Box<dyn TtsAdapter>)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 没配密钥就没有音色供应方() {
        // 用显式配置，不碰环境变量——环境变量是进程全局的，
        // cargo test 的用例是并发的，改它会互相干扰。
        let 供应方 = 选音色供应方按(音色配置 { 密钥: None, ..Default::default() });
        assert!(供应方.is_none(), "没配密钥就不该选得出音色供应方，不许拿假音色充数");
    }

    #[test]
    fn 空白密钥也算没配() {
        let 供应方 = 选音色供应方按(音色配置 {
            密钥: Some("   ".into()),
            ..Default::default()
        });
        assert!(供应方.is_none(), "空白密钥等于没配，不该选得出供应方");
    }

    #[test]
    fn 配了密钥就有音色供应方() {
        let 供应方 = 选音色供应方按(音色配置 {
            密钥: Some("test-key-不进日志".into()),
            ..Default::default()
        });
        assert!(供应方.is_some(), "配了密钥就该选得出供应方");
    }

    #[test]
    fn 多音字替换在送进引擎前做掉() {
        let mut 请求 = 配音请求::new("一行数据", "voice-1");
        请求.pronunciation.insert("一行".into(), "壹行".into());
        let 替换后 = 请求.替换后的文本();
        assert_eq!(替换后, "壹行数据");
        assert_eq!(请求.text, "一行数据", "口播稿本身不改");
    }

    #[test]
    fn 十六进制能解回字节() {
        assert_eq!(解十六进制("00ff10").unwrap(), vec![0u8, 255, 16]);
        assert!(解十六进制("0g").is_err(), "不是十六进制要报错");
    }

    #[test]
    fn 配置的调试输出里没有密钥原文() {
        let 配置 = 音色配置 {
            密钥: Some("test-key-不进日志".into()),
            ..Default::default()
        };
        let 文本 = format!("{:?}", 配置);
        assert!(
            !文本.contains("test-key-不进日志"),
            "密钥不能出现在调试输出里：{文本}"
        );
    }

    #[test]
    fn 供应方的调试输出里没有密钥原文() {
        let 供应方 = MiniMaxTts::new(
            缺省基址.to_string(),
            "test-key-不进日志".to_string(),
            缺省模型.to_string(),
        )
        .unwrap();
        let 文本 = format!("{:?}", 供应方);
        assert!(
            !文本.contains("test-key-不进日志"),
            "密钥不能出现在调试输出里：{文本}"
        );
    }

    #[test]
    fn 口播稿是空的不发请求() {
        let 供应方 = MiniMaxTts::new(
            缺省基址.to_string(),
            "test-key-不进日志".to_string(),
            缺省模型.to_string(),
        )
        .unwrap();
        let 错误 = 供应方
            .synthesize(&配音请求::new("   ", "voice-1"))
            .expect_err("空稿子不该发出去");
        assert!(
            matches!(错误, ProviderError::InvalidRequest(_)),
            "空稿子该报请求不合法：{错误}"
        );
        assert!(
            !错误.to_string().contains("test-key-不进日志"),
            "错误信息里不许出现密钥：{错误}"
        );
    }
}
