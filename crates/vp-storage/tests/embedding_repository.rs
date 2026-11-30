//! 知识向量仓储的集成测试。
//!
//! 覆盖向量检索这条路的存储侧：向量挂在切片上，检索时按余弦相似度
//! 排序返回，维度对不上的向量不参与比较。
//!
//! 断言都对着真实 SQLite 库跑，不是对着 mock。

use chrono::Utc;
use vp_domain::knowledge::{EmbeddingRecord, KnowledgeChunk, KnowledgeItem};
use vp_domain::ports::{EmbeddingRepository, KnowledgeRepository, PersonRepository, VPerson};
use vp_storage::repository::{SqliteEmbeddingRepository, SqliteKnowledgeRepository, SqlitePersonRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 造一条检索查询。
fn 查询(person_id: &str) -> vp_domain::knowledge::SearchQuery {
    vp_domain::knowledge::SearchQuery::for_retrieval(person_id, "测试")
}

fn 数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    (dir, conn)
}

fn 建人(conn: &rusqlite::Connection) {
    SqlitePersonRepository::new(conn)
        .upsert_person(&VPerson {
            person_id: "v-people-growdu".into(),
            display_name: "Growdu".into(),
            positioning: "技术型数字人".into(),
            instance_id: "inst-001".into(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .expect("写入数字人");
}

/// 建一个条目与两条切片。
fn 建条目与切片(conn: &rusqlite::Connection, knowledge_id: &str) {
    let 知识 = SqliteKnowledgeRepository::new(conn);
    let mut 条目 = KnowledgeItem::new(
        "v-people-growdu",
        knowledge_id,
        "Rust 所有权",
        "技术笔记",
        "所有权是 Rust 的核心概念。",
        "file:///notes/rust.md",
    )
    .expect("条目参数应当合法");
    条目.lifecycle = vp_domain::knowledge::KnowledgeLifecycle::Active;
    条目.verification_status = vp_domain::knowledge::VerificationStatus::Passed;
    知识.save_item(&条目).expect("保存条目");

    for (seq, 内容) in ["所有权是 Rust 的核心概念。", "借用检查器在编译期阻止悬垂引用。"]
        .iter()
        .enumerate()
    {
        知识
            .save_chunks(&[KnowledgeChunk::new(
                format!("{knowledge_id}-c{seq}"),
                knowledge_id,
                seq as u32,
                *内容,
                None,
                None,
            )
            .expect("切片参数应当合法")])
            .expect("保存切片");
    }
}

#[test]
fn 向量存下来能按相似度检索到() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    建条目与切片(&conn, "k-1");
    let 向量仓储 = SqliteEmbeddingRepository::new(&conn);

    向量仓储
        .save_embedding(&EmbeddingRecord::new(
            "k-1-c0",
            "k-1",
            "v-people-growdu",
            "local",
            "local-bag",
            vec![1.0, 0.0],
        ))
        .expect("保存向量");
    向量仓储
        .save_embedding(&EmbeddingRecord::new(
            "k-1-c1",
            "k-1",
            "v-people-growdu",
            "local",
            "local-bag",
            vec![0.0, 1.0],
        ))
        .expect("保存向量");

    let 命中 = 向量仓储
        .search_by_vector(&查询("v-people-growdu"), &[0.9, 0.1])
        .expect("向量检索应当成功");

    assert_eq!(命中.len(), 2, "两条切片都该被检索到");
    assert_eq!(命中[0].chunk_id, "k-1-c0", "更近的排前面");
    assert!(
        命中[0].score > 命中[1].score,
        "相似度要递减：{} vs {}",
        命中[0].score,
        命中[1].score
    );
    assert_eq!(命中[0].title, "Rust 所有权", "命中要带着来源");
    assert_eq!(命中[0].source_uri, "file:///notes/rust.md");
}

#[test]
fn 维度对不上的向量不参与比较() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    建条目与切片(&conn, "k-1");
    let 向量仓储 = SqliteEmbeddingRepository::new(&conn);

    向量仓储
        .save_embedding(&EmbeddingRecord::new(
            "k-1-c0",
            "k-1",
            "v-people-growdu",
            "local",
            "local-bag",
            vec![1.0, 0.0],
        ))
        .expect("保存向量");

    // 换了嵌入模型，维度就变了：老的向量不能和新查询混着比。
    let 命中 = 向量仓储
        .search_by_vector(&查询("v-people-growdu"), &[1.0, 0.0, 0.0])
        .expect("向量检索应当成功");

    assert!(命中.is_empty(), "维度不一样就没有可比的结果");
}

#[test]
fn 反方向的向量不算命中() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    建条目与切片(&conn, "k-1");
    let 向量仓储 = SqliteEmbeddingRepository::new(&conn);

    向量仓储
        .save_embedding(&EmbeddingRecord::new(
            "k-1-c0",
            "k-1",
            "v-people-growdu",
            "local",
            "local-bag",
            vec![1.0, 0.0],
        ))
        .expect("保存向量");

    let 命中 = 向量仓储
        .search_by_vector(&查询("v-people-growdu"), &[-1.0, 0.0])
        .expect("向量检索应当成功");

    assert!(命中.is_empty(), "方向相反的片段不是「意思相近」");
}

