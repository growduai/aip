//! v-people 存储适配层。
//!
//! 本层是唯一允许直接依赖数据库驱动与文件系统的 crate（`docs/kernel.md` §8.1 约束 5）。
//! 运行时通过 `vp-domain` 定义的仓储接口访问数据，不直接依赖本层。

pub mod backup;
pub mod bootstrap;
pub mod diagnostics;
pub mod error;
pub mod instance_lock;
pub mod repository;
pub mod setup;
pub mod sqlite;

pub use error::StorageError;
