//! 表达运行时：模态适配、产物落盘、溯源记录。
//!
//! 依据 `docs/kernel.md` §4.5：表达运行时负责选择模态适配器、把执行上下文投影为
//! 具体模态的输入、调用 Provider 生成内容、产物落盘到本地资产目录、
//! 记录 Artifact 与 Provenance，并在产物生成后做身份一致性检查。
//!
//! **表达运行时不定义人格**，只消费调用方给的（已冻结的）执行上下文。
//! 它只依赖 `vp_domain::ports` 里的仓储接口，不依赖具体存储实现
//! （`docs/kernel.md` §8.1 约束 3）。

pub mod adapters;
pub mod png;
pub mod runtime;
pub mod wav;

pub use runtime::{
    AssetBundle, ExpressionError, ExpressionOutcome, ExpressionRequest, ExpressionRuntime,
    ModalityAdapter, RenderContext,
};
