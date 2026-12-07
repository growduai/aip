//! 人格运行时：契约加载、约束生成、一致性检查、版本快照。
//!
//! 依据 `docs/kernel.md` §4.1：人格运行时负责契约加载、人格版本解析、
//! 人格约束生成、人格属性优先级处理、人格一致性检查与人格版本快照。
//! 它**不负责**知识检索、记忆提取、直接调用模型与自动发布人格。
//!
//! 运行时不接触具体存储实现，只依赖 `vp_domain::ports` 的仓储接口
//! （`docs/kernel.md` §8.1 约束 3）。

pub mod anchor;
pub mod compare;
pub mod context;
pub mod policy;
pub mod runtime;

pub use anchor::{
    check_drift, check_output, AnchorDrift, ConsistencyReport, ConsistencyViolation, DriftReport,
    PersonaAnchor,
};
pub use compare::{diff, field_value, FieldChange};
pub use context::PersonaRuntimeContext;
pub use policy::{PersonaLoadPolicy, ALWAYS_LOADED, BASELINE};
pub use runtime::{PersonaError, PersonaRuntime};
