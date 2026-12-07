//! 变更提案。
//!
//! 依据 `docs/kernel.md` §2.4.3 人格演化流程与 §2.4.4 人格发布规则：
//! 反馈不能直接改已发布的人格，只能先变成一条提案，
//! 走完评测与审批才轮得到发布。
//!
//! 提案状态与数据库 `change_proposals.status` 的检查约束逐字对应。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::persona::ChangeLevel;

/// 提案状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalStatus {
    /// 草稿：还没提交评测。
    Draft,
    /// 待审批：已提交，等待评测与人工审批。
    PendingApproval,
    /// 已批准。
    Approved,
    /// 已驳回。
    Rejected,
    /// 已发布。
    Published,
    /// 已回滚。
    RolledBack,
}

impl ProposalStatus {
    /// 全部状态。
    pub fn all() -> [ProposalStatus; 6] {
        [
            ProposalStatus::Draft,
            ProposalStatus::PendingApproval,
            ProposalStatus::Approved,
            ProposalStatus::Rejected,
            ProposalStatus::Published,
            ProposalStatus::RolledBack,
        ]
    }

    /// 状态的稳定标识，与数据库检查约束逐字对应。
    pub fn as_str(&self) -> &'static str {
        match self {
            ProposalStatus::Draft => "draft",
            ProposalStatus::PendingApproval => "pending_approval",
            ProposalStatus::Approved => "approved",
            ProposalStatus::Rejected => "rejected",
            ProposalStatus::Published => "published",
            ProposalStatus::RolledBack => "rolled_back",
        }
    }

    /// 解析状态字符串。
    pub fn parse(text: &str) -> Result<Self, ProposalStatusParseError> {
        Self::all()
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| ProposalStatusParseError(text.to_string()))
    }

    /// 允许的后继状态。
    ///
    /// 流程是「提交评测 → 审批 → 发布 → 回滚」，
    /// 没有回头的路：已发布的提案不能退回草稿。
    pub fn allowed_transitions(&self) -> &'static [ProposalStatus] {
        use ProposalStatus::*;
        match self {
            Draft => &[PendingApproval, Rejected],
            PendingApproval => &[Approved, Rejected],
            Approved => &[Published, Rejected],
            Rejected => &[],
            Published => &[RolledBack],
            RolledBack => &[],
        }
    }
}

impl std::str::FromStr for ProposalStatus {
    type Err = ProposalStatusParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        ProposalStatus::parse(text)
    }
}

/// 状态字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的提案状态：{0}")]
pub struct ProposalStatusParseError(pub String);

/// 提案的变更方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalOperation {
    /// 整体替换。
    Set,
    /// 追加一项。
    Append,
    /// 去掉一项。
    Remove,
}

impl ProposalOperation {
    /// 全部变更方式。
    pub fn all() -> [ProposalOperation; 3] {
        [
            ProposalOperation::Set,
            ProposalOperation::Append,
            ProposalOperation::Remove,
        ]
    }

    /// 变更方式的稳定标识。
    pub fn as_str(&self) -> &'static str {
        match self {
            ProposalOperation::Set => "set",
            ProposalOperation::Append => "append",
            ProposalOperation::Remove => "remove",
        }
    }

    /// 解析变更方式字符串。
    pub fn parse(text: &str) -> Result<Self, ProposalOperationParseError> {
        Self::all()
            .into_iter()
            .find(|o| o.as_str() == text)
            .ok_or_else(|| ProposalOperationParseError(text.to_string()))
    }
}

impl std::str::FromStr for ProposalOperation {
    type Err = ProposalOperationParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        ProposalOperation::parse(text)
    }
}

/// 变更方式字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的变更方式：{0}")]
pub struct ProposalOperationParseError(pub String);

/// 提案风险等级。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalRisk {
    /// 低风险。
    Low,
    /// 中风险。
    Medium,
    /// 高风险。
    High,
}

impl ProposalRisk {
    /// 全部风险等级。
    pub fn all() -> [ProposalRisk; 3] {
        [
            ProposalRisk::Low,
            ProposalRisk::Medium,
            ProposalRisk::High,
        ]
    }

    /// 风险等级的稳定标识。
    pub fn as_str(&self) -> &'static str {
        match self {
            ProposalRisk::Low => "low",
            ProposalRisk::Medium => "medium",
            ProposalRisk::High => "high",
        }
    }

    /// 解析风险等级字符串。
    pub fn parse(text: &str) -> Result<Self, ProposalRiskParseError> {
        Self::all()
            .into_iter()
            .find(|r| r.as_str() == text)
            .ok_or_else(|| ProposalRiskParseError(text.to_string()))
    }
}

impl std::str::FromStr for ProposalRisk {
    type Err = ProposalRiskParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        ProposalRisk::parse(text)
    }
}

/// 风险等级字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的风险等级：{0}")]
pub struct ProposalRiskParseError(pub String);

