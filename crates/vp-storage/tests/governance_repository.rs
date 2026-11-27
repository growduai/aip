//! 治理仓储的集成测试（反馈与提案）。
//!
//! 覆盖 P4-C5：反馈事件与变更提案的落库与读回。
//! 断言都对着真实 SQLite 库跑。

use chrono::{Duration, Utc};
use vp_domain::feedback::{FeedbackCategory, FeedbackEvent, FeedbackOwner, FeedbackSource};
use vp_domain::governance::{ChangeProposal, ProposalOperation, ProposalRisk, ProposalStatus};
use vp_domain::ports::{FeedbackRepository, PersonRepository, ProposalRepository, VPerson};
use vp_storage::repository::{SqliteFeedbackRepository, SqlitePersonRepository, SqliteProposalRepository};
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

fn 反馈(event_id: &str, category: FeedbackCategory, offset_secs: i64) -> FeedbackEvent {
    let mut event = FeedbackEvent::new(
        event_id,
        "v-people-growdu",
        "answer_edited",
        FeedbackSource::AnswerEdit,
        category,
    )
    .expect("创建反馈");
    event.occurred_at = Utc::now() + Duration::seconds(offset_secs);
    event.edits = Some("用户把开头改成了「先给结论」".to_string());
    event.actor = Some("user".to_string());
    event
}

fn 提案(proposal_id: &str, target: &str) -> ChangeProposal {
    let mut proposal = ChangeProposal::new(
        proposal_id,
        "v-people-growdu",
        target,
        ProposalOperation::Append,
    )
    .expect("创建提案");
    proposal.set_value("先给结论，再解释机制");
    proposal.set_evidence("f-1");
    proposal.set_rationale("用户多次反馈开头太啰嗦");
    proposal
}

#[test]
fn 反馈保存后可以读回() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let mut 原件 = 反馈("f-1", FeedbackCategory::Tone, 0);
    原件.task_id = None;
    原件.artifact_id = None;
    原件.persona_release_id = Some("rel-001".to_string());
    原件.modality = Some("text".to_string());
    原件.draft_ref = Some("draft://a".to_string());
    原件.final_ref = Some("final://a".to_string());

    SqliteFeedbackRepository::new(&conn)
        .save_event(&原件)
        .expect("保存反馈");

    let 读回 = SqliteFeedbackRepository::new(&conn)
        .load_event("f-1")
        .expect("读取反馈")
        .expect("反馈应当存在");

    assert_eq!(读回, 原件, "反馈读回来必须一模一样");
    assert_eq!(读回.category, FeedbackCategory::Tone);
    assert_eq!(读回.owner, 原件.owner);
    assert_eq!(读回.persona_release_id.as_deref(), Some("rel-001"));
}

#[test]
fn 读不存在的反馈返回空() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 结果 = SqliteFeedbackRepository::new(&conn)
        .load_event("不存在的反馈")
        .expect("读取反馈");

    assert!(结果.is_none(), "不存在的反馈不该凭空出现");
}

#[test]
fn 反馈可以按分类筛选并按发生时间倒序() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 仓储 = SqliteFeedbackRepository::new(&conn);
    仓储.save_event(&反馈("f-1", FeedbackCategory::Tone, 0)).unwrap();
    仓储.save_event(&反馈("f-2", FeedbackCategory::Fact, 60)).unwrap();
    仓储.save_event(&反馈("f-3", FeedbackCategory::Tone, 120)).unwrap();

    let 语气 = 仓储
        .list_events("v-people-growdu", &[FeedbackCategory::Tone])
        .expect("列出语气反馈");

    assert_eq!(语气.len(), 2, "只该列出语气类的两条");
    assert_eq!(
        语气.iter().map(|e| e.event_id.as_str()).collect::<Vec<_>>(),
        vec!["f-3", "f-1"],
        "按发生时间倒序"
    );
}

#[test]
fn 分类列表为空时列出全部反馈() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 仓储 = SqliteFeedbackRepository::new(&conn);
    仓储.save_event(&反馈("f-1", FeedbackCategory::Tone, 0)).unwrap();
    仓储.save_event(&反馈("f-2", FeedbackCategory::Fact, 60)).unwrap();

    let 全部 = 仓储
        .list_events("v-people-growdu", &[])
        .expect("列出全部反馈");

    assert_eq!(全部.len(), 2);
}

