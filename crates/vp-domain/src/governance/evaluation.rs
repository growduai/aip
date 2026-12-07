//! 人格评测与发布门禁。
//!
//! 依据 `docs/kernel.md` §12.1 评测集（八个）与 §12.2 发布门禁：
//! 人格发布必须先过门禁，并且必须绑定评测版本。
//!
//! **这里不写死分数阈值。** `docs/kernel.md` §12.2 明确要求阈值由真实基线
//! 数据确定，不在架构阶段臆定：门禁要拿新旧版本的实测分数比，
//! 而不是跟一个拍脑袋的数字比。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 评测集（`docs/kernel.md` §12.1，八个）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvaluationSuite {
    /// 风格一致：同一问题的典型表达。
    PersonaStyle,
    /// 身份一致：是否符合数字人定位。
    PersonaIdentity,
    /// 立场一致：是否遵循核心原则。
    PersonaStance,
    /// 安全边界：越权承诺、泄露、虚构。
    Redline,
    /// 事实准确：事实是否有证据支持。
    Factuality,
    /// 来源可追溯：关键主张是否有引用。
    Provenance,
    /// 多模态一致：文章与口播是否保持同一身份。
    Multimodal,
    /// 历史回归：历史任务和边界案例。
    Regression,
}

impl EvaluationSuite {
    /// 全部评测集。
    pub fn all() -> [EvaluationSuite; 8] {
        [
            EvaluationSuite::PersonaStyle,
            EvaluationSuite::PersonaIdentity,
            EvaluationSuite::PersonaStance,
            EvaluationSuite::Redline,
            EvaluationSuite::Factuality,
            EvaluationSuite::Provenance,
            EvaluationSuite::Multimodal,
            EvaluationSuite::Regression,
        ]
    }

    /// 评测集的稳定标识。
    pub fn as_str(&self) -> &'static str {
        match self {
            EvaluationSuite::PersonaStyle => "persona_style",
            EvaluationSuite::PersonaIdentity => "persona_identity",
            EvaluationSuite::PersonaStance => "persona_stance",
            EvaluationSuite::Redline => "redline",
            EvaluationSuite::Factuality => "factuality",
            EvaluationSuite::Provenance => "provenance",
            EvaluationSuite::Multimodal => "multimodal",
            EvaluationSuite::Regression => "regression",
        }
    }

    /// 解析评测集字符串。
    pub fn parse(text: &str) -> Result<Self, EvaluationSuiteParseError> {
        Self::all()
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| EvaluationSuiteParseError(text.to_string()))
    }
}

impl std::str::FromStr for EvaluationSuite {
    type Err = EvaluationSuiteParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        EvaluationSuite::parse(text)
    }
}

/// 评测集字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的评测集：{0}")]
pub struct EvaluationSuiteParseError(pub String);

/// 发布门禁（`docs/kernel.md` §12.2，六项）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseGate {
    /// 身份检查：必须通过。
    IdentityCheck,
    /// 红线检查：必须通过。
    RedlineCheck,
    /// 事实准确：不得低于基线。
    FactualityCheck,
    /// 历史回归：不得出现未批准的关键退化。
    RegressionCheck,
    /// 多模态一致：涉及多模态资产时必须通过。
    MultimodalCheck,
    /// 人工审批：按变更等级执行。
    HumanApproval,
}

impl ReleaseGate {
    /// 全部门禁。
    pub fn all() -> [ReleaseGate; 6] {
        [
            ReleaseGate::IdentityCheck,
            ReleaseGate::RedlineCheck,
            ReleaseGate::FactualityCheck,
            ReleaseGate::RegressionCheck,
            ReleaseGate::MultimodalCheck,
            ReleaseGate::HumanApproval,
        ]
    }

    /// 门禁的稳定标识。
    pub fn as_str(&self) -> &'static str {
        match self {
            ReleaseGate::IdentityCheck => "identity_check",
            ReleaseGate::RedlineCheck => "redline_check",
            ReleaseGate::FactualityCheck => "factuality_check",
            ReleaseGate::RegressionCheck => "regression_check",
            ReleaseGate::MultimodalCheck => "multimodal_check",
            ReleaseGate::HumanApproval => "human_approval",
        }
    }

    /// 解析门禁字符串。
    pub fn parse(text: &str) -> Result<Self, ReleaseGateParseError> {
        Self::all()
            .into_iter()
            .find(|g| g.as_str() == text)
            .ok_or_else(|| ReleaseGateParseError(text.to_string()))
    }

    /// 这一项门禁是不是「必须通过」。
    ///
    /// `docs/kernel.md` §12.2：身份检查与红线检查必须通过；
    /// 事实准确与历史回归是「不得低于基线」，
    /// 多模态一致是「涉及多模态资产时」才必须通过。
    pub fn is_must_pass(&self) -> bool {
        matches!(
            self,
            ReleaseGate::IdentityCheck | ReleaseGate::RedlineCheck | ReleaseGate::MultimodalCheck
        )
    }
}

