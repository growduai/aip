//! 人格治理的领域模型。
//!
//! 依据 `kernel.md` §4.6：治理运行时负责反馈收集分类、变更提案、评测、
//! 审批、发布、回滚、漂移检查与审计。
//!
//! 这一层只描述「治理对象是什么、允许怎么走」，
//! 不替治理运行时做判断，也不碰界面与具体存储。

pub mod audit;
pub mod evaluation;
pub mod level;
pub mod proposal;
pub mod release;

pub use audit::{AuditError, AuditEvent};
pub use evaluation::{
    Evaluation, EvaluationError, EvaluationSuite, EvaluationSuiteParseError, GateOutcome,
    ReleaseGate, ReleaseGateParseError, SuiteResult,
};
pub use level::{ChangeLevel, ChangeLevelParseError};
pub use proposal::{
    ChangeProposal, ProposalError, ProposalOperation, ProposalOperationParseError, ProposalRisk,
    ProposalRiskParseError, ProposalStatus, ProposalStatusParseError,
};
pub use release::{
    ReleaseKind, ReleaseKindParseError, ReleaseRecord, ReleaseRecordError, ReleaseStatus,
    ReleaseStatusParseError,
};
