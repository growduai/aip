//! 知识检索的集成测试。
//!
//! 覆盖 P2-C2b：FTS5 全文索引、检索与来源追踪。
//! 检索行为以真实 SQLite 的 FTS5 为准，不做模拟。

use vp_domain::knowledge::{
    KnowledgeChunk, KnowledgeItem, KnowledgeLifecycle, SearchQuery, VerificationStatus,
};
use vp_domain::ports::{KnowledgeRepository, KnowledgeSearchRepository, PersonRepository, VPerson};
use vp_storage::repository::{
    SqliteKnowledgeRepository, SqliteKnowledgeSearchRepository, SqlitePersonRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database, user_tables};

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
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    }
}

/// 建一个人、一条生效条目和两个切片。
fn 准备数据(conn: &rusqlite::Connection) {
    SqlitePersonRepository::new(conn)
        .upsert_person(&数字人())
        .expect("写入数字人");

    let mut item = KnowledgeItem::new(
        "v-people-growdu",
        "k-1",
        "Rust 所有权",
        "技术笔记",
        "所有权是 Rust 的核心概念，内存管理与并发安全是另外两个主题。",
        "file:///notes/rust.md",
    )
    .expect("条目参数应当合法");
    item.source_locator = Some("#所有权".into());
    item.lifecycle = KnowledgeLifecycle::Active;
    item.verification_status = VerificationStatus::Passed;

    let repo = SqliteKnowledgeRepository::new(conn);
    repo.save_item(&item).expect("写入条目");
    repo.save_chunks(&[
        KnowledgeChunk::new(
            "c-0",
            "k-1",
            0,
            "所有权是 Rust 的核心概念。",
            Some(0),
            Some(12),
        )
        .unwrap(),
        KnowledgeChunk::new(
            "c-1",
            "k-1",
            1,
            "内存管理与并发安全是另外两个主题。",
            Some(12),
            Some(30),
        )
        .unwrap(),
        KnowledgeChunk::new("c-2", "k-1", 2, "所有权的三条规则。", Some(30), Some(40)).unwrap(),
    ])
    .expect("写入切片");
}


/// 建一条指定分类的生效条目（带切片）。
fn 建条目(conn: &rusqlite::Connection, 标识: &str, 分类: &str, 标题: &str) {
    // knowledge_items.person_id 有外键，先把数字人建出来。
    SqlitePersonRepository::new(conn)
        .upsert_person(&数字人())
        .expect("写入数字人");

    let mut item = KnowledgeItem::new(
        "v-people-growdu",
        标识,
        标题,
        分类,
        format!("{标题}：逻辑解码怎么实现，这是条目的正文。"),
        "file:///notes/scope.md",
    )
    .expect("条目参数应当合法");
    item.lifecycle = KnowledgeLifecycle::Active;
    item.verification_status = VerificationStatus::Passed;

    let repo = SqliteKnowledgeRepository::new(conn);
    repo.save_item(&item).expect("写入条目");
    repo.save_chunks(&[KnowledgeChunk::new(
        format!("c-{标识}"),
        标识,
        0,
        format!("{标题}：逻辑解码怎么实现，这是条目的正文。"),
        Some(0),
        Some(20),
    )
    .unwrap()])
    .expect("写入切片");
}

/// 给这个数字人的全部条目建索引。
fn 建索引(conn: &rusqlite::Connection) {
    检索(conn).rebuild_index("v-people-growdu").expect("建索引应当成功");
}

fn 检索(conn: &rusqlite::Connection) -> SqliteKnowledgeSearchRepository<'_> {
    SqliteKnowledgeSearchRepository::new(conn)
}

#[test]
fn 建索引后能检索到切片() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");

    let hits = 检索(&conn)
        .search(&SearchQuery::for_retrieval("v-people-growdu", "所有权"))
        .expect("检索");

    assert!(!hits.is_empty(), "应当检索到内容匹配的切片");
    assert!(hits.iter().all(|hit| hit.knowledge_id == "k-1"));
}

#[test]
fn 检索结果带来源追踪信息() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");

    let hits = 检索(&conn)
        .search(&SearchQuery::for_retrieval("v-people-growdu", "所有权"))
        .expect("检索");

    let hit = hits.first().expect("应当有命中");
    assert_eq!(hit.source_uri, "file:///notes/rust.md");
    assert_eq!(hit.source_locator.as_deref(), Some("#所有权"));
    assert_eq!(hit.title, "Rust 所有权");
    assert_eq!(hit.knowledge_id, "k-1");
}

#[test]
fn 候选条目不会被检索到() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    // 把条目退回候选态并撤掉核验结论。
    let mut item = SqliteKnowledgeRepository::new(&conn)
        .load_item("k-1")
        .unwrap()
        .unwrap();
    item.lifecycle = KnowledgeLifecycle::Candidate;
    item.verification_status = VerificationStatus::Unverified;
    SqliteKnowledgeRepository::new(&conn)
        .save_item(&item)
        .unwrap();

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");

    let hits = 检索(&conn)
        .search(&SearchQuery::for_retrieval("v-people-growdu", "内存管理"))
        .expect("检索");
    assert!(hits.is_empty(), "未生效未核验的条目不应进入检索结果");

    // 不带过滤条件时才能看到它。
    let hits = 检索(&conn)
        .search(&SearchQuery::new("v-people-growdu", "内存管理"))
        .expect("检索");
    assert_eq!(hits.len(), 1, "不带过滤条件时能看到候选条目");
}

