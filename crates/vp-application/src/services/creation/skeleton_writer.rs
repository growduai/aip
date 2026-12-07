//! 骨架生成：母稿 → 讲法。
//!
//! **形状以 aiv 的声明为准，平台不自创**（设计的 §8.2.1）：
//! 段 id 不能重复，角色与画面种类是哪几个，aiv 在规则文件
//! `rules/skeleton-shape.json` 里声明（应用层读它，
//! 并与领域层那一份对拍——`services/skeleton_shape.rs` 的 `核骨架形状`）。
//!
//! **提示词里的清单不许再抄一份**：清单从领域层与 aiv 的声明**生成**。
//! 抄一份就有两份，改了 aiv 那边而这里没改，模型就照着旧清单
//! 产出 aiv 认不了的骨架——那一段在「按 role 裁剪」的口径下
//! 从三档里同时消失，而页面上看不出少了东西。
//!
//! **平台自己先体检一遍**再交出去——别用「aiv 会报错」当校验手段：
//! 报错发生在出片的中途，那时母稿已经写了、配音可能已经付过钱了。
//!
//! 提示词让模型出 **JSON**：JSON 好写也好校验，
//! 平台校验完再落成 aiv 要的那个骨架文件（**文件名由 aiv 的规则文件给**）。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use vp_domain::artifact::Modality;
use vp_domain::creation::episode::期路径;
use vp_domain::creation::skeleton::{骨架, 骨架错误, 视觉类别, 角色};
use vp_provider::adapter::{GenerationRequest, ModelAdapter, ProviderError};

use crate::services::skeleton_shape::骨架形状;

