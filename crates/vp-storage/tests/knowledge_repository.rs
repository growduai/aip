//! 知识仓储的集成测试。
//!
//! 覆盖 P2-C2a：条目、切片与来源的落库与读回，以及按生命周期与核验状态过滤。
//! 这里的断言都对着真实 SQLite 库跑，不是对着 mock。

use chrono::Utc;
use vp_domain::knowledge::{
    KnowledgeChunk, KnowledgeFilter, KnowledgeItem, KnowledgeLifecycle, KnowledgeSource,
    LayerOutcome, Sensitivity, VerificationLayer, VerificationRecord, VerificationStatus, Verifier,
};
use vp_domain::ports::{KnowledgeRepository, PersonRepository, VPerson};
use vp_storage::repository::{SqliteKnowledgeRepository, SqlitePersonRepository};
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

fn 条目(knowledge_id: &str, title: &str) -> KnowledgeItem {
    KnowledgeItem::new(
        "v-people-growdu",
        knowledge_id,
        title,
        "技术笔记",
        "所有权是 Rust 的核心概念。",
        "file:///notes/rust.md",
    )
    .expect("条目参数应当合法")
}

fn 仓储<'a>(conn: &'a rusqlite::Connection) -> SqliteKnowledgeRepository<'a> {
    SqliteKnowledgeRepository::new(conn)
}

fn 建人(conn: &rusqlite::Connection) {
    SqlitePersonRepository::new(conn)
        .upsert_person(&数字人())
        .expect("写入数字人");
}

#[test]
fn 条目保存后可以读回() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let mut item = 条目("k-1", "Rust 所有权");
    item.source_locator = Some("#所有权".into());
    item.source_sha256 = Some("a".repeat(64));
    item.verification_status = VerificationStatus::Passed;
    item.verification_layers = Some("L0:pass,L1:pass,L2:skip,L3:n/a".into());
    item.verifier = Some(Verifier::Model);
    item.verified_at = Some(Utc::now());
    item.confidence = Some(0.93);
    item.lifecycle = KnowledgeLifecycle::Active;
    item.sensitivity = Sensitivity::High;
    item.supersedes = Some("k-0".into());
    item.conflicts_with = Some("k-2".into());
    item.valid_from = Some(Utc::now());

    仓储(&conn).save_item(&item).unwrap();

    let loaded = 仓储(&conn).load_item("k-1").unwrap().expect("应当读回条目");
    assert_eq!(loaded.knowledge_id, item.knowledge_id);
    assert_eq!(loaded.person_id, item.person_id);
    assert_eq!(loaded.title, item.title);
    assert_eq!(loaded.knowledge_type, item.knowledge_type);
    assert_eq!(loaded.content, item.content);
    assert_eq!(loaded.source_uri, item.source_uri);
    assert_eq!(loaded.source_locator, item.source_locator);
    assert_eq!(loaded.source_sha256, item.source_sha256);
    assert_eq!(loaded.verification_status, item.verification_status);
    assert_eq!(loaded.verification_layers, item.verification_layers);
    assert_eq!(loaded.verifier, item.verifier);
    assert_eq!(loaded.confidence, item.confidence);
    assert_eq!(loaded.lifecycle, item.lifecycle);
    assert_eq!(loaded.version, item.version);
    assert_eq!(loaded.sensitivity, item.sensitivity);
    assert_eq!(loaded.supersedes, item.supersedes);
    assert_eq!(loaded.conflicts_with, item.conflicts_with);
    assert_eq!(loaded.created_at, item.created_at);
    assert_eq!(loaded.updated_at, item.updated_at);
}

