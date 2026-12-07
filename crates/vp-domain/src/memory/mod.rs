//! 记忆领域模型：分类、状态机、条目与事件。
//!
//! 依据 `docs/kernel.md` §2.2：记忆是「我经历过什么」，与知识（事实）与人格（规范）
//! 分开；自动提取允许，**自动写入必须经人工确认**（`docs/kernel.md` §2.2.5）。

pub mod filter;
pub mod item;
pub mod kind;
pub mod status;

pub use filter::MemoryFilter;
pub use item::{
    MemoryEvent, MemoryEventType, MemoryItem, MemoryItemError, MemorySource,
};
pub use kind::{MemoryKind, MemoryKindParseError};
pub use status::{MemoryStatus, MemoryStatusParseError};

// 敏感级别是知识与记忆共用的属性，取值相同。
pub use crate::knowledge::{Sensitivity, SensitivityParseError};
