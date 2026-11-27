//! 任务领域模型：生命周期状态机与执行上下文快照。

pub mod context;
pub mod status;

pub use context::{
    MemorySelection, SkillVersionRef, TaskContextError, TaskContextSnapshot, ToolVersionRef,
};
pub use status::{Task, TaskError, TaskStatus, TaskTransitionError};