#[test]
fn 提案保存后可以读回() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let mut 原件 = 提案("p-1", "tone.preferences");
    原件.submit().expect("提交应当成功");
    原件.approve("human:owner").expect("审批应当成功");
    原件.set_risk(ProposalRisk::Medium);

    SqliteProposalRepository::new(&conn)
        .save_proposal(&原件)
        .expect("保存提案");

    let 读回 = SqliteProposalRepository::new(&conn)
        .load_proposal("p-1")
        .expect("读取提案")
        .expect("提案应当存在");

    assert_eq!(读回, 原件, "提案读回来必须一模一样");
    assert_eq!(读回.status, ProposalStatus::Approved);
    assert_eq!(读回.scope, "tone");
    assert_eq!(读回.risk, ProposalRisk::Medium);
    assert_eq!(读回.decided_by.as_deref(), Some("human:owner"));
    assert!(读回.decided_at.is_some(), "审批时间也要落库");
}

#[test]
fn 提案按状态筛选列出() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 仓储 = SqliteProposalRepository::new(&conn);

    let 草稿 = 提案("p-1", "tone.preferences");
    仓储.save_proposal(&草稿).unwrap();

    let mut 待批 = 提案("p-2", "stance.values");
    待批.submit().unwrap();
    仓储.save_proposal(&待批).unwrap();

    let 待审批 = 仓储
        .list_proposals("v-people-growdu", &[ProposalStatus::PendingApproval])
        .expect("列出待审批提案");

    assert_eq!(待审批.len(), 1);
    assert_eq!(待审批[0].proposal_id, "p-2");

    let 全部 = 仓储
        .list_proposals("v-people-growdu", &[])
        .expect("列出全部提案");
    assert_eq!(全部.len(), 2);
}

#[test]
fn 重复保存同一条提案是覆盖写入() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 仓储 = SqliteProposalRepository::new(&conn);

    let mut 原件 = 提案("p-1", "tone.preferences");
    仓储.save_proposal(&原件).unwrap();

    原件.submit().unwrap();
    仓储.save_proposal(&原件).unwrap();

    let 读回 = 仓储.load_proposal("p-1").unwrap().unwrap();
    assert_eq!(读回.status, ProposalStatus::PendingApproval);
    assert_eq!(
        仓储.list_proposals("v-people-growdu", &[]).unwrap().len(),
        1,
        "覆盖写入不该多出一条"
    );
}

#[test]
fn 别人的反馈不会被列出来() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 仓储 = SqliteFeedbackRepository::new(&conn);
    仓储.save_event(&反馈("f-1", FeedbackCategory::Tone, 0)).unwrap();

    let 另一个 = 仓储.list_events("另一个数字人", &[]).unwrap();
    assert!(另一个.is_empty(), "不该看到别的数字人的反馈");
}

#[test]
fn 归属与分类对不上的反馈被拒绝入库() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    // 归属由分类决定；对不上说明这条反馈会走错治理通路。
    let mut event = 反馈("f-1", FeedbackCategory::Tone, 0);
    event.owner = FeedbackOwner::Knowledge;

    let 结果 = SqliteFeedbackRepository::new(&conn).save_event(&event);

    assert!(结果.is_err(), "归属与分类对不上的反馈不该入库");
    assert!(
        SqliteFeedbackRepository::new(&conn)
            .load_event("f-1")
            .unwrap()
            .is_none(),
        "被拒绝的反馈不该留在库里"
    );
}

#[test]
fn 别人的提案不会被列出来() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let mut 另一个 = VPerson {
        person_id: "v-people-another".into(),
        display_name: "另一个数字人".into(),
        positioning: "另一个定位".into(),
        instance_id: "inst-002".into(),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    另一个.person_id = "v-people-another".to_string();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&另一个)
        .expect("写入另一个数字人");

    let 仓储 = SqliteProposalRepository::new(&conn);
    仓储.save_proposal(&提案("p-1", "tone.preferences")).unwrap();

    let mut 别人的 = 提案("p-2", "tone.preferences");
    别人的.person_id = "v-people-another".to_string();
    仓储.save_proposal(&别人的).unwrap();

    let 我的 = 仓储.list_proposals("v-people-growdu", &[]).unwrap();
    assert_eq!(我的.len(), 1, "只该看到自己的提案");
    assert_eq!(我的[0].proposal_id, "p-1");
}
