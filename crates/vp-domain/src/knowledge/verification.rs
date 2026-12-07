//! 知识分层核验。
//!
//! 依据 `docs/kernel.md` §2.7.4：核验分四层（L0 确定性 → L1 结构 → L2 语义（可选）
//! → L3 人工），前两层必开，后两层按需，并有三条硬约束：
//!
//! 1. L2 无升级权——模型判别「一致」不能单独把条目判为 `active`。
//! 2. L2 只在 L0、L1 均通过后运行——不可溯源的内容不值得花费模型调用。
//! 3. L2 的隐私规则与创作同规（由调用方保证只发送当前条目与它的来源正文，
//!    不发送整个知识库）。
//!
//! 结论记录可拼成 `docs/kernel.md` §2.7.5 规定的 `verification_layers` 字符串，
//! 例如 `L0:pass,L1:pass,L2:skip,L3:n/a`。

use chrono::{DateTime, Utc};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// 知识核验状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationStatus {
    Unverified,
    Passed,
    Flagged,
    Rejected,
}

/// 核验状态字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的核验状态：{0}")]
pub struct VerificationStatusParseError(pub String);

impl VerificationStatus {
    /// 全部核验状态。
    pub fn all() -> [VerificationStatus; 4] {
        [
            VerificationStatus::Unverified,
            VerificationStatus::Passed,
            VerificationStatus::Flagged,
            VerificationStatus::Rejected,
        ]
    }

    /// 状态的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            VerificationStatus::Unverified => "unverified",
            VerificationStatus::Passed => "passed",
            VerificationStatus::Flagged => "flagged",
            VerificationStatus::Rejected => "rejected",
        }
    }

    /// 解析状态字符串。
    pub fn parse(text: &str) -> Result<Self, VerificationStatusParseError> {
        VerificationStatus::all()
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| VerificationStatusParseError(text.to_string()))
    }
}

/// 核验分层。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VerificationLayer {
    L0,
    L1,
    L2,
    L3,
}

impl VerificationLayer {
    /// 全部层。
    pub fn all() -> [VerificationLayer; 4] {
        [
            VerificationLayer::L0,
            VerificationLayer::L1,
            VerificationLayer::L2,
            VerificationLayer::L3,
        ]
    }

    /// 层的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            VerificationLayer::L0 => "L0",
            VerificationLayer::L1 => "L1",
            VerificationLayer::L2 => "L2",
            VerificationLayer::L3 => "L3",
        }
    }

    /// 解析层标识。
    ///
    /// **认不出来就报错**：把一个陌生标识当成某一层，等于替用户编造核验事实。
    pub fn parse(text: &str) -> Result<Self, VerificationLayerParseError> {
        VerificationLayer::all()
            .into_iter()
            .find(|layer| layer.as_str() == text)
            .ok_or_else(|| VerificationLayerParseError(text.to_string()))
    }
}

/// 核验层标识解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的核验层：{0}")]
pub struct VerificationLayerParseError(pub String);

impl Serialize for VerificationLayer {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for VerificationLayer {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        VerificationLayer::parse(&text).map_err(|e| D::Error::custom(e.to_string()))
    }
}

/// 单层核验结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerOutcome {
    /// 该层通过。
    Pass,
    /// 该层未通过。
    Fail,
    /// 该层因前置层未通过而没有运行。
    Skipped,
    /// 该层已运行但结论待定，等待人工裁决。
    Pending,
    /// 该层按规则不需要执行。
    NotApplicable,
}

impl LayerOutcome {
    /// 结论的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            LayerOutcome::Pass => "pass",
            LayerOutcome::Fail => "fail",
            LayerOutcome::Skipped => "skip",
            LayerOutcome::Pending => "pending",
            LayerOutcome::NotApplicable => "n/a",
        }
    }

    /// 解析结论标识。
    ///
    /// **认不出来就报错**：把它当成「不适用」，
    /// 等于把一条看不懂的核验记录说成「这一层按规则不用做」——
    /// 那是在替用户下结论。
    pub fn parse(text: &str) -> Result<Self, LayerOutcomeParseError> {
        match text {
            "pass" => Ok(LayerOutcome::Pass),
            "fail" => Ok(LayerOutcome::Fail),
            "skip" => Ok(LayerOutcome::Skipped),
            "pending" => Ok(LayerOutcome::Pending),
            "n/a" => Ok(LayerOutcome::NotApplicable),
            _ => Err(LayerOutcomeParseError(text.to_string())),
        }
    }
}

/// 核验结论标识解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的核验结论：{0}")]
pub struct LayerOutcomeParseError(pub String);

