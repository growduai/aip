//! 身份契约：aim 的 `model.json` 的形状（平台写到第 3 版）。
//!
//! **这是导出的目标形状，不是解析 aim 的输入**——事实来源永远是
//! v-people 的人格契约与身份资产（设计的 §7.2）。
//!
//! 字段与 aim 的 `model.json` 逐字一致，因为导出出来的东西要被
//! `aim doctor` 体检、要被 aiv 读。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use vp_common::文本摘要;

/// 契约版本：**平台自己写到第几版** aim 的 `model.json`。
///
/// **不是 aim 现在认的那一版**：aim 的版本号在 aim 仓的
/// `rules/model-schema.json` 里，平台读**那一份**
/// （`services/model_schema.rs` 的 `读模型形状`）——
/// 两边各写死一个号，涨版本时必有一头忘了改，
/// 而报错落在 aim 那一头，根因却在这一头。
/// 两边对不上就在导出时当场报错。
pub const 身份契约版本: i64 = 3;

/// 身份契约：一个人的完整契约。
///
/// 字段名与 aim 的 `model.json` 逐字一致——导出物要被 `aim doctor`
/// 体检，键名差一个字母 aim 就读不出来。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct 身份契约 {
    #[serde(default)]
    pub schema: i64,
    #[serde(default)]
    pub person: String,
    #[serde(default)]
    pub identity: 身份标识,
    #[serde(default)]
    pub voice: 声音契约,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
    #[serde(default)]
    pub brand: 品牌契约,
    #[serde(default)]
    pub assets: 素材契约,
    #[serde(default)]
    pub look_spec: 形象规格,
}

/// 身份标识：这个人是谁、给谁看、避开什么。
///
/// `audience` 是**文字不是数组**——aim 那份 `model.json` 就是文字。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct 身份标识 {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub role: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub positioning: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub audience: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub taboos: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub series: Option<String>,
}

/// 声音契约：音色与念法。
///
/// **每一项的来源**（`docs/kernel.md` §2.11）：
/// - `voice_id` / `pitch` / `speed` / `emotion`：**声音资产**
///   （`expression_asset::VoiceParams`）——以前这四项根本没有来源；
/// - `voice_name`：声音资产的音色描述；
/// - `measured`：声音资产的基频与实测语速；
/// - `pronunciation`：**人格的语气资产** `tone.vocabulary`（术语 → 读音）。
///
/// 两处来源各管各的，不设第二份——一份参数两处说法，最后谁生效说不清。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct 声音契约 {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub voice_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub voice_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emotion: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub measured: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pronunciation: BTreeMap<String, String>,
}

/// 品牌契约：品牌片的文案、配色与素材位置。
///
/// `clips` / `audio` / `colors` / `backgrounds` 是**对象不是数组**——
/// aim 的 `aimkit/model.py:validate()` 查的就是「必须是对象」，
/// 写成数组 aim 直接读不了这份契约。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct 品牌契约 {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub token: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tagline: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intro_tagline: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intro_line: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outro_line: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outro_narration: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outro_subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outro_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_suffix: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share_emphasis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub windows: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outro_labels: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub clips: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub audio: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub backgrounds: BTreeMap<String, String>,
}

/// 素材契约：人物形象素材的位置。
///
/// 五个字段全是可选的——**素材缺失不是错误**，是降级。
/// 值是**相对 `model.json` 所在目录**的路径。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct 素材契约 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mascot: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mascot_plain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pose_sheet: Option<String>,
}

/// 形象规格：眼镜、配色与耳麦。
///
/// `headset` 是**文字**（`"黑色头戴式耳机 + 麦克风臂"`）——
/// 写成布尔 aim doctor 会抓出来。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct 形象规格 {
    #[serde(default)]
    pub glasses: 眼镜规格,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vest_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_icon_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_text_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headset: Option<String>,
}

