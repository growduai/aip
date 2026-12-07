//! 治理运行时：反馈分类、变更提案、评测、审批、发布、回滚、漂移检查。
//!
//! 依据 `docs/kernel.md` §4.6：治理运行时负责这十件事。
//! 这一层只做判断与编排，不碰界面，也不直接依赖具体存储
//! ——仓储接口在 `vp_domain::ports` 里。

pub mod candidate;
pub mod classify;
pub mod drift;
pub mod evaluation;
pub mod gate;
pub mod proposal;
pub mod workflow;

pub use classify::{反馈分类器, 判定依据, 分类结果};
pub use candidate::{构建候选人格, 候选构建错误};
pub use drift::{检查漂移, 漂移档位, 漂移结论};
pub use evaluation::{评测, 评测输入};
pub use gate::{判定门禁, 门禁报告, 门禁项};
pub use proposal::{从反馈构建提案, 从反馈生成提案, 提案构建错误};
pub use workflow::{检查工作流, 工作流结论};
