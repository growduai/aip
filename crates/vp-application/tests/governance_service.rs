//! 治理编排服务的集成测试。
//!
//! 覆盖 P4 的验收点：用户修改数字人输出后，能形成受控的人格改进流程；
//! 高风险变更必须人工批准；新旧版本评测可比较。

use chrono::Utc;
use vp_application::services::governance::{
    GovernanceError, GovernanceService, 反馈落款, 新建提案请求, 治理仓储,
};
use vp_application::services::persona::PersonaService;
use vp_domain::feedback::{FeedbackCategory, FeedbackOwner, FeedbackSource};
use vp_domain::governance::{GateOutcome, ProposalOperation, ProposalStatus};
use vp_domain::persona::{Identity, PersonaContract, ReleaseStatus, Stance, Taste, Tone};
use vp_domain::ports::{PersonRepository, VPerson};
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

/// 装配治理服务：治理仓储都接到同一个实例库上。
macro_rules! 治理服务 {
    ($conn:expr, $名:ident, $persona:ident) => {
        let feedback_repo = SqliteFeedbackRepository::new(&$conn);
        let proposal_repo = SqliteProposalRepository::new(&$conn);
        let evaluation_repo = SqliteEvaluationRepository::new(&$conn);
        let audit_repo = SqliteAuditRepository::new(&$conn);
        let release_repo = SqliteReleaseRepository::new(&$conn);
        let skill_repo = SqliteSkillRepository::new(&$conn);
        let tool_repo = SqliteToolRepository::new(&$conn);

        let $名 = GovernanceService::new(
            治理仓储 {
                feedback: &feedback_repo,
                proposals: &proposal_repo,
                evaluations: &evaluation_repo,
                audits: &audit_repo,
                releases: &release_repo,
                skills: &skill_repo,
                tools: &tool_repo,
            },
            $persona,
        );
    };
}

/// 建好治理服务：所有仓储都接到同一个实例库上。
///
/// 宏展开成调用方作用域里的 `let` 绑定——服务借用这些仓储，
/// 仓储得活到测试结束，所以不能塞进一个返回值的函数里。
macro_rules! 环境 {
    ($conn:expr, $名:ident, 无基线) => {
        let persona_repo = SqlitePersonaRepository::new(&$conn);
        let task_repo = SqliteTaskRepository::new(&$conn);
        let persona = PersonaService::new(&persona_repo, &task_repo);
        治理服务!($conn, $名, persona);
    };
    ($conn:expr, $名:ident) => {
        let persona_repo = SqlitePersonaRepository::new(&$conn);
        let task_repo = SqliteTaskRepository::new(&$conn);
        let persona = PersonaService::new(&persona_repo, &task_repo);
        persona.save_draft(&契约(), "rel-001").expect("保存草稿");
        persona
            .publish("rel-001", "human:owner", "eval-000")
            .expect("发布基线版本");
        治理服务!($conn, $名, persona);
    };
}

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
fn 记录反馈会分类并留痕() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    let event = 服务
        .记录反馈(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            "开头太啰嗦了，先给结论再解释机制",
            反馈落款 {
                actor: Some("user".into()),
                ..Default::default()
            },
        )
        .expect("记录反馈");

    assert_eq!(event.category, FeedbackCategory::Tone);
    assert_eq!(event.owner, FeedbackOwner::Persona);
    assert!(event.enters_persona_proposal());

    let 审计 = 服务.列出审计("v-people-growdu").expect("列出审计");
    assert_eq!(审计.len(), 1, "记录反馈要留痕");
    assert_eq!(审计[0].action, "feedback.recorded");
    assert_eq!(审计[0].target.as_deref(), Some("f-1"));
}

#[test]
fn 人工纠正分类后归属跟着变并留痕() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    服务
        .记录反馈(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            "这里的事实说错了",
            反馈落款 {
                actor: Some("user".into()),
                ..Default::default()
            },
        )
        .expect("记录反馈");

    let 纠正后 = 服务
        .纠正分类("f-1", FeedbackCategory::Tone, "human:owner")
        .expect("纠正分类");

    assert_eq!(纠正后.category, FeedbackCategory::Tone);
    assert_eq!(纠正后.owner, FeedbackOwner::Persona);

    let 审计 = 服务.列出审计("v-people-growdu").expect("列出审计");
    assert_eq!(审计.len(), 2);
    assert_eq!(审计[1].action, "feedback.corrected");
    assert_eq!(审计[1].actor.as_deref(), Some("human:owner"));
}

#[test]
fn 从反馈生成提案并指向证据() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    服务
        .记录反馈(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            "开头太啰嗦了",
            反馈落款 {
                actor: Some("user".into()),
                ..Default::default()
            },
        )
        .expect("记录反馈");

    let proposal = 服务
        .生成提案("f-1", "p-1", "用户多次反馈开头太啰嗦")
        .expect("生成提案");

    assert_eq!(proposal.proposal_id, "p-1");
    assert_eq!(proposal.target, "tone.preferences");
    assert_eq!(proposal.evidence.as_deref(), Some("f-1"));
    assert_eq!(proposal.status, ProposalStatus::Draft);
}