#[test]
fn 两字短查询走子串兜底() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");

    let hits = 检索(&conn)
        .search(&SearchQuery::for_retrieval("v-people-growdu", "内存"))
        .expect("检索");
    assert!(
        !hits.is_empty(),
        "少于三个字的查询应当走子串兜底，而不是查不到"
    );
    assert_eq!(hits[0].chunk_id, "c-1");
}

#[test]
fn 重建索引不会重复命中() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");
    检索(&conn).rebuild_index("v-people-growdu").expect("重建索引");

    let hits = 检索(&conn)
        .search(&SearchQuery::for_retrieval("v-people-growdu", "内存管理"))
        .expect("检索");
    assert_eq!(hits.len(), 1, "重建索引后同一段内容只应出现一次");
}

#[test]
fn 条目删除后重建索引不再命中() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");
    SqliteKnowledgeRepository::new(&conn)
        .delete_item("k-1")
        .expect("删除条目");
    检索(&conn).rebuild_index("v-people-growdu").expect("重建索引");

    let hits = 检索(&conn)
        .search(&SearchQuery::for_retrieval("v-people-growdu", "所有权"))
        .expect("检索");
    assert!(hits.is_empty(), "条目删除后不应再被检索到");
}

#[test]
fn 全文索引不污染用户表计数() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    let before = user_tables(&conn);
    assert_eq!(before.len(), 35, "迁移后应当恰好 35 张用户表");

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");

    let after = user_tables(&conn);
    assert_eq!(
        after.len(),
        35,
        "FTS5 虚拟表不是业务表，不应计入用户表数量"
    );
    assert_eq!(after, before, "建索引前后用户表集合应当一致");
}

#[test]
fn 索引状态记录在索引登记表里() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");

    let row: (String, String, String) = conn
        .query_row(
            "SELECT index_kind, status, detail FROM knowledge_indexes WHERE index_id = ?1",
            ["v-people-growdu:fts"],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .expect("索引登记表里应当有一行记录");
    assert_eq!(row.0, "fts");
    assert_eq!(row.1, "ready");
    assert_eq!(row.2, "3", "索引条目数应当记在 detail 里");
}

#[test]
fn 查不到内容时返回空结果() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");

    let hits = 检索(&conn)
        .search(&SearchQuery::for_retrieval("v-people-growdu", "量子纠缠"))
        .expect("检索");
    assert!(hits.is_empty());
}

#[test]
fn 特殊字符查询不会让检索崩掉() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");

    // `%` 与 `_` 是 LIKE 通配符，不转义就会把整库都匹配出来。
    for query in ["*", "%", "_", "\"", "()", "NEAR(", "所有权 OR", "-所有权"] {
        let hits = 检索(&conn)
            .search(&SearchQuery::for_retrieval("v-people-growdu", query))
            .expect("检索");
        assert!(hits.is_empty(), "查询 {query:?} 不应当命中任何内容");
    }
}

#[test]
fn 命中按相关度从高到低排列() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");

    let hits = 检索(&conn)
        .search(&SearchQuery::for_retrieval("v-people-growdu", "所有权"))
        .expect("检索");

    assert_eq!(hits.len(), 3, "三个切片都包含该词（标题也进了索引）");
    for pair in hits.windows(2) {
        assert!(
            pair[0].score >= pair[1].score,
            "相关度应当从高到低：{} 然后 {}",
            pair[0].score,
            pair[1].score
        );
    }
}

#[test]
fn 别的数字人检索不到别人的条目() {
    let (_dir, conn) = 数据库();
    准备数据(&conn);

    检索(&conn).rebuild_index("v-people-growdu").expect("建立索引");

    let hits = 检索(&conn)
        .search(&SearchQuery::for_retrieval("v-people-other", "所有权"))
        .expect("检索");
    assert!(hits.is_empty(), "检索必须按数字人隔离");
}

#[test]
fn 限定知识分类时只返回该分类的命中() {
    let (_dir, conn) = 数据库();
    let repo = SqliteKnowledgeSearchRepository::new(&conn);

    建条目(&conn, "kn-tech", "技术", "逻辑解码怎么实现");
    建条目(&conn, "kn-life", "生活", "逻辑解码怎么实现");
    建索引(&conn);

    let 全部 = repo
        .search(&SearchQuery::new("v-people-growdu", "逻辑解码"))
        .expect("检索应当成功");
    assert_eq!(全部.len(), 2, "没限分类时两类都能命中");

    let 只技术 = repo
        .search(
            &SearchQuery::new("v-people-growdu", "逻辑解码")
                .with_knowledge_types(vec!["技术".to_string()]),
        )
        .expect("检索应当成功");
    assert_eq!(只技术.len(), 1, "限定分类后只该命中那一类");
    assert_eq!(只技术[0].knowledge_type, "技术");
}

#[test]
fn 限定的分类没有命中时返回空结果() {
    let (_dir, conn) = 数据库();
    let repo = SqliteKnowledgeSearchRepository::new(&conn);

    建条目(&conn, "kn-tech", "技术", "逻辑解码怎么实现");
    建索引(&conn);

    let 结果 = repo
        .search(
            &SearchQuery::new("v-people-growdu", "逻辑解码")
                .with_knowledge_types(vec!["时事".to_string()]),
        )
        .expect("检索应当成功");
    assert!(结果.is_empty());
}