impl Serialize for LayerOutcome {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for LayerOutcome {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        LayerOutcome::parse(&text).map_err(|e| D::Error::custom(e.to_string()))
    }
}

/// 语义核验的判别结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SemanticVerdict {
    Consistent,
    Inconsistent,
    Uncertain,
}

/// 核验结论对应的处置动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationDecision {
    /// 满足自动生效条件。
    Activate,
    /// 退回候选补齐元数据。
    ReturnToCandidate,
    /// 转人工复核。
    FlagForReview,
    /// 不满足入库条件。
    Reject,
}

impl VerificationDecision {
    /// 处置动作对应的核验状态。
    ///
    /// 依据 `docs/ui.md` §3.4 的核验状态取值表。
    pub fn verification_status(&self) -> VerificationStatus {
        match self {
            VerificationDecision::Activate => VerificationStatus::Passed,
            VerificationDecision::ReturnToCandidate => VerificationStatus::Unverified,
            VerificationDecision::FlagForReview => VerificationStatus::Flagged,
            VerificationDecision::Reject => VerificationStatus::Rejected,
        }
    }
}

/// 核验人标识。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verifier {
    Deterministic,
    Model,
    Human,
    /// `human:<editor_id>`，记录具体裁决人。
    HumanBy(String),
}

impl Verifier {
    /// 核验人的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> String {
        match self {
            Verifier::Deterministic => "deterministic".to_string(),
            Verifier::Model => "model".to_string(),
            Verifier::Human => "human".to_string(),
            Verifier::HumanBy(editor_id) => format!("human:{editor_id}"),
        }
    }

    /// 解析核验人标识。
    pub fn parse(text: &str) -> Result<Self, VerifierParseError> {
        match text {
            "deterministic" => Ok(Verifier::Deterministic),
            "model" => Ok(Verifier::Model),
            "human" => Ok(Verifier::Human),
            other => match other.strip_prefix("human:") {
                Some(editor_id) if !editor_id.is_empty() => {
                    Ok(Verifier::HumanBy(editor_id.to_string()))
                }
                _ => Err(VerifierParseError(text.to_string())),
            },
        }
    }
}

/// 核验人标识解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的核验人：{0}")]
pub struct VerifierParseError(pub String);

impl Serialize for Verifier {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.as_str())
    }
}

impl<'de> Deserialize<'de> for Verifier {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Verifier::parse(&text).map_err(D::Error::custom)
    }
}

/// 单层核验记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerificationRecord {
    pub layer: VerificationLayer,
    pub outcome: LayerOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// 这一层是谁核的：确定性判据、模型，还是人工（`human:<editor_id>`）。
    ///
    /// **没跑过的层没有核验人**：被跳过的层没被人看过，
    /// 给它挂一个核验人等于说「有人核过这一层」——那是假话。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verifier: Option<Verifier>,
    /// 这一层核完的时间。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_at: Option<DateTime<Utc>>,
}

impl VerificationRecord {
    /// 新建一条分层核验记录。
    pub fn new(layer: VerificationLayer, outcome: LayerOutcome, note: Option<String>) -> Self {
        Self {
            layer,
            outcome,
            note,
            verifier: None,
            verified_at: None,
        }
    }

    /// 记上这一层的核验人与核验时间。
    ///
    /// **为什么逐层要记人**：整体核验人只说得出「这次核验是模型做的」，
    /// 逐层记下来才答得出「哪一层是谁做的」——L0 与 L1 是确定性判据，
    /// L2 是模型，L3 是人，混成一句「模型核验过」就把事实说糊了。
    pub fn 记核验(mut self, verifier: Verifier, at: DateTime<Utc>) -> Self {
        self.verifier = Some(verifier);
        self.verified_at = Some(at);
        self
    }
}

/// L0 确定性核验判据。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeterministicChecks {
    /// 解析成功。
    pub parsed_ok: bool,
    /// SHA-256 与来源一致。
    pub sha256_matches: bool,
    /// 切片可回溯到原文 span。
    pub chunk_traceable: bool,
    /// 编码正常。
    pub encoding_ok: bool,
    /// 内容非空。
    pub non_empty: bool,
}

impl DeterministicChecks {
    /// 全部通过时的判据集合。
    pub fn all_passed() -> Self {
        Self {
            parsed_ok: true,
            sha256_matches: true,
            chunk_traceable: true,
            encoding_ok: true,
            non_empty: true,
        }
    }

