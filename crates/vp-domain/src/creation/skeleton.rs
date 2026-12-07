//! 骨架：一篇母稿的讲法，三档共用。
//!
//! **形状照抄 aiv 的 `pyv/skeleton.py`，不自创**（设计的 §8.2.1）：
//! 档位裁剪只看 `role`，段 id 不能重复，口播句数与字幕行数必须相等。
//! 平台生成骨架后**自己先校验一遍**再交给 aiv——
//! 别用「aiv 会报错」当校验手段，那样报错发生在出片的中途，
//! 母稿已经写了、配音可能已经付过钱了。
//!
//! **词汇只有一处**：这一层写死的角色与画面种类是**平台这一份**，
//! aiv 认哪几个是 **aiv 的事实**（aiv 仓 `rules/skeleton-shape.json`）。
//! 应用层读那份声明，与这一层对拍
//! （`services/skeleton_shape.rs` 的 `核骨架形状`）——
//! 对不上就在成片通道里当场停，别等 aiv 报「role 不认识」才红。
//!
//! **字幕单行的宽度上限不是这一层的事**：那是 **aiv 的事实**
//! （aiv 仓 `rules/skeleton-shape.json` 的 `subtitle_max_width`——
//! 字幕排不排得下由渲染那侧说了算）。这一层不写死那个数，
//! 由调用方把它传进来（`体检` 与 `超宽字幕` 的参数）——
//! 领域层不许读文件，而**写死一份就是第二份上限**：
//! 平台照着旧的数写提示词，模型就写出排不下的字幕，
//! 要到渲染那一步才炸，**那时配音的钱已经花了**。

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use unicode_width::UnicodeWidthChar;

use crate::creation::episode::期路径;

/// 骨架：一篇母稿的讲法。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct 骨架 {
    /// 母稿的相对路径（相对母稿树）。
    ///
    /// **以平台算出来的为准**：模型给的值一律被覆盖（`骨架::定路径`）。
    /// 带 `#[serde(default)]` 是因为模型漏字段是常态——
    /// 不带它，模型不吐这个字段时整份骨架都读不进来。
    #[serde(default)]
    pub source: String,
    /// 期路径的**文档目录**（三段，不含档位）。
    ///
    /// **以平台算出来的为准**：模型给的值一律被覆盖（`骨架::定路径`）。
    #[serde(default)]
    pub episode: String,
    #[serde(default)]
    pub title: String,
    pub segments: Vec<段>,
}

/// 一段。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct 段 {
    pub id: String,
    pub role: 角色,
    #[serde(default)]
    pub narration: Vec<String>,
    #[serde(default)]
    pub subtitles: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visual: Option<视觉>,
}

/// 段在讲什么。**裁剪只看这个**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum 角色 {
    Hook,
    Mechanism,
    Evidence,
    Conclusion,
    Aside,
}

/// 视觉的种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum 视觉类别 {
    Scene,
    Mermaid,
    Code,
    Table,
    Card,
}

impl<'de> Deserialize<'de> for 角色 {
    fn deserialize<D>(解析器: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        // 类型不对也自己造中文错：serde 原来的英文错里
        // 只有 `expected a string`，既不说是哪个字段，
        // 也不该直接进界面（界面是中文的）。
        let 文本 = String::deserialize(解析器).map_err(|错| 中文类型错(错, "role"))?;
        角色::全部
            .iter()
            .copied()
            .find(|角色| 角色.as_str() == 文本)
            .ok_or_else(|| {
                <D::Error as serde::de::Error>::custom(format!(
                    "role {文本:?} 不认识（只认 {}）",
                    角色::全部
                        .iter()
                        .map(|角色| 角色.as_str())
                        .collect::<Vec<_>>()
                        .join("、")
                ))
            })
    }
}

impl<'de> Deserialize<'de> for 视觉类别 {
    fn deserialize<D>(解析器: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        // 同 `角色`：类型不对要说中文、要点名是哪个字段。
        let 文本 = String::deserialize(解析器).map_err(|错| 中文类型错(错, "visual.kind"))?;
        视觉类别::全部
            .iter()
            .copied()
            .find(|类别| 类别.as_str() == 文本)
            .ok_or_else(|| {
                <D::Error as serde::de::Error>::custom(format!(
                    "visual.kind {文本:?} 不认识（只认 {}）",
                    视觉类别::全部
                        .iter()
                        .map(|类别| 类别.as_str())
                        .collect::<Vec<_>>()
                        .join("、")
                ))
            })
    }
}

/// 类型不对时自己造一句中文错；**缺字段那条错原样留着**。
///
/// 两条错路得分开：
/// - **缺字段**（模型没给这个字段）→ 错里是 `missing field \`role\``，
///   得留给 `翻报错` 翻成「缺字段 role（模型给的骨架不完整）」——
///   换成「不是字符串」就分不清「没给」和「给错了」；
/// - **类型不对**（给了个数字）→ serde 的英文错里只有 `expected a string`，
///   既不说是哪个字段，也不该直接进界面（界面是中文的），
///   这里换成一句点名字段的中文。
fn 中文类型错<E>(错: E, 字段: &str) -> E
where
    E: serde::de::Error,
{
    if 错.to_string().contains("missing field") {
        错
    } else {
        E::custom(format!("{字段} 不是字符串"))
    }
}

