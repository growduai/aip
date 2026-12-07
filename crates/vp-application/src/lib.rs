//! v-people 应用编排层。
//!
//! 职责：命令入口、业务编排与跨 Runtime 的工作流。
//! 约束见 `docs/kernel.md` §8.1 —— 本层不直接依赖具体存储实现与 UI 框架。

pub mod commands;
pub mod events;
pub mod services;
pub mod workflows;