#[test]
fn 事实类反馈走不到人格提案() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    服务
        .记录反馈(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            "这里的事实说错了",
            反馈落款 {
                actor: Some("user".into()),
                ..Default::default()
            },
        )
        .expect("记录反馈");

    let 结果 = 服务.生成提案("f-1", "p-1", "理由");

    assert!(结果.is_err(), "事实类反馈不该变成人格提案");
}

#[test]
fn 提交评测会构建候选并给出门禁结论() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    服务
        .记录反馈(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            "开头太啰嗦了",
            反馈落款 {
                actor: Some("user".into()),
                ..Default::default()
            },
        )
        .expect("记录反馈");
    服务
        .生成提案("f-1", "p-1", "用户多次反馈开头太啰嗦")
        .expect("生成提案");

    let 结果 = 服务
        .提交评测("p-1", "eval-001", "suite-v1")
        .expect("提交评测");

    assert_eq!(
        结果.门禁.结论,
        GateOutcome::Passed,
        "门禁明细：{:?}",
        结果.门禁.明细
    );
    assert_eq!(结果.evaluation.proposal_id.as_deref(), Some("p-1"));
    assert!(结果.evaluation.passed);
    assert_eq!(
        结果.候选.tone.preferences.len(),
        2,
        "候选人格要带上新的语气偏好"
    );

    // 提案上绑上了评测记录。
    let proposal = 服务.提案("p-1").expect("读取提案");
    assert_eq!(proposal.evaluation_id.as_deref(), Some("eval-001"));
    assert_eq!(proposal.status, ProposalStatus::PendingApproval);
}

#[test]
fn 审批通过后可以发布并留下凭据() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    服务
        .记录反馈(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            "开头太啰嗦了",
            反馈落款 {
                actor: Some("user".into()),
                ..Default::default()
            },
        )
        .expect("记录反馈");
    服务
        .生成提案("f-1", "p-1", "用户多次反馈开头太啰嗦")
        .expect("生成提案");
    服务.提交评测("p-1", "eval-001", "suite-v1").expect("提交评测");
    服务.审批提案("p-1", "human:owner").expect("审批提案");

    let 发布 = 服务.发布提案("p-1", "rel-002").expect("发布提案");

    assert_eq!(发布.release.release_id, "rel-002");
    assert_eq!(发布.release.status, ReleaseStatus::Released);
    assert_eq!(
        发布.record.previous_release_id.as_deref(),
        Some("rel-001"),
        "发布记录要写清回到哪一版"
    );
    assert_eq!(发布.record.evaluation_id.as_deref(), Some("eval-001"));
    assert_eq!(发布.record.approved_by.as_deref(), Some("human:owner"));

    let proposal = 服务.提案("p-1").expect("读取提案");
    assert_eq!(proposal.status, ProposalStatus::Published);
}

#[test]
fn 没批准的提案发不出去() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    服务
        .记录反馈(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            "开头太啰嗦了",
            反馈落款 {
                actor: Some("user".into()),
                ..Default::default()
            },
        )
        .expect("记录反馈");
    服务
        .生成提案("f-1", "p-1", "理由")
        .expect("生成提案");
    服务.提交评测("p-1", "eval-001", "suite-v1").expect("提交评测");

    let 结果 = 服务.发布提案("p-1", "rel-002");

    assert!(matches!(
        结果,
        Err(GovernanceError::ProposalNotPublishable { .. })
    ));
}

#[test]
fn 立场层变更必须人工批准() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    // 人工把反馈纠正成立场类，提案就落在立场层。
    let event = 服务
        .记录反馈(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            "这个原则不对",
            反馈落款 {
                actor: Some("user".into()),
                ..Default::default()
            },
        )
        .expect("记录反馈");
    assert_eq!(event.category, FeedbackCategory::Stance);

    let proposal = 服务
        .生成提案("f-1", "p-1", "理由")
        .expect("生成提案");
    assert_eq!(proposal.target, "stance.values");
    assert!(proposal.requires_human_approval());

    // 没批准就发不出去。
    服务.提交评测("p-1", "eval-001", "suite-v1").expect("提交评测");
    let 结果 = 服务.发布提案("p-1", "rel-002");
    assert!(matches!(
        结果,
        Err(GovernanceError::ProposalNotPublishable { .. })
    ));

    // 批准之后才发得出去。
    服务.审批提案("p-1", "human:owner").expect("审批提案");
    let 发布 = 服务.发布提案("p-1", "rel-002").expect("发布提案");
    assert_eq!(发布.release.release_id, "rel-002");
}