    /// 是不是全部判据都过了。
    ///
    /// **调用方要拿它决定要不要调模型**：L0 没通过就不该花那次模型调用
    /// （`docs/kernel.md` §2.7.4 硬约束 2）。
    pub fn 全部通过(&self) -> bool {
        self.failures().is_empty()
    }

    /// 未通过的判据说明，用于生成核验记录。
    fn failures(&self) -> Vec<&'static str> {
        let mut failures = Vec::new();
        if !self.parsed_ok {
            failures.push("解析失败");
        }
        if !self.sha256_matches {
            failures.push("SHA-256 校验不通过");
        }
        if !self.chunk_traceable {
            failures.push("切片无法回溯到原文");
        }
        if !self.encoding_ok {
            failures.push("编码异常");
        }
        if !self.non_empty {
            failures.push("内容为空");
        }
        failures
    }
}

/// L1 结构核验判据。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuralChecks {
    /// 元数据完整。
    pub metadata_complete: bool,
    /// 与已有条目不重复。
    pub not_duplicate: bool,
    /// 类型可判定。
    pub classifiable: bool,
    /// 时效字段齐全。
    pub validity_fields_present: bool,
}

impl StructuralChecks {
    /// 全部通过时的判据集合。
    pub fn all_passed() -> Self {
        Self {
            metadata_complete: true,
            not_duplicate: true,
            classifiable: true,
            validity_fields_present: true,
        }
    }

    /// 是不是全部判据都过了。
    ///
    /// **调用方要拿它决定要不要调模型**：L1 没通过同样不该花那次模型调用。
    pub fn 全部通过(&self) -> bool {
        self.failures().is_empty()
    }

    /// 未通过的判据说明，用于生成核验记录。
    fn failures(&self) -> Vec<&'static str> {
        let mut failures = Vec::new();
        if !self.metadata_complete {
            failures.push("元数据不完整");
        }
        if !self.not_duplicate {
            failures.push("与已有条目重复");
        }
        if !self.classifiable {
            failures.push("类型无法判定");
        }
        if !self.validity_fields_present {
            failures.push("时效字段缺失");
        }
        failures
    }
}

/// L2 语义核验结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SemanticOutcome {
    /// 模型判别结论。
    pub verdict: SemanticVerdict,
    /// 模型给出的置信度；`null` 表示未给出。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    /// 模型给的理由。
    ///
    /// **理由要一起留着**：`docs/ui.md` §4.4.3 要展示「模型判定结论与理由」。
    /// 只留结论，界面上就只剩一个「通过」，看不出凭什么。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// L2 语义核验的结论。
///
/// **四种状态都是事实**：没启用、启用了没跑、跑出了结论、这一趟没跑成。
/// 少一种就得拿别的顶——把「没跑成」说成「未启用」，
/// 等于把一次失败说成一次没做（`AGENTS.md` §9.1）。
#[derive(Debug, Clone, PartialEq)]
pub enum 语义核验结论 {
    /// 没启用（L2 默认关闭）。
    未启用,

    /// 启用过，但这一趟没跑：带原因。
    跳过(String),

    /// 模型给了结论。
    判定(SemanticOutcome),

    /// 这一趟没跑成：模型调不通，或它给的结论读不出来。
    ///
    /// **不算通过**：用户要求了语义核验却没做成，
    /// 条目转人工复核，不能悄悄放行。
    没跑成(String),
}

/// 一次核验的完整结果。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerificationOutcome {
    /// 处置动作。
    pub decision: VerificationDecision,
    /// 逐层结论记录。
    pub layers: Vec<VerificationRecord>,
    /// 置信度；仅在启用 L2 且 L2 通过时由模型给出。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    /// 本次核验的整体核验人。
    ///
    /// **整体是谁做的**与**逐层是谁做的**是两回事：整体只说明
    /// 「这次核验里有没有模型参与」，逐层才说得出 L0 是判据、
    /// L2 是模型、L3 是人。两者都记，界面才不用替用户猜。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verifier: Option<Verifier>,
}

impl VerificationOutcome {
    /// 核验摘要，格式见 `docs/kernel.md` §2.7.5。
    pub fn summary(&self) -> String {
        summary_of(&self.layers)
    }
}