#[test]
fn 逐层核验明细能存能读回() {
    // 明细是「为什么」的落点：判据逐条结果、每层的核验人，都得在库里。
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 时刻 = Utc::now();
    let mut item = 条目("k-1", "Rust 所有权");
    item.verification_status = VerificationStatus::Passed;
    item.verification_layers = Some("L0:pass,L1:pass,L2:skip,L3:n/a".into());
    item.verification_details = vec![
        VerificationRecord::new(VerificationLayer::L0, LayerOutcome::Pass, None)
            .记核验(Verifier::Deterministic, 时刻),
        VerificationRecord::new(
            VerificationLayer::L1,
            LayerOutcome::Fail,
            Some("元数据不完整".into()),
        )
        .记核验(Verifier::Deterministic, 时刻),
        VerificationRecord::new(
            VerificationLayer::L2,
            LayerOutcome::Skipped,
            Some("语义核验未启用".into()),
        ),
        VerificationRecord::new(
            VerificationLayer::L3,
            LayerOutcome::Pending,
            Some("已触发人工裁决".into()),
        ),
    ];

    仓储(&conn).save_item(&item).unwrap();

    let loaded = 仓储(&conn).load_item("k-1").unwrap().expect("应当读回条目");
    assert_eq!(loaded.verification_details.len(), 4, "四层明细都要读回");

    let l0 = &loaded.verification_details[0];
    assert_eq!(l0.layer, VerificationLayer::L0);
    assert_eq!(l0.outcome, LayerOutcome::Pass);
    assert_eq!(l0.verifier, Some(Verifier::Deterministic));
    assert!(l0.verified_at.is_some());

    let l1 = &loaded.verification_details[1];
    assert_eq!(l1.note.as_deref(), Some("元数据不完整"), "判据说明要存得住");

    let l2 = &loaded.verification_details[2];
    assert_eq!(
        l2.verifier, None,
        "没跑过的层没有核验人——空就是空，不能替它编一个"
    );
}

#[test]
fn 重新核验后旧明细不留着() {
    // 明细是全量状态，不是增量日志：留着的旧行就是假的。
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 时刻 = Utc::now();
    let mut item = 条目("k-1", "Rust 所有权");
    item.verification_details = vec![VerificationRecord::new(
        VerificationLayer::L0,
        LayerOutcome::Fail,
        Some("内容为空".into()),
    )
    .记核验(Verifier::Deterministic, 时刻)];
    仓储(&conn).save_item(&item).unwrap();

    item.verification_details = vec![VerificationRecord::new(
        VerificationLayer::L0,
        LayerOutcome::Pass,
        None,
    )
    .记核验(Verifier::Deterministic, 时刻)];
    仓储(&conn).save_item(&item).unwrap();

    let loaded = 仓储(&conn).load_item("k-1").unwrap().expect("应当读回条目");
    assert_eq!(loaded.verification_details.len(), 1, "旧的那条要被替换掉");
    assert_eq!(loaded.verification_details[0].outcome, LayerOutcome::Pass);
    assert_eq!(loaded.verification_details[0].note, None);
}

#[test]
fn 列出条目时明细也跟着挂上() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let 时刻 = Utc::now();
    let mut item = 条目("k-1", "Rust 所有权");
    item.verification_details = vec![VerificationRecord::new(
        VerificationLayer::L0,
        LayerOutcome::Pass,
        None,
    )
    .记核验(Verifier::Deterministic, 时刻)];
    仓储(&conn).save_item(&item).unwrap();

    let 列出 = 仓储(&conn)
        .list_items("v-people-growdu", &KnowledgeFilter::new())
        .unwrap();
    assert_eq!(列出.len(), 1);
    assert_eq!(
        列出[0].verification_details.len(),
        1,
        "列表里的条目也要带明细"
    );
}

#[test]
fn 条目重复保存是覆盖而不是新增() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let mut item = 条目("k-1", "初版标题");
    仓储(&conn).save_item(&item).unwrap();

    item.title = "改过的标题".into();
    item.lifecycle = KnowledgeLifecycle::Active;
    仓储(&conn).save_item(&item).unwrap();

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM knowledge_items", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 1, "同一个 knowledge_id 不应产生两条记录");

    let loaded = 仓储(&conn).load_item("k-1").unwrap().unwrap();
    assert_eq!(loaded.title, "改过的标题");
    assert_eq!(loaded.lifecycle, KnowledgeLifecycle::Active);
}

