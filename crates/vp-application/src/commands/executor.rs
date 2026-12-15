//! 执行器命令：批准与对外动作。
//!
//! 依据 `docs/kernel.md` §2.9.1：有外部副作用的动作必须有人点头。
//!
//! **批准是一次性的**：批准「发这一篇」不等于「批准以后都发」，
//! 用掉的批准不能复用（`executor_approvals.consumed_at`）。
//!
//! **发布是产物级动作**：用户在作品上点「发到公众号」→ 确认 → 执行。
//! 不是聊天里的一句话——文本只能说「我要发」，不能自己发。
//!
//! 五道闸的编排规则在 `vp_application::services::executor`；
//! 这一层只做两件事：装配依赖、把结果摆成前后端之间的词汇。

use std::path::PathBuf;

use vp_agent_runtime::{ExecutionRequest, Tool, ToolContext};
use vp_domain::executor::ExecutorApproval;
use vp_domain::ports::{
    ApprovalRepository, ArtifactRepository, AuditRepository, SkillRepository, ToolRepository,
};
use vp_executor_runtime::wechat::{微信配置, 微信公众号通道};

use crate::services::channels::wechat::读限额;
use crate::services::executor::{执行器工具, 批准确认闸, 记批准};

/// 微信公众号的发布凭据。
///
/// 凭据由桌面层读（凭据文件、钥匙串），命令层只拿得到值——
/// 密钥不进数据库、不进日志、不进错误信息（`docs/kernel.md` §11）。
pub struct 微信发布凭据 {
    /// 公众号的 AppID。
    pub app_id: Option<String>,
    /// 公众号的 AppSecret。
    pub app_secret: Option<String>,
    /// 封面素材的 media_id。
    ///
    /// 草稿必须有封面（微信的 `draft/add` 要求 `thumb_media_id`）。
    pub thumb_media_id: Option<String>,
}

/// 执行器命令：批准。
///
/// 只拿批准仓储：写一条批准不需要锁住别的仓储。
pub struct 执行器命令<'a> {
    approvals: &'a dyn ApprovalRepository,
    /// 当前数字人。
    person_id: String,
}

impl<'a> 执行器命令<'a> {
    /// 造一个执行器命令。
    pub fn new(approvals: &'a dyn ApprovalRepository, person_id: &str) -> Self {
        Self {
            approvals,
            person_id: person_id.to_string(),
        }
    }

    /// 批准一个对外动作。
    ///
    /// 界面上确认之后调它：写一条批准，执行器下次跑这一件事就放行。
    pub fn 批准对外动作(
        &self,
        channel_id: &str,
        subject_id: &str,
        approved_by: &str,
    ) -> Result<String, String> {
        if channel_id.trim().is_empty() || subject_id.trim().is_empty() {
            return Err("批准要指明是哪个通道、哪一件事".to_string());
        }
        记批准(
            self.approvals,
            &self.person_id,
            channel_id,
            subject_id,
            approved_by,
        )
        .map_err(|错误| 错误.to_string())
    }

    /// 列一件事的批准记录（批准留痕的查询口，`docs/ui.md` §发布到渠道）。
    ///
    /// **留痕要能翻回去看**：「批准了什么、谁批的、什么时候批的、
    /// 用掉没有」——只会记不会查的账，等于没让人核对过。
    /// 用掉的批准不是敏感信息（它只是说明这次发布已经发生）。
    pub fn 批准记录(
        &self,
        channel_id: &str,
        subject_id: &str,
    ) -> Result<Vec<批准记录Dto>, String> {
        if channel_id.trim().is_empty() || subject_id.trim().is_empty() {
            return Err("查批准记录要指明是哪个通道、哪一件事".to_string());
        }
        let 记录 = self
            .approvals
            .list_subject_approvals(&self.person_id, channel_id, subject_id, 20)
            .map_err(|错误| 错误.to_string())?;
        Ok(记录
            .into_iter()
            .map(|一条| 批准记录Dto {
                approval_id: 一条.approval_id,
                channel_id: 一条.channel_id,
                subject_id: 一条.subject_id,
                approved_by: 一条.approved_by,
                approved_at: 一条.approved_at.to_rfc3339(),
                consumed: 一条.consumed_at.is_some(),
            })
            .collect())
    }
}

/// 一条批准记录（前后端之间的词汇，字段名用英文）。
#[derive(Debug, Clone, serde::Serialize)]
pub struct 批准记录Dto {
    /// 批准标识。
    pub approval_id: String,
    /// 批准了哪个通道。
    pub channel_id: String,
    /// 批准的是哪件事。
    pub subject_id: String,
    /// 谁批的。
    pub approved_by: String,
    /// 什么时候批的。
    pub approved_at: String,
    /// 用掉没有（发布发生后批准被消耗）。
    pub consumed: bool,
}

/// 发布命令：把产物发进对外通道。
///
/// 依赖一次带齐：发布要过权限、配额、确认、时限、审计五道闸
/// （`docs/kernel.md` §2.9.1），每道闸各要一个仓储。
pub struct 发布命令<'a> {
    artifacts: &'a dyn ArtifactRepository,
    tools: &'a dyn ToolRepository,
    skills: &'a dyn SkillRepository,
    audits: &'a dyn AuditRepository,
    approvals: &'a dyn ApprovalRepository,
    /// 当前数字人。
    person_id: String,
    /// aid 仓：微信的限额声明在那儿（`platforms/wechat/capability.toml`）。
    ///
    /// **发布要认得 aid 仓**：微信的标题、正文、摘要各有多长，
    /// 是 aid 声明的能力——平台不自己写死一份
    /// （`docs/kernel.md` §2.12.6「发到微信的限额只有一处」）。
    aid仓: PathBuf,
}