/// 骨架生成错误。
///
/// **照 `crates/vp-application/src/services/knowledge.rs` 的 `KnowledgeError`
/// 那个写法**：领域错误与供应方错误各自包起来，各自有话说。
#[derive(Debug, thiserror::Error)]
pub enum 骨架生成错误 {
    /// 骨架本身不合法。
    #[error("骨架不合法：{0}")]
    骨架不对(#[from] 骨架错误),

    /// 模型这一趟没成（网络、供应方、配额……）。
    #[error("模型这一趟没成：{0}")]
    模型没成(#[from] ProviderError),
}

/// 骨架生成器：调模型出骨架，平台校验完再落盘。
///
/// 模型标识是**固定的**（`skeleton-writer`），不从 `模型.models()` 里挑——
/// `ModelAdapter::models()` 可以是空的（测试里那个假模型就是空的）。
pub struct 骨架生成器 {
    模型: Arc<dyn ModelAdapter>,
}

impl 骨架生成器 {
    /// 拿一个模型适配器造骨架生成器。
    pub fn new(模型: Arc<dyn ModelAdapter>) -> Self {
        Self { 模型 }
    }

    /// 生成一份骨架：调模型 → 解析 → **路径由平台定** → 体检。
    ///
    /// **体检不过就报错，不写盘**——这一步在配音之前，配音的钱还没花。
    ///
    /// `形状` 是 **aiv 声明的那一份**（`services/skeleton_shape.rs` 读来的）：
    /// 提示词里要 `ref` 的那些、能通用渲染的那些，都从它来。
    pub fn 生成(
        &self,
        母稿: &str,
        母稿相对路径: &str,
        期: &期路径,
        形状: &骨架形状,
    ) -> Result<骨架, 骨架生成错误> {
        let 请求 = GenerationRequest {
            provider_id: self.模型.provider_id().to_string(),
            model_id: 模型标识.to_string(),
            system_prompt: Self::系统提示(母稿相对路径, 形状),
            user_prompt: 母稿.to_string(),
            context: Vec::new(),
            modality: Modality::Text,
            parameters: Default::default(),
        };
        // 先校验再调模型：母稿是空的时候请求不合法，
        // 在调模型之前就红（省一次调用）。
        请求.validate()?;
        let 响应 = self.模型.generate(&请求)?;
        let mut 骨架 = 骨架::from_json(剥围栏(&响应.content))?;
        // **路径由平台定，不听模型的**：模型给的值一律作废
        // （模型不知道母稿相对路径、也不知道期目录，瞎猜出来的路径比没有更糟）。
        骨架.定路径(母稿相对路径, 期);
        // 标题也是平台说了算：母稿的 H1，没有就用期路径的文档名。
        骨架.title = 母稿标题(母稿).unwrap_or_else(|| 期.文档.clone());
        self.体检(&骨架, 形状)?;
        Ok(骨架)
    }

    /// 体检：直接调领域层那份 `骨架::体检()`。
    ///
    /// **不许在应用层再实现一遍**：那几条判据是**形状**的属性，
    /// 两份判据以后一定会漂。
    ///
    /// `形状` 是 **aiv 声明的那一份**：字幕单行能有多宽由它说了算——
    /// 平台自己写死一个数，就是第二份上限，两份各改各的，
    /// 平台就会放过去排不下的字幕（**配音的钱那时已经花了**）。
    pub fn 体检(&self, 骨架: &骨架, 形状: &骨架形状) -> Result<(), 骨架生成错误> {
        骨架.体检(形状.字幕宽度上限)?;
        Ok(())
    }

    /// 写 `<文档目录>/<骨架名>`。
    ///
    /// **骨架住在文档目录（不是档位目录）**——三档共用一份
    /// （aiv 的 `pyv/skeleton.py` 模块说明就是这么写的）。
    ///
    /// **文件名是传进来的，不在这里写死**：那个名字是 aiv 的契约
    /// （aiv 仓的 `rules/episode-shape.json`），平台自己写死一份就是
    /// 第二份契约——aiv 改了名字，平台这边还在按旧的写，
    /// aiv 读不到骨架，而用户只看到「成片失败」。
    pub fn 写盘(
        &self,
        骨架: &骨架,
        文档目录: &Path,
        骨架名: &str,
    ) -> Result<PathBuf, 骨架生成错误> {
        // 先把目录建出来——否则第一次跑就因为「目录不存在」而红，
        // 那不是骨架的问题。
        std::fs::create_dir_all(文档目录).map_err(|错| {
            骨架错误::写不出(format!("目录 {} 建不出来：{错}", 文档目录.display()))
        })?;
        let 路径 = 文档目录.join(骨架名);
        let 内容 = 骨架.to_yaml()?;
        std::fs::write(&路径, 内容).map_err(|错| {
            骨架错误::写不出(format!("{} 写不出去：{错}", 路径.display()))
        })?;
        Ok(路径)
    }

    /// 系统提示：把「怎么写骨架」讲清楚。
    ///
    /// **合法取值要列全**——模型不知道 `role` 只有五种，
    /// 拼错了那一段在三档里会同时消失，而页面上看不出少了东西。
    ///
    /// **清单从单一出处生成，不许在这里另抄一份**：
    /// - 角色与画面种类：领域层那两份（`角色::全部` / `视觉类别::全部`）；
    /// - 要 `ref` 的、能通用渲染的、字幕单行能有多宽：aiv 的声明（`形状`）；
    /// - 母稿的相对路径：调用方给的那一个——**模型不知道母稿叫什么**，
    ///   不给它就自己编一个，编错了 aiv 那边找不到母稿。
    pub fn 系统提示(母稿相对路径: &str, 形状: &骨架形状) -> String {
        let 角色清单 = 角色::全部
            .iter()
            .map(|一档| format!("{}（{}）", 一档.as_str(), 一档.说明()))
            .collect::<Vec<String>>()
            .join("、");

        // **只列能通用渲染的种类**：没有通用渲染器的那种，渲染器模块名
        // 得由写骨架的人给一个**真实存在**的——平台的模型给不出来，
        // 它给的模块名 aiv 那边根本不存在，片子到渲染那一步才炸，
        // 而配音的钱那时已经花了。
        let 画面种类: Vec<视觉类别> = 视觉类别::全部
            .iter()
            .copied()
            .filter(|一种| 形状.通用渲染器.contains_key(一种.as_str()))
            .collect();
        let 画面清单 = 画面种类
            .iter()
            .map(|一种| format!("{}（{}）", 一种.as_str(), 一种.说明()))
            .collect::<Vec<String>>()
            .join("、");

        // **要 ref 的那些**是 aiv 说的（规则文件的 `ref_kinds`）。
        let 引用清单 = 形状.引用种类.join(" / ");

        // **字幕单行能有多宽**也是 aiv 说的（规则文件的 `subtitle_max_width`）——
        // 平台自己写死一个数，就是第二份上限：aiv 改了而平台没改，
        // 模型就照着旧上限写，字幕排不下，要到渲染那一步才炸，
        // **那时配音的钱已经花了**。
        let 字幕上限 = 整数文本(形状.字幕宽度上限);

        // **要 params 的那些**：能通用渲染、又不是从母稿里取块的那种
        // （aiv 的通用渲染器要一份自己的内容，比如卡片的标题）。
        let 参数清单 = 画面种类
            .iter()
            .map(|一种| 一种.as_str())
            .filter(|一种| !形状.引用种类.iter().any(|一种2| 一种2 == 一种))
            .collect::<Vec<&str>>()
            .join(" / ");

        // 例子用**清单里的第一个**：例子里的取值得是合法的。
        let 示例角色 = 角色::全部.first().map(|一档| 一档.as_str()).unwrap_or("");
        let 示例画面 = match 画面种类.first() {
            None => "{}".to_string(),
            Some(一种) if 形状.引用种类.iter().any(|一种2| 一种2 == 一种.as_str()) => format!(
                "{{\"kind\":\"{}\",\"ref\":{{\"doc\":\"{}\",\"nth\":1}}}}",
                一种.as_str(),
                母稿相对路径
            ),
            Some(种类) => format!(
                "{{\"kind\":\"{}\",\"params\":{{\"title\":\"这一段的小标题\"}}}}",
                种类.as_str()
            ),
        };

        format!(
            "\
你是这个数字创作人的编剧。把一篇母稿拆成若干段，一段讲一件事。

只输出一份 JSON，不要 markdown 代码围栏，不要任何解释。形状：

{{\"segments\":[{{\"id\":\"s01\",\"role\":\"{示例角色}\",\"narration\":[\"一句口播。\"],\
\"subtitles\":[\"一行字幕\"],\"visual\":{示例画面}}}]}}

规矩：
- id：每段一个，不重复，不为空（s01、s02……）。
- role：只能是 {角色清单} 之一。
- narration：这段的口播，一句一句。
- subtitles：这段的字幕，一行一行，**句数必须与 narration 一样**。
- visual：每段都要有，且只能有一种画面。
  - kind：只能是 {画面清单} 之一。
  - kind={引用清单} 时必须给 ref：指到母稿里的块，\
{{\"doc\":\"{母稿相对路径}\",\"nth\":块序号}}——块序号从 1 起，\
同一种块各自独立编号（别把几种块数在一起）。
  - kind={参数清单} 时必须给 params：{{\"title\":\"这一段的小标题\"}}\
（可选 subtitle 与 items）。
  - 其余的 kind 不用给 renderer：引擎自己套通用渲染器。
- 每一行字幕不超过 {字幕上限} 个全角字（超了渲染时会挤爆）。

不要给 source 与 episode 这两个字段：路径由平台自己算。",
            字幕上限 = 字幕上限,
        )
    }

    /// 拼好的一整段提示：系统提示 + 母稿正文。
    ///
    /// 给只吃一栏提示的调用方用；`生成()` 走的是
    /// `GenerationRequest` 的 `system_prompt` / `user_prompt` 两栏。
    pub fn 提示词(母稿: &str, 母稿相对路径: &str, 形状: &骨架形状) -> String {
        format!(
            "{}\n\n{}",
            Self::系统提示(母稿相对路径, 形状),
            母稿
        )
    }
}

/// 骨架生成用的模型标识。
///
/// **固定值**，不从 `模型.models()` 里挑——那个列表可以是空的。
const 模型标识: &str = "skeleton-writer";

/// 剥掉模型可能加的 markdown 代码围栏。
///
/// 模型爱给 JSON 套一层 ```` ```json ````——不剥就 `from_json` 读不了。
///
/// **整个 crate 可见**：写母稿通道也要剥同一层围栏，
/// 抄一份的话，两处的围栏口径迟早漂。
pub(crate) fn 剥围栏(文本: &str) -> &str {
    let 去头 = 文本.trim_start();
    if !去头.starts_with("```") {
        return 文本.trim();
    }
    let 余 = match 去头.find('\n') {
        Some(位) => &去头[位 + 1..],
        None => return 文本.trim(),
    };
    let 余 = 余.trim_end();
    match 余.rfind("```") {
        Some(位) => 余[..位].trim(),
        None => 余,
    }
}

/// 取母稿的 H1 标题。
///
/// 母稿是 markdown，H1 就是标题；没有 H1 就交给调用方兜底。
fn 母稿标题(母稿: &str) -> Option<String> {
    for 行 in 母稿.lines() {
        let 行 = 行.trim();
        if let Some(余) = 行.strip_prefix("# ") {
            let 标题 = 余.trim();
            if !标题.is_empty() {
                return Some(标题.to_string());
            }
        }
    }
    None
}

/// 把一个上限写成**提示词里能读的那个数**。
///
/// **整数就写整数**：`14.0` 写成「14.0」会让人以为能写 14.0 个字——
/// 提示词是给模型看的，数得是个人话。
/// 非整数（小数上限）是允许的，照原样写。
fn 整数文本(数: f64) -> String {
    if 数.fract() == 0.0 && 数.is_finite() {
        format!("{}", 数 as i64)
    } else {
        format!("{数}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::creation::test_support::{假模型, 调不通的模型, 骨架json, 宽骨架json};
    use crate::services::skeleton_shape::测试件::形状值;

    #[test]
    fn 模型给的骨架缺字段要报错不补() {
        // 模型漏字段是常态（真实模型经常不吐 `role`）。
        // 平台**不补**：报错，而且要说清缺的是哪个字段。
        // 注意 `source` / `episode` 缺了**不算错**——那两个字段平台自己填。
        let 模型 = Arc::new(假模型(r#"{"segments":[{"id":"s01"}]}"#.into()));
        let 生成 = 骨架生成器::new(模型);
        let 期 = 期路径::从母稿("docs/分类/一篇文章.md").unwrap();
        let 错 = 生成
            .生成("母稿正文", "docs/分类/一篇文章.md", &期, &形状值())
            .expect_err("缺字段不行");
        let 文案 = 错.to_string();
        assert!(文案.contains("role"), "要点名缺的是哪个字段：{文案}");
        assert!(!文案.contains("missing field"), "serde 的英文原文要翻成中文：{文案}");
    }

    #[test]
    fn 模型给的骨架一个段都没有要报错() {
        // 这是**另一条路**：JSON 读得进来，但骨架不合法。
        // 报错里要出现「段」——空的段落列表等于白跑一趟模型。
        let 模型 = Arc::new(假模型(r#"{"segments":[]}"#.into()));
        let 生成 = 骨架生成器::new(模型);
        let 期 = 期路径::从母稿("docs/分类/一篇文章.md").unwrap();
        let 错 = 生成
            .生成("母稿正文", "docs/分类/一篇文章.md", &期, &形状值())
            .expect_err("空的骨架不行");
        assert!(错.to_string().contains("段"), "{err}", err = 错);
    }

    #[test]
    fn 骨架的路径由平台定不由模型定() {
        // 夹具里的 `source` / `episode` 是模型乱填的，
        // 平台解析后要**无条件改对**——模型给错值也一样改。
        let 模型 = Arc::new(假模型(骨架json()));
        let 生成 = 骨架生成器::new(模型);
        let 期 = 期路径::从母稿("docs/分类/一篇文章.md").unwrap();
        let 骨架 = 生成
            .生成("母稿正文", "docs/分类/一篇文章.md", &期, &形状值())
            .expect("生成");
        assert_eq!(骨架.source, "docs/分类/一篇文章.md", "路径是平台算的，不是模型给的");
        assert_eq!(
            骨架.episode, "数字创作人/分类/一篇文章",
            "路径是平台算的，不是模型给的"
        );
        assert_eq!(骨架.title, "一篇文章");
    }

    #[test]
    fn 标题取母稿的一级标题取不到就用期路径的文档名() {
        // 标题也是平台说了算——模型给什么不算数。
        let 模型 = Arc::new(假模型(骨架json()));
        let 生成 = 骨架生成器::new(模型);
        let 期 = 期路径::从母稿("docs/分类/一篇文章.md").unwrap();
        let 骨架 = 生成
            .生成("# 母稿里的标题\n\n正文", "docs/分类/一篇文章.md", &期, &形状值())
            .expect("生成");
        assert_eq!(骨架.title, "母稿里的标题", "H1 优先");
    }

    #[test]
    fn 体检挑得出超宽字幕() {
        // 宽骨架里那行字幕是 15 个全角字，按 `显示宽度` 的口径宽 15.0 > 14。
        let 形状 = 形状值();
        let 骨架 = 骨架::from_json(&宽骨架json()).expect("解析");
        let 超宽 = 骨架.超宽字幕(形状.字幕宽度上限);
        assert_eq!(超宽.len(), 1, "只有那一行超宽：{超宽:?}");
        assert_eq!(
            超宽[0].1, 15.0,
            "15 个全角字 = 宽 15.0（全角算 1、半角算 0.5）：{超宽:?}"
        );
        let 生成 = 骨架生成器::new(Arc::new(假模型(String::new())));
        let 错 = 生成.体检(&骨架, &形状).expect_err("超宽要报出来");
        assert!(错.to_string().contains("超过"), "{err}", err = 错);
    }

    #[test]
    fn 上限跟着aiv声明的走() {
        // **平台不自己写死那个数**：aiv 声明 20，平台就按 20 拦。
        // 写死一份的话，aiv 改了而平台没改，平台就会放过去排不下的字幕——
        // 要到渲染那一步才炸，**那时配音的钱已经花了**。
        let mut 形状 = 形状值();
        形状.字幕宽度上限 = 20.0;
        let 骨架 = 骨架::from_json(&宽骨架json()).expect("解析");
        // 那行字幕宽 15.0：按 14 要拦，按 20 就放行。
        assert!(
            骨架.超宽字幕(14.0).len() == 1,
            "按 14 该挑出那一行"
        );
        assert!(
            骨架.超宽字幕(形状.字幕宽度上限).is_empty(),
            "按 20 就放行：{:?}",
            骨架.超宽字幕(形状.字幕宽度上限)
        );
    }

    #[test]
    fn 提示词里的上限是aiv声明的那个() {
        // 提示词告诉模型的那个数，必须是 aiv 声明的那一个——
        // 写死一份，模型就照着旧上限写。
        let mut 形状 = 形状值();
        形状.字幕宽度上限 = 20.0;
        let 提示 = 骨架生成器::系统提示("docs/分类/一篇文章.md", &形状);
        assert!(
            提示.contains("不超过 20 个全角字"),
            "提示词里的上限要跟着 aiv 走：{提示}"
        );
        assert!(
            !提示.contains("不超过 14 个全角字"),
            "不该还留着旧上限：{提示}"
        );
    }

    #[test]
    fn 模型给的段没有visual也要炸() {
        // aiv 的 derive 抛「段 {sid} 没有 visual」——
        // 平台要在**配音之前**拦住，不能等到出片中途才发现。
        // 判据在**领域层**（`骨架::体检`），这里钉的是**接上了**：
        // 平台体检真的调了领域层那份。
        let 文本 = 骨架json().replace(
            r#""visual": {"kind": "scene", "renderer": "pyv.generic.gen_scene", "params": {}}"#,
            r#""visual": null"#,
        );
        let 模型 = Arc::new(假模型(文本));
        let 生成 = 骨架生成器::new(模型);
        let 期 = 期路径::从母稿("docs/分类/一篇文章.md").unwrap();
        let 错 = 生成
            .生成("母稿正文", "docs/分类/一篇文章.md", &期, &形状值())
            .expect_err("没有 visual 的段不行");
        assert!(错.to_string().contains("visual"), "{err}", err = 错);
    }

    #[test]
    fn 模型调不通要说清是模型没成() {
        // 「模型这一趟没成」与「骨架不合法」是两回事，处置也不同：
        // 前者是供应方/网络的事，后者是模型给的东西不对。
        // 报错不许把两者混成一句——混了用户就不知道该重试还是该改母稿。
        let 生成 = 骨架生成器::new(Arc::new(调不通的模型));
        let 期 = 期路径::从母稿("docs/分类/一篇文章.md").unwrap();
        let 错 = 生成
            .生成("母稿正文", "docs/分类/一篇文章.md", &期, &形状值())
            .expect_err("模型没成要报错");
        let 文案 = 错.to_string();
        assert!(文案.contains("模型"), "要点明是模型这一趟没成：{文案}");
        assert!(!文案.contains("骨架不合法"), "别把模型没成说成骨架不合法：{文案}");
    }

    #[test]
    fn 母稿是空的在调模型之前就红() {
        // `GenerationRequest::validate()` 查的就是「用户输入不能为空」。
        // 空母稿调一次模型是白花钱——请求先红。
        let 生成 = 骨架生成器::new(Arc::new(调不通的模型));
        let 期 = 期路径::从母稿("docs/分类/一篇文章.md").unwrap();
        let 错 = 生成.生成("  ", "docs/分类/一篇文章.md", &期, &形状值()).expect_err("空母稿不行");
        let 文案 = 错.to_string();
        assert!(文案.contains("模型"), "{文案}");
        assert!(
            文案.contains("用户输入"),
            "要说的是请求不合法，不是模型调不通：{文案}"
        );
    }

    #[test]
    fn 模型套了代码围栏也能读() {
        // 模型爱给 JSON 套一层 ```json——不剥就读不了。
        let 内容 = format!("```json\n{}\n```", 骨架json());
        let 模型 = Arc::new(假模型(内容));
        let 生成 = 骨架生成器::new(模型);
        let 期 = 期路径::从母稿("docs/分类/一篇文章.md").unwrap();
        let 骨架 = 生成
            .生成("母稿正文", "docs/分类/一篇文章.md", &期, &形状值())
            .expect("生成");
        assert_eq!(骨架.segments.len(), 1);
    }

    #[test]
    fn 写盘落在文档目录下并用给定的名字() {
        // 骨架住在**文档目录**（不是档位目录）——三档共用一份。
        let 骨架 = 骨架::from_json(&骨架json()).expect("解析");
        let 生成 = 骨架生成器::new(Arc::new(假模型(String::new())));
        let 目录 = std::env::temp_dir().join("vp-骨架写盘-测试");
        let _ = std::fs::remove_dir_all(&目录);
        // **文件名是给定的**：平台不自己写死那个名字（aiv 的规则文件说了算）。
        let 路径 = 生成.写盘(&骨架, &目录, "骨架.yaml").expect("写盘");
        assert_eq!(路径, 目录.join("骨架.yaml"));
        assert!(路径.exists(), "文件要真在盘上");
        let 读回 = 骨架::from_yaml(&std::fs::read_to_string(&路径).expect("读回")).expect("读得回");
        assert_eq!(读回, 骨架, "写出去的 YAML 要读得回来");
        let _ = std::fs::remove_dir_all(&目录);
    }
}