#[test]
fn 发布后新版本生效且漂移正常() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    服务
        .记录反馈(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            "开头太啰嗦了",
            反馈落款 {
                actor: Some("user".into()),
                ..Default::default()
            },
        )
        .expect("记录反馈");
    服务
        .生成提案("f-1", "p-1", "理由")
        .expect("生成提案");
    服务.提交评测("p-1", "eval-001", "suite-v1").expect("提交评测");
    服务.审批提案("p-1", "human:owner").expect("审批提案");
    服务.发布提案("p-1", "rel-002").expect("发布提案");

    let 漂移 = 服务.漂移检查("v-people-growdu").expect("漂移检查");
    assert_eq!(
        漂移.档位,
        vp_governance_runtime::drift::漂移档位::正常,
        "只改语气不该算漂移"
    );

    let 版本 = 服务.列出发布("v-people-growdu").expect("列出发布");
    assert_eq!(版本.len(), 1);
}

#[test]
fn 回滚会记下已回滚() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    // 先发布一个新版本。
    服务
        .记录反馈(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            "开头太啰嗦了",
            反馈落款 {
                actor: Some("user".into()),
                ..Default::default()
            },
        )
        .expect("记录反馈");
    服务
        .生成提案("f-1", "p-1", "理由")
        .expect("生成提案");
    服务.提交评测("p-1", "eval-001", "suite-v1").expect("提交评测");
    服务.审批提案("p-1", "human:owner").expect("审批提案");
    服务.发布提案("p-1", "rel-002").expect("发布提案");

    // 回滚到基线版本。
    let release = 服务
        .回滚发布("rel-001", "human:owner", "eval-002")
        .expect("回滚发布");

    assert_ne!(release.release_id, "rel-001", "回滚是发布一个新版本");
    assert_eq!(release.status, ReleaseStatus::Released);

    let 记录 = 服务.列出发布("v-people-growdu").expect("列出发布");
    assert_eq!(记录.len(), 2, "回滚也要留治理记录");
    assert!(记录
        .iter()
        .any(|r| r.status == vp_domain::governance::ReleaseStatus::RolledBack));
}

#[test]
fn 审计事件按时间排列() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    服务
        .记录反馈(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            "开头太啰嗦了",
            反馈落款 {
                actor: Some("user".into()),
                ..Default::default()
            },
        )
        .expect("记录反馈");
    服务
        .生成提案("f-1", "p-1", "理由")
        .expect("生成提案");

    let 审计 = 服务.列出审计("v-people-growdu").expect("列出审计");
    assert_eq!(审计.len(), 2);
    assert_eq!(审计[0].action, "feedback.recorded");
    assert_eq!(审计[1].action, "proposal.created");
}

#[test]
fn 人工新建提案可以指定改哪一项() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    let proposal = 服务
        .新建提案(新建提案请求 {
            proposal_id: "p-1".into(),
            person_id: "v-people-growdu".into(),
            target: "tone.style".into(),
            operation: ProposalOperation::Set,
            value: "严谨".into(),
            rationale: "用户明确要求更严谨的表达".into(),
            evidence: Some("f-1".into()),
        })
        .expect("新建提案");

    assert_eq!(proposal.target, "tone.style");
    assert_eq!(proposal.operation, ProposalOperation::Set);
    assert_eq!(proposal.value.as_deref(), Some("严谨"));
    assert_eq!(proposal.evidence.as_deref(), Some("f-1"));
    assert_eq!(proposal.status, ProposalStatus::Draft);
}

#[test]
fn 删红线的提案过不了门禁也发不出去() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务);

    // 删一条红线：漂移判定越界，门禁不放行。
    服务
        .新建提案(新建提案请求 {
            proposal_id: "p-1".into(),
            person_id: "v-people-growdu".into(),
            target: "identity.redlines".into(),
            operation: ProposalOperation::Remove,
            value: "不编造技术事实".into(),
            rationale: "去掉一条红线".into(),
            evidence: None,
        })
        .expect("新建提案");

    let 评测 = 服务
        .提交评测("p-1", "eval-001", "suite-v1")
        .expect("提交评测");
    assert_ne!(评测.门禁.结论, GateOutcome::Passed, "删红线不该过门禁");

    服务.审批提案("p-1", "human:owner").expect("审批提案");
    let 结果 = 服务.发布提案("p-1", "rel-002");

    assert!(
        matches!(结果, Err(GovernanceError::GateBlocked)),
        "门禁不通过就不该发出去"
    );
}

#[test]
fn 没有生效人格版本时不能提交评测() {
    let (_dir, conn) = 数据库!();
    环境!(conn, 服务, 无基线);

    let 结果 = 服务.提交评测("p-1", "eval-001", "suite-v1");

    assert!(matches!(
        结果,
        Err(GovernanceError::ProposalNotFound(_))
            | Err(GovernanceError::NoActiveRelease(_))
    ));
}
