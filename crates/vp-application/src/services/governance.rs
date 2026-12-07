//! 治理编排服务。
//!
//! 应用层通过仓储接口协调人格治理闭环：反馈 → 提案 → 评测 → 审批 →
//! 发布 → 回滚，并把每一步留痕（`docs/kernel.md` §4.6）。
//! 它**不直接依赖具体存储实现**（`docs/kernel.md` §8.1 约束 3）。
//!
//! 判断与规则都在治理运行时里；这一层只负责把它们按顺序接起来，
//! 并把每一步的结果落库。

use std::collections::BTreeMap;

use serde::Serialize;

use vp_domain::feedback::{FeedbackCategory, FeedbackEvent, FeedbackEventError, FeedbackSource};
use vp_domain::governance::{
    AuditError, AuditEvent, ChangeProposal, Evaluation, EvaluationError, EvaluationSuite,
    GateOutcome, ProposalError, ProposalOperation, ProposalStatus, ReleaseKind, ReleaseRecord,
    ReleaseRecordError, SuiteResult,
};
use vp_domain::persona::{PersonaContract, PersonaRelease};
use vp_domain::skill::tool::{内置工具名, 查工具};
use vp_domain::skill::{Skill, SkillError, SkillVersion, SkillVersionError};
use vp_domain::task::{TaskStatus, TaskStep};
use vp_domain::ports::{
    AuditRepository, EvaluationRepository, FeedbackRepository, ProposalRepository,
    ReleaseRepository, RepositoryError, SkillRepository, ToolRepository,
};
use vp_governance_runtime::candidate::{构建候选人格, 候选构建错误};
use vp_governance_runtime::classify::反馈分类器;
use vp_governance_runtime::drift::{检查漂移, 漂移结论};
use vp_governance_runtime::evaluation::{评测, 评测输入};
use vp_governance_runtime::gate::{判定门禁, 门禁报告};
use vp_governance_runtime::proposal::{从反馈生成提案, 提案构建错误};
use vp_governance_runtime::workflow::检查工作流;
use vp_persona_runtime::anchor::PersonaAnchor;

use crate::services::persona::{PersonaError, PersonaService};