/// 提案参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProposalError {
    #[error("提案缺少 proposal_id")]
    EmptyProposalId,

    #[error("提案缺少 person_id")]
    EmptyPersonId,

    #[error("提案缺少变更目标")]
    EmptyTarget,

    #[error("提案状态不能从 {from:?} 转移到 {to:?}")]
    Transition { from: ProposalStatus, to: ProposalStatus },
}

/// 一条变更提案。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeProposal {
    pub proposal_id: String,
    pub person_id: String,
    /// 变更落在哪类资产上。
    pub scope: String,
    /// 变更的具体字段路径（如 `tone.style`）。
    pub target: String,
    /// 变更方式。
    pub operation: ProposalOperation,
    /// 变更后的值。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// 证据：来自哪些反馈。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    /// 变更理由。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    /// 风险等级。
    pub risk: ProposalRisk,
    /// 评测记录标识。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evaluation_id: Option<String>,
    pub status: ProposalStatus,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_at: Option<DateTime<Utc>>,
    /// 谁批的。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decided_by: Option<String>,
}

impl ChangeProposal {
    /// 起草一条提案。
    ///
    /// 新提案一律从草稿开始：走不走评测、要不要审批，由提交时决定。
    pub fn new(
        proposal_id: impl Into<String>,
        person_id: impl Into<String>,
        target: impl Into<String>,
        operation: ProposalOperation,
    ) -> Result<Self, ProposalError> {
        let proposal_id = proposal_id.into();
        let person_id = person_id.into();
        let target = target.into();

        if proposal_id.trim().is_empty() {
            return Err(ProposalError::EmptyProposalId);
        }
        if person_id.trim().is_empty() {
            return Err(ProposalError::EmptyPersonId);
        }
        if target.trim().is_empty() {
            return Err(ProposalError::EmptyTarget);
        }

        Ok(Self {
            proposal_id,
            person_id,
            scope: 资产范围(&target),
            target,
            operation,
            value: None,
            evidence: None,
            rationale: None,
            risk: ProposalRisk::Low,
            evaluation_id: None,
            status: ProposalStatus::Draft,
            created_at: Utc::now(),
            decided_at: None,
            decided_by: None,
        })
    }

    /// 记录变更后的值。
    pub fn set_value(&mut self, value: impl Into<String>) {
        self.value = Some(value.into());
    }

    /// 记录证据。
    pub fn set_evidence(&mut self, evidence: impl Into<String>) {
        self.evidence = Some(evidence.into());
    }

    /// 记录变更理由。
    pub fn set_rationale(&mut self, rationale: impl Into<String>) {
        self.rationale = Some(rationale.into());
    }

    /// 记录风险等级。
    pub fn set_risk(&mut self, risk: ProposalRisk) {
        self.risk = risk;
    }

    /// 绑定评测记录。
    pub fn bind_evaluation(&mut self, evaluation_id: impl Into<String>) {
        self.evaluation_id = Some(evaluation_id.into());
    }

    /// 这条提案属于哪一级变更。
    pub fn level(&self) -> Option<ChangeLevel> {
        ChangeLevel::of_target(&self.target)
    }

    /// 这条提案要不要人工审批。
    ///
    /// 等级判不出来时按「要人工审批」处理：认不准的变更，
    /// 不该被自动放行。
    pub fn requires_human_approval(&self) -> bool {
        match self.level() {
            Some(level) => level.requires_human_approval(),
            None => true,
        }
    }

    /// 这条提案能不能自动发布。
    ///
    /// 自动发布要同时满足：等级允许、风险低、且已经绑上评测记录
    /// （`docs/kernel.md` §2.1.2：任何自动发布都必须通过对应评测集）。
    pub fn allows_auto_publish(&self) -> bool {
        match self.level() {
            Some(level) => {
                level.allows_auto_publish()
                    && self.risk == ProposalRisk::Low
                    && self.evaluation_id.is_some()
            }
            None => false,
        }
    }

    /// 提交评测：草稿进入待审批。
    pub fn submit(&mut self) -> Result<(), ProposalError> {
        self.transition_to(ProposalStatus::PendingApproval)
    }

    /// 审批通过。
    pub fn approve(&mut self, approver: impl Into<String>) -> Result<(), ProposalError> {
        self.transition_to(ProposalStatus::Approved)?;
        self.decided_by = Some(approver.into());
        self.decided_at = Some(Utc::now());
        Ok(())
    }

    /// 驳回。
    pub fn reject(&mut self, approver: impl Into<String>) -> Result<(), ProposalError> {
        self.transition_to(ProposalStatus::Rejected)?;
        self.decided_by = Some(approver.into());
        self.decided_at = Some(Utc::now());
        Ok(())
    }

    /// 标记为已发布。
    pub fn publish(&mut self) -> Result<(), ProposalError> {
        self.transition_to(ProposalStatus::Published)
    }

    /// 标记为已回滚。
    pub fn roll_back(&mut self) -> Result<(), ProposalError> {
        self.transition_to(ProposalStatus::RolledBack)
    }