/// 执行一次分层核验。
///
/// * `semantic` 是 L2 的结论：没启用、跳过、判定或没跑成。
/// * `needs_human` 表示触发了 L3 人工裁决（敏感条目、抽样复核或用户指定）。
pub fn verify(
    deterministic: &DeterministicChecks,
    structural: &StructuralChecks,
    semantic: 语义核验结论,
    needs_human: bool,
) -> VerificationOutcome {
    let mut layers: Vec<VerificationRecord> = Vec::with_capacity(VerificationLayer::all().len());
    // 一次核验里的各层共用同一个时刻：层与层之间只隔了几毫秒，
    // 记两个时间戳只会让「哪层先跑的」看不出来，没有信息量。
    let 时刻 = Utc::now();

    // L0 确定性：不通过直接驳回，后续层不再运行。
    let l0_failures = deterministic.failures();
    if !l0_failures.is_empty() {
        layers.push(
            VerificationRecord::new(
                VerificationLayer::L0,
                LayerOutcome::Fail,
                Some(l0_failures.join("、")),
            )
            .记核验(Verifier::Deterministic, 时刻),
        );
        layers.push(VerificationRecord::new(
            VerificationLayer::L1,
            LayerOutcome::Skipped,
            Some("L0 未通过，不进入结构核验".to_string()),
        ));
        layers.push(VerificationRecord::new(
            VerificationLayer::L2,
            LayerOutcome::Skipped,
            Some("L0 未通过，不运行语义核验".to_string()),
        ));
        layers.push(VerificationRecord::new(
            VerificationLayer::L3,
            LayerOutcome::NotApplicable,
            None,
        ));
        return VerificationOutcome {
            decision: VerificationDecision::Reject,
            layers,
            confidence: None,
            verifier: Some(Verifier::Deterministic),
        };
    }
    layers.push(
        VerificationRecord::new(VerificationLayer::L0, LayerOutcome::Pass, None)
            .记核验(Verifier::Deterministic, 时刻),
    );

    // L1 结构：不通过退回候选补齐元数据。
    let l1_failures = structural.failures();
    if !l1_failures.is_empty() {
        layers.push(
            VerificationRecord::new(
                VerificationLayer::L1,
                LayerOutcome::Fail,
                Some(l1_failures.join("、")),
            )
            .记核验(Verifier::Deterministic, 时刻),
        );
        layers.push(VerificationRecord::new(
            VerificationLayer::L2,
            LayerOutcome::Skipped,
            Some("L1 未通过，不运行语义核验".to_string()),
        ));
        layers.push(VerificationRecord::new(
            VerificationLayer::L3,
            LayerOutcome::NotApplicable,
            None,
        ));
        return VerificationOutcome {
            decision: VerificationDecision::ReturnToCandidate,
            layers,
            confidence: None,
            verifier: Some(Verifier::Deterministic),
        };
    }
    layers.push(
        VerificationRecord::new(VerificationLayer::L1, LayerOutcome::Pass, None)
            .记核验(Verifier::Deterministic, 时刻),
    );

    // L2 语义：只在 L0、L1 均通过后运行；无升级权。
    let mut confidence = None;
    let mut escalated = false;
    let mut 模型参与 = false;
    match semantic {
        语义核验结论::未启用 => {
            layers.push(VerificationRecord::new(
                VerificationLayer::L2,
                LayerOutcome::Skipped,
                Some("语义核验未启用".to_string()),
            ));
        }
        语义核验结论::跳过(原因) => {
            layers.push(VerificationRecord::new(
                VerificationLayer::L2,
                LayerOutcome::Skipped,
                Some(format!("语义核验已跳过：{原因}")),
            ));
        }
        语义核验结论::判定(outcome) => {
            模型参与 = true;
            let (layer_outcome, note) = match outcome.verdict {
                SemanticVerdict::Consistent => (LayerOutcome::Pass, "语义核验判定一致".to_string()),
                SemanticVerdict::Inconsistent => {
                    escalated = true;
                    (LayerOutcome::Fail, "语义核验判定不一致".to_string())
                }
                SemanticVerdict::Uncertain => {
                    escalated = true;
                    (LayerOutcome::Pending, "语义核验无法判定".to_string())
                }
            };
            // 理由跟结论一起记：界面上要能看到「凭什么」（`docs/ui.md` §4.4.3）。
            let note = match outcome.reason.as_deref() {
                Some(理由) if !理由.trim().is_empty() => format!("{note}：{理由}"),
                _ => note,
            };
            layers.push(
                VerificationRecord::new(VerificationLayer::L2, layer_outcome, Some(note))
                    .记核验(Verifier::Model, 时刻),
            );
            if layer_outcome == LayerOutcome::Pass {
                confidence = outcome.confidence;
            }
        }
        语义核验结论::没跑成(原因) => {
            // 跑没成不算通过：用户要求了语义核验却没做成，
            // 条目转人工复核，不悄悄放行（`docs/kernel.md` §2.7.4 硬约束 1）。
            模型参与 = true;
            escalated = true;
            layers.push(
                VerificationRecord::new(
                    VerificationLayer::L2,
                    LayerOutcome::Pending,
                    Some(format!("语义核验没跑成：{原因}")),
                )
                .记核验(Verifier::Model, 时刻),
            );
        }
    }

    // L3 人工：触发即待裁决；未触发则不适用。
    layers.push(VerificationRecord::new(
        VerificationLayer::L3,
        if needs_human {
            LayerOutcome::Pending
        } else {
            LayerOutcome::NotApplicable
        },
        if needs_human {
            Some("已触发人工裁决".to_string())
        } else {
            None
        },
    ));

    // L2 判为不一致或不确定时直接转人工；L2 通过不构成自动生效的充分条件，
    // 自动生效还要求 L0、L1 均通过且未触发 L3。
    let decision = if escalated || needs_human {
        VerificationDecision::FlagForReview
    } else {
        VerificationDecision::Activate
    };

    VerificationOutcome {
        decision,
        layers,
        confidence,
        // 模型参与过就算模型核验过——哪怕它判的是「不一致」，
        // 也哪怕它这一趟没跑成（跑没成的说明写在这一层的明细里）。
        verifier: Some(if 模型参与 {
            Verifier::Model
        } else {
            Verifier::Deterministic
        }),
    }
}

