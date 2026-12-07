//! 语音合成适配器。
//!
//! 依据 `docs/kernel.md` §8.1 约束 4：**Provider Adapter 不定义人格**。
//! 音色、口径、语速是调用方给的，适配器只负责把文本变成音频字节。
//!
//! **不塞进 `ModelAdapter`**：`GenerationResponse.content` 是 `String`，
//! 装不下音频字节。
//!
//! **协议实测可用**：MiniMax 的 `t2a_v2` 原样接受 aim 的音色 id
//! （`Chinese (Mandarin)_Radio_Host`），返回的 `data` 是**十六进制**的音频。
//! （实测记录见设计稿 §16.2：`api.minimaxi.com/v1/t2a_v2` 已实测可用，
//! 产出是 198KB 的 32kHz 单声道 mp3。）

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use vp_domain::expression_asset::{语速下限, 语速上限, 音调下限, 音调上限};

use crate::adapter::ProviderError;

/// 请求超时。配音比对话慢，但也不能无限等。
const 默认超时: Duration = Duration::from_secs(120);

/// 供应方标识。
///
/// **不与对话/嵌入适配器共用一个 id**：对话那条的 `minimax` 是
/// `provider_configs.provider_id` 的主键，共用会让两条配置互相覆盖
/// （同层的嵌入适配器已经占了这个坑）。
pub const MINIMAX_TTS_PROVIDER_ID: &str = "minimax-tts";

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
    ///
    /// 替换只在**独立成词**时做：照抄 aiv 的口径
    /// （`aiv/video/voice/scripts/pronunciation.py` 的 `_replace_standalone`），
    /// 「每一行」「哪一行」「同一行」「这一行」实测本来就念 háng
    /// （0/5 样本出错），碰了就把对的改成错的。
    ///
    /// **最长匹配优先**：表里若同时有「行锁」与「行」，
    /// 先替换短的会把长的改坏（短的先命中，长的就没机会了）。
    pub fn 替换后的文本(&self) -> String {
        let mut 规则: Vec<(&String, &String)> = self.pronunciation.iter().collect();
        规则.sort_by_key(|左| std::cmp::Reverse(左.0.chars().count()));
        let mut 文本 = self.text.clone();
        for (从, 到) in 规则 {
            文本 = 替换成词(&文本, 从, 到);
        }
        文本
    }
}

/// 复合前缀：这些字打头的词里，「一行」不是独立成词。
///
/// 照抄 aiv 的 `_COMPOUND_PREFIX`。
const 复合前缀: &str = "每哪同这那某上好另第整";

/// 只在**独立成词**时才替换的词。
///
/// 照抄 aiv 的口径：aiv 只对「一行」用否定前瞻，其它词直接替换。
const 独立成词才替换: [&str; 1] = ["一行"];

/// 把一个词换掉。
///
/// 「独立成词才替换」的词要看**前一个字**：前一个字是「每」「哪」「这」这类时，
/// 它是那个词的一部分，不该换——这是 aiv 的否定前瞻，这里照抄。
fn 替换成词(文本: &str, 从: &str, 到: &str) -> String {
    if !独立成词才替换.contains(&从) {
        return 文本.replace(从, 到);
    }
    // 按字符走，不按字节：前一个字是汉字（三个字节），
    // 按字节判断会把一个汉字拆成三个前缀字符。
    let 字符: Vec<(usize, char)> = 文本.char_indices().collect();
    let mut 出 = String::with_capacity(文本.len());
    let mut 序 = 0;
    while 序 < 字符.len() {
        if 文本[字符[序].0..].starts_with(从) {
            let 前 = if 序 > 0 { Some(字符[序 - 1].1) } else { None };
            let 独立 = !前.is_some_and(|字| 复合前缀.contains(字));
            if 独立 {
                出.push_str(到);
                序 += 从.chars().count();
                continue;
            }
        }
        出.push(字符[序].1);
        序 += 1;
    }
    出
}

