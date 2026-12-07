//! 语义判别器：调模型判「抽取出来的正文忠实于来源正文吗」。
//!
//! 依据 `docs/kernel.md` §2.7.4 的 L2 层与硬约束 3：
//! **只发当前条目与它的来源正文**，不发整个知识库、不发别的条目、
//! 不发历史对话与记忆。
//!
//! **模型给的只是「模型认为」**：它不能单独把条目判成生效
//! （`docs/kernel.md` §2.7.4 硬约束 1）。这一层只负责把模型的话读成结论，
//! 判据与处置都在 `vp_domain::knowledge::verify` 那里。
//!
//! 提示词让模型出 **JSON**：JSON 好读也好校验，
//! 读不出来时能说清是「模型没成」还是「结论不对」——两者的处置不同。

use std::sync::Arc;

use vp_domain::artifact::Modality;
use vp_domain::knowledge::{
    判别器情况, 语义判别请求, 语义判别器, 语义判别错误, SemanticOutcome, SemanticVerdict,
};
use vp_provider::adapter::{GenerationRequest, ModelAdapter};
use vp_provider::供应方性质;

use crate::services::creation::skeleton_writer::剥围栏;

/// 语义判别器：调模型判一次。
///
/// **模型标识是固定的**：判别用的是哪台模型由供应方自己知道
/// （`GenerationRequest` 里的 `model_id` 只是给适配器看的，
/// OpenAI 形状的适配器用的是自己配好的那个模型）。
pub struct 模型语义判别器 {
    模型: Arc<dyn ModelAdapter>,
}

impl 模型语义判别器 {
    /// 拿一个模型适配器造判别器。
    pub fn new(模型: Arc<dyn ModelAdapter>) -> Self {
        Self { 模型 }
    }
}

impl 语义判别器 for 模型语义判别器 {
    /// 这个判别器背后是什么模型。
    ///
    /// **调用方靠它决定要不要发出去**：远程模型要把资料发出去，
    /// 得先问过用户；占位模型判出来的结论不算数。
    fn 情况(&self) -> 判别器情况 {
        match 供应方性质(self.模型.provider_id()) {
            供应方性质::本地 => 判别器情况::本地,
            供应方性质::远程 => 判别器情况::远程,
            供应方性质::占位 => 判别器情况::占位,
        }
    }

    /// 判一次。
    fn 判别(&self, 请求: &语义判别请求) -> Result<SemanticOutcome, 语义判别错误> {
        let 提示 = GenerationRequest {
            provider_id: self.模型.provider_id().to_string(),
            model_id: 模型标识.to_string(),
            system_prompt: 系统提示().to_string(),
            user_prompt: 拼输入(请求),
            context: Vec::new(),
            modality: Modality::Text,
            parameters: Default::default(),
        };
        // 先校验再调模型：请求不合法就别花这一次调用。
        提示
            .validate()
            .map_err(|错| 语义判别错误::模型没成(错.to_string()))?;
        let 响应 = self
            .模型
            .generate(&提示)
            .map_err(|错| 语义判别错误::模型没成(错.to_string()))?;
        解析结论(&响应.content)
    }
}

/// 语义判别用的模型标识。
///
/// **固定值**：模型清单里挑一个模型出来是另一回事——
/// 判别要的是「一次校对」，不是「某个擅长写作的模型」。
const 模型标识: &str = "semantic-judge";

/// 系统提示：把「怎么校对」讲清楚。
///
/// **两种说法都认**（`consistent` 与「一致」）：模型爱怎么答就怎么答，
/// 但**答错了要认得出来**——认不出来的结论宁可报错，
/// 也不能自己猜一个（`AGENTS.md` §9.1）。
pub fn 系统提示() -> &'static str {
    "\
你是知识库的资料校对员。给你两段文字：
「来源正文」是资料原来的样子；「条目正文」是从它抽出来、清洗之后要入库的样子。

判断条目正文是否忠实于来源正文：
- 忠实：没有多出原文没有的说法，也没有丢掉原文的关键意思。
- 不忠实：出现了原文没有的断言，或者把原文的意思说歪了。
- 不确定：两段对不上，看不出是抽错了还是原文本来就含糊。

只输出一份 JSON，不要 markdown 代码围栏，不要任何解释。形状：

{\"verdict\":\"consistent\",\"confidence\":0.0,\"reason\":\"一句话说清依据\"}

verdict 只能是 consistent（忠实）、inconsistent（不忠实）、uncertain（不确定）之一。
confidence 是 0 到 1 之间的数。reason 用一句话说清依据。"
}

/// 拼好的一整段提示：系统提示 + 两段正文。
///
/// 给只吃一栏提示的调用方用；`判别()` 走的是
/// `GenerationRequest` 的 `system_prompt` / `user_prompt` 两栏。
pub fn 提示词(请求: &语义判别请求) -> String {
    format!("{}\n\n{}", 系统提示(), 拼输入(请求))
}