/// 把逐层记录拼成核验摘要。
///
/// 格式见 `docs/kernel.md` §2.7.5，例如 `L0:pass,L1:pass,L2:skip,L3:n/a`。
pub fn summary_of(records: &[VerificationRecord]) -> String {
    records
        .iter()
        .map(|record| format!("{}:{}", record.layer.as_str(), record.outcome.as_str()))
        .collect::<Vec<String>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 核验状态标识与数据库检查约束一致() {
        let allowed = ["unverified", "passed", "flagged", "rejected"];
        for s in VerificationStatus::all() {
            assert!(allowed.contains(&s.as_str()), "{} 不在数据库枚举内", s.as_str());
        }
    }

    #[test]
    fn 处置动作映射到核验状态() {
        assert_eq!(
            VerificationDecision::Activate.verification_status(),
            VerificationStatus::Passed
        );
        assert_eq!(
            VerificationDecision::ReturnToCandidate.verification_status(),
            VerificationStatus::Unverified
        );
        assert_eq!(
            VerificationDecision::FlagForReview.verification_status(),
            VerificationStatus::Flagged
        );
        assert_eq!(
            VerificationDecision::Reject.verification_status(),
            VerificationStatus::Rejected
        );
    }

    #[test]
    fn 逐层记录顺序固定为四层() {
        let outcome = verify(
            &DeterministicChecks::all_passed(),
            &StructuralChecks::all_passed(),
            语义核验结论::未启用,
            false,
        );
        let layers: Vec<VerificationLayer> = outcome.layers.iter().map(|r| r.layer).collect();
        assert_eq!(layers, VerificationLayer::all().to_vec());
    }

    #[test]
    fn 摘要格式与文档一致() {
        let outcome = verify(
            &DeterministicChecks::all_passed(),
            &StructuralChecks::all_passed(),
            语义核验结论::未启用,
            false,
        );
        assert_eq!(outcome.summary(), "L0:pass,L1:pass,L2:skip,L3:n/a");
    }

    #[test]
    fn 核验人标识可往返解析() {
        assert_eq!(Verifier::parse("deterministic").unwrap(), Verifier::Deterministic);
        assert_eq!(Verifier::parse("model").unwrap(), Verifier::Model);
        assert_eq!(Verifier::parse("human").unwrap(), Verifier::Human);
        assert_eq!(
            Verifier::parse("human:editor-1").unwrap(),
            Verifier::HumanBy("editor-1".to_string())
        );
        assert!(Verifier::parse("human:").is_err());
        assert!(Verifier::parse("机器人").is_err());
    }

    #[test]
    fn 核验人标识序列化与文档一致() {
        assert_eq!(Verifier::HumanBy("e-1".to_string()).as_str(), "human:e-1");
        let json = serde_json::to_string(&Verifier::Model).unwrap();
        assert_eq!(json, "\"model\"");
    }

    #[test]
    fn 层级与结论序列化与摘要格式一致() {
        assert_eq!(
            serde_json::to_string(&VerificationLayer::L2).unwrap(),
            "\"L2\""
        );
        assert_eq!(
            serde_json::to_string(&LayerOutcome::NotApplicable).unwrap(),
            "\"n/a\""
        );
    }
}