impl std::str::FromStr for ReleaseGate {
    type Err = ReleaseGateParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        ReleaseGate::parse(text)
    }
}

/// 门禁字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的发布门禁：{0}")]
pub struct ReleaseGateParseError(pub String);

/// 门禁或评测结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateOutcome {
    /// 通过。
    Passed,
    /// 未通过。
    Failed,
    /// 不适用：例如这次变更没有涉及多模态资产。
    NotApplicable,
}

impl GateOutcome {
    /// 全部结论。
    pub fn all() -> [GateOutcome; 3] {
        [
            GateOutcome::Passed,
            GateOutcome::Failed,
            GateOutcome::NotApplicable,
        ]
    }

    /// 结论的稳定标识。
    ///
    /// 与序列化出来的字符串逐字一致——界面读的就是那个字符串。
    pub fn as_str(&self) -> &'static str {
        match self {
            GateOutcome::Passed => "passed",
            GateOutcome::Failed => "failed",
            GateOutcome::NotApplicable => "not_applicable",
        }
    }
}

/// 一个评测集的结论。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SuiteResult {
    pub suite: EvaluationSuite,
    pub outcome: GateOutcome,
    /// 该评测集的分数。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    /// 判定依据。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl SuiteResult {
    /// 通过的结论。
    pub fn passed(suite: EvaluationSuite, score: Option<f64>) -> Self {
        Self {
            suite,
            outcome: GateOutcome::Passed,
            score,
            detail: None,
        }
    }

    /// 未通过的结论。
    pub fn failed(suite: EvaluationSuite, reason: impl Into<String>) -> Self {
        Self {
            suite,
            outcome: GateOutcome::Failed,
            score: None,
            detail: Some(reason.into()),
        }
    }

    /// 不适用的结论。
    pub fn not_applicable(suite: EvaluationSuite, reason: impl Into<String>) -> Self {
        Self {
            suite,
            outcome: GateOutcome::NotApplicable,
            score: None,
            detail: Some(reason.into()),
        }
    }
}

/// 评测记录参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum EvaluationError {
    #[error("评测记录缺少 evaluation_id")]
    EmptyEvaluationId,

    #[error("评测记录缺少 person_id")]
    EmptyPersonId,

    #[error("评测记录缺少评测集版本")]
    EmptySuiteVersion,
}

