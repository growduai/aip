//! 诊断与日志命令：Tauri 适配层。
//!
//! 规则在 `vp_application::commands::diagnostics`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。

use tauri::State;
use vp_provider::adapter::ModelAdapter;

use crate::AppState;

/// 诊断报告与日志条目从命令层来——它们是前后端之间的词汇。
pub use vp_application::commands::diagnostics::{DiagnosticReportDto, LogEntryDto};

/// 出一份诊断报告。
#[tauri::command]
pub fn get_diagnostics(state: State<'_, AppState>) -> Result<DiagnosticReportDto, String> {
    get_diagnostics_of(&state)
}

/// 出一份诊断报告。
pub fn get_diagnostics_of(state: &AppState) -> Result<DiagnosticReportDto, String> {
    vp_application::commands::diagnostics::诊断命令::new(&state.maintenance)
        .出报告(env!("CARGO_PKG_VERSION"), state.provider.provider_id())
}

/// 列出最近的日志。
#[tauri::command]
pub fn list_logs(state: State<'_, AppState>, limit: Option<usize>) -> Result<Vec<LogEntryDto>, String> {
    list_logs_of(&state, limit.unwrap_or(100))
}

/// 列出最近的日志。
pub fn list_logs_of(state: &AppState, limit: usize) -> Result<Vec<LogEntryDto>, String> {
    vp_application::commands::diagnostics::诊断命令::new(&state.maintenance).列日志(limit)
}

/// 写一条日志。
pub fn 记日志(state: &AppState, level: &str, message: &str) {
    // 写日志失败不该把应用搞崩：日志是给人看的。
    vp_application::commands::diagnostics::诊断命令::new(&state.maintenance).写日志(level, message);
}