/// 一次配音的结果。
#[derive(Debug, Clone, PartialEq)]
pub struct 配音结果 {
    /// 音频字节（mp3）。
    pub audio: Vec<u8>,
    /// 模型标识：**供应方返回的**那个；供应方没返回时用请求的模型兜底。
    ///
    /// 实测 MiniMax 的 `t2a_v2` 响应里通常没有 `model` 字段，
    /// 所以这个值常常就等于请求的模型——**别把它当成供应方的版本号**。
    pub model_version: Option<String>,
}

/// 音色供应方的配置。
///
/// **密钥由调用方给**——适配器不读环境变量、不读钥匙串，
/// 「密钥从哪来」是组合根的事（`docs/kernel.md` §8.1）。
/// 同层的 `minimax.rs` / `embedding.rs` 也是这个契约，
/// 同一条 crate 里不该有一种「适配器自己找密钥」的例外。
///
/// 不进数据库、不进日志、不进错误信息。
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
    ///
    /// **空白密钥在这里就拒**：同层的 `minimax.rs` / `embedding.rs`
    /// 都在构造时拒空密钥并返回「缺少密钥」，同一条 crate 里不该有三种
    /// 「空密钥」语义。（这条判据由 `构造器拒空白密钥` 那条用例单独钉住——
    /// 「算不算配了」由 `选音色供应方按` 那一处说了算，两处各钉一处。）
    pub fn new(基址: String, 密钥: String, 模型: String) -> Result<Self, ProviderError> {
        let 基址 = 基址.trim_end_matches('/').to_string();
        if 基址.trim().is_empty() {
            return Err(ProviderError::InvalidRequest("缺少端点地址".into()));
        }
        if 密钥.trim().is_empty() {
            return Err(ProviderError::InvalidRequest("缺少密钥".into()));
        }
        // 模型空 = 没配，回落缺省——与 `选音色供应方按` 同一口径，
        // 免得请求体里出现 `"model": ""`。
        let 模型 = match 模型.trim() {
            "" => 缺省模型.to_string(),
            修剪后 => 修剪后.to_string(),
        };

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
        // **超范围在这里就拒**：音调与语速的范围是 MiniMax 的口径，
        // 常量写在领域层（`vp_domain::expression_asset`）——
        // 界面、导出器、适配器拿同一把尺子，三处各写一个数早晚对不上。
        // 放到发请求之后才知道的话，引擎那边只会回一句看不懂的错。
        if let Some(音调) = 请求.pitch {
            if !(音调下限..=音调上限).contains(&音调) {
                return Err(ProviderError::InvalidRequest(format!(
                    "音调 {音调} 超出 {音调下限}～{音调上限}"
                )));
            }
        }
        if let Some(语速) = 请求.speed {
            if !(语速下限..=语速上限).contains(&语速) {
                return Err(ProviderError::InvalidRequest(format!(
                    "语速 {语速} 超出 {语速下限}～{语速上限}"
                )));
            }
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
                // `status_msg` 是供应方可控的任意长度文本——与正文一样截一段，
                // 免得一条错误消息把日志撑爆（两条路径口径要一致）。
                let 片段: String = base.status_msg.chars().take(200).collect();
                return Err(ProviderError::Failed(format!(
                    "供应方报错（{}）：{}",
                    base.status_code, 片段
                )));
            }
        }

        let 字节 = 解十六进制(&解析.data)?;
        if 字节.is_empty() {
            // 空音频比没有更糟：下游会拿到一个 0 字节的片子却以为配音成功。
            return Err(ProviderError::Failed("供应方没返回音频".into()));
        }
        if !是音频(&字节) {
            // 十六进制解码只验「是 hex」——base64 载荷恰好全由 hex 合法字符组成时，
            // 会静默解成错字节。验一下音频头，把那个窗口关死。
            return Err(ProviderError::Failed("供应方返回的不是音频数据".into()));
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

/// 是不是 mp3。
///
/// 十六进制解码只验「是 hex」——base64 串恰好全由 hex 合法字符组成时，
/// 会静默解成错字节。mp3 有固定的头（`ID3` 或帧同步 `0xFF Ex`），
/// 验一下就把那个窗口关死。
fn 是音频(字节: &[u8]) -> bool {
    if 字节.starts_with(b"ID3") {
        return true;
    }
    字节.len() >= 2 && 字节[0] == 0xFF && (字节[1] & 0xE0) == 0xE0
}

/// 按**显式配置**选供应方。
///
/// **测试与接线都走这个入口**——适配器不读环境变量、不读钥匙串，
/// 「密钥从哪来」是组合根的事（`docs/kernel.md` §8.1）。
///
/// 返回 `Result` 是为了把两件事分开：
/// - **没配**（`Ok(None)`）：界面显示「未启用（未配置音色）」；
/// - **配错了**（`Err`）：界面得说清哪儿错了。
///
/// 把配错显示成「未启用」，那是一句没有后台依据的话（`AGENTS.md` §9.1）。
///
/// 密钥是 `None` 或全是空白 = 没配 = `Ok(None)`。
pub fn 选音色供应方按(配置: 音色配置) -> Result<Option<Box<dyn TtsAdapter>>, ProviderError> {
    let Some(密钥) = 配置.密钥 else {
        return Ok(None);
    };
    if 密钥.trim().is_empty() {
        return Ok(None);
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
    // 构造失败是「配错了」，不是「没配」——不 `.ok()` 吞掉。
    match MiniMaxTts::new(基址, 密钥, 模型) {
        Ok(供应方) => Ok(Some(Box::new(供应方) as Box<dyn TtsAdapter>)),
        Err(错) => Err(错),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 没配密钥就没有音色供应方() {
        // 用显式配置，不碰环境变量——环境变量是进程全局的，
        // cargo test 的用例是并发的，改它会互相干扰。
        let 供应方 = 选音色供应方按(音色配置 { 密钥: None, ..Default::default() })
            .expect("没配不算错误");
        assert!(供应方.is_none(), "没配密钥就不该选得出音色供应方，不许拿假音色充数");
    }

    #[test]
    fn 空白密钥也算没配() {
        let 供应方 = 选音色供应方按(音色配置 {
            密钥: Some("   ".into()),
            ..Default::default()
        })
        .expect("没配不算错误");
        assert!(供应方.is_none(), "空白密钥等于没配，不该选得出供应方");
    }

    #[test]
    fn 构造器拒空白密钥() {
        // 「算不算配了」在两处判断时，注入缺陷抓不住其中任何一处——
        // 所以构造器自己那条要单独钉住（与同层 minimax.rs / embedding.rs 同契约）。
        let 错 = MiniMaxTts::new(
            缺省基址.to_string(),
            "   ".into(),
            缺省模型.to_string(),
        )
        .expect_err("空白密钥不该造出适配器");
        assert!(
            matches!(&错, ProviderError::InvalidRequest(说明) if 说明 == "缺少密钥"),
            "空白密钥该报「缺少密钥」：{错}"
        );
    }

    #[test]
    fn 配了密钥就有音色供应方() {
        let 供应方 = 选音色供应方按(音色配置 {
            密钥: Some("test-key-不进日志".into()),
            ..Default::default()
        })
        .expect("配了就不该是错误")
        .expect("配了密钥就该选得出供应方");
        // 不止断言「不是 None」：选出来的得真是 MiniMax 的语音适配器，
        // 模型与基址也得是缺省那两个——否则「模型配错成别的模型」这类缺陷照样绿灯。
        assert_eq!(供应方.provider_id(), MINIMAX_TTS_PROVIDER_ID);
        assert_eq!(供应方.model_id(), "speech-02-hd");
        let 文本 = format!("{:?}", 供应方);
        assert!(
            文本.contains("api.minimaxi.com/v1"),
            "基址该是缺省那个：{文本}"
        );
    }

    #[test]
    fn 模型没配就回落缺省() {
        // 与 `选音色供应方按` 同一口径：空模型 = 没配 = 回落缺省，
        // 免得请求体里出现 `"model": ""`。
        let 供应方 = MiniMaxTts::new(
            缺省基址.to_string(),
            "test-key-不进日志".into(),
            "   ".into(),
        )
        .expect("模型空不该报错");
        assert_eq!(供应方.model_id(), "speech-02-hd");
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
    fn 每一行不被替换() {
        // aiv 的口径：「每一行」「哪一行」「同一行」「这一行」里「一行」
        // 不是独立成词，那些词实测本来就念 háng（0/5 样本出错）——
        // 碰了就把对的改成错的。
        for 稿 in ["每一行代码", "哪一行", "同一行", "这一行"] {
            let mut 请求 = 配音请求::new(稿, "voice-1");
            请求.pronunciation.insert("一行".into(), "壹行".into());
            assert_eq!(
                请求.替换后的文本(),
                稿,
                "「{稿}」里的「一行」不该被替换"
            );
        }
    }

    #[test]
    fn 替换按最长匹配优先() {
        // 表里同时有「行锁」与「行」时，先替换短的会把长的改坏。
        let mut 请求 = 配音请求::new("行锁行", "voice-1");
        请求.pronunciation.insert("行".into(), "航".into());
        请求.pronunciation.insert("行锁".into(), "航锁".into());
        assert_eq!(请求.替换后的文本(), "航锁航");
    }

    #[test]
    fn 十六进制能解回字节() {
        assert_eq!(解十六进制("00ff10").unwrap(), vec![0u8, 255, 16]);
        assert!(解十六进制("0g").is_err(), "不是十六进制要报错");
    }

    #[test]
    fn 音频头认得出mp3() {
        // base64 载荷恰好全由 hex 合法字符组成时，会静默解成错字节——
        // 音频头一验就响亮失败。
        assert!(是音频(b"ID3\x04\x00\x00\x00"), "ID3 头该认得出");
        assert!(是音频(&[0xFF, 0xFB, 0x90, 0x00]), "帧同步该认得出");
        assert!(!是音频(&[0x00, 0x01, 0x02, 0x03]), "不是音频就该拒");
        assert!(!是音频(&[]), "空的不该认成音频");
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

#[cfg(test)]
mod 范围测试 {
    //! 音调与语速的范围**在进引擎之前**就拒。
    //!
    //! 范围写在领域层（`vp_domain::expression_asset`）——
    //! 界面、导出器、适配器拿同一把尺子。

    use super::*;

    fn 供应方() -> MiniMaxTts {
        MiniMaxTts::new(
            缺省基址.to_string(),
            "test-key-不进日志".to_string(),
            缺省模型.to_string(),
        )
        .expect("能造出适配器")
    }

    #[test]
    fn 音调超范围不发请求() {
        let 供应方 = 供应方();
        let mut 请求 = 配音请求::new("一段口播稿", "voice-1");
        请求.pitch = Some(音调上限 + 0.5);

        let 错 = 供应方
            .synthesize(&请求)
            .expect_err("超范围的音调不该发出去");

        assert!(
            matches!(&错, ProviderError::InvalidRequest(说明) if 说明.contains("音调")),
            "该报音调超范围：{错}"
        );
    }

    #[test]
    fn 语速超范围不发请求() {
        let 供应方 = 供应方();
        let mut 请求 = 配音请求::new("一段口播稿", "voice-1");
        请求.speed = Some(语速下限 - 0.1);

        let 错 = 供应方
            .synthesize(&请求)
            .expect_err("超范围的语速不该发出去");

        assert!(
            matches!(&错, ProviderError::InvalidRequest(说明) if 说明.contains("语速")),
            "该报语速超范围：{错}"
        );
    }
}
