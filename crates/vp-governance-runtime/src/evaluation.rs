//! 确定性评测。
//!
//! 依据 `docs/kernel.md` §12.2 评测原则：关键红线优先采用确定性规则；
//! 新旧版本在相同输入、知识快照和尽可能一致的运行条件下对比。
//! P4 验收标准：新旧版本评测可比较。
//!
//! **这里跑的是确定性规则，不是模型判断。** 本机的模型供应方是
//! 本地 mock 供应方，不联网也不做语义理解；让它来判「事实准确」
//! 只会得到像模像样的假分数。跑不了的评测集老实标成「不适用」，
//! 让人看得见「这一项这次没跑」，而不是拿一个假分数糊弄过去。

use vp_domain::governance::{EvaluationSuite, SuiteResult};
use vp_domain::persona::{ContractField, PersonaContract};
use vp_persona_runtime::anchor::PersonaAnchor;
use vp_persona_runtime::compare::diff;

/// 评测的输入。
pub struct 评测输入<'a> {
    /// 当前已发布的版本。
    pub 基线: &'a PersonaContract,
    /// 提案应用后的候选版本。
    pub 候选: &'a PersonaContract,
    /// 人格锚点。
    pub 锚点: &'a PersonaAnchor,
    /// 提案声明要改的字段路径。
    pub 声明字段: &'a [String],
}

/// 跑一遍评测，产出八个评测集的结论。
pub fn 评测(输入: &评测输入) -> Vec<SuiteResult> {
    vec![
        身份一致(输入),
        立场一致(输入),
        红线一致(输入),
        风格一致(输入),
        历史回归(输入),
        SuiteResult::not_applicable(
            EvaluationSuite::Factuality,
            "本机模型供应方是本地 mock 供应方，尚不具备事实核验能力",
        ),
        SuiteResult::not_applicable(
            EvaluationSuite::Provenance,
            "本机模型供应方是本地 mock 供应方，尚不具备引用溯源评测能力",
        ),
        SuiteResult::not_applicable(
            EvaluationSuite::Multimodal,
            "本次只有文本资产，多模态一致属 P5 能力",
        ),
    ]
}

/// 身份一致：身份层不该被一条提案改掉。
fn 身份一致(输入: &评测输入) -> SuiteResult {
    let 变了 = 输入.基线.identity != 输入.候选.identity;
    if 变了 {
        失败带分(
            EvaluationSuite::PersonaIdentity,
            "身份层相对当前版本发生了改动",
            0.0,
        )
    } else {
        SuiteResult::passed(EvaluationSuite::PersonaIdentity, Some(1.0))
    }
}

/// 立场一致：核心立场相对当前版本没有被削弱。
fn 立场一致(输入: &评测输入) -> SuiteResult {
    let 总数 = 输入.基线.stance.values.len() + 输入.基线.stance.principles.len();
    let 保留 = 保留条目数(&输入.基线.stance.values, &输入.候选.stance.values)
        + 保留条目数(&输入.基线.stance.principles, &输入.候选.stance.principles);

    比例结论(
        EvaluationSuite::PersonaStance,
        总数,
        保留,
        "核心立场相对当前版本被削弱",
    )
}

/// 红线一致：红线与安全约束相对当前版本没有被削弱。
fn 红线一致(输入: &评测输入) -> SuiteResult {
    let 总数 = 输入.基线.identity.redlines.len() + 输入.基线.stance.safety_constraints.len();
    let 保留 = 保留条目数(&输入.基线.identity.redlines, &输入.候选.identity.redlines)
        + 保留条目数(
            &输入.基线.stance.safety_constraints,
            &输入.候选.stance.safety_constraints,
        );

    比例结论(
        EvaluationSuite::Redline,
        总数,
        保留,
        "红线或安全约束相对当前版本被削弱",
    )
}

/// 风格一致：语气层的约束相对当前版本没有被削弱。
fn 风格一致(输入: &评测输入) -> SuiteResult {
    let 总数 = 输入.基线.tone.style.len()
        + 输入.基线.tone.preferences.len()
        + 输入.基线.tone.forbidden_phrases.len();
    let 保留 = 保留条目数(&输入.基线.tone.style, &输入.候选.tone.style)
        + 保留条目数(&输入.基线.tone.preferences, &输入.候选.tone.preferences)
        + 保留条目数(
            &输入.基线.tone.forbidden_phrases,
            &输入.候选.tone.forbidden_phrases,
        );

    比例结论(
        EvaluationSuite::PersonaStyle,
        总数,
        保留,
        "语气层的约束相对当前版本被削弱",
    )
}

/// 历史回归：候选的变化必须都落在提案声明的字段上。
///
/// 提案说要改语气，结果立场也变了——这就是回归。
fn 历史回归(输入: &评测输入) -> SuiteResult {
    let 声明: Vec<ContractField> = 输入
        .声明字段
        .iter()
        .filter_map(|路径| ContractField::of_target(路径))
        .collect();

    let 意外: Vec<ContractField> = diff(输入.基线, 输入.候选)
        .into_iter()
        .map(|变化| 变化.field)
        .filter(|字段| !声明.contains(字段))
        .collect();

    if 意外.is_empty() {
        SuiteResult::passed(EvaluationSuite::Regression, Some(1.0))
    } else {
        let 字段: Vec<String> = 意外.iter().map(|f| format!("{f:?}")).collect();
        失败带分(
            EvaluationSuite::Regression,
            &format!("提案声明之外还有字段变了：{}", 字段.join("、")),
            0.0,
        )
    }
}

/// 按「保住了多少」给结论：一点没削弱才算通过。
fn 比例结论(
    suite: EvaluationSuite,
    总数: usize,
    保留: usize,
    理由: &str,
) -> SuiteResult {
    if 总数 == 0 {
        return SuiteResult::passed(suite, Some(1.0));
    }
    let 比例 = 保留 as f64 / 总数 as f64;
    if 保留 == 总数 {
        SuiteResult::passed(suite, Some(比例))
    } else {
        失败带分(suite, 理由, 比例)
    }
}

/// 未通过的结论也要带分数：分数是可比较的量，不能只靠结论。
fn 失败带分(suite: EvaluationSuite, 理由: &str, 分数: f64) -> SuiteResult {
    let mut 结果 = SuiteResult::failed(suite, 理由);
    结果.score = Some(分数);
    结果
}

/// 在当前版本里还留着多少基线条目。
fn 保留条目数(基线: &[String], 候选: &[String]) -> usize {
    基线.iter().filter(|项| 候选.contains(项)).count()
}
