//! 知识编排服务的集成测试。
//!
//! 覆盖 P2-C5a：导入、列表、检索与删除这条链路跑在真实 SQLite 上。
//! 应用层只经由仓储接口访问数据，不直接依赖数据库驱动
//! （`docs/kernel.md` §8.1 约束 5）。

use chrono::Utc;
use vp_application::services::knowledge::{KnowledgeError, KnowledgeService};
use vp_domain::knowledge::{KnowledgeFilter, KnowledgeLifecycle, Sensitivity, VerificationStatus};
use vp_domain::ports::{KnowledgeRepository, PersonRepository};
use vp_knowledge_runtime::ImportRequest;
use vp_storage::repository::{
    SqliteKnowledgeRepository, SqliteKnowledgeSearchRepository, SqlitePersonRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建好一个带数字人的实例数据库。
///
/// 这里刻意不写出 `rusqlite::Connection` 这个类型名：应用层不得直接
/// 依赖数据库驱动，类型由 `open_database` 推断。
macro_rules! 数据库 {
    () => {{
        let dir = tempfile::tempdir().expect("创建临时目录");
        let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");

        SqlitePersonRepository::new(&conn)
            .upsert_person(&vp_domain::ports::VPerson {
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

fn 请求() -> ImportRequest {
    ImportRequest {
        person_id: "v-people-growdu".into(),
        knowledge_id: Some("k-1".into()),
        title: "Rust 所有权".into(),
        knowledge_type: "技术笔记".into(),
        content: "所有权是 Rust 的核心概念，内存管理与并发安全是另外两个主题。".into(),
        source_uri: "file:///notes/rust.md".into(),
        source_locator: Some("#所有权".into()),
        sensitivity: Sensitivity::Normal,
        valid_from: None,
        valid_until: None,
        needs_human: None,
    }
}

#[test]
fn 导入后条目生效并能检索到() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    let outcome = service.import(请求(), None).expect("导入应当成功");
    assert_eq!(outcome.item.lifecycle, KnowledgeLifecycle::Active);
    assert_eq!(outcome.item.verification_status, VerificationStatus::Passed);

    let hits = service
        .retrieve("v-people-growdu", "所有权", 5)
        .expect("检索应当成功");
    assert!(!hits.is_empty(), "导入完应当能检索到内容");
    assert_eq!(hits[0].source_uri, "file:///notes/rust.md");
    assert_eq!(hits[0].source_locator.as_deref(), Some("#所有权"));
}

#[test]
fn 可以按核验状态列出条目() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    service.import(请求(), None).expect("导入应当成功");

    let filter = KnowledgeFilter::new().with_verification_status(VerificationStatus::Passed);
    let items = service
        .list("v-people-growdu", &filter)
        .expect("列出应当成功");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].knowledge_id, "k-1");

    let filter = KnowledgeFilter::new().with_verification_status(VerificationStatus::Rejected);
    let items = service
        .list("v-people-growdu", &filter)
        .expect("列出应当成功");
    assert!(items.is_empty());
}

#[test]
fn 删除条目后检索不到() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    service.import(请求(), None).expect("导入应当成功");
    service.remove("k-1").expect("删除应当成功");

    let hits = service
        .retrieve("v-people-growdu", "所有权", 5)
        .expect("检索应当成功");
    assert!(hits.is_empty(), "条目删掉后不该再被检索到");
}

#[test]
fn 重建索引之后仍然检索得到() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    service.import(请求(), None).expect("导入应当成功");
    service.reindex("v-people-growdu").expect("重建索引应当成功");

    let hits = service
        .retrieve("v-people-growdu", "所有权", 5)
        .expect("检索应当成功");
    assert!(!hits.is_empty());
}

#[test]
fn 删除不存在的条目会报错() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    assert!(matches!(
        service.remove("k-不存在"),
        Err(KnowledgeError::NotFound(_))
    ));
}

#[test]
fn 人工裁决让待复核条目生效() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    let mut request = 请求();
    request.needs_human = Some(true);
    let outcome = service.import(request, None).expect("导入应当成功");
    assert_eq!(outcome.item.lifecycle, KnowledgeLifecycle::Validating);
    assert_eq!(outcome.item.verification_status, VerificationStatus::Flagged);

    let reviewed = service
        .human_review(&outcome.item.knowledge_id, true, "editor-1")
        .expect("裁决应当成功");

    assert_eq!(reviewed.lifecycle, KnowledgeLifecycle::Active);
    assert_eq!(reviewed.verification_status, VerificationStatus::Passed);
    assert_eq!(reviewed.verifier, Some(vp_domain::knowledge::Verifier::HumanBy("editor-1".into())));
}

#[test]
fn 人工裁决不通过则条目驳回() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    let mut request = 请求();
    request.needs_human = Some(true);
    let outcome = service.import(request, None).expect("导入应当成功");

    let reviewed = service
        .human_review(&outcome.item.knowledge_id, false, "editor-1")
        .expect("裁决应当成功");

    assert_eq!(reviewed.lifecycle, KnowledgeLifecycle::Rejected);
    assert_eq!(reviewed.verification_status, VerificationStatus::Rejected);
}

#[test]
fn 裁决要落库并且摘要跟着改() {
    // 裁决只改状态不改摘要，库里就留下「状态通过、摘要 L3:pending」这种矛盾；
    // 裁决不落明细，用户展开核验记录就看不见是谁裁的。
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    let mut request = 请求();
    request.needs_human = Some(true);
    let outcome = service.import(request, None).expect("导入应当成功");

    service
        .human_review(&outcome.item.knowledge_id, true, "editor-1")
        .expect("裁决应当成功");

    // 从库里读回来：裁决的结果与依据都得在。
    let loaded = knowledge
        .load_item(&outcome.item.knowledge_id)
        .expect("应当读得回条目")
        .expect("条目应当还在");

    assert_eq!(
        loaded.verification_layers.as_deref(),
        Some("L0:pass,L1:pass,L2:skip,L3:pass"),
        "摘要要跟裁决一起改"
    );

    let l3 = loaded
        .verification_details
        .iter()
        .find(|记录| 记录.layer == vp_domain::knowledge::VerificationLayer::L3)
        .expect("应有 L3 明细");
    assert_eq!(l3.outcome, vp_domain::knowledge::LayerOutcome::Pass);
    assert_eq!(
        l3.verifier,
        Some(vp_domain::knowledge::Verifier::HumanBy("editor-1".into())),
        "裁决人要记在明细里"
    );
    assert!(l3.verified_at.is_some(), "裁决要有时间");
}
