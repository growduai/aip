//! v-people 领域模型。
//!
//! 本层定义人格、知识、记忆、任务、产物等核心概念，以及运行时与存储
//! 之间依赖的仓储接口。约束见 `docs/kernel.md` §8.1 —— 本层不依赖界面框架，
//! 也不直接依赖任何具体模型供应商。

pub mod artifact;
pub mod content_ir;
pub mod conversation;
pub mod creation;
pub mod events;
pub mod executor;
pub mod expression_asset;
pub mod feedback;
pub mod governance;
pub mod instance;
pub mod knowledge;
pub mod memory;
pub mod persona;
pub mod settings;
pub mod skill;
pub mod ports;
pub mod task;