#[test]
fn 删掉条目会清掉它的向量() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    建条目与切片(&conn, "k-1");
    let 向量仓储 = SqliteEmbeddingRepository::new(&conn);

    向量仓储
        .save_embedding(&EmbeddingRecord::new(
            "k-1-c0",
            "k-1",
            "v-people-growdu",
            "local",
            "local-bag",
            vec![1.0, 0.0],
        ))
        .expect("保存向量");

    向量仓储.delete_embeddings("k-1").expect("删向量");

    let 命中 = 向量仓储
        .search_by_vector(&查询("v-people-growdu"), &[1.0, 0.0])
        .expect("向量检索应当成功");
    assert!(命中.is_empty(), "删掉了就不该再命中");
}

#[test]
fn 别人的数字人不被检索到() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    建条目与切片(&conn, "k-1");
    let 向量仓储 = SqliteEmbeddingRepository::new(&conn);

    向量仓储
        .save_embedding(&EmbeddingRecord::new(
            "k-1-c0",
            "k-1",
            "v-people-growdu",
            "local",
            "local-bag",
            vec![1.0, 0.0],
        ))
        .expect("保存向量");

    let 命中 = 向量仓储
        .search_by_vector(&查询("另一个人"), &[1.0, 0.0])
        .expect("向量检索应当成功");
    assert!(命中.is_empty(), "知识是按数字人分的");
}

#[test]
fn 切片不存在时保存向量会报错() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    let 向量仓储 = SqliteEmbeddingRepository::new(&conn);

    let 结果 = 向量仓储.save_embedding(&EmbeddingRecord::new(
        "不存在的切片",
        "k-1",
        "v-people-growdu",
        "local",
        "local-bag",
        vec![1.0, 0.0],
    ));

    assert!(结果.is_err(), "没有这条切片就不能挂向量");
}

#[test]
fn 向量检索也要按知识分类过滤() {
    let (_dir, conn) = 数据库();
    建人(&conn);
    建条目与切片(&conn, "k-1");
    let 向量仓储 = SqliteEmbeddingRepository::new(&conn);

    向量仓储
        .save_embedding(&EmbeddingRecord::new(
            "k-1-c0",
            "k-1",
            "v-people-growdu",
            "local",
            "local-bag",
            vec![1.0, 0.0],
        ))
        .expect("保存向量");

    // 选了别的分类，就不该命中——两路过滤口径必须一样。
    let mut 查询 = vp_domain::knowledge::SearchQuery::for_retrieval("v-people-growdu", "测试");
    查询.knowledge_types = vec!["别的分类".into()];

    let 命中 = 向量仓储
        .search_by_vector(&查询, &[1.0, 0.0])
        .expect("向量检索应当成功");
    assert!(命中.is_empty(), "分类对不上就不该命中：{命中:?}");

    // 分类对得上，就该命中。
    let mut 查询 = vp_domain::knowledge::SearchQuery::for_retrieval("v-people-growdu", "测试");
    查询.knowledge_types = vec!["技术笔记".into()];
    let 命中 = 向量仓储
        .search_by_vector(&查询, &[1.0, 0.0])
        .expect("向量检索应当成功");
    assert_eq!(命中.len(), 1, "分类对得上就该命中");
}
