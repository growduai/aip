//! 命令层：前后端之间的业务入口。
//!
//! 这一层回答「前端能调什么、传什么、拿到什么」——命令与它的 DTO。
//! 依据 `docs/kernel.md` §9：前端不直接调用各个 Runtime 的内部实现，
//! 业务能力统一从这里暴露。
//!
//! **这一层不依赖界面框架，也不依赖具体存储实现**：
//! 仓储走 `vp_domain::ports` 的接口，具体实现由桌面壳这个组合根注入
//! （`docs/kernel.md` §8.1 约束 3）。
//!
//! 桌面壳里的 `#[tauri::command]` 只是适配：取状态、装配依赖、转发。
//! 真正的业务规则住在这里——这样前端改了界面，后端的验收判据不用动；
//! 后端加了能力，前端只多认一个契约。
//!
//! ## 命名
//!
//! DTO 的类型名沿用既有拼法（`PersonaDetail`、`ToolDto`……）——
//! 它们是前后端之间的词汇，改名会连着改契约。
//! 命令结构与命令方法用中文标识符，与仓库其余部分一致。

pub mod backup;
pub mod chat;
pub mod creation;
pub mod diagnostics;
pub mod engine;
pub mod executor;
pub mod governance;
pub mod help;
pub mod home;
pub mod instance;
pub mod knowledge;
pub mod memory;
pub mod memory_extract;
pub mod persona;
pub mod settings;
pub mod setup;
pub mod skill;
pub mod studio;
pub mod task;
pub mod tool;

/// 命令层的通用错误。
///
/// 一个命令可能要同时经手仓储错误与编排错误；把它们收进一个枚举，
/// 桌面壳那边只要一句 `map_err(|e| e.to_string())` 就能转成前端可读的串。
#[derive(Debug, thiserror::Error)]
pub enum 命令错误 {
    /// 仓储读写失败。
    #[error("仓储操作失败：{0}")]
    仓储(#[from] vp_domain::ports::RepositoryError),

    /// 业务规则不满足。`{0}` 要说清怎么办，不能只说「不行」。
    #[error("{0}")]
    业务(String),

    /// 底层存储出错。
    #[error("存储出错：{0}")]
    存储(String),
}

impl 命令错误 {
    /// 业务规则不满足时用这个。
    pub fn 业务(message: impl Into<String>) -> Self {
        Self::业务(message.into())
    }
}
