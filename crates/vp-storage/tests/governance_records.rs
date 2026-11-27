//! 治理仓储的集成测试（评测、审计与发布记录）。
//!
//! 覆盖 P4-C6：评测结论、治理动作留痕与发布凭据的落库与读回。
//! 断言都对着真实 SQLite 库跑。

use chrono::{Duration, Utc};
use vp_domain::governance::{
    AuditEvent, ChangeProposal, Evaluation, ProposalOperation, ReleaseKind, ReleaseRecord,
    ReleaseStatus,
};
use vp_domain::ports::{
    AuditRepository, EvaluationRepository, PersonRepository, ProposalRepository, ReleaseRepository,
    VPerson,
};
use vp_storage::repository::{
    SqliteAuditRepository, SqliteEvaluationRepository, SqlitePersonRepository,
    SqliteProposalRepository, SqliteReleaseRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

fn 数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    (dir, conn)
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

fn 建人(conn: &rusqlite::Connection) {
    SqlitePersonRepository::new(conn)
        .upsert_person(&数字人())
        .expect("写入数字人");
}

/// 评测要绑定提案，外键拦得住悬空的评测。
fn 建提案(conn: &rusqlite::Connection) {
    let proposal = ChangeProposal::new(
        "p-1",
        "v-people-growdu",
        "tone.preferences",
        ProposalOperation::Append,
    )
    .expect("创建提案");
    SqliteProposalRepository::new(conn)
        .save_proposal(&proposal)
        .expect("写入提案");
}

fn 评测(evaluation_id: &str, offset_secs: i64) -> Evaluation {
    let mut evaluation = Evaluation::new(evaluation_id, "v-people-growdu", "suite-v1")
        .expect("创建评测");
    evaluation.created_at = Utc::now() + Duration::seconds(offset_secs);
    evaluation.bind_proposal("p-1");
    evaluation.set_model("local/mock-text");
    evaluation.set_criteria_version("criteria-v1");
    evaluation.set_outcome(Some(0.93), true);
    evaluation.set_detail("八个评测集全过");
    evaluation
}

fn 审计(audit_id: &str, action: &str, offset_secs: i64) -> AuditEvent {
    let mut event = AuditEvent::new(audit_id, action).expect("创建审计事件");
    event.occurred_at = Utc::now() + Duration::seconds(offset_secs);
    event.person_id = Some("v-people-growdu".to_string());
    event.target = Some("p-1".to_string());
    event.detail = Some("评测通过，人工批准".to_string());
    event.actor = Some("human:owner".to_string());
    event
}

fn 发布(release_id: &str, target_id: &str, offset_secs: i64) -> ReleaseRecord {
    let mut record = ReleaseRecord::new(
        release_id,
        "v-people-growdu",
        ReleaseKind::Persona,
        target_id,
    )
    .expect("创建发布记录")
    .rolled_back_from("rel-000")
    .with_evaluation("eval-1")
    .approved_by("human:owner");
    record.created_at = Utc::now() + Duration::seconds(offset_secs);
    record
}

#[test]
fn 评测保存后可以读回() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    建提案(&conn);

    let 原件 = 评测("eval-1", 0);

    SqliteEvaluationRepository::new(&conn)
        .save_evaluation(&原件)
        .expect("保存评测");

    let 读回 = SqliteEvaluationRepository::new(&conn)
        .load_evaluation("eval-1")
        .expect("读取评测")
        .expect("评测应当存在");

    assert_eq!(读回, 原件, "评测读回来必须一模一样");
    assert!(读回.passed, "通过与否要读回来");
    assert_eq!(读回.score, Some(0.93));
    assert_eq!(读回.proposal_id.as_deref(), Some("p-1"));
    assert_eq!(读回.model_id.as_deref(), Some("local/mock-text"));
    assert_eq!(读回.criteria_version.as_deref(), Some("criteria-v1"));
}

