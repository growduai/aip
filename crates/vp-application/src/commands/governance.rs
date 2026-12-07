//! 治理命令：反馈 → 提案 → 评测 → 审批 → 发布 → 回滚。
//!
//! 覆盖 `docs/ui.md` §4.7 人格进化页，外加漂移检查与审计留痕。
//!
//! 业务规则在 `vp_application::services::governance`；这一层只做两件事：
//! 把运行时结论翻成界面要的载荷，以及补上命令才关心的前提
//! （反馈要指回它来自哪条回复、哪个作品，沉淀技能要读任务与步骤）。
//!
//! 依赖走仓储接口——具体实现由桌面壳这个组合根注入
//! （`docs/kernel.md` §8.1 约束 3）。

use serde::Serialize;
use vp_domain::feedback::{FeedbackCategory, FeedbackEvent, FeedbackSource};
use vp_domain::governance::{
    AuditEvent, ChangeProposal, Evaluation, ProposalOperation, ProposalStatus, ReleaseRecord,
};
use vp_domain::persona::{PersonaContract, PersonaRelease};
use vp_domain::ports::{
    ArtifactRepository, AuditRepository, ConversationRepository, EvaluationRepository,
    FeedbackRepository, PersonaRepository, ProposalRepository, ReleaseRepository,
    SkillRepository, TaskRepository, ToolRepository,
};
use vp_governance_runtime::drift::漂移结论;
use vp_governance_runtime::gate::门禁报告;

use crate::events::{事件名, 事件发布器, 标识事件};
use crate::services::governance::{
    GovernanceError, GovernanceService, 反馈落款, 新建提案请求, 技能发布结果, 通过率与趋势,
};
use crate::services::persona::PersonaService;
use crate::services::task::{TaskService, TaskServiceError};

/// 评测集版本。
///
/// 评测结果要能说清用的是哪一版评测集（`docs/ui.md` §4.7.5）。
const 评测集版本: &str = "suite-v1";

/// 人格进化页的概览。
///
/// 字段名用英文，跟其它页面的载荷保持一致——界面这一侧只有一套命名。
#[derive(Debug, Clone, Serialize)]
pub struct GovernanceOverview {
    /// 当前生效的人格版本。
    pub current_release: Option<String>,
    /// 最近评测的通过率。没评测过就是空。
    pub evaluation_pass_rate: Option<f64>,
    /// 最近评测的通过率趋势，从旧到新。
    pub evaluation_trend: Vec<f64>,
    /// 漂移档位：normal / watch / out_of_bounds。
    pub drift_tier: Option<String>,
    /// 漂移的逐条说明。
    pub drift_details: Vec<String>,
    /// 还在等评测的提案数。
    pub pending_evaluation_proposals: usize,
    /// 在等人工审批的提案数。
    pub pending_approval_proposals: usize,
}

/// 漂移检查结果。
#[derive(Debug, Clone, Serialize)]
pub struct DriftReport {
    /// 档位：normal / watch / out_of_bounds。
    pub tier: String,
    /// 每一条漂移的中文说明。
    pub details: Vec<String>,
    /// 是否阻断自动发布。
    pub blocks_auto_publish: bool,
    /// 身份是否被改动。
    pub identity_changed: bool,
    /// 红线或安全约束是否被削弱。
    pub redline_weakened: bool,
    /// 核心立场是否被削弱或改写。
    pub stance_weakened: bool,
}

impl DriftReport {
    /// 把运行时的漂移结论翻成界面用的载荷。
    fn from_结论(漂移: 漂移结论) -> Self {
        Self {
            tier: 漂移.档位.as_str().to_string(),
            details: 漂移.明细,
            blocks_auto_publish: 漂移.阻断自动发布,
            identity_changed: 漂移.身份被改动,
            redline_weakened: 漂移.红线被削弱,
            stance_weakened: 漂移.立场被削弱,
        }
    }
}

/// 一项发布门禁的结论。
#[derive(Debug, Clone, Serialize)]
pub struct GateItem {
    /// 门禁项：identity_check / redline_check / …
    pub gate: String,
    /// 结论：passed / failed / not_applicable。
    pub outcome: String,
    /// 这一项为什么是这个结论。
    pub detail: String,
}

/// 发布门禁的结论。
#[derive(Debug, Clone, Serialize)]
pub struct GateReport {
    /// 总体结论：passed / failed。
    pub outcome: String,
    /// 是否允许发布。
    pub allows_publish: bool,
    /// 是否允许自动发布。
    pub allows_auto_publish: bool,
    /// 逐项结论。
    pub items: Vec<GateItem>,
}