/// 治理编排错误。
#[derive(Debug, thiserror::Error)]
pub enum GovernanceError {
    #[error("仓储错误：{0}")]
    Repository(#[from] RepositoryError),

    #[error("反馈事件错误：{0}")]
    Feedback(#[from] FeedbackEventError),

    #[error("提案错误：{0}")]
    Proposal(#[from] ProposalError),

    #[error("评测错误：{0}")]
    Evaluation(#[from] EvaluationError),

    #[error("发布记录错误：{0}")]
    ReleaseRecord(#[from] ReleaseRecordError),

    #[error("审计事件错误：{0}")]
    Audit(#[from] AuditError),

    #[error("序列化失败：{0}")]
    Serialization(#[from] serde_json::Error),

    #[error("提案构建错误：{0}")]
    ProposalBuild(#[from] 提案构建错误),

    #[error("候选人格构建错误：{0}")]
    Candidate(#[from] 候选构建错误),

    #[error("人格服务错误：{0}")]
    Persona(#[from] PersonaError),

    #[error("找不到反馈：{0}")]
    FeedbackNotFound(String),

    #[error("找不到提案：{0}")]
    ProposalNotFound(String),

    #[error("找不到评测记录：{0}")]
    EvaluationNotFound(String),

    #[error("这条提案不是技能提案：{0}")]
    ProposalNotSkill(String),

    #[error("任务还没跑完，沉淀不了：{0:?}")]
    TaskNotCompleted(TaskStatus),

    #[error("技能工作流不合法：{}", .0.join("；"))]
    WorkflowInvalid(Vec<String>),

    #[error("技能错误：{0}")]
    Skill(#[from] SkillError),

    #[error("技能版本错误：{0}")]
    SkillVersion(#[from] SkillVersionError),

    #[error("还没有生效的人格版本：{0}")]
    NoActiveRelease(String),

    #[error("提案当前状态不能发布：{status:?}")]
    ProposalNotPublishable { status: ProposalStatus },

    #[error("发布门禁未通过，不能发布")]
    GateBlocked,
}

/// 评测的通过率与趋势。
///
/// **算法只有这一处**：主界面的「成长评分」与进化页的「评测通过率」
/// 是同一个数，两处各算一次必然漂移——一个说 80% 一个说 60%，
/// 用户会以为是两个指标。
///
/// 评测记录按时间倒序（存储层保证），趋势要按**从旧到新**排——
/// 页面上画的是时间线，顺序反了就成了「越改越差」。
///
/// 通过率看的是门禁结论（`passed`），不是分数：分数是这次评测的
/// 打分，通过率是「有没有过」——两件事，不能混。
pub fn 通过率与趋势(评测: &[Evaluation]) -> (Option<f64>, Vec<f64>) {
    let 趋势: Vec<f64> = 评测
        .iter()
        .rev()
        .map(|e| if e.passed { 1.0 } else { 0.0 })
        .collect();

    let 通过率 = if 趋势.is_empty() {
        None
    } else {
        Some(趋势.iter().sum::<f64>() / 趋势.len() as f64)
    };

    (通过率, 趋势)
}

/// 一次评测的结果。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct 评测结果 {
    /// 落库的评测记录。
    pub evaluation: Evaluation,
    /// 发布门禁的逐项结论。
    pub 门禁: 门禁报告,
    /// 提案应用后的候选人格。
    pub 候选: PersonaContract,
    /// 候选人格相对锚点的漂移。
    pub 漂移: 漂移结论,
}

/// 一次发布的结果。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct 发布结果 {
    /// 治理侧的发布记录：发了哪一版、凭什么发的、回到哪一版。
    pub record: ReleaseRecord,
    /// 人格侧的发布版本。
    pub release: PersonaRelease,
    /// 发布时的门禁结论。
    pub 门禁: 门禁报告,
}

/// 技能提案的资产范围。
///
/// 提案的 `scope` 由目标前缀推出来（`vp_domain::governance::proposal`），
/// `skill.*` 的目标就是技能提案。
pub const 技能范围: &str = "skill";

/// 技能发布的结论。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct 技能发布结果 {
    /// 治理侧的发布记录：发了哪个技能版本、凭什么发的。
    pub record: ReleaseRecord,
    /// 技能标识。
    pub skill_id: String,
    /// 技能版本标识。
    pub skill_version_id: String,
    /// 版本号。
    pub version: String,
}

/// 反馈的落款与关联。
///
/// 反馈要指回它来自哪次任务、哪个产物、哪一版人格——
/// 不然它就只是一句话，没有出处（`docs/kernel.md` §2.4.2）。
#[derive(Debug, Clone, Default)]
pub struct 反馈落款 {
    /// 谁提的这条反馈。
    pub actor: Option<String>,
    /// 反馈来自哪次任务。
    pub task_id: Option<String>,
    /// 反馈来自哪个产物。
    pub artifact_id: Option<String>,
    /// 反馈发生时数字人用的是哪一版人格。
    pub persona_release_id: Option<String>,
}

/// 人工新建提案的入参。
#[derive(Debug, Clone)]
pub struct 新建提案请求 {
    /// 提案标识。
    pub proposal_id: String,
    /// 归属的数字人。
    pub person_id: String,
    /// 要改的字段路径（如 `tone.style`）。
    pub target: String,
    /// 怎么改：整体替换、追加一项、去掉一项。
    pub operation: ProposalOperation,
    /// 改成什么。
    pub value: String,
    /// 为什么改。
    pub rationale: String,
    /// 证据：来自哪条反馈。
    pub evidence: Option<String>,
}

/// 治理编排服务。
pub struct GovernanceService<'a> {
    feedback: &'a dyn FeedbackRepository,
    proposals: &'a dyn ProposalRepository,
    evaluations: &'a dyn EvaluationRepository,
    audits: &'a dyn AuditRepository,
    releases: &'a dyn ReleaseRepository,
    persona: PersonaService<'a>,
    /// 技能仓储：技能提案发布时要把技能与版本写进去。
    skills: &'a dyn SkillRepository,
    /// 工具注册表：技能的权限从这儿来。
    tools: &'a dyn ToolRepository,
    classifier: 反馈分类器,
}

/// 治理要用的仓储。
///
/// 打包成一个结构体：仓储越加越多，构造函数的参数列表已经太长了。
pub struct 治理仓储<'a> {
    pub feedback: &'a dyn FeedbackRepository,
    pub proposals: &'a dyn ProposalRepository,
    pub evaluations: &'a dyn EvaluationRepository,
    pub audits: &'a dyn AuditRepository,
    pub releases: &'a dyn ReleaseRepository,
    /// 技能仓储：技能提案发布时要把技能与版本写进去。
    pub skills: &'a dyn SkillRepository,
    /// 工具注册表：技能的权限从这儿来。
    pub tools: &'a dyn ToolRepository,
}

impl<'a> GovernanceService<'a> {
    /// 装配治理编排服务。
    pub fn new(仓储: 治理仓储<'a>, persona: PersonaService<'a>) -> Self {
        Self {
            feedback: 仓储.feedback,
            proposals: 仓储.proposals,
            evaluations: 仓储.evaluations,
            audits: 仓储.audits,
            releases: 仓储.releases,
            persona,
            skills: 仓储.skills,
            tools: 仓储.tools,
            classifier: 反馈分类器::默认识别器(),
        }
    }

    // —— 反馈 ——

    /// 记录一条反馈：分类 → 落库 → 留痕。
    ///
    /// 分类是机器初判，可以人工纠正（`docs/ui.md` §4.7.4）。
    pub fn 记录反馈(
        &self,
        event_id: &str,
        person_id: &str,
        event_type: &str,
        source: FeedbackSource,
        文本: &str,
        落款: 反馈落款,
    ) -> Result<FeedbackEvent, GovernanceError> {
        let 分类 = self.classifier.分类(文本);

        let mut event =
            FeedbackEvent::new(event_id, person_id, event_type, source, 分类.category)?;
        event.edits = Some(文本.to_string());
        event.actor = 落款.actor.clone();
        event.task_id = 落款.task_id.clone();
        event.artifact_id = 落款.artifact_id.clone();
        event.persona_release_id = 落款.persona_release_id.clone();

        self.feedback.save_event(&event)?;
        self.留痕(
            person_id,
            "feedback.recorded",
            event_id,
            Some(&format!("分类 {:?}：{文本}", 分类.category)),
            落款.actor.as_deref(),
        )?;
        Ok(event)
    }

    /// 人工纠正反馈分类。
    ///
    /// 纠正动作本身要另记审计事件，不靠反馈记录留痕
    /// （`docs/kernel.md` §2.4.2）。
    pub fn 纠正分类(
        &self,
        event_id: &str,
        category: FeedbackCategory,
        actor: &str,
    ) -> Result<FeedbackEvent, GovernanceError> {
        let mut event = self.反馈(event_id)?;
        event.correct_category(category);
        self.feedback.save_event(&event)?;
        self.留痕(
            &event.person_id,
            "feedback.corrected",
            event_id,
            Some(&format!("人工纠正为 {:?}", category)),
            Some(actor),
        )?;
        Ok(event)
    }

    /// 列出某个数字人的反馈。
    pub fn 列出反馈(
        &self,
        person_id: &str,
        categories: &[FeedbackCategory],
    ) -> Result<Vec<FeedbackEvent>, GovernanceError> {
        Ok(self.feedback.list_events(person_id, categories)?)
    }

    // —— 提案 ——

    /// 从一条反馈生成变更提案。
    pub fn 生成提案(
        &self,
        event_id: &str,
        proposal_id: &str,
        rationale: &str,
    ) -> Result<ChangeProposal, GovernanceError> {
        let event = self.反馈(event_id)?;
        let proposal = 从反馈生成提案(&event, proposal_id, rationale)?;

        self.proposals.save_proposal(&proposal)?;
        self.留痕(
            &proposal.person_id,
            "proposal.created",
            proposal_id,
            Some(&format!("由反馈 {event_id} 生成，目标 {}", proposal.target)),
            None,
        )?;
        Ok(proposal)
    }

    /// 列出某个数字人的提案。
    pub fn 列出提案(
        &self,
        person_id: &str,
        statuses: &[ProposalStatus],
    ) -> Result<Vec<ChangeProposal>, GovernanceError> {
        Ok(self.proposals.list_proposals(person_id, statuses)?)
    }

    /// 人工新建一条变更提案。
    ///
    /// 「从反馈生成提案」是自动路径：字段按反馈的分类推荐。
    /// 这里是人直接指定改什么——界面的「新建提案」按钮走这条
    /// （`docs/ui.md` §4.7.2）。
    pub fn 新建提案(
        &self,
        request: 新建提案请求,
    ) -> Result<ChangeProposal, GovernanceError> {
        let mut proposal = ChangeProposal::new(
            request.proposal_id.clone(),
            request.person_id.clone(),
            request.target.clone(),
            request.operation,
        )?;
        proposal.set_value(request.value.clone());
        proposal.set_rationale(request.rationale.clone());
        if let Some(evidence) = request.evidence.clone() {
            proposal.set_evidence(evidence);
        }

        self.proposals.save_proposal(&proposal)?;
        self.留痕(
            &request.person_id,
            "proposal.created",
            &request.proposal_id,
            Some(&format!("人工新建，目标 {}", request.target)),
            None,
        )?;
        Ok(proposal)
    }

    /// 读取一条提案。
    pub fn 提案(&self, proposal_id: &str) -> Result<ChangeProposal, GovernanceError> {
        self.proposals
            .load_proposal(proposal_id)?
            .ok_or_else(|| GovernanceError::ProposalNotFound(proposal_id.to_string()))
    }

    /// 审批提案。
    pub fn 审批提案(
        &self,
        proposal_id: &str,
        approver: &str,
    ) -> Result<ChangeProposal, GovernanceError> {
        let mut proposal = self.提案(proposal_id)?;
        proposal.approve(approver)?;
        self.proposals.save_proposal(&proposal)?;
        self.留痕(
            &proposal.person_id,
            "proposal.approved",
            proposal_id,
            Some("人工批准"),
            Some(approver),
        )?;
        Ok(proposal)
    }

    // —— 评测与门禁 ——

    /// 提交评测：构建候选 → 跑评测 → 判门禁 → 落库 → 绑定提案。
    pub fn 提交评测(
        &self,
        proposal_id: &str,
        evaluation_id: &str,
        suite_version: &str,
    ) -> Result<评测结果, GovernanceError> {
        let mut proposal = self.提案(proposal_id)?;
        if proposal.status == ProposalStatus::Draft {
            proposal.submit()?;
        }

        let 基线契约 = self.生效契约(&proposal.person_id)?;
        let 锚点 = self.锚点(&proposal.person_id, &基线契约)?;
        let 候选 = 构建候选人格(&基线契约, &proposal)?;

        let 声明字段 = vec![proposal.target.clone()];
        let 套件结果 = 评测(&评测输入 {
            基线: &基线契约,
            候选: &候选,
            锚点: &锚点,
            声明字段: &声明字段,
        });
        let 漂移 = 检查漂移(&锚点, &候选);

        // 基线分数取当前生效版本自己的评测结果：新旧版本比的是实测分数，
        // 不是跟一个拍脑袋的数字比（`docs/kernel.md` §12.2）。
        let 基线分数 = 基线分数表(&基线契约, &锚点);
        let 门禁 = 判定门禁(&proposal, &套件结果, &漂移, &基线分数);

        let mut evaluation = Evaluation::new(evaluation_id, &proposal.person_id, suite_version)?;
        evaluation.bind_proposal(proposal.proposal_id.clone());
        evaluation.set_model("local/mock-text");
        evaluation.set_criteria_version("criteria-v1");
        evaluation.set_outcome(总分(&套件结果), 门禁.结论 == GateOutcome::Passed);
        evaluation.set_detail(评测明细(&套件结果, &门禁));
        self.evaluations.save_evaluation(&evaluation)?;

        proposal.bind_evaluation(evaluation.evaluation_id.clone());
        self.proposals.save_proposal(&proposal)?;
        self.留痕(
            &proposal.person_id,
            "evaluation.submitted",
            evaluation_id,
            Some(&format!("门禁结论 {:?}", 门禁.结论)),
            None,
        )?;

        Ok(评测结果 {
            evaluation,
            门禁,
            候选,
            漂移,
        })
    }

    /// 读取一个数字人的评测记录。
    pub fn 列出评测(&self, person_id: &str) -> Result<Vec<Evaluation>, GovernanceError> {
        Ok(self.evaluations.list_evaluations(person_id)?)
    }

    // —— 发布与回滚 ——

    /// 发布一条已批准的提案。
    ///
    /// 发布前**再判一次门禁**：审批通过之后人格可能又变了，
    /// 发布那一刻的候选必须重新过门禁。
    pub fn 发布提案(
        &self,
        proposal_id: &str,
        release_id: &str,
    ) -> Result<发布结果, GovernanceError> {
        let mut proposal = self.提案(proposal_id)?;
        if proposal.status != ProposalStatus::Approved {
            return Err(GovernanceError::ProposalNotPublishable {
                status: proposal.status,
            });
        }

        let evaluation_id = proposal
            .evaluation_id
            .clone()
            .ok_or_else(|| GovernanceError::EvaluationNotFound(proposal_id.to_string()))?;
        let _evaluation = self
            .evaluations
            .load_evaluation(&evaluation_id)?
            .ok_or_else(|| GovernanceError::EvaluationNotFound(evaluation_id.clone()))?;

        let 基线契约 = self.生效契约(&proposal.person_id)?;
        let 锚点 = self.锚点(&proposal.person_id, &基线契约)?;
        let 候选 = 构建候选人格(&基线契约, &proposal)?;

        let 声明字段 = vec![proposal.target.clone()];
        let 套件结果 = 评测(&评测输入 {
            基线: &基线契约,
            候选: &候选,
            锚点: &锚点,
            声明字段: &声明字段,
        });
        let 漂移 = 检查漂移(&锚点, &候选);
        let 基线分数 = 基线分数表(&基线契约, &锚点);
        let 门禁 = 判定门禁(&proposal, &套件结果, &漂移, &基线分数);
        if !门禁.允许发布 {
            return Err(GovernanceError::GateBlocked);
        }

        // 人格发布：草稿 → 发布。
        self.persona.save_draft(&候选, release_id)?;
        let release = self.persona.publish(
            release_id,
            proposal.decided_by.as_deref().unwrap_or("unknown"),
            &evaluation_id,
        )?;

        // 治理发布记录：发了哪一版、凭什么发的、回到哪一版。
        let mut record = ReleaseRecord::new(
            uuid::Uuid::new_v4().to_string(),
            &proposal.person_id,
            ReleaseKind::Persona,
            &release.release_id,
        )?;
        if let Some(上一版) = release.previous_release_id.clone() {
            record = record.rolled_back_from(上一版);
        }
        let record = record
            .with_evaluation(&evaluation_id)
            .approved_by(proposal.decided_by.as_deref().unwrap_or("unknown"));
        self.releases.save_release(&record)?;

        proposal.publish()?;
        self.proposals.save_proposal(&proposal)?;
        self.留痕(
            &proposal.person_id,
            "persona.published",
            &release.release_id,
            Some(&format!("由提案 {proposal_id} 发布")),
            proposal.decided_by.as_deref(),
        )?;

        Ok(发布结果 {
            record,
            release,
            门禁,
        })
    }

    // —— 技能提案：任务做完，这套做法可以沉淀成技能 ——

    /// 从一次任务提出「这套做法可以沉淀成技能」的提案。
    ///
    /// **不自动入库**：提案要人工批准，批准后才能发布（`docs/kernel.md` §4.6）。
    /// 依据 `docs/ui.md` §4.1.3 的「这次学会的 → 固化为技能」。
    pub fn 提出技能提案(
        &self,
        person_id: &str,
        task_id: &str,
        task_type: &str,
        task_status: TaskStatus,
        steps: &[TaskStep],
    ) -> Result<ChangeProposal, GovernanceError> {
        // 沉淀的是**跑通的做法**：失败的任务没有「这套做法」可言。
        if task_status != TaskStatus::Completed {
            return Err(GovernanceError::TaskNotCompleted(task_status));
        }
        let workflow = 推工作流(task_type, steps);
        let mut proposal = ChangeProposal::new(
            uuid::Uuid::new_v4().to_string(),
            person_id,
            format!("{技能范围}.{task_type}"),
            ProposalOperation::Set,
        )?;
        proposal.set_value(&workflow);
        proposal.set_evidence(task_id);
        proposal.set_rationale("这次任务的做法可以复用");
        // 提出来就是给人看的：直接进待审批，不留在草稿里等人再点一次「提交」。
        proposal.submit()?;
        self.proposals.save_proposal(&proposal)?;
        self.留痕(
            person_id,
            "skill.proposed",
            &proposal.proposal_id,
            Some(task_id),
            None,
        )?;
        Ok(proposal)
    }

    /// 发布一条技能提案。
    ///
    /// 走的是**另一条路**：人格提案评的是人格四资产，技能提案评的是
    /// 工作流本身——形状对不对、每一步说不说清调什么工具。
    /// 工具存不存在要到阶段 D 的工具注册表才说得清。
    pub fn 发布技能提案(&self, proposal_id: &str) -> Result<技能发布结果, GovernanceError> {
        let mut proposal = self.提案(proposal_id)?;
        if proposal.scope != 技能范围 {
            return Err(GovernanceError::ProposalNotSkill(proposal_id.to_string()));
        }
        if proposal.status != ProposalStatus::Approved {
            return Err(GovernanceError::ProposalNotPublishable {
                status: proposal.status,
            });
        }
        let workflow = proposal.value.clone().ok_or_else(|| {
            GovernanceError::WorkflowInvalid(vec!["提案里没有工作流".into()])
        })?;
        let 已知工具 = 可用工具名(self.tools)?;
        let 结论 = 检查工作流(&workflow, &已知工具);
        if !结论.可发布 {
            return Err(GovernanceError::WorkflowInvalid(结论.问题));
        }

        let skill_id = 技能标识(&proposal.target);
        let 已有版本 = self.skills.list_versions(&skill_id)?;
        let 版本号 = 下一个版本号(&已有版本);
        let 版本标识 = format!("{skill_id}-v{版本号}");

        // 权限先算：工作流待会儿要挪进版本里。
        let 权限 = 工具权限(&workflow, self.tools)?;

        let mut 版本 = SkillVersion::new(&版本标识, &skill_id, &版本号)?;
        版本.workflow = Some(workflow);

        // 技能本身：已有就保留它自己的名字与说明（人可能改过）。
        if self.skills.load_skill(&skill_id)?.is_none() {
            let mut 技能 = Skill::new(
                &skill_id,
                format!("从「{}」学到的做法", 任务类型(&proposal.target)),
                "这套做法从一次真实任务里提取，等人批准后才算数。",
            )?;
            // 权限跟着工具走：调了要写的工具，这个技能就是要写。
            技能.permissions = Some(权限.clone());
            // **默认停用**：这是机器从一次任务里推出来的做法，还没被证明
            // 可靠。它跟内置技能服务同一类任务（task_types 一样），
            // 一启用就静默接管正常对话——用户点了「固化为技能」是同意
            // 「记下这套做法」，不是同意「让它接管我的流程」。
            // 要启用，去设置页的技能管理里开。
            技能.enabled = false;
            self.skills.save_skill(&技能)?;
        }
        self.skills.save_version(&版本)?;

        let record = ReleaseRecord::new(
            uuid::Uuid::new_v4().to_string(),
            &proposal.person_id,
            ReleaseKind::Skill,
            &版本标识,
        )?
        .approved_by(proposal.decided_by.as_deref().unwrap_or("unknown"));
        self.releases.save_release(&record)?;

        proposal.publish()?;
        self.proposals.save_proposal(&proposal)?;
        self.留痕(
            &proposal.person_id,
            "skill.published",
            &版本标识,
            Some(&format!("由提案 {proposal_id} 发布")),
            proposal.decided_by.as_deref(),
        )?;

        Ok(技能发布结果 {
            record,
            skill_id,
            skill_version_id: 版本标识,
            version: 版本号,
        })
    }

    /// 回滚到指定的人格版本。
    ///
    /// 回滚不是抹掉历史，而是用目标版本的资产重新发布一个新版本
    /// （`docs/kernel.md` §2.4.4）。
    pub fn 回滚发布(
        &self,
        target_release_id: &str,
        approved_by: &str,
        evaluation_id: &str,
    ) -> Result<PersonaRelease, GovernanceError> {
        let release = self.persona.rollback(target_release_id, approved_by, evaluation_id)?;

        // 被回滚掉的那一版标成已回滚。
        //
        // 注意标的是**被取代的那一版**（`previous_release_id`），
        // 不是回滚的目标版本——目标版本此刻是生效版本。
        if let Some(被回滚的) = release.previous_release_id.clone() {
            let 记录列表 = self.releases.list_releases(&release.person_id)?;
            if let Some(mut record) = 记录列表.into_iter().find(|r| r.target_id == 被回滚的) {
                record.mark_rolled_back();
                self.releases.save_release(&record)?;
            }
        }

        // 新发布的那一版也要留治理记录。
        let mut record = ReleaseRecord::new(
            uuid::Uuid::new_v4().to_string(),
            &release.person_id,
            ReleaseKind::Persona,
            &release.release_id,
        )?;
        if let Some(上一版) = release.previous_release_id.clone() {
            record = record.rolled_back_from(上一版);
        }
        let record = record
            .with_evaluation(evaluation_id)
            .approved_by(approved_by);
        self.releases.save_release(&record)?;

        self.留痕(
            &release.person_id,
            "persona.rolled_back",
            &release.release_id,
            Some(&format!("回滚到 {target_release_id}")),
            Some(approved_by),
        )?;
        Ok(release)
    }

    /// 列出某个数字人的发布记录。
    pub fn 列出发布(&self, person_id: &str) -> Result<Vec<ReleaseRecord>, GovernanceError> {
        Ok(self.releases.list_releases(person_id)?)
    }

    /// 当前生效的人格发布版本。
    ///
    /// 还没有发布过时是空——人格进化页要能说清「还没有生效版本」。
    pub fn 当前发布版本(&self, person_id: &str) -> Result<Option<PersonaRelease>, GovernanceError> {
        Ok(self.persona.active_release(person_id)?)
    }

    // —— 漂移 ——

    /// 当前生效版本相对锚点的漂移。
    pub fn 漂移检查(&self, person_id: &str) -> Result<漂移结论, GovernanceError> {
        let release = self
            .persona
            .active_release(person_id)?
            .ok_or_else(|| GovernanceError::NoActiveRelease(person_id.to_string()))?;
        let contract = self.persona.contract_of_release(&release.release_id)?;
        let 锚点 = self.锚点(person_id, &contract)?;
        Ok(检查漂移(&锚点, &contract))
    }

    /// 列出审计事件。
    pub fn 列出审计(&self, person_id: &str) -> Result<Vec<AuditEvent>, GovernanceError> {
        Ok(self.audits.list_events(person_id)?)
    }

    // —— 内部 ——

    /// 读取一条反馈。
    fn 反馈(&self, event_id: &str) -> Result<FeedbackEvent, GovernanceError> {
        self.feedback
            .load_event(event_id)?
            .ok_or_else(|| GovernanceError::FeedbackNotFound(event_id.to_string()))
    }

    /// 当前生效的人格契约。
    fn 生效契约(&self, person_id: &str) -> Result<PersonaContract, GovernanceError> {
        let release = self
            .persona
            .active_release(person_id)?
            .ok_or_else(|| GovernanceError::NoActiveRelease(person_id.to_string()))?;
        Ok(self.persona.contract_of_release(&release.release_id)?)
    }

    /// 人格锚点：沿用当前生效版本的锚点；没有则由当前契约确立。
    fn 锚点(
        &self,
        person_id: &str,
        contract: &PersonaContract,
    ) -> Result<PersonaAnchor, GovernanceError> {
        if let Some(release) = self.persona.active_release(person_id)? {
            if let Some(snapshot) = release.anchor_snapshot {
                return Ok(PersonaAnchor::from_snapshot(&snapshot)?);
            }
        }
        Ok(PersonaAnchor::from_contract(contract))
    }

    /// 记一条审计事件。
    ///
    /// 审计事件要带上数字人，否则按人查审计时这条会查不到。
    fn 留痕(
        &self,
        person_id: &str,
        action: &str,
        target: &str,
        detail: Option<&str>,
        actor: Option<&str>,
    ) -> Result<(), GovernanceError> {
        let mut event = AuditEvent::new(uuid::Uuid::new_v4().to_string(), action)?;
        event.person_id = Some(person_id.to_string());
        event.target = Some(target.to_string());
        event.detail = detail.map(|d| d.to_string());
        event.actor = actor.map(|a| a.to_string());
        self.audits.append_event(&event)?;
        Ok(())
    }
}

/// 基线分数：当前生效版本自己的评测结果。
fn 基线分数表(基线: &PersonaContract, 锚点: &PersonaAnchor) -> BTreeMap<EvaluationSuite, f64> {
    let 结果 = 评测(&评测输入 {
        基线,
        候选: 基线,
        锚点,
        声明字段: &[],
    });

    结果
        .into_iter()
        .filter_map(|r| r.score.map(|score| (r.suite, score)))
        .collect()
}

/// 总分：能算分的评测集的平均分。跑不了的评测集不计入。
fn 总分(套件结果: &[SuiteResult]) -> Option<f64> {
    let 分数: Vec<f64> = 套件结果.iter().filter_map(|r| r.score).collect();
    if 分数.is_empty() {
        return None;
    }
    Some(分数.iter().sum::<f64>() / 分数.len() as f64)
}

/// 评测明细：逐个评测集的结论，加上门禁的逐项结论。
fn 评测明细(套件结果: &[SuiteResult], 门禁: &门禁报告) -> String {
    let 明细 = serde_json::json!({
        "suites": 套件结果
            .iter()
            .map(|r| serde_json::json!({
                "suite": r.suite.as_str(),
                "outcome": r.outcome,
                "score": r.score,
                "detail": r.detail,
            }))
            .collect::<Vec<_>>(),
        "gates": 门禁
            .明细
            .iter()
            .map(|项| serde_json::json!({
                "gate": 项.gate.as_str(),
                "outcome": 项.outcome,
                "说明": 项.说明,
            }))
            .collect::<Vec<_>>(),
    });

    明细.to_string()
}

// —— 技能提案的辅助 ——

/// 从任务步骤推出工作流。
///
/// 步骤的 name / tool / 输入**模板**就是工作流的形状：
/// 「这一步叫什么、调什么工具、传什么」。
///
/// **模板不是解析后的输入**：记下来的实际输入里已经把这次的话
/// 固化了，拿它当模板，技能就只会做那一次的事。
fn 推工作流(task_type: &str, steps: &[TaskStep]) -> String {
    let 步骤: Vec<serde_json::Value> = steps
        .iter()
        .map(|步| {
            serde_json::json!({
                "name": 步.name,
                "tool": 步.tool.clone().unwrap_or_default(),
                "input": 步.input_template.clone().unwrap_or_default(),
            })
        })
        .collect();

    serde_json::json!({
        "task_types": [task_type],
        "steps": 步骤,
    })
    .to_string()
}

/// 技能标识：同类任务沉淀成同一个技能，每做一次加一版。
fn 技能标识(target: &str) -> String {
    format!("learned-{}", 任务类型(target))
}

/// 目标里的任务类型。
fn 任务类型(target: &str) -> String {
    target
        .strip_prefix(&format!("{技能范围}."))
        .unwrap_or(target)
        .trim()
        .to_string()
}

/// 从工作流推出这个技能要什么权限。
///
/// 权限跟着工具走：调了要写的工具，技能就是要写。
///
/// **crate 内可见**：命令层种内置技能时也要用它——权限是同一条算法，
/// 两处各算一遍会漂。
pub(crate) fn 工具权限(
    workflow: &str,
    注册表: &dyn ToolRepository,
) -> Result<String, serde_json::Error> {
    let 值: serde_json::Value = serde_json::from_str(workflow)?;
    let mut 权限: Vec<String> = Vec::new();
    for 步 in 值
        .get("steps")
        .and_then(|值| 值.as_array())
        .into_iter()
        .flatten()
    {
        let Some(工具) = 步.get("tool").and_then(|值| 值.as_str()) else {
            continue;
        };
        // 权限先看注册表——那是用户改过的地方；没登记就退回内置目录。
        let 声明: Vec<String> = match 注册表.load_tool(工具) {
            Ok(Some(已登记)) => serde_json::from_str(&已登记.permissions).unwrap_or_default(),
            _ => 查工具(工具)
                .map(|说明| 说明.权限.iter().map(|权限| 权限.to_string()).collect())
                .unwrap_or_default(),
        };
        for 权限项 in 声明 {
            if !权限.contains(&权限项) {
                权限.push(权限项);
            }
        }
    }
    serde_json::to_string(&权限)
}

/// 这个实例能调到的工具：内置目录 ∪ 工具注册表。
///
/// **注册表也要算进去**：用户自己加的工具就该能被工作流引用——
/// 只认内置目录的话，用户工具永远过不了发布校验，等于加不了。
///
/// **注册表读不出来就只用内置目录**：那是「查不到」，不是「没有」——
/// 宁可少认几个工具，也不把发布这条路整个堵死。
fn 可用工具名(注册表: &dyn ToolRepository) -> Result<Vec<String>, RepositoryError> {
    let mut 名字: Vec<String> = 内置工具名().into_iter().map(String::from).collect();
    let Ok(工具们) = 注册表.list_tools(false) else {
        return Ok(名字);
    };
    for 工具 in 工具们 {
        if !名字.contains(&工具.tool_id) {
            名字.push(工具.tool_id);
        }
    }
    Ok(名字)
}

/// 下一个版本号。
///
/// 补丁号递增：同一套做法越用越熟，版本号往前走。
fn 下一个版本号(已有: &[SkillVersion]) -> String {
    format!("1.0.{}", 已有.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    use vp_domain::governance::{ReleaseGate, SuiteResult};
    use vp_domain::persona::{Identity, Stance, Taste, Tone};
    use vp_governance_runtime::gate::门禁项;

    fn 契约() -> PersonaContract {
        PersonaContract {
            schema_version: "1.0".into(),
            person_id: "v-people-growdu".into(),
            identity: Identity {
                display_name: "Growdu".into(),
                positioning: "讲解数据库内核的技术型数字人".into(),
                background: Some("长期从事数据库内核研究".into()),
                audience: vec!["数据库工程师".into()],
                redlines: vec!["不编造技术事实".into()],
            },
            tone: Tone {
                language: "zh-CN".into(),
                style: vec!["准确".into()],
                preferences: vec!["先给结论，再解释机制".into()],
                forbidden_phrases: vec!["未经证实的绝对化宣传".into()],
                vocabulary: Default::default(),
                output_format: Some("markdown".into()),
            },
            stance: Stance {
                traits: vec!["严谨".into()],
                temperament: vec!["克制".into()],
                values: vec!["求真".into()],
                principles: vec!["先给结论".into()],
                decision_rules: vec!["有证据才下判断".into()],
                allowed_behaviors: vec!["承认不确定".into()],
                forbidden_behaviors: vec!["夸大".into()],
                uncertainty_policy: Some("不确定就说不确定".into()),
                safety_constraints: vec!["不泄露未公开信息".into()],
            },
            taste: Taste {
                topics: vec!["数据库".into()],
                formats: vec!["长文".into()],
                aesthetic: vec!["克制".into()],
                preferred_models: Default::default(),
                preferred_tools: Default::default(),
                modality_preferences: Default::default(),
            },
        }
    }

    #[test]
    fn 总分只算能打分的评测集() {
        let 结果 = vec![
            SuiteResult::passed(EvaluationSuite::PersonaIdentity, Some(1.0)),
            SuiteResult::passed(EvaluationSuite::Factuality, Some(0.0)),
            SuiteResult::not_applicable(EvaluationSuite::Multimodal, "本机供应方跑不了"),
        ];

        // 跑不了的评测集不计入——把它当 0 分等于凭空判定它不及格。
        assert_eq!(总分(&结果), Some(0.5));
    }

    #[test]
    fn 总分没有可打分的就返回空() {
        let 结果 = vec![SuiteResult::not_applicable(
            EvaluationSuite::Multimodal,
            "本机供应方跑不了",
        )];

        assert_eq!(总分(&结果), None);
    }

    #[test]
    fn 基线分数表只收有分数的评测集() {
        let 契约 = 契约();
        let 锚点 = PersonaAnchor::from_contract(&契约);

        let 分数表 = 基线分数表(&契约, &锚点);

        assert!(!分数表.is_empty(), "基线得测得出分数");
        assert!(
            分数表.values().all(|s| (0.0..=1.0).contains(s)),
            "分数要落在 0 到 1 之间：{:?}",
            分数表
        );
        // 跑不了的评测集不能进基线——当成 0 分等于凭空判定它不及格。
        assert!(
            !分数表.contains_key(&EvaluationSuite::Factuality),
            "事实准确本机跑不了，不该有基线分数：{:?}",
            分数表
        );
    }

    #[test]
    fn 评测明细同时列出评测集与门禁() {
        let 套件结果 = vec![SuiteResult::passed(
            EvaluationSuite::PersonaIdentity,
            Some(1.0),
        )];
        let 门禁 = 门禁报告 {
            结论: GateOutcome::Passed,
            明细: vec![门禁项 {
                gate: ReleaseGate::HumanApproval,
                outcome: GateOutcome::Passed,
                说明: "已人工批准".into(),
            }],
            允许发布: true,
            允许自动发布: false,
        };

        let 明细 = 评测明细(&套件结果, &门禁);
        let 解析: serde_json::Value = serde_json::from_str(&明细).expect("明细是合法 JSON");

        assert_eq!(解析["suites"].as_array().map(|a| a.len()), Some(1));
        assert_eq!(解析["gates"].as_array().map(|a| a.len()), Some(1));
        assert_eq!(解析["suites"][0]["suite"], "persona_identity");
    }
}