/// 一段的视觉。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct 视觉 {
    pub kind: 视觉类别,
    /// `kind=scene` 时必填（aiv 的 `derive` 要它选渲染器）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub renderer: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, serde_json::Value>,
    /// 指到母稿里的块。`mermaid` / `code` / `table` 必填。
    #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
    pub 引用: Option<块引用>,
}

/// 指到母稿里的第几个块。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct 块引用 {
    /// 相对母稿树的路径。
    pub doc: String,
    /// 同类块里的序号，从 1 起。
    pub nth: i64,
}

/// 骨架的错。
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum 骨架错误 {
    #[error("骨架里一个段都没有")]
    没有段,
    #[error("骨架读不了：{0}")]
    读不了(String),
    #[error("骨架写不出去：{0}")]
    写不出(String),
    #[error("第 {0} 段没有 id")]
    没有id(usize),
    #[error("段 id {0} 重复")]
    重复id(String),
    #[error("段 {0} 的口播 {1} 句与字幕 {2} 行不一致")]
    句数不等(String, usize, usize),
    #[error("段 {0} 没有口播")]
    没口播(String),
    #[error("段 {0} 没有字幕")]
    没字幕(String),
    #[error("段 {0} 的 kind={1} 但没有 ref")]
    缺引用(String, String),
    /// 段压根没有 `visual`。
    ///
    /// **与「有 `visual` 但形状不对」是两回事**：aiv 的 `pyv/derive.py`
    /// 两种都炸（前者抛「段 X 没有 visual」），平台要**在配音之前**拦住。
    ///
    /// 文案里**「视觉」与 `visual` 都留着**：界面是中文的，
    /// 而下游按 `visual` 这个键名找问题——少哪个都有一头看不懂。
    #[error("段 {0} 没有视觉（visual）")]
    缺视觉(String),
    #[error("段 {0} 的 kind=scene 但没有 renderer")]
    缺渲染器(String),
    #[error("字幕 {0:?} 宽 {1}，超过 {2}")]
    超宽(String, f64, f64),
}

impl 角色 {
    /// 全部角色，按 aiv `ROLE_TIERS` 的键序。
    ///
    /// **这是平台这边的一份**：aiv 认哪几个角色是 **aiv 的事实**
    /// （aiv 仓 `rules/skeleton-shape.json` 的 `roles`），
    /// 平台从那儿读（`services/skeleton_shape.rs`），
    /// 两边对不上就在成片通道里当场停（`核骨架形状`）。
    ///
    /// **为什么这里还要留一份**：领域层不许读文件——
    /// 解析与校验得在这一层做，而它得知道自己认哪几个角色。
    /// 留一份**不等于**留两份事实：应用层那条对拍盯着两份对不对得上。
    pub const 全部: [角色; 5] = [
        角色::Hook,
        角色::Mechanism,
        角色::Evidence,
        角色::Conclusion,
        角色::Aside,
    ];

    /// aiv `ROLE_TIERS` 的键。
    pub fn as_str(&self) -> &'static str {
        match self {
            角色::Hook => "hook",
            角色::Mechanism => "mechanism",
            角色::Evidence => "evidence",
            角色::Conclusion => "conclusion",
            角色::Aside => "aside",
        }
    }

    /// 这个角色是什么意思（写给模型看的中文）。
    ///
    /// **提示词里的清单从这儿生成**——清单不许在提示词里另写一份，
    /// 写了就有两份，改一处忘一处，模型照着旧清单产出 aiv 不认的角色。
    pub fn 说明(&self) -> &'static str {
        match self {
            角色::Hook => "钩子",
            角色::Mechanism => "机制",
            角色::Evidence => "证据",
            角色::Conclusion => "结论",
            角色::Aside => "题外话",
        }
    }
}

impl 视觉类别 {
    /// 全部种类，按 aiv `VISUAL_KINDS` 的键序。
    ///
    /// **这是平台这边的一份**，跟 [`角色::全部`] 一个理：
    /// aiv 认哪几个种类是 aiv 的事实，平台读它，对不上就当场停
    /// （`services/skeleton_shape.rs` 的 `核骨架形状`）。
    pub const 全部: [视觉类别; 5] = [
        视觉类别::Scene,
        视觉类别::Mermaid,
        视觉类别::Code,
        视觉类别::Table,
        视觉类别::Card,
    ];