impl GateReport {
    /// 把运行时的门禁报告翻成界面用的载荷。
    fn from_报告(门禁: 门禁报告) -> Self {
        Self {
            outcome: 门禁.结论.as_str().to_string(),
            allows_publish: 门禁.允许发布,
            allows_auto_publish: 门禁.允许自动发布,
            items: 门禁
                .明细
                .into_iter()
                .map(|项| GateItem {
                    gate: 项.gate.as_str().to_string(),
                    outcome: 项.outcome.as_str().to_string(),
                    detail: 项.说明,
                })
                .collect(),
        }
    }
}

/// 一次评测的结论。
#[derive(Debug, Clone, Serialize)]
pub struct EvaluationOutcome {
    /// 落库的评测记录。
    pub evaluation: Evaluation,
    /// 发布门禁的逐项结论。
    pub gate: GateReport,
    /// 提案应用后的候选人格。
    pub candidate: PersonaContract,
    /// 候选人格相对锚点的漂移。
    pub drift: DriftReport,
}

/// 一次发布的结论。
#[derive(Debug, Clone, Serialize)]
pub struct ReleaseOutcome {
    /// 治理侧的发布记录。
    pub record: ReleaseRecord,
    /// 人格侧的发布版本。
    pub release: PersonaRelease,
    /// 发布时的门禁结论。
    pub gate: GateReport,
}

/// 治理命令的错误。
#[derive(Debug, thiserror::Error)]
pub enum 治理错误 {
    /// 治理编排层不答应。
    #[error("{0}")]
    治理(#[from] GovernanceError),

    /// 任务读不出来：沉淀技能提案要读任务与步骤。
    #[error("{0}")]
    任务(#[from] TaskServiceError),

    /// 前提不成立：找不到回复、找不到作品、内容为空。
    #[error("{0}")]
    业务(String),
}

/// 治理命令要的仓储。
///
/// 打包成一个结构体：仓储越加越多，构造函数的参数列表已经太长
/// （与 `services::governance::治理仓储` 同一理由）。
pub struct 治理仓储<'a> {
    /// 反馈事件仓储：反馈的落点。
    pub feedback: &'a dyn FeedbackRepository,
    /// 变更提案仓储：提案的落点。
    pub proposals: &'a dyn ProposalRepository,
    /// 评测记录仓储：评测的落点。
    pub evaluations: &'a dyn EvaluationRepository,
    /// 审计事件仓储：每一步的留痕。
    pub audits: &'a dyn AuditRepository,
    /// 发布记录仓储：发了哪一版的留痕。
    pub releases: &'a dyn ReleaseRepository,
    /// 人格仓储：治理闭环最终落在人格资产上。
    pub persona: &'a dyn PersonaRepository,
    /// 任务仓储：沉淀技能提案要读任务与步骤。
    pub tasks: &'a dyn TaskRepository,
    /// 技能仓储：技能提案发布时要把技能与版本写进去。
    pub skills: &'a dyn SkillRepository,
    /// 工具注册表：技能的权限从这儿来。
    pub tools: &'a dyn ToolRepository,
    /// 会话仓储：回复反馈要指回它来自哪条回复。
    pub conversations: &'a dyn ConversationRepository,
    /// 产物仓储：作品反馈要指回它来自哪个作品。
    pub artifacts: &'a dyn ArtifactRepository,
}

/// 治理命令。
///
/// 人格进化页的动作都在这里：反馈 → 提案 → 评测 → 审批 → 发布 → 回滚，
/// 外加漂移检查、审计留痕与「这套做法可以沉淀成技能」。
pub struct 治理命令<'a> {
    feedback: &'a dyn FeedbackRepository,
    proposals: &'a dyn ProposalRepository,
    evaluations: &'a dyn EvaluationRepository,
    audits: &'a dyn AuditRepository,
    releases: &'a dyn ReleaseRepository,
    persona: &'a dyn PersonaRepository,
    tasks: &'a dyn TaskRepository,
    skills: &'a dyn SkillRepository,
    tools: &'a dyn ToolRepository,
    conversations: &'a dyn ConversationRepository,
    artifacts: &'a dyn ArtifactRepository,
    person_id: String,
    /// 事件发布口：治理是一个长流程，界面上得看得见它走到哪儿了。
    events: Option<&'a dyn 事件发布器>,
}

