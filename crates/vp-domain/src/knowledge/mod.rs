//! 知识领域模型：七态生命周期、分层核验与条目结构。
//!
//! 依据 `docs/kernel.md` §2.7：知识条目有七态生命周期，核验分四层，
//! 前两层必开、后两层按需，且有三条硬约束。

pub mod embedding;
pub mod filter;
pub mod item;
pub mod lifecycle;
pub mod search;
pub mod semantic;
pub mod snapshot;
pub mod verification;

pub use embedding::{EmbeddingRecord, 余弦相似度};
pub use filter::KnowledgeFilter;
pub use item::{
    KnowledgeChunk, KnowledgeItem, KnowledgeItemError, KnowledgeSource, KnowledgeTransitionError,
    Sensitivity, SensitivityParseError,
};
pub use lifecycle::{KnowledgeLifecycle, KnowledgeLifecycleParseError};
pub use search::{SearchHit, SearchQuery, DEFAULT_SEARCH_LIMIT};
pub use semantic::{
    判别器情况, 语义判别请求, 语义判别器, 语义判别错误, 语义核验安排,
};
pub use snapshot::{KnowledgeSnapshot, KnowledgeSnapshotError};
pub use verification::{
    summary_of, verify, DeterministicChecks, LayerOutcome, SemanticOutcome, SemanticVerdict,
    StructuralChecks, VerificationDecision, VerificationLayer, VerificationOutcome,
    VerificationRecord, VerificationStatus, VerificationStatusParseError, Verifier,
    VerifierParseError, 语义核验结论,
};
