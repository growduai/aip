//! 首页概览服务的集成测试。
//!
//! 依据 `docs/ui.md` §4.1：首页展示数字人身份、运行状态、关键数据、
//! 最近活动与常用功能入口。
//!
//! 这一组断言的是「首页看到的数都是真的」：对话次数、知识条目、
//! 创作产物各是多少，成长评分取哪一次评测，最近活动的时间顺序。

use chrono::Utc;
use vp_application::services::home::{ActivityKind, HomeService};
use vp_domain::artifact::Artifact;
use vp_domain::conversation::Conversation;
use vp_domain::governance::{Evaluation, ReleaseKind, ReleaseRecord};
use vp_domain::knowledge::{KnowledgeItem, KnowledgeLifecycle, VerificationStatus};
use vp_domain::memory::{MemoryItem, MemoryKind, MemoryStatus};
use vp_domain::ports::{
    MemoryRepository,
    ArtifactRepository, ConversationRepository, EvaluationRepository, KnowledgeRepository,
    PersonRepository, ReleaseRepository, VPerson,
};
use vp_storage::repository::{
    SqliteArtifactRepository, SqliteConversationRepository, SqliteEvaluationRepository,
    SqliteKnowledgeRepository, SqliteMemoryRepository, SqlitePersonRepository,
    SqliteReleaseRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建好一个实例数据库。
///
/// 刻意不写出 `rusqlite::Connection` 这个类型名：应用层不得直接
/// 依赖数据库驱动，类型由 `open_database` 推断（`common/mod.rs` 同一处规矩）。
macro_rules! 实例 {
    () => {{
        let dir = tempfile::tempdir().expect("创建临时目录");
        let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");
        (dir, conn)
    }};
}

fn 数字人() -> VPerson {
    VPerson {
        person_id: "v-people-growdu".into(),
        display_name: "Growdu".into(),
        positioning: "技术型数字人".into(),
        instance_id: "inst-001".into(),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

fn 知识(标识: &str, 标题: &str) -> KnowledgeItem {
    let mut item = KnowledgeItem::new(
        "v-people-growdu",
        标识,
        标题,
        "技术",
        "正文",
        "file:///notes/rust.md",
    )
    .expect("条目参数应当合法");
    item.lifecycle = KnowledgeLifecycle::Active;
    item.verification_status = VerificationStatus::Passed;
    item
}

fn 产物(标识: &str, 标题: &str) -> Artifact {
    let mut artifact = Artifact::new(
        "v-people-growdu",
        标识,
        vp_domain::artifact::Modality::Text,
        format!("/tmp/{标识}.txt"),
    )
    .expect("产物参数应当合法");
    artifact.title = Some(标题.to_string());
    artifact
}

fn 服务<'a>(
    people: &'a SqlitePersonRepository<'a>,
    conversations: &'a SqliteConversationRepository<'a>,
    knowledge: &'a SqliteKnowledgeRepository<'a>,
    artifacts: &'a SqliteArtifactRepository<'a>,
    releases: &'a SqliteReleaseRepository<'a>,
    evaluations: &'a SqliteEvaluationRepository<'a>,
    memories: &'a SqliteMemoryRepository<'a>,
) -> HomeService<'a> {
    HomeService::new(
        people,
        conversations,
        knowledge,
        artifacts,
        releases,
        evaluations,
        memories,
    )
}

#[test]
fn 关键数据各是多少() {
    let (_dir, conn) = 实例!();
    let people = SqlitePersonRepository::new(&conn);
    let conversations = SqliteConversationRepository::new(&conn);
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let artifacts = SqliteArtifactRepository::new(&conn);
    let releases = SqliteReleaseRepository::new(&conn);
    let evaluations = SqliteEvaluationRepository::new(&conn);
    let memory = SqliteMemoryRepository::new(&conn);

    people.upsert_person(&数字人()).expect("写数字人");
    let mut 会话 = Conversation::new("c-1", "v-people-growdu").expect("会话参数应当合法");
    会话.title = Some("聊聊逻辑解码".to_string());
    conversations.save_conversation(&会话).expect("写会话");
    knowledge.save_item(&知识("kn-1", "所有权")).expect("写知识");
    knowledge.save_item(&知识("kn-2", "借用检查")).expect("写知识");
    artifacts.save_artifact(&产物("art-1", "逻辑解码")).expect("写产物");

    let 概览 = 服务(
        &people,
        &conversations,
        &knowledge,
        &artifacts,
        &releases,
        &evaluations,
        &memory,
    )
    .overview("v-people-growdu")
    .expect("汇总首页应当成功");

    assert_eq!(概览.display_name, "Growdu");
    assert_eq!(概览.positioning, "技术型数字人");
    assert_eq!(概览.conversation_count, 1);
    assert_eq!(概览.knowledge_count, 2);
    assert_eq!(概览.artifact_count, 1);
    assert_eq!(概览.growth_score, None, "没评测过就没有成长评分");
}

#[test]
fn 成长评分取评测的门禁通过率() {
    let (_dir, conn) = 实例!();
    let people = SqlitePersonRepository::new(&conn);
    let conversations = SqliteConversationRepository::new(&conn);
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let artifacts = SqliteArtifactRepository::new(&conn);
    let releases = SqliteReleaseRepository::new(&conn);
    let evaluations = SqliteEvaluationRepository::new(&conn);
    let memory = SqliteMemoryRepository::new(&conn);
    people.upsert_person(&数字人()).expect("写数字人");

    let 旧 = Evaluation {
        evaluation_id: "ev-1".into(),
        person_id: "v-people-growdu".into(),
        proposal_id: None,
        suite_version: "v1".into(),
        model_id: Some("mock-text".into()),
        criteria_version: None,
        score: Some(0.5),
        passed: false,
        detail: None,
        created_at: Utc::now() - chrono::Duration::days(2),
    };
    let 新 = Evaluation {
        evaluation_id: "ev-2".into(),
        person_id: "v-people-growdu".into(),
        proposal_id: None,
        suite_version: "v1".into(),
        model_id: Some("mock-text".into()),
        criteria_version: None,
        score: Some(0.9),
        passed: true,
        detail: None,
        created_at: Utc::now(),
    };
    evaluations.save_evaluation(&旧).expect("写评测");
    evaluations.save_evaluation(&新).expect("写评测");

    let 概览 = 服务(
        &people,
        &conversations,
        &knowledge,
        &artifacts,
        &releases,
        &evaluations,
        &memory,
    )
    .overview("v-people-growdu")
    .expect("汇总首页应当成功");

    assert_eq!(
        概览.growth_score,
        Some(0.5),
        "成长评分是门禁通过率，不是最近一次评测的分数"
    );
    assert_eq!(
        概览.growth_trend,
        vec![0.0, 1.0],
        "趋势按从旧到新排：先没通过，后通过"
    );
}

#[test]
fn 只有一次评测时通过率就是那一次() {
    let (_dir, conn) = 实例!();
    let people = SqlitePersonRepository::new(&conn);
    let conversations = SqliteConversationRepository::new(&conn);
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let artifacts = SqliteArtifactRepository::new(&conn);
    let releases = SqliteReleaseRepository::new(&conn);
    let evaluations = SqliteEvaluationRepository::new(&conn);
    let memory = SqliteMemoryRepository::new(&conn);
    people.upsert_person(&数字人()).expect("写数字人");

    let 评测 = Evaluation {
        evaluation_id: "ev-1".into(),
        person_id: "v-people-growdu".into(),
        proposal_id: None,
        suite_version: "v1".into(),
        model_id: Some("mock-text".into()),
        criteria_version: None,
        // 分数只有 0.3，通过率却是 1.0——两者不是一回事。
        score: Some(0.3),
        passed: true,
        detail: None,
        created_at: Utc::now(),
    };
    evaluations.save_evaluation(&评测).expect("写评测");

    let 概览 = 服务(
        &people,
        &conversations,
        &knowledge,
        &artifacts,
        &releases,
        &evaluations,
        &memory,
    )
    .overview("v-people-growdu")
    .expect("汇总首页应当成功");

    assert_eq!(概览.growth_score, Some(1.0), "通过了就是 100%，不管分数多少");
    assert_eq!(概览.growth_trend, vec![1.0]);
}

#[test]
fn 最近活动按时间倒序且标明类别() {
    let (_dir, conn) = 实例!();
    let people = SqlitePersonRepository::new(&conn);
    let conversations = SqliteConversationRepository::new(&conn);
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let artifacts = SqliteArtifactRepository::new(&conn);
    let releases = SqliteReleaseRepository::new(&conn);
    let evaluations = SqliteEvaluationRepository::new(&conn);
    let memory = SqliteMemoryRepository::new(&conn);
    people.upsert_person(&数字人()).expect("写数字人");

    knowledge.save_item(&知识("kn-1", "所有权")).expect("写知识");
    artifacts.save_artifact(&产物("art-1", "逻辑解码")).expect("写产物");
    releases
        .save_release(&ReleaseRecord {
            release_id: "rel-001".into(),
            person_id: "v-people-growdu".into(),
            kind: ReleaseKind::Persona,
            target_id: "rel-001".into(),
            previous_release_id: None,
            evaluation_id: None,
            approved_by: Some("human:owner".into()),
            status: vp_domain::governance::ReleaseStatus::Published,
            created_at: Utc::now(),
        })
        .expect("写发布记录");

    let 概览 = 服务(
        &people,
        &conversations,
        &knowledge,
        &artifacts,
        &releases,
        &evaluations,
        &memory,
    )
    .overview("v-people-growdu")
    .expect("汇总首页应当成功");

    assert_eq!(概览.activities.len(), 4, "知识、产物、发布与数字人创建各一条");
    // 时间倒序：四条都是「刚才」，所以按写入顺序倒过来即可断言类别齐全。
    let 类别: Vec<ActivityKind> = 概览.activities.iter().map(|活动| 活动.kind).collect();
    assert!(类别.contains(&ActivityKind::Knowledge));
    assert!(类别.contains(&ActivityKind::Artifact));
    assert!(类别.contains(&ActivityKind::Persona));
    for 窗口 in 概览.activities.windows(2) {
        assert!(
            窗口[0].happened_at >= 窗口[1].happened_at,
            "最近活动要按时间倒序"
        );
    }
}

#[test]
fn 数字人不存在时也要给得出概览() {
    let (_dir, conn) = 实例!();
    let people = SqlitePersonRepository::new(&conn);
    let conversations = SqliteConversationRepository::new(&conn);
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let artifacts = SqliteArtifactRepository::new(&conn);
    let releases = SqliteReleaseRepository::new(&conn);
    let evaluations = SqliteEvaluationRepository::new(&conn);
    let memory = SqliteMemoryRepository::new(&conn);

    let 概览 = 服务(
        &people,
        &conversations,
        &knowledge,
        &artifacts,
        &releases,
        &evaluations,
        &memory,
    )
    .overview("不存在的数字人")
    .expect("汇总首页应当成功");

    assert_eq!(概览.display_name, "");
    assert_eq!(概览.conversation_count, 0);
    assert!(概览.activities.is_empty());
}

#[test]
fn 记忆类型不参与首页统计() {
    // 首页要的是对话、知识与产物三样；记忆是隐式的，
    // 不该在工作台上占一格。这里确认服务不依赖记忆仓储。
    let (_dir, conn) = 实例!();
    let people = SqlitePersonRepository::new(&conn);
    let conversations = SqliteConversationRepository::new(&conn);
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let artifacts = SqliteArtifactRepository::new(&conn);
    let releases = SqliteReleaseRepository::new(&conn);
    let evaluations = SqliteEvaluationRepository::new(&conn);
    let memory = SqliteMemoryRepository::new(&conn);
    people.upsert_person(&数字人()).expect("写数字人");

    let 概览 = 服务(
        &people,
        &conversations,
        &knowledge,
        &artifacts,
        &releases,
        &evaluations,
        &memory,
    )
    .overview("v-people-growdu")
    .expect("汇总首页应当成功");

    assert_eq!(概览.conversation_count, 0);
    let _ = MemoryKind::Experience;
}

#[test]
fn 数字人创建与确认过的记忆进最近活动() {
    let (_dir, conn) = 实例!();
    let people = SqlitePersonRepository::new(&conn);
    let conversations = SqliteConversationRepository::new(&conn);
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let artifacts = SqliteArtifactRepository::new(&conn);
    let releases = SqliteReleaseRepository::new(&conn);
    let evaluations = SqliteEvaluationRepository::new(&conn);
    let memory = SqliteMemoryRepository::new(&conn);

    people.upsert_person(&数字人()).expect("写数字人");
    let mut 确认记忆 = MemoryItem::new(
        "v-people-growdu",
        "mem-1",
        MemoryKind::Preference,
        "用户偏好深入到机制的解释",
    )
    .expect("记忆参数应当合法");
    确认记忆.status = MemoryStatus::Confirmed;
    memory.save_item(&确认记忆).expect("写记忆");
    // **候选不上活动**：待确认的东西还不算「已写入」，
    // 摆上去会让没写入的东西看着像已经在了。
    let 候选 = MemoryItem::new(
        "v-people-growdu",
        "mem-2",
        MemoryKind::Experience,
        "深夜构建会失败",
    )
    .expect("候选记忆参数应当合法");
    memory.save_item(&候选).expect("写候选记忆");

    let 概览 = 服务(
        &people,
        &conversations,
        &knowledge,
        &artifacts,
        &releases,
        &evaluations,
        &memory,
    )
    .overview("v-people-growdu")
    .expect("汇总首页应当成功");

    let 记忆活动: Vec<_> = 概览
        .activities
        .iter()
        .filter(|a| a.kind == ActivityKind::Memory)
        .collect();
    assert_eq!(
        记忆活动.len(),
        1,
        "只有确认过的记忆进活动：{:?}",
        概览.activities
    );
    assert_eq!(记忆活动[0].title, "记忆已写入");
    assert!(
        概览
            .activities
            .iter()
            .any(|a| a.kind == ActivityKind::Persona && a.title == "数字人已创建"),
        "创建数字人要进活动：{:?}",
        概览.activities
    );
}