#[test]
fn 找不到的条目读回为空() {
    let (_dir, conn) = 数据库();
    assert!(仓储(&conn).load_item("不存在的条目").unwrap().is_none());
}

#[test]
fn 落库的状态列用的是文档里的字面量() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let mut item = 条目("k-1", "Rust 所有权");
    item.lifecycle = KnowledgeLifecycle::Validating;
    item.verification_status = VerificationStatus::Flagged;
    item.sensitivity = Sensitivity::High;
    仓储(&conn).save_item(&item).unwrap();

    // 直接查库，确认列里存的是文档约定的字符串，而不是 Rust 变体名。
    let row: (String, String, String) = conn
        .query_row(
            "SELECT lifecycle, verification_status, sensitivity FROM knowledge_items
             WHERE knowledge_id = ?1",
            ["k-1"],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(row.0, "validating");
    assert_eq!(row.1, "flagged");
    assert_eq!(row.2, "high");
}

#[test]
fn 切片按序号读回() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    仓储(&conn).save_item(&条目("k-1", "Rust 所有权")).unwrap();

    let chunks = vec![
        KnowledgeChunk::new("c-2", "k-1", 1, "第二段内容", Some(10), Some(20)).unwrap(),
        KnowledgeChunk::new("c-0", "k-1", 0, "第一段内容", Some(0), Some(10)).unwrap(),
        KnowledgeChunk::new("c-1", "k-1", 2, "第三段内容", Some(20), Some(30)).unwrap(),
    ];
    仓储(&conn).save_chunks(&chunks).unwrap();

    let loaded = 仓储(&conn).list_chunks("k-1").unwrap();
    assert_eq!(loaded.len(), 3);
    assert_eq!(
        loaded.iter().map(|c| c.seq).collect::<Vec<u32>>(),
        vec![0, 1, 2],
        "读回顺序按切片序号排列"
    );
    assert_eq!(loaded[0].chunk_id, "c-0");
    assert_eq!(loaded[1].chunk_id, "c-2");
    assert_eq!(loaded[0].content, "第一段内容");
    assert_eq!(loaded[0].start_offset, Some(0));
    assert_eq!(loaded[0].end_offset, Some(10));
}

#[test]
fn 切片必须挂在已有条目上() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let chunk = KnowledgeChunk::new("c-0", "不存在的条目", 0, "内容", Some(0), Some(4)).unwrap();
    assert!(
        仓储(&conn).save_chunks(&[chunk]).is_err(),
        "外键约束应当拒绝挂在不存在条目上的切片"
    );
}

#[test]
fn 来源记录可以读回() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    仓储(&conn).save_item(&条目("k-1", "Rust 所有权")).unwrap();

    let source = KnowledgeSource::new(
        "s-1",
        "k-1",
        "file:///notes/rust.md",
        Some("#所有权".into()),
        Some("Rust 笔记".into()),
        Some("b".repeat(64)),
    );
    仓储(&conn).save_source(&source).unwrap();

    let loaded = 仓储(&conn).list_sources("k-1").unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].source_id, "s-1");
    assert_eq!(loaded[0].uri, "file:///notes/rust.md");
    assert_eq!(loaded[0].locator.as_deref(), Some("#所有权"));
    assert_eq!(loaded[0].title.as_deref(), Some("Rust 笔记"));
    assert_eq!(loaded[0].sha256.as_ref().map(|s| s.len()), Some(64));
}