    /// 推进到下一个状态。
    ///
    /// 非法转移会被拒绝，状态保持原样。
    pub fn transition_to(&mut self, next: ProposalStatus) -> Result<(), ProposalError> {
        if !self.status.allowed_transitions().contains(&next) {
            return Err(ProposalError::Transition {
                from: self.status,
                to: next,
            });
        }
        self.status = next;
        Ok(())
    }
}

/// 从字段路径推出资产范围。
fn 资产范围(target: &str) -> String {
    let path = target.trim().to_ascii_lowercase();
    // 「skill.workflow」这类目标算技能提案——沉淀链路要用它。
    for 资产 in ["identity", "tone", "stance", "taste", "skill"] {
        if path.starts_with(&format!("{资产}.")) {
            return 资产.to_string();
        }
    }
    "other".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 提案() -> ChangeProposal {
        ChangeProposal::new(
            "p-1",
            "v-people-growdu",
            "tone.style",
            ProposalOperation::Set,
        )
        .unwrap()
    }

    #[test]
    fn 状态标识与数据库检查约束逐字对应() {
        let 约束 = [
            "draft",
            "pending_approval",
            "approved",
            "rejected",
            "published",
            "rolled_back",
        ];
        let 实际: Vec<&str> = ProposalStatus::all().iter().map(|s| s.as_str()).collect();
        assert_eq!(实际, 约束);
    }

    #[test]
    fn 新提案从草稿开始() {
        let proposal = 提案();
        assert_eq!(proposal.status, ProposalStatus::Draft);
        assert_eq!(proposal.scope, "tone");
        assert_eq!(proposal.risk, ProposalRisk::Low);
    }

    #[test]
    fn 资产范围能推出来() {
        let 身份 = ChangeProposal::new("p-2", "v-1", "identity.redlines", ProposalOperation::Append)
            .unwrap();
        assert_eq!(身份.scope, "identity");

        let 立场 =
            ChangeProposal::new("p-3", "v-1", "stance.values", ProposalOperation::Append).unwrap();
        assert_eq!(立场.scope, "stance");
    }

    #[test]
    fn 提案能走完提交审批发布回滚() {
        let mut proposal = 提案();

        proposal.submit().unwrap();
        assert_eq!(proposal.status, ProposalStatus::PendingApproval);

        proposal.approve("human:owner").unwrap();
        assert_eq!(proposal.status, ProposalStatus::Approved);
        assert_eq!(proposal.decided_by.as_deref(), Some("human:owner"));
        assert!(proposal.decided_at.is_some());

        proposal.publish().unwrap();
        assert_eq!(proposal.status, ProposalStatus::Published);

        proposal.roll_back().unwrap();
        assert_eq!(proposal.status, ProposalStatus::RolledBack);
    }

    #[test]
    fn 非法转移被拒绝且状态不变() {
        let mut proposal = 提案();
        assert!(proposal.publish().is_err());
        assert_eq!(proposal.status, ProposalStatus::Draft);

        proposal.submit().unwrap();
        assert!(proposal.submit().is_err());
        assert_eq!(proposal.status, ProposalStatus::PendingApproval);
    }

    #[test]
    fn 立场层提案必须人工批准() {
        let proposal =
            ChangeProposal::new("p-4", "v-1", "stance.values", ProposalOperation::Append).unwrap();

        assert!(proposal.requires_human_approval());
        assert!(!proposal.allows_auto_publish());
    }

    #[test]
    fn 表达层低风险提案绑上评测后可以自动发布() {
        let mut proposal = 提案();
        assert!(!proposal.allows_auto_publish(), "没评测记录就不能自动发布");

        proposal.bind_evaluation("eval-1");
        assert!(proposal.allows_auto_publish());
    }

    #[test]
    fn 高风险提案不能自动发布() {
        let mut proposal = 提案();
        proposal.bind_evaluation("eval-1");
        proposal.set_risk(ProposalRisk::High);

        assert!(!proposal.allows_auto_publish());
    }

    #[test]
    fn 等级判不出来的提案要人工批准() {
        let proposal =
            ChangeProposal::new("p-5", "v-1", "knowledge.title", ProposalOperation::Set).unwrap();

        assert_eq!(proposal.level(), None);
        assert!(proposal.requires_human_approval());
        assert!(!proposal.allows_auto_publish());
    }

    #[test]
    fn 提案缺项时被拒绝() {
        assert_eq!(
            ChangeProposal::new("", "v-1", "tone.style", ProposalOperation::Set).unwrap_err(),
            ProposalError::EmptyProposalId
        );
        assert_eq!(
            ChangeProposal::new("p-1", " ", "tone.style", ProposalOperation::Set).unwrap_err(),
            ProposalError::EmptyPersonId
        );
        assert_eq!(
            ChangeProposal::new("p-1", "v-1", "  ", ProposalOperation::Set).unwrap_err(),
            ProposalError::EmptyTarget
        );
    }
}