impl<'a> 发布命令<'a> {
    /// 造一个发布命令。
    pub fn new(
        artifacts: &'a dyn ArtifactRepository,
        tools: &'a dyn ToolRepository,
        skills: &'a dyn SkillRepository,
        audits: &'a dyn AuditRepository,
        approvals: &'a dyn ApprovalRepository,
        person_id: &str,
        aid仓: PathBuf,
    ) -> Self {
        Self {
            artifacts,
            tools,
            skills,
            audits,
            approvals,
            person_id: person_id.to_string(),
            aid仓,
        }
    }

    /// 把一件产物发进微信公众号的草稿箱。
    pub fn 发布到微信(
        &self,
        artifact_id: &str,
        凭据: &微信发布凭据,
    ) -> Result<String, String> {
        let Some(产物) = self
            .artifacts
            .load_artifact(artifact_id)
            .map_err(|错误| 错误.to_string())?
        else {
            return Err(format!("找不到这个产物：{artifact_id}"));
        };

        let (Some(app_id), Some(app_secret), Some(封面)) = (
            凭据.app_id.clone(),
            凭据.app_secret.clone(),
            凭据.thumb_media_id.clone(),
        ) else {
            return Err(
                "微信公众号没配全：在凭据文件的 [wechat] 段填 app_id、app_secret、thumb_media_id"
                    .to_string(),
            );
        };

        // 正文在产物文件里，不在字段里（`docs/ui.md` §5.6：产物一律存在资产目录）。
        let 字节 = std::fs::read(&产物.path).map_err(|错误| format!("读取产物失败：{错误}"))?;
        let 正文 = String::from_utf8_lossy(&字节).to_string();
        let 标题 = 产物.title.clone().unwrap_or_else(|| "未命名".to_string());

        // **限额照 aid 声明的来**：读不到就当场说清，
        // 不拿一份写死的数字顶上（`docs/kernel.md` §2.12.6）。
        let 限额 = 读限额(&self.aid仓)?;

        // 输入里带上 subject_id——批准是对着这一篇点的。
        let 输入 = serde_json::json!({
            "subject_id": artifact_id,
            "title": 标题,
            "content": 正文,
        })
        .to_string();

        let 通道 = 微信公众号通道::new(微信配置::new(app_id, app_secret, 封面, 限额));

        let 闸 = 批准确认闸::new(self.approvals);
        let 工具 = 执行器工具::new(Box::new(通道))
            .with_registry(self.tools)
            .with_skills(self.skills)
            .with_audit(self.audits)
            .with_approval(&闸)
            .with_approvals(self.approvals);

        // 执行器要一个执行上下文；这里没有任务，用一个最小的。
        let 请求 = ExecutionRequest {
            person_id: self.person_id.clone(),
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
            content_ir_id: None,
            plan_override: None,
        };

        let 人格上下文 = vp_persona_runtime::context::PersonaRuntimeContext {
            persona_id: self.person_id.clone(),
            persona_release_id: String::new(),
            contract: vp_domain::persona::PersonaContract {
                schema_version: "1.0".to_string(),
                person_id: self.person_id.clone(),
                ..Default::default()
            },
            loaded_fields: Vec::new(),
            redlines: Vec::new(),
        };

        let 上下文 = ToolContext {
            request: &请求,
            persona: &人格上下文,
            history: &[],
            claim_refs: &[],
            system_prompt: "",
        };

        let 结果 = 工具
            .invoke(&输入, &上下文)
            .map_err(|错误| 错误.to_string())?;
        Ok(发布结果文案(&结果.output))
    }
}

/// 把通道的输出摆成界面上能直接看的一句话。
///
/// **「未知」不是失败**：建草稿的请求可能已经到微信了
/// （`docs/kernel.md` §2.9.1 批准那节）。通道把这种结果回报成
/// `{"status":"unknown","message":…}`——界面得说清「结果不确定，
/// 先去看草稿箱」，而不是甩一段 JSON，更不是让人直接重发
/// （重发要重新点头）。
pub fn 发布结果文案(output: &str) -> String {
    let 值: Option<serde_json::Value> = serde_json::from_str(output.trim()).ok();
    let 是未知 = 值
        .as_ref()
        .and_then(|值| 值.get("status"))
        .and_then(|状态| 状态.as_str())
        == Some("unknown");
    if !是未知 {
        return output.to_string();
    }
    let 说明 = 值
        .and_then(|值| {
            值.get("message")
                .and_then(|说明| 说明.as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "这次发布没能记下结果".to_string());
    format!(
        "这次发布结果不确定：{说明}\n\n\
         先去公众号后台的草稿箱看看有没有这一篇，再决定要不要重发——重发要重新确认。"
    )
}

/// 往工具注册表里种下发布通道。
///
/// **发布通道不进内置工具目录**：技能的工作流引用它会被工作流检查早失败
/// 拦下——发布是产物级动作，由人在界面上发起（`docs/kernel.md` §2.9.1）。
///
/// **但它要在注册表里**：执行器的权限闸查的就是注册表（注册表是用户
/// 改过的地方）。注册表里有它、权限是 `publish`，发布才跑得起来。
///
/// 幂等：已经种过就不覆盖——用户改过的权限不能被下次启动盖回去。
pub fn 种下发布通道<R: ToolRepository>(仓储: &R) -> Result<(), String> {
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

/// 建一条批准（给测试与将来的其他入口用）。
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