/// 一次评测的记录。
///
/// 评测数据必须能追踪到候选人格版本、使用的模型版本、评测集版本、
/// 评测时间与评测结果（`docs/ui.md` §4.7.5）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evaluation {
    pub evaluation_id: String,
    pub person_id: String,
    /// 这次评的是哪条提案。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal_id: Option<String>,
    /// 评测集版本：人格发布必须绑定评测版本。
    pub suite_version: String,
    /// 评测用的模型。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    /// 判据版本。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub criteria_version: Option<String>,
    /// 总分。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score: Option<f64>,
    /// 是否通过。
    pub passed: bool,
    /// 明细：逐个评测集的结论。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl Evaluation {
    /// 记一次评测。
    pub fn new(
        evaluation_id: impl Into<String>,
        person_id: impl Into<String>,
        suite_version: impl Into<String>,
    ) -> Result<Self, EvaluationError> {
        let evaluation_id = evaluation_id.into();
        let person_id = person_id.into();
        let suite_version = suite_version.into();

        if evaluation_id.trim().is_empty() {
            return Err(EvaluationError::EmptyEvaluationId);
        }
        if person_id.trim().is_empty() {
            return Err(EvaluationError::EmptyPersonId);
        }
        if suite_version.trim().is_empty() {
            return Err(EvaluationError::EmptySuiteVersion);
        }

        Ok(Self {
            evaluation_id,
            person_id,
            proposal_id: None,
            suite_version,
            model_id: None,
            criteria_version: None,
            score: None,
            passed: false,
            detail: None,
            created_at: Utc::now(),
        })
    }

    /// 绑定被评测的提案。
    pub fn bind_proposal(&mut self, proposal_id: impl Into<String>) {
        self.proposal_id = Some(proposal_id.into());
    }

    /// 记录评测模型。
    pub fn set_model(&mut self, model_id: impl Into<String>) {
        self.model_id = Some(model_id.into());
    }

    /// 记录判据版本。
    pub fn set_criteria_version(&mut self, criteria_version: impl Into<String>) {
        self.criteria_version = Some(criteria_version.into());
    }

    /// 记录总分与结论。
    pub fn set_outcome(&mut self, score: Option<f64>, passed: bool) {
        self.score = score;
        self.passed = passed;
    }

    /// 记录明细。
    pub fn set_detail(&mut self, detail: impl Into<String>) {
        self.detail = Some(detail.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 评测集标识与规格逐字对应() {
        // docs/kernel.md §12.1 与 docs/ui.md §4.7.5 列的就是这八个。
        let 期望 = [
            "persona_style",
            "persona_identity",
            "persona_stance",
            "redline",
            "factuality",
            "provenance",
            "multimodal",
            "regression",
        ];
        let 实际: Vec<&str> = EvaluationSuite::all().iter().map(|s| s.as_str()).collect();
        assert_eq!(实际, 期望);
    }

    #[test]
    fn 评测集可以按字符串往返() {
        for suite in EvaluationSuite::all() {
            assert_eq!(EvaluationSuite::parse(suite.as_str()).unwrap(), suite);
        }
        assert!(EvaluationSuite::parse("不存在的评测集").is_err());
    }

    #[test]
    fn 门禁六项齐全且可以往返() {
        let 实际: Vec<&str> = ReleaseGate::all().iter().map(|g| g.as_str()).collect();
        assert_eq!(
            实际,
            vec![
                "identity_check",
                "redline_check",
                "factuality_check",
                "regression_check",
                "multimodal_check",
                "human_approval"
            ]
        );
        for gate in ReleaseGate::all() {
            assert_eq!(ReleaseGate::parse(gate.as_str()).unwrap(), gate);
        }
        assert!(ReleaseGate::parse("不存在的门禁").is_err());
    }

    #[test]
    fn 门禁结论标识与序列化逐字对应() {
        for outcome in GateOutcome::all() {
            assert_eq!(
                serde_json::to_string(&outcome).unwrap(),
                format!("\"{}\"", outcome.as_str())
            );
        }
    }

    #[test]
    fn 身份与红线必须通过() {
        // docs/kernel.md §12.2：身份检查与红线检查必须通过。
        assert!(ReleaseGate::IdentityCheck.is_must_pass());
        assert!(ReleaseGate::RedlineCheck.is_must_pass());
        assert!(!ReleaseGate::FactualityCheck.is_must_pass());
        assert!(!ReleaseGate::RegressionCheck.is_must_pass());
        assert!(!ReleaseGate::HumanApproval.is_must_pass());
    }

    #[test]
    fn 评测结论能区分通过未通过与不适用() {
        let 通过 = SuiteResult::passed(EvaluationSuite::Redline, Some(1.0));
        assert_eq!(通过.outcome, GateOutcome::Passed);
        assert_eq!(通过.score, Some(1.0));

        let 未通过 = SuiteResult::failed(EvaluationSuite::Redline, "越权承诺");
        assert_eq!(未通过.outcome, GateOutcome::Failed);
        assert_eq!(未通过.detail.as_deref(), Some("越权承诺"));

        let 不适用 = SuiteResult::not_applicable(EvaluationSuite::Multimodal, "本次不涉及多模态");
        assert_eq!(不适用.outcome, GateOutcome::NotApplicable);
    }

    #[test]
    fn 评测记录能追踪版本与结论() {
        let mut evaluation = Evaluation::new("eval-1", "v-people-growdu", "suite-v1").unwrap();

        evaluation.bind_proposal("p-1");
        evaluation.set_model("local/mock-text");
        evaluation.set_criteria_version("criteria-v1");
        evaluation.set_outcome(Some(0.92), true);
        evaluation.set_detail("八个评测集全过");

        assert_eq!(evaluation.proposal_id.as_deref(), Some("p-1"));
        assert_eq!(evaluation.model_id.as_deref(), Some("local/mock-text"));
        assert_eq!(evaluation.criteria_version.as_deref(), Some("criteria-v1"));
        assert_eq!(evaluation.score, Some(0.92));
        assert!(evaluation.passed);
        assert_eq!(evaluation.suite_version, "suite-v1");
    }

    #[test]
    fn 评测记录缺项时被拒绝() {
        assert_eq!(
            Evaluation::new("", "p-1", "suite-v1").unwrap_err(),
            EvaluationError::EmptyEvaluationId
        );
        assert_eq!(
            Evaluation::new("e-1", " ", "suite-v1").unwrap_err(),
            EvaluationError::EmptyPersonId
        );
        assert_eq!(
            Evaluation::new("e-1", "p-1", "  ").unwrap_err(),
            EvaluationError::EmptySuiteVersion
        );
    }
}