/// 把两段正文拼成用户输入。
///
/// **两段都要标清楚**：模型分不清哪段是哪段的时候，
/// 判出来的「不忠实」可能是它自己看错了。
fn 拼输入(请求: &语义判别请求) -> String {
    format!(
        "【来源正文】\n{}\n\n【条目正文】\n{}",
        请求.来源正文, 请求.条目正文
    )
}

/// 模型给的结论。
#[derive(Debug, serde::Deserialize)]
struct 模型结论 {
    /// 模型判的结论。
    verdict: String,
    /// 模型给的置信度。
    #[serde(default)]
    confidence: Option<f64>,
    /// 模型给的理由。
    #[serde(default)]
    reason: Option<String>,
}

/// 把模型的回答读成结论。
///
/// **读不出来就报错，不猜**：猜出来的结论会变成核验依据，
/// 而它根本不是模型说的（`AGENTS.md` §9.1）。
pub fn 解析结论(文本: &str) -> Result<SemanticOutcome, 语义判别错误> {
    let 文本 = 剥围栏(文本);
    let json = 截出json(文本).ok_or_else(|| {
        语义判别错误::结论不对(format!("回答里没有 JSON：{}", 截短(文本)))
    })?;
    let 结论: 模型结论 = serde_json::from_str(&json)
        .map_err(|错| 语义判别错误::结论不对(format!("JSON 读不出来：{错}")))?;

    let verdict = match 结论.verdict.trim().to_lowercase().as_str() {
        "consistent" | "一致" => SemanticVerdict::Consistent,
        "inconsistent" | "不一致" => SemanticVerdict::Inconsistent,
        "uncertain" | "不确定" => SemanticVerdict::Uncertain,
        other => {
            return Err(语义判别错误::结论不对(format!(
                "认不出来的结论「{other}」"
            )))
        }
    };

    Ok(SemanticOutcome {
        verdict,
        // 置信度落在 0 到 1 之间：模型给负数或 2 都不该照抄。
        confidence: 结论.confidence.map(|值| 值.clamp(0.0, 1.0)),
        reason: 结论.reason,
    })
}

/// 从一段文字里截出 JSON 对象。
///
/// **模型爱在 JSON 前后加话**（「好的，这是结论：{...}」），
/// 所以取第一个 `{` 到最后一个 `}` 之间的那一段。
fn 截出json(文本: &str) -> Option<String> {
    let 起 = 文本.find('{')?;
    let 止 = 文本.rfind('}')?;
    if 止 < 起 {
        return None;
    }
    Some(文本[起..=止].to_string())
}

/// 把长文本截短：报错信息里要看得见，又不能整篇贴出来。
fn 截短(文本: &str) -> String {
    let 干净 = 文本.trim();
    if 干净.chars().count() <= 120 {
        return 干净.to_string();
    }
    let 头: String = 干净.chars().take(120).collect();
    format!("{头}……")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 读得出模型的结论() {
        let 结论 = 解析结论(r#"{"verdict":"consistent","confidence":0.9,"reason":"两段一致"}"#)
            .expect("应当读得出");
        assert_eq!(结论.verdict, SemanticVerdict::Consistent);
        assert_eq!(结论.confidence, Some(0.9));
        assert_eq!(结论.reason.as_deref(), Some("两段一致"));
    }

    #[test]
    fn 模型套了代码围栏也能读() {
        let 文本 = "```json\n{\"verdict\":\"inconsistent\",\"confidence\":0.2}\n```";
        let 结论 = 解析结论(文本).expect("应当读得出");
        assert_eq!(结论.verdict, SemanticVerdict::Inconsistent);
    }

    #[test]
    fn 模型在json前后加了话也读得出() {
        let 文本 = "好的，这是结论：{\"verdict\":\"uncertain\"} 以上。";
        let 结论 = 解析结论(文本).expect("应当读得出");
        assert_eq!(结论.verdict, SemanticVerdict::Uncertain);
    }

    #[test]
    fn 认不出来的结论要报错不猜() {
        let 错 = 解析结论(r#"{"verdict":"maybe"}"#).expect_err("认不出来要报错");
        assert!(错.to_string().contains("认不出来"), "{错}");
    }

    #[test]
    fn 没有json要报错() {
        let 错 = 解析结论("我看过了，没问题。").expect_err("没有 JSON 要报错");
        assert!(错.to_string().contains("没有 JSON"), "{错}");
    }

    #[test]
    fn 置信度落在零到一之间() {
        let 结论 = 解析结论(r#"{"verdict":"consistent","confidence":3.5}"#).expect("应当读得出");
        assert_eq!(结论.confidence, Some(1.0), "模型给 3.5 要压到 1");
    }

    #[test]
    fn 两段正文都要标清楚() {
        let 提示 = 提示词(&语义判别请求 {
            条目正文: "条目这边".to_string(),
            来源正文: "来源那边".to_string(),
        });
        assert!(提示.contains("【来源正文】"), "{提示}");
        assert!(提示.contains("【条目正文】"), "{提示}");
        assert!(提示.contains("来源那边"), "{提示}");
        assert!(提示.contains("条目这边"), "{提示}");
    }
}