#[test]
fn 评测不通过也要记下来() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    建提案(&conn);

    let mut evaluation = 评测("eval-2", 0);
    evaluation.set_outcome(Some(0.41), false);

    SqliteEvaluationRepository::new(&conn)
        .save_evaluation(&evaluation)
        .expect("保存评测");

    let 读回 = SqliteEvaluationRepository::new(&conn)
        .load_evaluation("eval-2")
        .unwrap()
        .unwrap();

    assert!(!读回.passed, "未通过的评测不能读成通过");
    assert_eq!(读回.score, Some(0.41));
}

#[test]
fn 评测按数字人列出并按时间倒序() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    建提案(&conn);

    let 仓储 = SqliteEvaluationRepository::new(&conn);
    仓储.save_evaluation(&评测("eval-1", 0)).unwrap();
    仓储.save_evaluation(&评测("eval-2", 60)).unwrap();
    仓储.save_evaluation(&评测("eval-3", 120)).unwrap();

    let 全部 = 仓储.list_evaluations("v-people-growdu").unwrap();

    assert_eq!(全部.len(), 3);
    assert_eq!(
        全部.iter().map(|e| e.evaluation_id.as_str()).collect::<Vec<_>>(),
        vec!["eval-3", "eval-2", "eval-1"],
        "按评测时间倒序"
    );
}

#[test]
fn 审计事件追加后能列出来() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 仓储 = SqliteAuditRepository::new(&conn);
    仓储
        .append_event(&审计("a-1", "proposal.approved", 0))
        .expect("追加审计");
    仓储
        .append_event(&审计("a-2", "persona.published", 60))
        .expect("追加审计");

    let 全部 = 仓储.list_events("v-people-growdu").unwrap();

    assert_eq!(全部.len(), 2, "两次治理动作要留两条痕");
    let 动作: Vec<&str> = 全部.iter().map(|e| e.action.as_str()).collect();
    assert!(动作.contains(&"proposal.approved"));
    assert!(动作.contains(&"persona.published"));
    for 事件 in &全部 {
        assert_eq!(事件.actor.as_deref(), Some("human:owner"), "谁做的也要留痕");
        assert_eq!(事件.detail.as_deref(), Some("评测通过，人工批准"));
        assert_eq!(事件.target.as_deref(), Some("p-1"));
    }
}

#[test]
fn 审计事件按发生时间排列() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 仓储 = SqliteAuditRepository::new(&conn);
    仓储.append_event(&审计("a-1", "先发生的", 0)).unwrap();
    仓储.append_event(&审计("a-2", "后发生的", 60)).unwrap();

    let 全部 = 仓储.list_events("v-people-growdu").unwrap();

    assert_eq!(全部[0].action, "先发生的");
    assert_eq!(全部[1].action, "后发生的");
}

#[test]
fn 没有数字人的审计事件也能留痕() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    // 表里的 person_id 可空：全局治理动作也要能记。
    let mut event = AuditEvent::new("a-1", "system.boot").expect("创建审计事件");
    event.person_id = None;

    SqliteAuditRepository::new(&conn)
        .append_event(&event)
        .expect("追加审计");

    let 全部 = SqliteAuditRepository::new(&conn)
        .list_events("v-people-growdu")
        .unwrap();
    assert!(全部.is_empty(), "没有数字人的事件不该混进别人的清单");
}

#[test]
fn 重复保存同一条评测是覆盖写入() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    建提案(&conn);

    let 仓储 = SqliteEvaluationRepository::new(&conn);
    let mut 原件 = 评测("eval-1", 0);
    仓储.save_evaluation(&原件).unwrap();

    原件.set_outcome(Some(0.55), false);
    仓储.save_evaluation(&原件).unwrap();

    let 读回 = 仓储.load_evaluation("eval-1").unwrap().unwrap();
    assert!(!读回.passed, "复评的结论要能覆盖上一次");
    assert_eq!(读回.score, Some(0.55));
    assert_eq!(仓储.list_evaluations("v-people-growdu").unwrap().len(), 1);
}