    /// aiv `VISUAL_KINDS` 的键。
    pub fn as_str(&self) -> &'static str {
        match self {
            视觉类别::Scene => "scene",
            视觉类别::Mermaid => "mermaid",
            视觉类别::Code => "code",
            视觉类别::Table => "table",
            视觉类别::Card => "card",
        }
    }

    /// 这个种类是什么画面（写给模型看的中文）。
    ///
    /// **提示词里的清单从这儿生成**（跟 [`角色::说明`] 一个理）。
    pub fn 说明(&self) -> &'static str {
        match self {
            视觉类别::Scene => "画面",
            视觉类别::Mermaid => "流程图",
            视觉类别::Code => "代码",
            视觉类别::Table => "表格",
            视觉类别::Card => "卡片",
        }
    }

    /// 要不要指到母稿的块。
    ///
    /// **哪些种类要 `ref` 是 aiv 的事实**（aiv 仓规则文件的 `ref_kinds`），
    /// 这里这一份要与它对得上（`核骨架形状` 盯着）。
    pub fn 需要引用(&self) -> bool {
        matches!(self, 视觉类别::Mermaid | 视觉类别::Code | 视觉类别::Table)
    }
}

impl 骨架 {
    /// 从 JSON 读。平台自己的 LLM 给的是 JSON——比 YAML 好写也好校验。
    ///
    /// **serde 的英文报错要翻成中文，并点名缺的是哪个字段**：
    /// 模型漏字段是常态（`missing field \`role\`` 这种英文原文
    /// 不能直接进界面）。翻成「缺字段 role（模型给的骨架不完整）」这一类。
    ///
    /// 两条错路要分得清：
    /// - **JSON 读不了**（缺字段、类型不对）→ `骨架错误::读不了`；
    /// - **读进来了但不合法**（一个段都没有、id 重复、字幕超宽）
    ///   → `骨架错误::体检` 那几条（`体检()` 才查）。
    pub fn from_json(文本: &str) -> Result<Self, 骨架错误> {
        serde_json::from_str(文本).map_err(|错| 骨架错误::读不了(翻报错(&错.to_string())))
    }

    /// 写成 YAML（PyYAML 读得了的那种）。
    pub fn to_yaml(&self) -> Result<String, 骨架错误> {
        serde_yaml_ng::to_string(self).map_err(|错| 骨架错误::写不出(错.to_string()))
    }

    /// 从 YAML 读。重跑第 3 步时读回磁盘上那一份。
    pub fn from_yaml(文本: &str) -> Result<Self, 骨架错误> {
        serde_yaml_ng::from_str(文本).map_err(|错| 骨架错误::读不了(翻报错(&错.to_string())))
    }

    /// **无条件覆盖**模型给的 `source` 与 `episode`。
    ///
    /// 这两个字段**以平台算出来的为准**：模型给什么值都不算数。
    /// 模型不知道母稿相对路径、也不知道期目录——真实模型漏字段是常态，
    /// 瞎猜出来的路径比没有路径更糟（下游会照着它去找文件）。
    ///
    /// 所以平台用 `#[serde(default)]` 让模型漏字段时也读得进来，
    /// 读完由这个方法把值改对。**无条件**：模型给了错值也照改不误。
    pub fn 定路径(&mut self, 母稿相对路径: &str, 期: &期路径) {
        self.source = 母稿相对路径.to_string();
        self.episode = 期.文档目录();
    }

    /// 体检：形状对不对。
    ///
    /// 查的每一条都是 aiv 会炸的：
    /// id 空不空、id 重不重、
    /// 口播与字幕**都非空**、口播句数与字幕行数等不等、
    /// `ref` 的 kind 对不对得上、字幕单行宽超不超上限。
    ///
    /// 另外加一条**平台自己的**规矩：**段至少一个**。
    /// aiv 不报这个（`pyv/derive.py` 对空的段落列表不炸，只派生出空口播稿），
    /// 但空骨架等于白跑一趟模型，平台要在生成时就拦住。
    ///
    /// 再加一条：**每段都要有 `visual`**。
    /// aiv 要到 `pyv/derive.py` 才炸，那时配音的钱已经花掉了。
    ///
    /// **role 与 `visual.kind` 认不认得，不在这里查**——
    /// 它们是枚举，反序列化时不认识的值直接读不了
    /// （跟 aiv 的 `parse_skeleton` 一个口径：
    /// role 拼错会让那一段在三档里同时消失，而页面上看不出少了东西）。
    ///
    /// `字幕宽度上限` 是 **aiv 声明的那一个**（调用方从 aiv 的规则文件读来）：
    /// 这一层不写死那个数——写死一份就是第二份上限，
    /// 两份各改各的，平台就会放过去排不下的字幕。
    pub fn 体检(&self, 字幕宽度上限: f64) -> Result<(), 骨架错误> {
        if self.segments.is_empty() {
            return Err(骨架错误::没有段);
        }
        let mut 见过的id = BTreeSet::new();
        for (序号, 段) in self.segments.iter().enumerate() {
            if 段.id.trim().is_empty() {
                // 序号从 1 起：「第 0 段没有 id」进界面别扭。
                return Err(骨架错误::没有id(序号 + 1));
            }
            if !见过的id.insert(段.id.as_str()) {
                return Err(骨架错误::重复id(段.id.clone()));
            }
            if 段.narration.is_empty() {
                return Err(骨架错误::没口播(段.id.clone()));
            }
            if 段.subtitles.is_empty() {
                return Err(骨架错误::没字幕(段.id.clone()));
            }
            if 段.narration.len() != 段.subtitles.len() {
                return Err(骨架错误::句数不等(
                    段.id.clone(),
                    段.narration.len(),
                    段.subtitles.len(),
                ));
            }
            if 段.visual.is_none() {
                // **每段都要有视觉**——一段没画面的片子等于白配音。
                // aiv 在 `pyv/derive.py` 里才炸（抛「段 X 没有 visual」），
                // 那时候配音的钱已经花掉了；平台要在生成时就拦住。
                return Err(骨架错误::缺视觉(段.id.clone()));
            }
            if let Some(视觉) = &段.visual {
                if 视觉.kind.需要引用() && 视觉.引用.is_none() {
                    return Err(骨架错误::缺引用(段.id.clone(), 视觉.kind.as_str().to_string()));
                }
                if 视觉.kind == 视觉类别::Scene && 视觉.renderer.is_none() {
                    return Err(骨架错误::缺渲染器(段.id.clone()));
                }
            }
        }
        if let Some((字幕, 宽)) = self.超宽字幕(字幕宽度上限).into_iter().next() {
            return Err(骨架错误::超宽(字幕, 宽, 字幕宽度上限));
        }
        Ok(())
    }