/// 眼镜规格：镜框样式与颜色。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct 眼镜规格 {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub style: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
}

/// 身份契约错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum 身份契约错误 {
    #[error("契约读不了：{0}")]
    读不了(String),
    #[error("契约写不出去：{0}")]
    写不出(String),
}

impl 身份契约 {
    /// 造一份什么都没填的契约。
    ///
    /// **缺字段不编造**（设计的 M9）：空的就是空的，
    /// `硬缺项()` / `软缺项()` 会把它们列出来，界面据此标「形象不完整」。
    ///
    /// 只填两样：`schema = 身份契约版本`（3）、`person`（传进来的那个），
    /// 其余全是默认值。
    pub fn 空(person: impl Into<String>) -> Self {
        Self {
            schema: 身份契约版本,
            person: person.into(),
            ..Self::default()
        }
    }

    /// 从 JSON 读。读不了就说读不了。
    ///
    /// **形状坏了当场报错**：类型不对（`look_spec.headset` 写成布尔）是
    /// 契约坏了，不是「没填」——悄悄降级会让 aim doctor 在下游才炸。
    pub fn from_json(文本: &str) -> Result<Self, 身份契约错误> {
        serde_json::from_str(文本).map_err(|错| 身份契约错误::读不了(错.to_string()))
    }

    /// 序列化成**单行** JSON。
    ///
    /// 单行是有理由的：这份 JSON 要进命令行通道，多一行就断一条。
    pub fn to_json(&self) -> Result<String, 身份契约错误> {
        serde_json::to_string(self).map_err(|错| 身份契约错误::写不出(错.to_string()))
    }

    /// 身份契约版本：内容哈希。
    ///
    /// 查「这版片子用的是哪版人设」要靠它——内容变了版本就变。
    pub fn 版本(&self) -> String {
        文本摘要(&self.to_json().unwrap_or_default())
    }

    /// **硬缺项**：缺了 aim 就读不了这份契约（`aimkit/model.py:validate()` 会报）。
    ///
    /// 只有三样：`schema` / `person` / `voice.voice_id`。
    /// 缺了它们，第 3 步的渲染链路根本起不来。
    ///
    /// 判据逐字写死：`schema != 3` → `"schema"`；
    /// `person` 去空白后为空 → `"person"`；
    /// `voice.voice_id` 去空白后为空 → `"voice.voice_id"`。
    /// **顺序就是上面这个顺序**——测试拿 `vec!["schema", "person", "voice.voice_id"]`
    /// 逐字比整个向量。
    pub fn 硬缺项(&self) -> Vec<String> {
        let mut 缺 = Vec::new();
        if self.schema != 身份契约版本 {
            缺.push("schema".to_string());
        }
        if self.person.trim().is_empty() {
            缺.push("person".to_string());
        }
        if self.voice.voice_id.trim().is_empty() {
            缺.push("voice.voice_id".to_string());
        }
        缺
    }

    /// **软缺项**：缺了能降级，但成片会少东西。
    ///
    /// 照 aim 的口径：「素材缺失不是错误」——
    /// `identity.name` / `identity.role` / `identity.positioning` /
    /// `identity.audience` / `look` / `persona` / `look_spec.vest_color` /
    /// `look_spec.headset` / `brand.token` / `brand.tagline` / `brand.site`。
    pub fn 软缺项(&self) -> Vec<String> {
        let mut 缺 = Vec::new();
        if self.identity.name.trim().is_empty() {
            缺.push("identity.name".to_string());
        }
        if self.identity.role.trim().is_empty() {
            缺.push("identity.role".to_string());
        }
        if self.identity.positioning.trim().is_empty() {
            缺.push("identity.positioning".to_string());
        }
        if self.identity.audience.trim().is_empty() {
            缺.push("identity.audience".to_string());
        }
        if 缺文字(&self.look) {
            缺.push("look".to_string());
        }
        if 缺文字(&self.persona) {
            缺.push("persona".to_string());
        }
        if 缺文字(&self.look_spec.vest_color) {
            缺.push("look_spec.vest_color".to_string());
        }
        if 缺文字(&self.look_spec.headset) {
            缺.push("look_spec.headset".to_string());
        }
        if self.brand.token.trim().is_empty() {
            缺.push("brand.token".to_string());
        }
        if self.brand.tagline.trim().is_empty() {
            缺.push("brand.tagline".to_string());
        }
        if 缺文字(&self.brand.site) {
            缺.push("brand.site".to_string());
        }
        缺
    }