#[test]
fn 别人的评测不会被列出来() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    建提案(&conn);

    let 仓储 = SqliteEvaluationRepository::new(&conn);
    仓储.save_evaluation(&评测("eval-1", 0)).unwrap();

    let 另一个 = 仓储.list_evaluations("另一个数字人").unwrap();
    assert!(另一个.is_empty(), "不该看到别的数字人的评测");
}

#[test]
fn 同一条审计不会被改写() {    let (_dir, conn) = 数据库();
    建人(&conn);

    let 仓储 = SqliteAuditRepository::new(&conn);
    let 原件 = 审计("a-1", "proposal.approved", 0);
    仓储.append_event(&原件).expect("第一次追加");

    // 审计只追加不覆盖：同一个标识再写一次要报错，
    // 不能悄悄改掉一条已经发生的记录。
    let mut 篡改 = 原件.clone();
    篡改.action = "proposal.rejected".to_string();
    assert!(
        仓储.append_event(&篡改).is_err(),
        "同一条审计不该被改写"
    );

    let 全部 = 仓储.list_events("v-people-growdu").unwrap();
    assert_eq!(全部.len(), 1);
    assert_eq!(全部[0].action, "proposal.approved");
}

#[test]
fn 发布记录保存后可以读回() {    let (_dir, conn) = 数据库();
    建人(&conn);

    let 原件 = 发布("rel-002", "rel-002", 0);

    SqliteReleaseRepository::new(&conn)
        .save_release(&原件)
        .expect("保存发布记录");

    let 读回 = SqliteReleaseRepository::new(&conn)
        .load_release("rel-002")
        .expect("读取发布记录")
        .expect("发布记录应当存在");

    assert_eq!(读回, 原件, "发布记录读回来必须一模一样");
    assert_eq!(读回.kind, ReleaseKind::Persona);
    assert_eq!(读回.status, ReleaseStatus::Published);
    assert_eq!(读回.previous_release_id.as_deref(), Some("rel-000"));
    assert_eq!(读回.evaluation_id.as_deref(), Some("eval-1"));
    assert_eq!(读回.approved_by.as_deref(), Some("human:owner"));
}

#[test]
fn 发布记录按数字人列出并按时间倒序() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 仓储 = SqliteReleaseRepository::new(&conn);
    仓储.save_release(&发布("rel-001", "rel-001", 0)).unwrap();
    仓储.save_release(&发布("rel-003", "rel-003", 120)).unwrap();

    let 全部 = 仓储.list_releases("v-people-growdu").unwrap();

    assert_eq!(全部.len(), 2);
    assert_eq!(全部[0].release_id, "rel-003", "按发布时间倒序");
}

#[test]
fn 重复保存同一条发布记录是覆盖写入() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 仓储 = SqliteReleaseRepository::new(&conn);
    let mut 原件 = 发布("rel-002", "rel-002", 0);
    仓储.save_release(&原件).unwrap();

    原件.mark_rolled_back();
    仓储.save_release(&原件).unwrap();

    let 读回 = 仓储.load_release("rel-002").unwrap().unwrap();
    assert_eq!(读回.status, ReleaseStatus::RolledBack);
    assert_eq!(仓储.list_releases("v-people-growdu").unwrap().len(), 1);
}

#[test]
fn 发布种类写错时数据库会拒绝() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    // releases.kind 有 CHECK 约束：只能是 persona / knowledge / skill。
    let 坏种类 = conn.execute(
        "INSERT INTO releases
            (release_id, person_id, kind, target_id, status, created_at)
         VALUES ('rel-x', 'v-people-growdu', 'unknown', 'rel-x', 'published', '2026-01-01T00:00:00Z')",
        [],
    );

    assert!(坏种类.is_err(), "数据库该拦住不认识的发布种类");
}