    /// 挑出宽度超过上限的字幕。
    ///
    /// 判据是 `>`：正好等于上限算过（aiv 的判据也是 `>`）。
    ///
    /// `字幕宽度上限` 是 **aiv 声明的那一个**（见 [`骨架::体检`]）。
    pub fn 超宽字幕(&self, 字幕宽度上限: f64) -> Vec<(String, f64)> {
        let mut 超宽 = Vec::new();
        for 段 in &self.segments {
            for 字幕 in &段.subtitles {
                let 宽 = 显示宽度(字幕);
                if 宽 > 字幕宽度上限 {
                    超宽.push((字幕.clone(), 宽));
                }
            }
        }
        超宽
    }
}

/// 一行的视觉宽度。
///
/// **照 aiv 的 `pyv/timeline.py` 的 `char_width` 的口径**：
/// 全角（East Asian Wide / Fullwidth）算 1，半角算 0.5。
/// 平台自己算一遍，是为了让**配音之前**就把超宽的字幕挑出来——
/// 到渲染阶段才发现超宽，配音的钱已经花了。
///
/// 用 `unicode-width`：`width()` 对全角返回 2、半角返回 1，
/// 除以 2 就与 aiv 的口径一致（组合记号与控制字符除外，
/// 字幕里不会出现）。
pub fn 显示宽度(文本: &str) -> f64 {
    文本.chars().map(|字| 字.width().unwrap_or(0) as f64 / 2.0).sum()
}

/// 把 serde 的英文报错翻成中文。
///
/// 界面是中文的，报错也得是中文——`missing field \`role\`` 这种英文原文
/// 直接进界面，用户看不懂「缺哪个字段」。
/// **要点名缺的是哪个字段**：「骨架读不了」一句顶不住用，
/// 用户得知道该让模型补什么。
fn 翻报错(原文: &str) -> String {
    if let Some(字段) = 取反引号之间(原文, "missing field `") {
        return format!("缺字段 {字段}（模型给的骨架不完整）");
    }
    if let Some(余下) = 原文.strip_prefix("invalid type: ") {
        return format!("字段类型不对：{余下}");
    }
    if 原文.contains("EOF while parsing") {
        return "骨架文本没写完".to_string();
    }
    if 原文.contains("expected value") {
        return "骨架文本不是合法的 JSON 或 YAML".to_string();
    }
    原文.to_string()
}

