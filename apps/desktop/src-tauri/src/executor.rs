//! 执行器命令：批准与对外动作。
//!
//! 依据 `kernel.md` §2.9.1：有外部副作用的动作必须有人点头。
//!
//! **批准是一次性的**：批准「发这一篇」不等于「批准以后都发」，
//! 用掉的批准不能复用（`executor_approvals.consumed_at`）。
//!
//! **发布是产物级动作**：用户在作品上点「发到公众号」→ 确认 → 执行。
//! 不是聊天里的一句话——文本只能说「我要发」，不能自己发。

use tauri::State;
use vp_application::services::executor::{
    执行器工具, 批准确认闸, 记批准,
};
use vp_domain::executor::ExecutorApproval;
use vp_domain::ports::ArtifactRepository;
use vp_executor_runtime::wechat::{微信配置, 微信公众号通道};
use vp_agent_runtime::Tool;
use vp_executor_runtime::通道错误;

use crate::AppState;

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
    if channel_id.trim().is_empty() || subject_id.trim().is_empty() {
        return Err("批准要指明是哪个通道、哪一件事".to_string());
    }
    let 批准仓储 = state.approvals.lock().map_err(|_| "批准仓储不可用".to_string())?;
    记批准(
        &*批准仓储,
        &state.instance.person_id,
        channel_id,
        subject_id,
        approved_by,
    )
    .map_err(|错误| 错误.to_string())
}

/// 往工具注册表里种下发布通道。
///
/// **发布通道不进内置工具目录**：技能的工作流引用它会被工作流检查早失败
/// 拦下——发布是产物级动作，由人在界面上发起（`kernel.md` §2.9.1）。
///
/// **但它要在注册表里**：执行器的权限闸查的就是注册表（注册表是用户
/// 改过的地方）。注册表里有它、权限是 `publish`，发布才跑得起来。
///
/// 幂等：已经种过就不覆盖——用户改过的权限不能被下次启动盖回去。
pub fn 种下发布通道<R: vp_domain::ports::ToolRepository>(
    仓储: &R,
) -> Result<(), String> {
    let 工具标识 = vp_domain::skill::tool::微信公众号工具名;
    if 仓储
        .load_tool(工具标识)
        .map_err(|错误| 错误.to_string())?
        .is_some()
    {
        return Ok(());
    }
    let 工具 = vp_domain::skill::tool::Tool::new(
        工具标识,
        "公众号草稿箱",
        "把文章写进微信公众号的草稿箱",
        r#"["publish"]"#,
    )
    .map_err(|错误| 错误.to_string())?;
    仓储.save_tool(&工具).map_err(|错误| 错误.to_string())?;

    let 版本 = vp_domain::skill::tool::ToolVersion::new(
        format!("{工具标识}-v1.0.0"),
        工具标识,
        "1.0.0",
    )
    .map_err(|错误| 错误.to_string())?;
    仓储.save_version(&版本).map_err(|错误| 错误.to_string())?;
    Ok(())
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
    let 产物仓储 = state
        .artifacts
        .lock()
        .map_err(|_| "产物仓储不可用".to_string())?;
    let Some(产物) = 产物仓储
        .load_artifact(artifact_id)
        .map_err(|错误| 错误.to_string())?
    else {
        return Err(format!("找不到这个产物：{artifact_id}"));
    };

    let 凭据 = crate::credentials::读凭据(&crate::credentials::默认路径().unwrap_or_default())
        .0;
    let (Some(app_id), Some(app_secret), Some(封面)) = (
        凭据.wechat.app_id.clone(),
        凭据.wechat.app_secret.clone(),
        凭据.wechat.thumb_media_id.clone(),
    ) else {
        return Err(
            "微信公众号没配全：在凭据文件的 [wechat] 段填 app_id、app_secret、thumb_media_id"
                .to_string(),
        );
    };

    // 正文在产物文件里，不在字段里（`ui.md` §5.6：产物一律存在资产目录）。
    let 字节 = std::fs::read(&产物.path).map_err(|错误| format!("读取产物失败：{错误}"))?;
    let 正文 = String::from_utf8_lossy(&字节).to_string();
    let 标题 = 产物.title.clone().unwrap_or_else(|| "未命名".to_string());

    // 输入里带上 subject_id——批准是对着这一篇点的。
    let 输入 = serde_json::json!({
        "subject_id": artifact_id,
        "title": 标题,
        "content": 正文,
    })
    .to_string();

    let 通道 = 微信公众号通道::new(微信配置::new(app_id, app_secret, 封面));

    let 工具仓储 = state.tools.lock().map_err(|_| "工具仓储不可用".to_string())?;
    let 技能仓储 = state.skills.lock().map_err(|_| "技能仓储不可用".to_string())?;
    let 审计仓储 = state.audits.lock().map_err(|_| "审计仓储不可用".to_string())?;
    let 批准仓储 = state.approvals.lock().map_err(|_| "批准仓储不可用".to_string())?;

    let 闸 = 批准确认闸::new(&*批准仓储);
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&*工具仓储)
        .with_skills(&*技能仓储)
        .with_audit(&*审计仓储)
        .with_approval(&闸)
        .with_approvals(&*批准仓储);

    // 执行器要一个执行上下文；这里没有任务，用一个最小的。
    let 请求 = vp_agent_runtime::ExecutionRequest {
        person_id: state.instance.person_id.clone(),
        task_id: format!("publish-{artifact_id}"),
        task_type: "publish".to_string(),
        user_request: 输入.clone(),
        persona_release_id: None,
        knowledge_snapshot_id: String::new(),
        prompt_template_version: "publish-v1".to_string(),
        provider_id: "wechat".to_string(),
        model_id: "wechat.draft".to_string(),
        model_version: None,
        parameters: Default::default(),
        memory_selection: Vec::new(),
        knowledge_scope: Vec::new(),
        memory_context: Vec::new(),
        skill_versions: Vec::new(),
        tool_versions: Vec::new(),
        privacy_policy_version: "privacy-v1".to_string(),
        plan_override: None,
    };

    let 人格上下文 = vp_persona_runtime::context::PersonaRuntimeContext {
        persona_id: state.instance.person_id.clone(),
        persona_release_id: String::new(),
        contract: vp_domain::persona::PersonaContract {
            schema_version: "1.0".to_string(),
            person_id: state.instance.person_id.clone(),
            ..Default::default()
        },
        loaded_fields: Vec::new(),
        redlines: Vec::new(),
    };

    let 上下文 = vp_agent_runtime::ToolContext {
        request: &请求,
        persona: &人格上下文,
        history: &[],
        claim_refs: &[],
        system_prompt: "",
    };

    let 结果 = 工具
        .invoke(&输入, &上下文)
        .map_err(|错误| 错误.to_string())?;
    Ok(结果.output)
}

/// 建一条批准（给测试与将来的其他入口用）。
#[allow(dead_code)]
pub fn 造批准(
    标识: &str,
    数字人: &str,
    通道: &str,
    主体: &str,
    谁批的: &str,
) -> ExecutorApproval {
    ExecutorApproval::new(
        标识,
        数字人,
        通道,
        主体,
        谁批的,
        chrono::Utc::now(),
    )
}

/// 通道错误转可读消息。
#[allow(dead_code)]
fn 转消息(错误: 通道错误) -> String {
    错误.to_string()
}
