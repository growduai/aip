//! 智能体运行时：任务规划、工具调用、多步执行、上下文管理。
//!
//! 依据 `docs/kernel.md` §4.2：智能体运行时负责理解用户任务、任务规划、工具调用、
//! 多步骤执行、上下文管理、输出生成与任务恢复。
//!
//! **智能体运行时必须通过人格运行时获取人格上下文，不能自行构造另一套人格定义。**
//! 本层只依赖 `vp_domain::ports` 里的仓储接口，不依赖具体存储实现
//! （`docs/kernel.md` §8.1 约束 3）。

pub mod plan;
pub mod prompt;
pub mod runtime;
pub mod tools;

pub use plan::{PlanStep, Planner, StandardPlanner, TaskPlan};
pub use prompt::system_prompt;
pub use runtime::{AgentError, AgentRuntime, ExecutionOutcome, ExecutionRequest};
pub use tools::{Tool, ToolContext, ToolError, ToolOutput};