/// 取 `前缀` 之后、反引号之前的那一段。
fn 取反引号之间(原文: &str, 前缀: &str) -> Option<String> {
    let 起 = 原文.find(前缀)? + 前缀.len();
    let 余 = &原文[起..];
    let 止 = 余.find('`')?;
    Some(余[..止].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 用例里用的字幕单行宽度上限。
    ///
    /// **这是夹具，不是第二份事实**：生产代码里那个数是
    /// **aiv 声明的**（aiv 仓 `rules/skeleton-shape.json` 的
    /// `subtitle_max_width`），由应用层读来传进 [`骨架::体检`]。
    /// 这里写一个，是因为领域层不许读文件——用例得自己给一个数。
    const 上限: f64 = 14.0;

    const 骨架文本: &str = r#"{
      "source": "docs/我的分类/一篇文章.md",
      "episode": "数字创作人/我的分类/一篇文章",
      "title": "一篇文章",
      "segments": [
        {"id": "s01", "role": "hook",
         "narration": ["今天讲一个内核里的事。"],
         "subtitles": ["今天讲一个内核里的事"],
         "visual": {"kind": "scene", "renderer": "pyv.generic.gen_scene", "params": {}}}
      ]
    }"#;

    /// 夹具二：**两段**，第二段带 `ref` 与**非空** `params`。
    ///
    /// 单段那个夹具抓不到 `ref` / `params` 这两个键：
    /// `params` 为空时 `skip_serializing_if` 会让它**根本不出现在 YAML 里**，
    /// `ref` 又只在 `kind` 需要引用时才带得出来——
    /// 键名清单照着空夹具列，列出来的键根本不会出现。
    /// 所以另造一份夹具：第二段 `kind=code`、带 `ref`、带非空 `params`。
    const 带块的骨架文本: &str = r#"{
      "source": "docs/我的分类/一篇文章.md",
      "episode": "数字创作人/我的分类/一篇文章",
      "title": "一篇文章",
      "segments": [
        {"id": "s01", "role": "hook",
         "narration": ["今天讲一个内核里的事。"],
         "subtitles": ["今天讲一个内核里的事"],
         "visual": {"kind": "scene", "renderer": "pyv.generic.gen_scene", "params": {}}},
        {"id": "s02", "role": "mechanism",
         "narration": ["第二段讲机制。"],
         "subtitles": ["第二段讲机制"],
         "visual": {"kind": "code",
                    "params": {"language": "rust", "caption": "一段代码"},
                    "ref": {"doc": "docs/我的分类/一篇文章.md", "nth": 1}}}
      ]
    }"#;

    /// 造一份只有一段的骨架，口播与字幕换成给的 JSON 数组字面量。
    ///
    /// 替换串跟夹具逐字对上——对不上就当场报错，
    /// 别让一条用例因为「没替换上」而假绿。
    fn 造单段骨架(narration: &str, subtitles: &str) -> 骨架 {
        let 文本 = 骨架文本
            .replace(
                r#""narration": ["今天讲一个内核里的事。"],"#,
                &format!(r#""narration": {narration},"#),
            )
            .replace(
                r#""subtitles": ["今天讲一个内核里的事"]"#,
                &format!(r#""subtitles": {subtitles}"#),
            );
        assert!(
            !文本.contains("今天讲一个内核里的事"),
            "口播/字幕没替换上，夹具跟替换串对不上：{文本}"
        );
        骨架::from_json(&文本).expect("解析")
    }

    #[test]
    fn 读得懂平台写出的骨架() {
        let 骨架 = 骨架::from_json(骨架文本).expect("解析");
        assert_eq!(骨架.segments.len(), 1);
        assert_eq!(骨架.segments[0].role, 角色::Hook);
    }

    #[test]
    fn 写出的yaml读得回来() {
        let 骨架 = 骨架::from_json(骨架文本).expect("解析");
        let yaml = 骨架.to_yaml().expect("写 yaml");
        assert!(yaml.contains("role: hook"));
        let 读回 = 骨架::from_yaml(&yaml).expect("读 yaml");
        assert_eq!(读回, 骨架);
    }

    #[test]
    fn 不认识的role读的时候就要炸() {
        // role 是枚举：拼错的值读不进来（跟 aiv 的 parse_skeleton 一个口径）。
        // 拼错的后果是那一段在三档里同时消失，而页面上看不出少了东西。
        let 文本 = 骨架文本.replace("\"hook\"", "\"mechanim\"");
        assert!(骨架::from_json(&文本).is_err(), "不认识的 role 要炸");
    }

    #[test]
    fn 空口播或空字幕也要炸() {
        // aiv 的 derive 要求口播与字幕**都非空**——
        // 少了样，出片的时候才会发现，母稿已经写了、配音可能已经付过钱了。
        // 替换串要跟夹具逐字对上：夹具里的口播是「今天讲一个内核里的事。」，
        // 带句号；少写那个句号就替换不中，这条用例会假绿。
        let 文本 = 骨架文本.replace(
            r#""narration": ["今天讲一个内核里的事。"],"#,
            r#""narration": [],"#,
        );
        assert_ne!(文本, 骨架文本, "替换没生效：夹具跟替换串对不上");
        let 骨架 = 骨架::from_json(&文本).expect("解析");
        assert!(骨架.体检(上限).is_err(), "空口播要炸");
    }

    #[test]
    fn 口播与字幕句数不等要报错() {
        let 文本 = 骨架文本.replace(
            r#""subtitles": ["今天讲一个内核里的事"]"#,
            r#""subtitles": ["今天讲一个内核里的事", "第二行"]"#,
        );
        let 骨架 = 骨架::from_json(&文本).expect("解析");
        assert!(骨架.体检(上限).is_err(), "句数不等要炸");
    }

    #[test]
    fn 段id重复要报错() {
        let 骨架 = 骨架::from_json(骨架文本).expect("解析");
        let mut 双份 = 骨架.clone();
        双份.segments.push(骨架.segments[0].clone());
        assert!(双份.体检(上限).is_err(), "重复 id 要炸");
    }

    #[test]
    fn 段没有visual也要炸() {
        // 一段没画面的片子等于白配音——平台要在生成时就拦住，
        // 而不是等到 aiv 的 `pyv/derive.py` 才炸（那时钱已经花掉了）。
        let 文本 = 骨架文本.replace(
            r#""visual": {"kind": "scene", "renderer": "pyv.generic.gen_scene", "params": {}}"#,
            r#""visual": null"#,
        );
        assert_ne!(文本, 骨架文本, "替换没生效：夹具跟替换串对不上");
        let 骨架 = 骨架::from_json(&文本).expect("解析");
        assert!(骨架.体检(上限).is_err(), "没有 visual 要炸");
    }

    #[test]
    fn 字幕超宽要挑出来() {
        // aiv 的规则：全角算 1、半角算 0.5，单行不超过 14。
        let 骨架 = 骨架::from_json(骨架文本).expect("解析");
        let 超宽 = 骨架.超宽字幕(上限);
        // 夹具里这行字幕是「今天讲一个内核里的事」——10 个全角字，宽 10.0，不超 14。
        assert!(超宽.is_empty(), "这一行宽 10.0，不该超宽：{超宽:?}");

        let 文本 = 骨架文本.replace("今天讲一个内核里的事", "夹具不追求内容完整只追求格式对");
        let 骨架 = 骨架::from_json(&文本).expect("解析");
        // 替上去那行是 15 个全角字，宽 15.0 > 14，该被挑出来。
        assert_eq!(骨架.超宽字幕(上限).len(), 1, "宽 15.0 该被挑出来：{:?}", 骨架.超宽字幕(上限));
    }

    #[test]
    fn 显示宽度全角算一_半角算半() {
        assert_eq!(显示宽度("中文"), 2.0);
        assert_eq!(显示宽度("ab"), 1.0);
        assert_eq!(显示宽度("中a"), 1.5);
    }

    #[test]
    fn 缺了路径字段也读得进来() {
        // `source` / `episode` 带 `#[serde(default)]`：
        // 模型漏这两个字段是常态，不该让整份骨架读不进来。
        // （读进来是空的，随后由平台 `定路径` 填上——见下一条。）
        let mut 值: serde_json::Value = serde_json::from_str(骨架文本).expect("夹具是 JSON");
        let 对象 = 值.as_object_mut().expect("夹具是对象");
        对象.remove("source");
        对象.remove("episode");
        let 骨架 = 骨架::from_json(&值.to_string()).expect("缺路径也要读得进来");
        assert_eq!(骨架.source, "", "缺的时候是空串，不是模型瞎猜的值");
        assert_eq!(骨架.episode, "");
    }

    #[test]
    fn 路径以平台算出来的为准模型给的不算数() {
        // 模型给的 `source` / `episode` **一律被覆盖**——
        // 模型不知道母稿相对路径、也不知道期目录，瞎猜出来的路径比没有路径更糟。
        let 文本 = 骨架文本
            .replace("docs/我的分类/一篇文章.md", "模型自己猜的母稿.md")
            .replace("数字创作人/我的分类/一篇文章", "模型自己猜的期");
        assert_ne!(文本, 骨架文本, "替换没生效：夹具跟替换串对不上");
        let mut 骨架 = 骨架::from_json(&文本).expect("解析");
        let 期 = 期路径::从母稿("docs/我的分类/一篇文章.md").expect("映射");
        骨架.定路径("docs/我的分类/一篇文章.md", &期);
        assert_eq!(骨架.source, "docs/我的分类/一篇文章.md", "source 以平台算的为准");
        assert_eq!(骨架.episode, "数字创作人/我的分类/一篇文章", "episode 以平台算的为准");
    }

    #[test]
    fn 一个段都没有要报错() {
        // 模型给了一份空骨架：读得进来，但**不合法**。
        // 空骨架会派生出空口播稿，aiv 那边不报（derive 对空段落列表不炸），
        // 所以平台得在生成时就拦住。
        let 骨架 = 骨架::from_json(r#"{"segments":[]}"#).expect("解析");
        let 错 = 骨架.体检(上限).expect_err("一个段都没有不行");
        assert!(错.to_string().contains("段"), "{err}", err = 错);
    }

    // ---- 以下几条钉的是契约里点名要求、上面那份清单没覆盖到的判据 ----

    #[test]
    fn 缺字段的报错是中文的且点名缺哪个字段() {
        // serde 的原文是 `missing field \`role\``——英文、且不告诉用户缺了啥。
        // 界面是中文的，报错也得是中文，**还要点名缺的是哪个字段**：
        // 用户得知道该让模型补什么。
        let 文本 = 骨架文本.replace(r#""role": "hook""#, r#""rol": "hook""#);
        assert_ne!(文本, 骨架文本, "替换没生效：夹具跟替换串对不上");
        let 错 = 骨架::from_json(&文本).expect_err("缺 role 读不了");
        let 话 = 错.to_string();
        assert!(话.contains("缺字段 role"), "{话}");
        assert!(!话.contains("missing field"), "英文原文不该进界面：{话}");
    }

    #[test]
    fn 不认识的role报错是中文的() {
        // 枚举的 `Deserialize` 自己写：报错是中文的，
        // 并且告诉用户只认哪几个。
        let 文本 = 骨架文本.replace("\"hook\"", "\"mechanim\"");
        let 错 = 骨架::from_json(&文本).expect_err("不认识的 role 要炸");
        let 话 = 错.to_string();
        assert!(话.contains("role \"mechanim\" 不认识"), "{话}");
        assert!(话.contains("hook"), "得告诉用户只认哪些：{话}");
        assert!(!话.contains("unknown variant"), "英文原文不该进界面：{话}");
    }

    #[test]
    fn 不认识的visual_kind报错是中文的() {
        let 文本 = 骨架文本.replace(r#""kind": "scene""#, r#""kind": "flowchart""#);
        assert_ne!(文本, 骨架文本, "替换没生效：夹具跟替换串对不上");
        let 错 = 骨架::from_json(&文本).expect_err("不认识的 kind 要炸");
        let 话 = 错.to_string();
        assert!(话.contains("visual.kind \"flowchart\" 不认识"), "{话}");
        assert!(话.contains("mermaid"), "得告诉用户只认哪些：{话}");
    }

    #[test]
    fn id空了要报错() {
        let 文本 = 骨架文本.replace(r#""id": "s01""#, r#""id": """#);
        assert_ne!(文本, 骨架文本, "替换没生效：夹具跟替换串对不上");
        let 骨架 = 骨架::from_json(&文本).expect("解析");
        let 错 = 骨架.体检(上限).expect_err("空 id 要炸");
        assert!(错.to_string().contains("没有 id"), "{错}");
    }

    #[test]
    fn kind要指母稿块时没有ref要报错() {
        // `mermaid` / `code` / `table` 得指到母稿里的块——
        // 指不到，aiv 那边派生视觉时会炸。
        let 文本 = 骨架文本.replace(r#""kind": "scene""#, r#""kind": "mermaid""#);
        assert_ne!(文本, 骨架文本, "替换没生效：夹具跟替换串对不上");
        let 骨架 = 骨架::from_json(&文本).expect("解析");
        let 错 = 骨架.体检(上限).expect_err("mermaid 段必须有 ref");
        assert!(错.to_string().contains("ref"), "{错}");
    }

    #[test]
    fn scene段没有renderer要报错() {
        // `kind=scene` 时 renderer 必填（aiv 的 `derive` 要它选渲染器）。
        let 文本 = 骨架文本.replace(r#""renderer": "pyv.generic.gen_scene", "#, "");
        assert_ne!(文本, 骨架文本, "替换没生效：夹具跟替换串对不上");
        let 骨架 = 骨架::from_json(&文本).expect("解析");
        let 错 = 骨架.体检(上限).expect_err("scene 段必须有 renderer");
        assert!(错.to_string().contains("renderer"), "{错}");
    }

    #[test]
    fn 体检要拦住超宽字幕() {
        // 体检是最后一道关：超宽的字幕不许流到配音那一步。
        let 文本 = 骨架文本.replace("今天讲一个内核里的事", "夹具不追求内容完整只追求格式对");
        let 骨架 = 骨架::from_json(&文本).expect("解析");
        let 错 = 骨架.体检(上限).expect_err("宽 15.0 的字幕要拦住");
        assert!(错.to_string().contains("超过"), "{错}");
    }

    #[test]
    fn yaml缺字段的报错也是中文的() {
        // 重跑第 3 步时读回磁盘上那一份——读坏了也得是中文的报错。
        let 错 = 骨架::from_yaml("source: a\nsegments:\n- id: s01\n").expect_err("缺 role");
        let 话 = 错.to_string();
        assert!(话.contains("缺字段 role"), "{话}");
        assert!(!话.contains("missing field"), "英文原文不该进界面：{话}");
    }

    #[test]
    fn 写出的yaml键名照aiv的键() {
        // aiv 读的是键名——键名差一个字母 aiv 就读不出来。
        // `ref` 恰恰是**需要显式 serde rename 才能对上 aiv 的那个键**
        // （Rust 字段叫 `引用`，线上键必须叫 `ref`），最该钉的一个键不能漏。
        let 骨架 = 骨架::from_json(带块的骨架文本).expect("解析");
        let yaml = 骨架.to_yaml().expect("写 yaml");
        for 键 in [
            "source:",
            "episode:",
            "title:",
            "segments:",
            "id:",
            "role:",
            "narration:",
            "subtitles:",
            "visual:",
            "kind:",
            "renderer:",
            "params:",
            "ref:",
            "doc:",
            "nth:",
        ] {
            assert!(yaml.contains(键), "yaml 里该有 {键}：{yaml}");
        }
    }

    #[test]
    fn params与ref的值不能丢() {
        // 光有键名不够：`ref` 整个丢掉，光靠「键名清单」抓不住，
        // 得看**值**还在不在。
        let 骨架 = 骨架::from_json(带块的骨架文本).expect("解析");
        let yaml = 骨架.to_yaml().expect("写 yaml");
        assert!(yaml.contains("language: rust"), "params 的值丢了：{yaml}");
        assert!(
            yaml.contains("doc: docs/我的分类/一篇文章.md"),
            "ref 里的 doc 丢了：{yaml}"
        );
        assert!(yaml.contains("nth: 1"), "ref 里的 nth 丢了：{yaml}");
    }

    #[test]
    fn 口播和字幕都空要报错() {
        // 两边都空 → 句数相等（0 == 0）→ **不触发 `句数不等`**。
        // 少了这条检查，这样的段会静默过体检，一路走到配音之后才炸。
        let 骨架 = 造单段骨架("[]", "[]");
        let 错 = 骨架.体检(上限).expect_err("口播与字幕都空不行");
        assert!(错.to_string().contains("没有口播"), "{错}");
        assert!(!错.to_string().contains("不一致"), "错路要分清：{错}");
    }

    #[test]
    fn 口播空字幕不空要报错() {
        // 句数不等（0 句 vs 1 行）会把「没口播」这一条顶替掉——
        // 所以要断言错里**不含**「不一致」。
        let 骨架 = 造单段骨架("[]", r#"["一行字幕"]"#);
        let 错 = 骨架.体检(上限).expect_err("口播空了不行");
        assert!(错.to_string().contains("没有口播"), "{错}");
        assert!(!错.to_string().contains("不一致"), "错路要分清：{错}");
    }

    #[test]
    fn 口播不空字幕空要报错() {
        let 骨架 = 造单段骨架(r#"["一句口播"]"#, "[]");
        let 错 = 骨架.体检(上限).expect_err("字幕空了不行");
        assert!(错.to_string().contains("没有字幕"), "{错}");
        assert!(!错.to_string().contains("不一致"), "错路要分清：{错}");
    }

    #[test]
    fn 宽度正好14的字幕算过() {
        // aiv 的判据是 `>`：正好 14.0 算过。
        // 14 个全角字是最常见的字幕长度——
        // 判据要是被改成 `>=`，平台会在配音前误杀一批本来能出的片子
        // （而 aiv 那边是放行的），两边口径就反了。
        let 骨架 = 造单段骨架(r#"["一句口播。"]"#, r#"["一二三四五六七八九十甲乙丙丁"]"#);
        assert_eq!(显示宽度("一二三四五六七八九十甲乙丙丁"), 14.0);
        assert!(骨架.超宽字幕(上限).is_empty(), "正好 14.0 不该超宽：{:?}", 骨架.超宽字幕(上限));
        assert!(骨架.体检(上限).is_ok(), "正好 14.0 要放行：{:?}", 骨架.体检(上限));
    }

    #[test]
    fn 宽度14点5的字幕要挑出来() {
        let 骨架 = 造单段骨架(r#"["一句口播。"]"#, r#"["一二三四五六七八九十甲乙丙丁a"]"#);
        assert_eq!(显示宽度("一二三四五六七八九十甲乙丙丁a"), 14.5);
        assert_eq!(骨架.超宽字幕(上限).len(), 1, "14.5 该被挑出来：{:?}", 骨架.超宽字幕(上限));
        let 错 = 骨架.体检(上限).expect_err("14.5 要拦住");
        assert!(错.to_string().contains("超过"), "{错}");
    }

    #[test]
    fn role给成数字的报错是中文的且点名role() {
        // 类型不对也要点名是哪个字段：半英文的
        // 「expected a string」既看不懂也不知道该改哪儿。
        let 文本 = 骨架文本.replace(r#""role": "hook""#, r#""role": 3"#);
        assert_ne!(文本, 骨架文本, "替换没生效：夹具跟替换串对不上");
        let 错 = 骨架::from_json(&文本).expect_err("role 给成数字要炸");
        let 话 = 错.to_string();
        assert!(话.contains("role"), "{话}");
        assert!(!话.contains("expected a string"), "英文原文不该进界面：{话}");
    }

    #[test]
    fn visual_kind给成数字的报错是中文的且点名visual_kind() {
        let 文本 = 骨架文本.replace(r#""kind": "scene""#, r#""kind": 3"#);
        assert_ne!(文本, 骨架文本, "替换没生效：夹具跟替换串对不上");
        let 错 = 骨架::from_json(&文本).expect_err("kind 给成数字要炸");
        let 话 = 错.to_string();
        assert!(话.contains("visual.kind"), "{话}");
        assert!(!话.contains("expected a string"), "英文原文不该进界面：{话}");
    }

    #[test]
    fn 字段类型不对的报错是中文的() {
        // `segments` 给成数字：serde 自己不带字段路径，这一支点不出字段名，
        // 所以只断言中文前缀——不许断言它带字段名（那会假红）。
        let 错 = 骨架::from_json(r#"{"segments": 3}"#).expect_err("segments 给成数字要炸");
        assert!(错.to_string().contains("字段类型不对"), "{错}");
    }

    #[test]
    fn 没有id的段序号从1起() {
        // 界面上的「第 0 段没有 id」别扭——第 1 段。
        let mut 骨架 = 造单段骨架(r#"["一句口播。"]"#, r#"["一行字幕"]"#);
        骨架.segments[0].id = String::new();
        let 错 = 骨架.体检(上限).expect_err("空 id 要炸");
        assert!(错.to_string().contains("第 1 段没有 id"), "{错}");
    }
}