    /// 有没有音色。没有音色就配不了音。
    pub fn 含语音色(&self) -> bool {
        !self.voice.voice_id.trim().is_empty()
    }
}

/// 可选文字算不算「没填」。
///
/// `None` 与「只有空白」都算没填——aim 那边的口径是
/// `str.strip()` 之后为空就算缺。
fn 缺文字(值: &Option<String>) -> bool {
    值.as_deref().unwrap_or_default().trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 空契约的schema是3() {
        let 契约 = 身份契约::空("growdu");
        assert_eq!(契约.schema, 3);
        assert_eq!(契约.person, "growdu");
    }

    #[test]
    fn to_json是单行的() {
        let mut 契约 = 身份契约::空("growdu");
        契约.identity.name = "Growdu".into();
        契约.identity.positioning = "给你讲内核的老兵".into();
        let 文本 = 契约.to_json().expect("序列化");
        assert!(!文本.contains('\n'), "通道输出不许内嵌换行");
        assert!(文本.contains("给你讲内核的老兵"));
    }

    #[test]
    fn from_json能读回to_json写出去的() {
        let mut 契约 = 身份契约::空("growdu");
        契约.voice.voice_id = "Chinese (Mandarin)_Radio_Host".into();
        let 文本 = 契约.to_json().expect("序列化");
        let 读回 = 身份契约::from_json(&文本).expect("反序列化");
        assert_eq!(读回, 契约);
    }

    #[test]
    fn 版本是内容哈希且内容变了版本就变() {
        let 契约 = 身份契约::空("growdu");
        let 另一 = 身份契约::空("growdu2");
        assert_eq!(契约.版本().len(), 64);
        assert_ne!(契约.版本(), 另一.版本());
    }

    #[test]
    fn 硬缺项只认aim读不了的那几样() {
        // aim 的 aimkit/model.py:validate() 只硬要这几样。
        // 缺了它们 aim 直接退出码 2（契约读不了），别的都还能降级。
        // 清单逐字比：少一项、多一项、换个顺序，都该红。
        let 契约 = 身份契约::空("growdu");
        let 硬缺 = 契约.硬缺项();
        assert_eq!(硬缺, vec!["voice.voice_id".to_string()], "{硬缺:?}");

        let mut 齐 = 契约;
        齐.voice.voice_id = "Chinese (Mandarin)_Radio_Host".into();
        assert!(齐.硬缺项().is_empty(), "{:?}", 齐.硬缺项());

        // 三样都缺时的完整清单：顺序就是 schema → person → voice.voice_id。
        let mut 全缺 = 身份契约::空("growdu");
        全缺.schema = 0;
        全缺.person = String::new();
        assert_eq!(
            全缺.硬缺项(),
            vec![
                "schema".to_string(),
                "person".to_string(),
                "voice.voice_id".to_string()
            ],
            "{:?}", 全缺.硬缺项()
        );
    }

    #[test]
    fn 软缺项列出没填但还能降级的字段() {
        let 契约 = 身份契约::空("growdu");
        let 软缺 = 契约.软缺项();
        // 十一项，逐字比：多报一项（`assets.*` 混进来）也该红。
        assert_eq!(
            软缺,
            vec![
                "identity.name".to_string(),
                "identity.role".to_string(),
                "identity.positioning".to_string(),
                "identity.audience".to_string(),
                "look".to_string(),
                "persona".to_string(),
                "look_spec.vest_color".to_string(),
                "look_spec.headset".to_string(),
                "brand.token".to_string(),
                "brand.tagline".to_string(),
                "brand.site".to_string(),
            ],
            "{软缺:?}"
        );

        // 填了一样就少报一样——清单跟着内容走，不是固定的一张表。
        let mut 填了一个 = 契约;
        填了一个.identity.name = "Growdu".into();
        let 少一项 = 填了一个.软缺项();
        assert_eq!(少一项.len(), 10, "{少一项:?}");
        assert!(!少一项.contains(&"identity.name".to_string()), "{少一项:?}");
    }

    #[test]
    fn 空的东西不写进json() {
        // 空的字段不写进 JSON：aim 那边看到的是「没这项」，不是「这项是空的」。
        let 契约 = 身份契约::空("growdu");
        let 文本 = 契约.to_json().expect("序列化");
        let 顶层 = serde_json::from_str::<serde_json::Value>(&文本)
            .expect("读回 JSON")
            .as_object()
            .expect("顶层是对象")
            .clone();

        // 没填的可选项：不写。
        assert!(!顶层.contains_key("look"), "空的 look 不该写进去：{文本}");
        assert!(!顶层.contains_key("persona"), "空的 persona 不该写进去：{文本}");
        // 没填的空字符串：也不写（`identity.name` / `brand.token` 都是空串）。
        let 身份 = 顶层
            .get("identity")
            .and_then(|v| v.as_object())
            .expect("identity 是对象");
        assert!(!身份.contains_key("name"), "空串不该写进去：{文本}");
        let 品牌 = 顶层
            .get("brand")
            .and_then(|v| v.as_object())
            .expect("brand 是对象");
        assert!(!品牌.contains_key("token"), "空串不该写进去：{文本}");

        // 填了就写进去——两条规则得同时成立，才不是「什么都没写」。
        let mut 填了 = 契约;
        填了.look = Some("白衬衫".into());
        填了.identity.name = "Growdu".into();
        填了.brand.token = "#07C160".into();
        let 文本2 = 填了.to_json().expect("序列化");
        let 顶层2 = serde_json::from_str::<serde_json::Value>(&文本2)
            .expect("读回 JSON")
            .as_object()
            .expect("顶层是对象")
            .clone();
        assert_eq!(
            顶层2.get("look").and_then(|v| v.as_str()),
            Some("白衬衫"),
            "{文本2}"
        );
        let 身份2 = 顶层2
            .get("identity")
            .and_then(|v| v.as_object())
            .expect("identity 是对象");
        assert_eq!(
            身份2.get("name").and_then(|v| v.as_str()),
            Some("Growdu"),
            "{文本2}"
        );
        let 品牌2 = 顶层2
            .get("brand")
            .and_then(|v| v.as_object())
            .expect("brand 是对象");
        assert_eq!(
            品牌2.get("token").and_then(|v| v.as_str()),
            Some("#07C160"),
            "{文本2}"
        );
    }

    #[test]
    fn 空的映射与列表也不写进json() {
        // `BTreeMap` 与 `Vec` 也是「空就不写」——
        // 只钉住可选项与空串，删掉这两类的 `skip_serializing_if` 照样全绿。
        let 契约 = 身份契约::空("growdu");
        let 文本 = 契约.to_json().expect("序列化");
        let 顶层 = serde_json::from_str::<serde_json::Value>(&文本)
            .expect("读回 JSON")
            .as_object()
            .expect("顶层是对象")
            .clone();

        let 身份 = 顶层.get("identity").and_then(|v| v.as_object()).expect("identity 是对象");
        assert!(!身份.contains_key("taboos"), "空的列表不该写进去：{文本}");
        let 声音 = 顶层.get("voice").and_then(|v| v.as_object()).expect("voice 是对象");
        assert!(!声音.contains_key("measured"), "空的映射不该写进去：{文本}");
        assert!(!声音.contains_key("pronunciation"), "空的映射不该写进去：{文本}");
        let 品牌 = 顶层.get("brand").and_then(|v| v.as_object()).expect("brand 是对象");
        assert!(!品牌.contains_key("colors"), "空的映射不该写进去：{文本}");
        assert!(!品牌.contains_key("clips"), "空的映射不该写进去：{文本}");
        assert!(!品牌.contains_key("audio"), "空的映射不该写进去：{文本}");
        assert!(!品牌.contains_key("backgrounds"), "空的映射不该写进去：{文本}");
        assert!(!品牌.contains_key("outro_labels"), "空的列表不该写进去：{文本}");

        // 填了就写进去——两边都成立才算数。
        let mut 填了 = 契约;
        填了.identity.taboos = vec!["不谈政治".to_string()];
        填了.voice.measured.insert("语速".to_string(), 1.0);
        填了.brand.colors.insert("主色".to_string(), "#07C160".to_string());
        填了.brand.clips.insert("开场".to_string(), "a.mp4".to_string());
        填了.brand.audio.insert("片头".to_string(), "b.mp3".to_string());
        填了.brand.backgrounds.insert("主背景".to_string(), "c.png".to_string());
        填了.brand.outro_labels = vec!["结尾".to_string()];
        let 文本2 = 填了.to_json().expect("序列化");
        let 顶层2 = serde_json::from_str::<serde_json::Value>(&文本2)
            .expect("读回 JSON")
            .as_object()
            .expect("顶层是对象")
            .clone();
        let 身份2 = 顶层2.get("identity").and_then(|v| v.as_object()).expect("identity 是对象");
        assert_eq!(
            身份2.get("taboos").and_then(|v| v.as_array()).map(|v| v.len()),
            Some(1),
            "{文本2}"
        );
        let 声音2 = 顶层2.get("voice").and_then(|v| v.as_object()).expect("voice 是对象");
        assert_eq!(
            声音2.get("measured").and_then(|v| v.get("语速")).and_then(|v| v.as_f64()),
            Some(1.0),
            "{文本2}"
        );
        let 品牌2 = 顶层2.get("brand").and_then(|v| v.as_object()).expect("brand 是对象");
        assert_eq!(
            品牌2.get("colors").and_then(|v| v.get("主色")).and_then(|v| v.as_str()),
            Some("#07C160"),
            "{文本2}"
        );
        assert_eq!(
            品牌2.get("clips").and_then(|v| v.get("开场")).and_then(|v| v.as_str()),
            Some("a.mp4"),
            "{文本2}"
        );
        assert_eq!(
            品牌2.get("audio").and_then(|v| v.get("片头")).and_then(|v| v.as_str()),
            Some("b.mp3"),
            "{文本2}"
        );
        assert_eq!(
            品牌2.get("backgrounds").and_then(|v| v.get("主背景")).and_then(|v| v.as_str()),
            Some("c.png"),
            "{文本2}"
        );
        assert_eq!(
            品牌2.get("outro_labels").and_then(|v| v.as_array()).map(|v| v.len()),
            Some(1),
            "{文本2}"
        );
    }

    #[test]
    fn 耳麦是文字不是布尔() {
        // aim 的契约要求 look_spec.headset 是文字——写成布尔 aim doctor 会抓出来。
        // 平台读契约时也不该把布尔当成「没填」放过去：宁可读不了，也不能悄悄降级。
        let 错 = 身份契约::from_json(
            r#"{"schema":3,"person":"p","identity":{"name":"n","role":"r","positioning":"p","audience":"a","taboos":[]},
                 "voice":{"voice_id":"v","voice_name":"vn"},
                 "look_spec":{"headset":true}}"#,
        )
        .expect_err("耳麦写成布尔，契约就该读不了");
        // 走 `from_json` 而不是 serde——界面上的话是 `身份契约错误` 说的，
        // 那句中文得有人钉住。
        assert!(错.to_string().contains("契约读不了"), "读不了要说读不了：{错}");
    }
}
