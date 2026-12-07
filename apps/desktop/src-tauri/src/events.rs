//! 事件发布：把编排层的事件送到界面上。
//!
//! 依据 `docs/kernel.md` §9.2：长任务不能依赖一次 Command 同步返回结果，
//! 过程靠事件说。
//!
//! **事件只负责通知**（`docs/kernel.md` §2.6.3）：发不出去不算失败，
//! 真正要紧的状态已经落库了。

use tauri::{AppHandle, Emitter};
use vp_application::events::{事件发布器, 领域事件};

/// 用 Tauri 的 `emit` 发事件。
///
/// 编排层只认 `事件发布器` 这个接口；事件怎么送到界面上，
/// 是这一层的事（`docs/kernel.md` §8.1 约束 1：领域与编排层不碰界面框架）。
pub struct Tauri事件发布器 {
    app: AppHandle,
}

impl Tauri事件发布器 {
    /// 绑定一个应用句柄。
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl 事件发布器 for Tauri事件发布器 {
    fn 发布(&self, 事件: &领域事件) {
        // 发不出去不该把命令搞崩：事件只是通知，状态已经在库里了。
        let _ = self.app.emit(事件.名字, &事件.载荷);
    }
}
