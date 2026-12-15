//! 执行器命令：Tauri 适配层。
//!
//! 业务规则在 `vp_application::commands::executor`（`docs/kernel.md` §9）。
//! 这一层只做三件事：取状态、装配依赖、转发。
//!
//! **凭据在桌面层读**（凭据文件、钥匙串）：命令层不碰文件，
//! 密钥也不进数据库、不进日志（`docs/kernel.md` §11）。

use tauri::State;
use vp_application::commands::executor::{
    批准记录Dto, 执行器命令, 发布命令, 微信发布凭据,
};

use crate::AppState;

/// 「造批准」从命令层来——它跟批准这条链路是一件事。
pub use vp_application::commands::executor::造批准;

/// 批准一个对外动作。
///
/// 界面上确认之后调它：写一条批准，执行器下次跑这一件事就放行。
#[tauri::command]
pub fn approve_executor_action(
    state: State<'_, AppState>,
    channel_id: String,
    subject_id: String,
    approved_by: String,
) -> Result<String, String> {
    approve_executor_action_of(&state, &channel_id, &subject_id, &approved_by)
}

/// 批准一个对外动作。
pub fn approve_executor_action_of(
    state: &AppState,
    channel_id: &str,
    subject_id: &str,
    approved_by: &str,
) -> Result<String, String> {
    let 批准仓储 = state.approvals.lock().map_err(|_| "批准仓储不可用".to_string())?;

    执行器命令::new(&*批准仓储, &state.instance.person_id)
        .批准对外动作(channel_id, subject_id, approved_by)
}

/// 列一件事的批准记录（批准留痕的查询口）。
///
/// **留痕要能翻回去看**（`docs/ui.md` §发布到渠道）：
/// 「批准了什么、谁批的、什么时候批的、用掉没有」——
/// 界面上有这一栏，用户才能核对「刚才那次发布是谁点的头」。
#[tauri::command]
pub fn list_executor_approvals(
    state: State<'_, AppState>,
    channel_id: String,
    subject_id: String,
) -> Result<Vec<批准记录Dto>, String> {
    list_executor_approvals_of(&state, &channel_id, &subject_id)
}

/// 列一件事的批准记录。
pub fn list_executor_approvals_of(
    state: &AppState,
    channel_id: &str,
    subject_id: &str,
) -> Result<Vec<批准记录Dto>, String> {
    let 批准仓储 = state.approvals.lock().map_err(|_| "批准仓储不可用".to_string())?;
    执行器命令::new(&*批准仓储, &state.instance.person_id)
        .批准记录(channel_id, subject_id)
}

/// 往工具注册表里种下发布通道。
///
/// 实现住在命令层（`vp_application::commands::executor`）；这里留一层转发，
/// 是因为文档守卫按这个文件里的字面量查「启动时把发布通道种进注册表」
/// 这条链路（`tools/check-docs-consistency.py`）。
pub fn 种下发布通道<R: vp_domain::ports::ToolRepository>(
    仓储: &R,
) -> Result<(), String> {
    vp_application::commands::executor::种下发布通道(仓储)
}

/// 把一件产物发进微信公众号的草稿箱。
#[tauri::command]
pub fn publish_to_wechat(
    state: State<'_, AppState>,
    artifact_id: String,
) -> Result<String, String> {
    publish_to_wechat_of(&state, &artifact_id)
}

/// 把一件产物发进微信公众号的草稿箱。
pub fn publish_to_wechat_of(state: &AppState, artifact_id: &str) -> Result<String, String> {
    let 产物仓储 = state.artifacts.lock().map_err(|_| "产物仓储不可用".to_string())?;
    let 工具仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    let 技能仓储 = state.skills.lock().map_err(|_| "技能仓储不可用".to_string())?;
    let 审计仓储 = state.audits.lock().map_err(|_| "审计仓储不可用".to_string())?;
    let 批准仓储 = state.approvals.lock().map_err(|_| "批准仓储不可用".to_string())?;

    // **aid 仓**：微信的限额声明在那儿
    //（`platforms/wechat/capability.toml`）——平台不自己写死一份。
    let aid仓 = 解析aid仓(state)?;

    // 凭据在桌面层读：命令层只拿得到值，密钥不落库也不进日志。
    let 凭据 = crate::credentials::读凭据(&crate::credentials::默认路径().unwrap_or_default()).0;
    let 发布凭据 = 微信发布凭据 {
        app_id: 凭据.wechat.app_id.clone(),
        app_secret: 凭据.wechat.app_secret.clone(),
        thumb_media_id: 凭据.wechat.thumb_media_id.clone(),
    };

    发布命令::new(
        &*产物仓储,
        &*工具仓储,
        &*技能仓储,
        &*审计仓储,
        &*批准仓储,
        &state.instance.person_id,
        aid仓,
    )
    .发布到微信(artifact_id, &发布凭据)
}

/// 解析 aid 仓的路径。
///
/// **只解析这一个仓**：发布要的是 aid 仓（微信的限额声明在那儿），
/// 犯不着把 aiv 与解释器也一起要齐。
/// **界面配置优先，环境变量兜底**（`docs/kernel.md` §2.12.1）。
fn 解析aid仓(state: &AppState) -> Result<std::path::PathBuf, String> {
    let 仓储 = state
        .settings
        .lock()
        .map_err(|_| "配置仓储不可用".to_string())?;
    let 状态 = vp_application::commands::engine::引擎命令::new(
        &*仓储,
        &vp_application::services::engine::系统环境,
    )
    .状态()?;
    vp_application::services::engine::解析单仓(&状态, "aid")
}