#[test]
fn 可以按生命周期与核验状态过滤条目() {
    let (_dir, conn) = 数据库();
    建人(&conn);

    let mut active = 条目("k-active", "生效条目");
    active.lifecycle = KnowledgeLifecycle::Active;
    active.verification_status = VerificationStatus::Passed;

    let mut candidate = 条目("k-candidate", "候选条目");
    candidate.lifecycle = KnowledgeLifecycle::Candidate;
    candidate.verification_status = VerificationStatus::Unverified;

    let mut rejected = 条目("k-rejected", "驳回条目");
    rejected.lifecycle = KnowledgeLifecycle::Rejected;
    rejected.verification_status = VerificationStatus::Rejected;

    let repo = 仓储(&conn);
    repo.save_item(&active).unwrap();
    repo.save_item(&candidate).unwrap();
    repo.save_item(&rejected).unwrap();

    let filter = KnowledgeFilter::new().with_lifecycle(KnowledgeLifecycle::Active);
    let items = repo.list_items("v-people-growdu", &filter).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].knowledge_id, "k-active");

    let filter = KnowledgeFilter::new().with_verification_status(VerificationStatus::Rejected);
    let items = repo.list_items("v-people-growdu", &filter).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].knowledge_id, "k-rejected");

    let items = repo.list_items("v-people-growdu", &KnowledgeFilter::new()).unwrap();
    assert_eq!(items.len(), 3, "不带过滤条件时返回全部条目");
}

#[test]
fn 可以按类型过滤并限制条数() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    let repo = 仓储(&conn);

    let mut 笔记 = 条目("k-1", "Rust 所有权");
    笔记.knowledge_type = "技术笔记".into();
    repo.save_item(&笔记).unwrap();

    let mut 心得 = 条目("k-2", "读后感");
    心得.knowledge_type = "心得".into();
    repo.save_item(&心得).unwrap();

    let filter = KnowledgeFilter::new().with_type("心得");
    let items = repo.list_items("v-people-growdu", &filter).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].knowledge_id, "k-2");

    let filter = KnowledgeFilter::new().with_limit(1);
    let items = repo.list_items("v-people-growdu", &filter).unwrap();
    assert_eq!(items.len(), 1, "限制条数后只返回一条");
}

#[test]
fn 条目列表只包含自己的数字人() {
    let (_dir, conn) = 数据库();
    let repo = 仓储(&conn);
    建人(&conn);

    let other = VPerson {
        person_id: "v-people-other".into(),
        display_name: "另一个人".into(),
        positioning: "另一个数字人".into(),
        instance_id: "inst-002".into(),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    SqlitePersonRepository::new(&conn)
        .upsert_person(&other)
        .expect("写入另一个数字人");

    repo.save_item(&条目("k-1", "Rust 所有权")).unwrap();
    let mut 别人的条目 = KnowledgeItem::new(
        "v-people-other",
        "k-2",
        "别人的条目",
        "技术笔记",
        "内容",
        "file:///other.md",
    )
    .unwrap();
    别人的条目.title = "别人的条目".into();
    repo.save_item(&别人的条目).unwrap();

    let items = repo.list_items("v-people-growdu", &KnowledgeFilter::new()).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].knowledge_id, "k-1");
}

#[test]
fn 删除条目会连带清掉切片与来源() {
    let (_dir, conn) = 数据库();
    let repo = 仓储(&conn);
    建人(&conn);
    repo.save_item(&条目("k-1", "Rust 所有权")).unwrap();
    repo.save_chunks(&[
        KnowledgeChunk::new("c-0", "k-1", 0, "第一段内容", Some(0), Some(10)).unwrap(),
    ])
    .unwrap();
    repo.save_source(&KnowledgeSource::new(
        "s-1",
        "k-1",
        "file:///notes/rust.md",
        None,
        None,
        None,
    ))
    .unwrap();

    repo.delete_item("k-1").unwrap();

    assert!(repo.load_item("k-1").unwrap().is_none());
    assert!(repo.list_chunks("k-1").unwrap().is_empty());
    assert!(repo.list_sources("k-1").unwrap().is_empty());
}
