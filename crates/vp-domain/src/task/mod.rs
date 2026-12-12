//! 任务领域模型：生命周期状态机、执行上下文快照与任务步骤。

pub mod context;
pub mod options;
pub mod plan;
pub mod status;
pub mod step;

pub use context::{
    EngineCommitRef, MemorySelection, SkillVersionRef, TaskContextError, TaskContextSnapshot,
    ToolVersionRef, 任务命中,
};
pub use options::{TaskExecutionOptions, TaskOptionsError};
pub use plan::{
    上游闭包, 依赖表, 依赖错误, 后继闭包, 审批决定, 就绪步骤, 计划, 计划审批, 计划步骤, 计划摘要,
    验证依赖,
};
pub use status::{Task, TaskError, TaskStatus, TaskTransitionError};
pub use step::{
    StepStatus, StepStatusParseError, StepTransitionError, TaskStep, TaskStepError, 外部提交键前缀,
};
