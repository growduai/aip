//! 记忆运行时：候选提取、人工确认写入、上下文选择。
//!
//! 依据 `docs/kernel.md` §2.2.5：记忆的自动提取允许，**自动写入必须经人工确认**，
//! 因此候选与确认是两条分开的路。
//!
//! 依据 `docs/kernel.md` §2.2.2：记忆不承载可独立核验的外部事实，
//! 这类内容由分类器标出来之后走知识库。
//!
//! 运行时只依赖 `vp_domain::ports` 里的仓储接口，不接触具体存储实现
//! （`docs/kernel.md` §8.1 约束 3）。

pub mod conflict;
pub mod extract;
pub mod runtime;

pub use conflict::{detect_conflicts, detect_pair, ConflictKind, MemoryConflict};
pub use extract::{MemoryCandidate, 提取候选};
pub use runtime::{MemoryError, MemoryExtraction, MemoryProposal, MemoryRuntime, MemoryTriage};