impl<'a> 治理命令<'a> {
    /// 造一个治理命令。
    pub fn new(仓储: 治理仓储<'a>, person_id: &str) -> Self {
        Self {
            feedback: 仓储.feedback,
            proposals: 仓储.proposals,
            evaluations: 仓储.evaluations,
            audits: 仓储.audits,
            releases: 仓储.releases,
            persona: 仓储.persona,
            tasks: 仓储.tasks,
            skills: 仓储.skills,
            tools: 仓储.tools,
            conversations: 仓储.conversations,
            artifacts: 仓储.artifacts,
            person_id: person_id.to_string(),
            events: None,
        }
    }

    /// 挂上事件发布口。
    pub fn 挂上事件(mut self, events: &'a dyn 事件发布器) -> Self {
        self.events = Some(events);
        self
    }

    /// 发一条只带标识的事件。
    ///
    /// 发不出去不算失败：治理的结果已经落库了，
    /// 事件只是让界面快一步知道（`docs/kernel.md` §2.6.3）。
    fn 发(&self, 名字: &'static str, id: &str) {
        if let Some(events) = self.events {
            events.发布(&标识事件(名字, id, &self.person_id));
        }
    }

    /// 治理编排服务。
    fn service(&self) -> GovernanceService<'_> {
        GovernanceService::new(
            crate::services::governance::治理仓储 {
                feedback: self.feedback,
                proposals: self.proposals,
                evaluations: self.evaluations,
                audits: self.audits,
                releases: self.releases,
                skills: self.skills,
                tools: self.tools,
            },
            PersonaService::new(self.persona, self.tasks),
        )
    }

    // —— 反馈 ——

    /// 记录一条反馈。
    pub fn 记录反馈(
        &self,
        event_type: &str,
        source: FeedbackSource,
        text: &str,
        actor: Option<&str>,
    ) -> Result<FeedbackEvent, 治理错误> {
        let service = self.service();
        let event_id = format!("feedback-{}", uuid::Uuid::new_v4());

        let 事件 = service.记录反馈(
            &event_id,
            &self.person_id,
            event_type,
            source,
            text,
            反馈落款 {
                actor: actor.map(|a| a.to_string()),
                ..Default::default()
            },
        )?;
        self.发(事件名::收到反馈, &事件.event_id);
        Ok(事件)
    }

    /// 对一条数字人回复提交反馈。
    ///
    /// `docs/ui.md` §4.2.3：每条数字人回复支持有帮助、没有帮助、修改回答、
    /// 加入知识库、生成记忆与提交人格改进建议。这里管的是会产生反馈事件的那几个——
    /// 有帮助 / 没有帮助 / 修改回答 / 提交人格改进建议。
    ///
    /// 反馈要指回它来自哪条回复、哪次任务：不然它就只是一句话，没有出处
    /// （`docs/kernel.md` §2.4.2）。
    pub fn 提交回复反馈(
        &self,
        conversation_id: &str,
        message_id: &str,
        source: FeedbackSource,
        text: &str,
        actor: Option<&str>,
    ) -> Result<FeedbackEvent, 治理错误> {
        let service = self.service();

        // 先找到那条回复：反馈要指回它来自哪次任务。
        let 消息列表 = self
            .conversations
            .list_messages(conversation_id)
            .map_err(|e| 治理错误::业务(e.to_string()))?;
        let 回复 = 消息列表
            .into_iter()
            .find(|m| m.message_id == message_id)
            .ok_or_else(|| 治理错误::业务(format!("找不到这条回复：{message_id}")))?;

        let event_id = format!("feedback-{}", uuid::Uuid::new_v4());
        let 事件 = service.记录反馈(
            &event_id,
            &self.person_id,
            source.as_str(),
            source,
            text,
            反馈落款 {
                actor: actor.map(|a| a.to_string()),
                task_id: 回复.task_id.clone(),
                artifact_id: None,
                persona_release_id: None,
            },
        )?;
        self.发(事件名::收到反馈, &事件.event_id);
        Ok(事件)
    }

    /// 提交对作品的编辑，产生一条反馈事件。
    ///
    /// 依据 `docs/ui.md` §5.6：作品抽屉支持「编辑并生成反馈」。
    /// **编辑不改写原作品**：改写后的内容作为反馈证据留着，
    /// 原作品还在（与对话页「修改回答」同一条道理）。
    pub fn 提交作品反馈(
        &self,
        artifact_id: &str,
        text: &str,
        actor: Option<&str>,
    ) -> Result<FeedbackEvent, 治理错误> {
        let service = self.service();

        // 先找到那个作品：反馈要指回它来自哪次任务。
        let 产物 = self
            .artifacts
            .load_artifact(artifact_id)
            .map_err(|e| 治理错误::业务(e.to_string()))?
            .ok_or_else(|| 治理错误::业务(format!("找不到这个作品：{artifact_id}")))?;

        if text.trim().is_empty() {
            return Err(治理错误::业务("编辑内容不能为空".to_string()));
        }

        let event_id = format!("feedback-{}", uuid::Uuid::new_v4());
        let 事件 = service.记录反馈(
            &event_id,
            &self.person_id,
            "artifact_edited",
            FeedbackSource::ArtifactEdit,
            text,
            反馈落款 {
                actor: actor.map(|a| a.to_string()),
                task_id: 产物.task_id.clone(),
                artifact_id: Some(产物.artifact_id.clone()),
                persona_release_id: None,
            },
        )?;
        self.发(事件名::收到反馈, &事件.event_id);
        Ok(事件)
    }

    /// 列出反馈。给分类就按分类筛。
    pub fn 列出反馈(
        &self,
        categories: &[FeedbackCategory],
    ) -> Result<Vec<FeedbackEvent>, 治理错误> {
        Ok(self.service().列出反馈(&self.person_id, categories)?)
    }

    /// 人工纠正反馈分类。
    pub fn 纠正分类(
        &self,
        event_id: &str,
        category: FeedbackCategory,
        actor: &str,
    ) -> Result<FeedbackEvent, 治理错误> {
        Ok(self.service().纠正分类(event_id, category, actor)?)
    }

    // —— 提案 ——

    /// 从一条反馈生成变更提案。
    pub fn 生成提案(&self, event_id: &str, rationale: &str) -> Result<ChangeProposal, 治理错误> {
        let service = self.service();
        let proposal_id = format!("proposal-{}", uuid::Uuid::new_v4());

        let 提案 = service.生成提案(event_id, &proposal_id, rationale)?;
        self.发(事件名::提案已创建, &提案.proposal_id);
        Ok(提案)
    }

    /// 人工新建一条变更提案。
    pub fn 新建提案(
        &self,
        target: &str,
        operation: ProposalOperation,
        value: &str,
        rationale: &str,
        evidence: Option<&str>,
    ) -> Result<ChangeProposal, 治理错误> {
        let service = self.service();
        let proposal_id = format!("proposal-{}", uuid::Uuid::new_v4());

        let 提案 = service.新建提案(新建提案请求 {
            proposal_id,
            person_id: self.person_id.clone(),
            target: target.to_string(),
            operation,
            value: value.to_string(),
            rationale: rationale.to_string(),
            evidence: evidence.map(|e| e.to_string()),
        })?;
        self.发(事件名::提案已创建, &提案.proposal_id);
        Ok(提案)
    }

    /// 列出变更提案。给状态就按状态筛。
    pub fn 列出提案(
        &self,
        statuses: &[ProposalStatus],
    ) -> Result<Vec<ChangeProposal>, 治理错误> {
        Ok(self.service().列出提案(&self.person_id, statuses)?)
    }

    /// 提交评测：构建候选 → 跑评测 → 判门禁。
    pub fn 提交评测(&self, proposal_id: &str) -> Result<EvaluationOutcome, 治理错误> {
        let service = self.service();
        let evaluation_id = format!("eval-{}", uuid::Uuid::new_v4());

        let 结果 = service.提交评测(proposal_id, &evaluation_id, 评测集版本)?;
        self.发(事件名::评测已完成, &evaluation_id);
        // 这次评测评的是人格候选，所以人格那条线也得说一声
        // （`docs/kernel.md` §14.1：变更提案要过人格评测才能发布）。
        self.发(事件名::人格评测已完成, &evaluation_id);

        Ok(EvaluationOutcome {
            evaluation: 结果.evaluation,
            gate: GateReport::from_报告(结果.门禁),
            candidate: 结果.候选,
            drift: DriftReport::from_结论(结果.漂移),
        })
    }

    /// 审批提案。
    pub fn 审批提案(&self, proposal_id: &str, approver: &str) -> Result<ChangeProposal, 治理错误> {
        Ok(self.service().审批提案(proposal_id, approver)?)
    }

    /// 发布提案。
    pub fn 发布提案(&self, proposal_id: &str) -> Result<ReleaseOutcome, 治理错误> {
        let service = self.service();
        let release_id = format!("release-{}", uuid::Uuid::new_v4());

        let 结果 = service.发布提案(proposal_id, &release_id)?;
        self.发(事件名::版本已发布, &release_id);

        Ok(ReleaseOutcome {
            record: 结果.record,
            release: 结果.release,
            gate: GateReport::from_报告(结果.门禁),
        })
    }

    // —— 评测、发布、回滚 ——

    /// 列出评测记录。
    pub fn 列出评测(&self) -> Result<Vec<Evaluation>, 治理错误> {
        Ok(self.service().列出评测(&self.person_id)?)
    }

    /// 列出发布记录。
    pub fn 列出发布(&self) -> Result<Vec<ReleaseRecord>, 治理错误> {
        Ok(self.service().列出发布(&self.person_id)?)
    }

    /// 回滚到历史版本。
    pub fn 回滚发布(
        &self,
        target_release_id: &str,
        approved_by: &str,
        evaluation_id: &str,
    ) -> Result<PersonaRelease, 治理错误> {
        let 版本 = self
            .service()
            .回滚发布(target_release_id, approved_by, evaluation_id)?;
        self.发(事件名::版本已回滚, &版本.release_id);
        Ok(版本)
    }

    // —— 漂移与审计 ——

    /// 当前生效版本相对锚点的漂移。
    pub fn 漂移检查(&self) -> Result<DriftReport, 治理错误> {
        let 漂移 = self.service().漂移检查(&self.person_id)?;
        Ok(DriftReport::from_结论(漂移))
    }

    /// 列出审计事件。
    pub fn 列出审计(&self) -> Result<Vec<AuditEvent>, 治理错误> {
        Ok(self.service().列出审计(&self.person_id)?)
    }

    /// 人格进化页的概览。
    pub fn 概览(&self) -> Result<GovernanceOverview, 治理错误> {
        let service = self.service();

        let 评测 = service.列出评测(&self.person_id)?;
        let 提案 = service.列出提案(&self.person_id, &[])?;

        let (通过率, 趋势) = 通过率与趋势(&评测);

        let 漂移 = service.漂移检查(&self.person_id).ok();
        let 当前版本 = service
            .当前发布版本(&self.person_id)
            .ok()
            .flatten()
            .map(|r| r.release_id);

        Ok(GovernanceOverview {
            current_release: 当前版本,
            evaluation_pass_rate: 通过率,
            evaluation_trend: 趋势,
            drift_tier: 漂移.as_ref().map(|d| d.档位.as_str().to_string()),
            drift_details: 漂移.map(|d| d.明细).unwrap_or_default(),
            pending_evaluation_proposals: 提案
                .iter()
                .filter(|p| p.status == ProposalStatus::Draft)
                .count(),
            pending_approval_proposals: 提案
                .iter()
                .filter(|p| p.status == ProposalStatus::PendingApproval)
                .count(),
        })
    }

    // —— 技能提案 ——

    /// 从一次任务提出「这套做法可以沉淀成技能」的提案。
    ///
    /// **沉淀不自动入库**：提案要人去进化页批准，批准后才能发布
    /// （`docs/kernel.md` §4.6 的治理闭环）。
    pub fn 提出技能提案(&self, task_id: &str) -> Result<ChangeProposal, 治理错误> {
        let service = self.service();
        let 详情 = TaskService::new(self.tasks).detail(task_id)?;

        Ok(service.提出技能提案(
            &self.person_id,
            task_id,
            &详情.task.task_type,
            详情.task.status,
            &详情.steps,
        )?)
    }

    /// 发布一条技能提案。
    ///
    /// 与人格提案走**不同的路**：人格那套评的是人格四资产，
    /// 技能这套评的是工作流本身。
    pub fn 发布技能提案(&self, proposal_id: &str) -> Result<技能发布结果, 治理错误> {
        Ok(self.service().发布技能提案(proposal_id)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 评测(evaluation_id: &str, passed: bool) -> Evaluation {
        let mut e = Evaluation::new(evaluation_id, "v-people-growdu", "suite-v1").expect("建评测");
        e.set_outcome(Some(if passed { 1.0 } else { 0.0 }), passed);
        e
    }

    #[test]
    fn 没有评测时通过率是空() {
        let (通过率, 趋势) = 通过率与趋势(&[]);

        assert_eq!(通过率, None);
        assert!(趋势.is_empty());
    }

    #[test]
    fn 通过率是过了的比例() {
        let 评测记录 = vec![评测("eval-1", true), 评测("eval-2", false)];

        let (通过率, _) = 通过率与趋势(&评测记录);

        assert_eq!(通过率, Some(0.5));
    }

    #[test]
    fn 趋势按从旧到新排() {
        // 仓储按时间倒序返回：最新的在前。
        let 评测记录 = vec![评测("eval-2", false), 评测("eval-1", true)];

        let (_, 趋势) = 通过率与趋势(&评测记录);

        assert_eq!(趋势, vec![1.0, 0.0], "趋势要从旧排到新");
    }
}
