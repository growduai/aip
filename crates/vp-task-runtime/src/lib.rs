//! 任务运行时：生命周期状态机、步骤管理、持久化、恢复。
//!
//! 依据 `docs/kernel.md` §4.7：任务运行时负责创建与调度任务、维护 12 态状态机、
//! 管理步骤、持久化、启动时扫描恢复、以及取消、暂停与重试。
//!
//! 本层只依赖 `vp_domain::ports` 里的仓储接口，不依赖任何具体存储实现
//! （`docs/kernel.md` §8.1 约束 3）。

pub mod lifecycle;
pub mod recovery;

pub use lifecycle::{TaskRuntime, TaskRuntimeError};
pub use recovery::{decide_recovery, scan_recoverable, RecoveryDecision};
