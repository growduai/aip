//! 技能提案的集成测试：任务做完 → 提出「固化为技能」的提案 → 审批 → 发布。
//!
//! 依据 `docs/ui.md` §4.1.3 的「这次学会的 → 固化为技能」与
//! `docs/kernel.md` §4.6 的治理闭环：沉淀不自动入库，提案要人批准。
//!
//! 盯四件事：
//! - 提案的 scope 是 `skill`，走的是**另一条发布路**（人格那套评不了技能）
//! - 发布前要检查工作流形状：不对就不许发
//! - 发布的记录是 `ReleaseKind::Skill`，技能与版本都落到库里
//! - 同类任务沉淀成**同一个技能**、每做一次加一版

use chrono::Utc;
use vp_application::services::governance::{GovernanceService, 治理仓储};
use vp_application::services::persona::PersonaService;
use vp_application::services::skill::SkillService;
use vp_domain::governance::{ProposalStatus, ReleaseKind};
use vp_domain::ports::{PersonRepository, SkillRepository, VPerson};
use vp_domain::task::{StepStatus, TaskStatus, TaskStep};
use vp_storage::repository::{
    SqliteAuditRepository, SqliteEvaluationRepository, SqliteFeedbackRepository,
    SqlitePersonRepository, SqlitePersonaRepository, SqliteProposalRepository,
    SqliteReleaseRepository, SqliteSkillRepository, SqliteTaskRepository,
    SqliteToolRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建好一个带数字人的实例数据库。
macro_rules! 数据库 {
    () => {{
        let dir = tempfile::tempdir().expect("创建临时目录");
        let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");

        SqlitePersonRepository::new(&conn)
            .upsert_person(&VPerson {
                person_id: "v-people-growdu".into(),
                display_name: "Growdu".into(),
                positioning: "技术型数字人".into(),
                instance_id: "inst-001".into(),
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .expect("保存数字人");

        (dir, conn)
    }};
}

/// 造两个步骤：检索知识 → 生成回答。
///
/// 步骤带着工具名与**输入模板**——沉淀技能靠的就是这两个。
fn 步骤() -> Vec<TaskStep> {
    let mut 一 = TaskStep::new("t-1", "t-1-step-0", 0, "检索知识").expect("造步骤");
    一.tool = Some("knowledge.search".into());
    一.input_template = Some("{request}".into());
    一.status = StepStatus::Completed;

    let mut 二 = TaskStep::new("t-1", "t-1-step-1", 1, "生成回答").expect("造步骤");
    二.tool = Some("expression.generate".into());
    二.input_template = Some("{request}\n{history}".into());
    二.status = StepStatus::Completed;

    vec![一, 二]
}

#[test]
fn 任务做完能提出技能提案() {
    let (_dir, conn) = 数据库!();
    let feedback_repo = SqliteFeedbackRepository::new(&conn);
    let proposal_repo = SqliteProposalRepository::new(&conn);
    let evaluation_repo = SqliteEvaluationRepository::new(&conn);
    let audit_repo = SqliteAuditRepository::new(&conn);
    let release_repo = SqliteReleaseRepository::new(&conn);
    let skill_repo = SqliteSkillRepository::new(&conn);
    let tool_repo = SqliteToolRepository::new(&conn);
    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let persona = PersonaService::new(&persona_repo, &task_repo);
    let 服务 = GovernanceService::new(
        治理仓储 {
            feedback: &feedback_repo,
            proposals: &proposal_repo,
            evaluations: &evaluation_repo,
            audits: &audit_repo,
            releases: &release_repo,
            skills: &skill_repo,
            tools: &tool_repo,
        },
        persona,
    );

    let 提案 = 服务
        .提出技能提案("v-people-growdu", "t-1", "chat", TaskStatus::Completed, &步骤())
        .expect("提出技能提案");

    assert_eq!(提案.scope, "skill", "提案要落在技能这个范围上");
    assert_eq!(提案.status, ProposalStatus::PendingApproval, "要等人批准");
    assert_eq!(提案.evidence.as_deref(), Some("t-1"), "要指回是哪次任务");
    let 工作流 = 提案.value.clone().expect("提案里要有工作流");
    assert!(
        工作流.contains("knowledge.search") && 工作流.contains("{request}"),
        "工作流要有工具与输入模板：{工作流}"
    );
    assert!(
        !工作流.contains("读一遍这个仓库"),
        "不能把这次的实际输入固化进模板：{工作流}"
    );
}

#[test]
fn 批准后能发布出技能版本() {
    let (_dir, conn) = 数据库!();
    let feedback_repo = SqliteFeedbackRepository::new(&conn);
    let proposal_repo = SqliteProposalRepository::new(&conn);
    let evaluation_repo = SqliteEvaluationRepository::new(&conn);
    let audit_repo = SqliteAuditRepository::new(&conn);
    let release_repo = SqliteReleaseRepository::new(&conn);
    let skill_repo = SqliteSkillRepository::new(&conn);
    let tool_repo = SqliteToolRepository::new(&conn);
    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let persona = PersonaService::new(&persona_repo, &task_repo);
    let 服务 = GovernanceService::new(
        治理仓储 {
            feedback: &feedback_repo,
            proposals: &proposal_repo,
            evaluations: &evaluation_repo,
            audits: &audit_repo,
            releases: &release_repo,
            skills: &skill_repo,
            tools: &tool_repo,
        },
        persona,
    );

    let 提案 = 服务
        .提出技能提案("v-people-growdu", "t-1", "chat", TaskStatus::Completed, &步骤())
        .expect("提出技能提案");
    服务
        .审批提案(&提案.proposal_id, "human:owner")
        .expect("批准提案");

    let 结果 = 服务
        .发布技能提案(&提案.proposal_id)
        .expect("发布技能提案");

    assert_eq!(结果.record.kind, ReleaseKind::Skill, "发布记录是技能");
    assert_eq!(结果.skill_id, "learned-chat", "同类任务沉淀成同一个技能");
    assert_eq!(结果.version, "1.0.0", "第一个版本");

    let 技能 = skill_repo
        .load_skill(&结果.skill_id)
        .expect("读技能")
        .expect("技能要落库");
    assert!(!技能.display_name.is_empty(), "技能要有名字");

    let 版本 = skill_repo
        .load_version(&结果.skill_version_id)
        .expect("读版本")
        .expect("版本要落库");
    assert!(版本.workflow.is_some(), "版本要带工作流");
}

#[test]
fn 同类任务沉淀成同一个技能_每做一次加一版() {
    let (_dir, conn) = 数据库!();
    let feedback_repo = SqliteFeedbackRepository::new(&conn);
    let proposal_repo = SqliteProposalRepository::new(&conn);
    let evaluation_repo = SqliteEvaluationRepository::new(&conn);
    let audit_repo = SqliteAuditRepository::new(&conn);
    let release_repo = SqliteReleaseRepository::new(&conn);
    let skill_repo = SqliteSkillRepository::new(&conn);
    let tool_repo = SqliteToolRepository::new(&conn);
    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let persona = PersonaService::new(&persona_repo, &task_repo);
    let 服务 = GovernanceService::new(
        治理仓储 {
            feedback: &feedback_repo,
            proposals: &proposal_repo,
            evaluations: &evaluation_repo,
            audits: &audit_repo,
            releases: &release_repo,
            skills: &skill_repo,
            tools: &tool_repo,
        },
        persona,
    );

    for _ in 0..2 {
        let 提案 = 服务
            .提出技能提案("v-people-growdu", "t-1", "chat", TaskStatus::Completed, &步骤())
            .expect("提出技能提案");
        服务
            .审批提案(&提案.proposal_id, "human:owner")
            .expect("批准提案");
        服务
            .发布技能提案(&提案.proposal_id)
            .expect("发布技能提案");
    }

    let 版本列表 = skill_repo
        .list_versions("learned-chat")
        .expect("列版本");
    assert_eq!(版本列表.len(), 2, "做两次就有两个版本");
    let 技能列表 = skill_repo.list_skills(false).expect("列技能");
    assert_eq!(
        技能列表.len(),
        1,
        "同类任务不该长出一堆技能，要长出同一个技能的新版本"
    );
}

#[test]
fn 没批准就不许发布() {
    let (_dir, conn) = 数据库!();
    let feedback_repo = SqliteFeedbackRepository::new(&conn);
    let proposal_repo = SqliteProposalRepository::new(&conn);
    let evaluation_repo = SqliteEvaluationRepository::new(&conn);
    let audit_repo = SqliteAuditRepository::new(&conn);
    let release_repo = SqliteReleaseRepository::new(&conn);
    let skill_repo = SqliteSkillRepository::new(&conn);
    let tool_repo = SqliteToolRepository::new(&conn);
    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let persona = PersonaService::new(&persona_repo, &task_repo);
    let 服务 = GovernanceService::new(
        治理仓储 {
            feedback: &feedback_repo,
            proposals: &proposal_repo,
            evaluations: &evaluation_repo,
            audits: &audit_repo,
            releases: &release_repo,
            skills: &skill_repo,
            tools: &tool_repo,
        },
        persona,
    );

    let 提案 = 服务
        .提出技能提案("v-people-growdu", "t-1", "chat", TaskStatus::Completed, &步骤())
        .expect("提出技能提案");

    let 错误 = 服务
        .发布技能提案(&提案.proposal_id)
        .expect_err("没批准就发布应当失败");

    assert!(
        错误.to_string().contains("不能发布"),
        "要说清是状态不对：{错误}"
    );
}

#[test]
fn 工作流形状不对就不许发布() {
    let (_dir, conn) = 数据库!();
    let feedback_repo = SqliteFeedbackRepository::new(&conn);
    let proposal_repo = SqliteProposalRepository::new(&conn);
    let evaluation_repo = SqliteEvaluationRepository::new(&conn);
    let audit_repo = SqliteAuditRepository::new(&conn);
    let release_repo = SqliteReleaseRepository::new(&conn);
    let skill_repo = SqliteSkillRepository::new(&conn);
    let tool_repo = SqliteToolRepository::new(&conn);
    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let persona = PersonaService::new(&persona_repo, &task_repo);
    let 服务 = GovernanceService::new(
        治理仓储 {
            feedback: &feedback_repo,
            proposals: &proposal_repo,
            evaluations: &evaluation_repo,
            audits: &audit_repo,
            releases: &release_repo,
            skills: &skill_repo,
            tools: &tool_repo,
        },
        persona,
    );

    // 步骤没记工具：推出来的工作流缺 tool。
    let mut 坏步骤 = 步骤();
    坏步骤[0].tool = None;
    let 提案 = 服务
        .提出技能提案("v-people-growdu", "t-1", "chat", TaskStatus::Completed, &坏步骤)
        .expect("提出技能提案");
    服务
        .审批提案(&提案.proposal_id, "human:owner")
        .expect("批准提案");

    let 错误 = 服务
        .发布技能提案(&提案.proposal_id)
        .expect_err("工作流不合法就不许发布");

    assert!(
        错误.to_string().contains("tool"),
        "要说清缺的是什么：{错误}"
    );
}

#[test]
fn 任务没跑完就不许沉淀() {
    let (_dir, conn) = 数据库!();
    let feedback_repo = SqliteFeedbackRepository::new(&conn);
    let proposal_repo = SqliteProposalRepository::new(&conn);
    let evaluation_repo = SqliteEvaluationRepository::new(&conn);
    let audit_repo = SqliteAuditRepository::new(&conn);
    let release_repo = SqliteReleaseRepository::new(&conn);
    let skill_repo = SqliteSkillRepository::new(&conn);
    let tool_repo = SqliteToolRepository::new(&conn);
    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let persona = PersonaService::new(&persona_repo, &task_repo);
    let 服务 = GovernanceService::new(
        治理仓储 {
            feedback: &feedback_repo,
            proposals: &proposal_repo,
            evaluations: &evaluation_repo,
            audits: &audit_repo,
            releases: &release_repo,
            skills: &skill_repo,
            tools: &tool_repo,
        },
        persona,
    );

    let 错误 = 服务
        .提出技能提案("v-people-growdu", "t-1", "chat", TaskStatus::Failed, &步骤())
        .expect_err("没跑完的任务沉淀不了");

    assert!(
        错误.to_string().contains("还没跑完"),
        "要说清是任务没跑完：{错误}"
    );
}

#[test]
fn 沉淀出来的技能默认停用_不抢正常对话() {
    let (_dir, conn) = 数据库!();
    let feedback_repo = SqliteFeedbackRepository::new(&conn);
    let proposal_repo = SqliteProposalRepository::new(&conn);
    let evaluation_repo = SqliteEvaluationRepository::new(&conn);
    let audit_repo = SqliteAuditRepository::new(&conn);
    let release_repo = SqliteReleaseRepository::new(&conn);
    let skill_repo = SqliteSkillRepository::new(&conn);
    let tool_repo = SqliteToolRepository::new(&conn);
    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let persona = PersonaService::new(&persona_repo, &task_repo);
    let 服务 = GovernanceService::new(
        治理仓储 {
            feedback: &feedback_repo,
            proposals: &proposal_repo,
            evaluations: &evaluation_repo,
            audits: &audit_repo,
            releases: &release_repo,
            skills: &skill_repo,
            tools: &tool_repo,
        },
        persona,
    );

    let 提案 = 服务
        .提出技能提案("v-people-growdu", "t-1", "chat", TaskStatus::Completed, &步骤())
        .expect("提出技能提案");
    服务
        .审批提案(&提案.proposal_id, "human:owner")
        .expect("批准提案");
    let 结果 = 服务
        .发布技能提案(&提案.proposal_id)
        .expect("发布技能提案");

    let 技能 = skill_repo
        .load_skill(&结果.skill_id)
        .expect("读技能")
        .expect("技能在");
    assert!(
        !技能.enabled,
        "沉淀出来的技能默认停用：机器推出来的做法还没被证明可靠，\
         不该静默接管正常对话"
    );

    // 停用的技能不该被挑中。
    let 选择 = SkillService::new(&skill_repo)
        .挑技能("chat")
        .expect("挑技能");
    assert!(
        选择.is_none(),
        "停用的技能不该被挑中：{选择:?}"
    );
}
