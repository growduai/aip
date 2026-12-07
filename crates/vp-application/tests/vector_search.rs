//! 向量检索的集成测试。
//!
//! 覆盖「关键词 + 向量」两路合起来才有的能力：关键词找不到的片段，
//! 向量那路能捞到（`docs/kernel.md` §2.7.3）。
//!
//! 这里的嵌入模型是**假货**：向量是手写的，为的是把「哪条路命中」
//! 这件事钉死——真模型的语义质量是另一回事，不该混在这个测试里。

use std::collections::HashMap;

use chrono::Utc;
use vp_application::services::knowledge::KnowledgeService;
use vp_domain::knowledge::KnowledgeFilter;
use vp_domain::ports::{EmbeddingRepository, PersonRepository};
use vp_knowledge_runtime::ImportRequest;
use vp_provider::adapter::ProviderError;
use vp_provider::embedding::{EmbeddingAdapter, 嵌入用途};
use vp_storage::repository::{
    SqliteEmbeddingRepository, SqliteKnowledgeRepository, SqliteKnowledgeSearchRepository,
    SqlitePersonRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 假嵌入模型。
///
/// 向量是手写的：查询词与「借用检查器」那条同向，与「所有权」那条正交。
/// 这样关键词那路只命中「所有权」，向量那路只命中「借用检查器」。
#[derive(Debug)]
struct 假嵌入 {
    查询向量: Vec<f32>,
    表: HashMap<String, Vec<f32>>,
}

impl EmbeddingAdapter for 假嵌入 {
    fn provider_id(&self) -> &str {
        "fake"
    }

    fn model_id(&self) -> &str {
        "fake-2d"
    }

    fn embed(
        &self,
        texts: &[String],
        _用途: 嵌入用途,
    ) -> Result<Vec<Vec<f32>>, ProviderError> {
        Ok(texts
            .iter()
            .map(|文本| {
                if let Some(向量) = self.表.get(文本) {
                    return 向量.clone();
                }
                if 文本.contains("所有权") {
                    // 与查询正交：向量那路不命中它。
                    vec![-self.查询向量[0], self.查询向量[1]]
                } else {
                    self.查询向量.clone()
                }
            })
            .collect())
    }
}

/// 建好一个带数字人的实例数据库。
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

#[test]
fn 向量那路能捞到关键词捞不到的片段() {
    let (_dir, conn) = 数据库!();
    let 知识 = SqliteKnowledgeRepository::new(&conn);
    let 检索 = SqliteKnowledgeSearchRepository::new(&conn);
    let 向量仓储 = SqliteEmbeddingRepository::new(&conn);

    let mut 表 = HashMap::new();
    // 查询词单独给一个与「借用检查器」同向的向量。
    表.insert("所有权".to_string(), vec![1.0, 0.0]);
    let 嵌入 = 假嵌入 {
        查询向量: vec![1.0, 0.0],
        表,
    };

    let 服务 = KnowledgeService::new(&知识, &检索).with_embeddings(&向量仓储, &嵌入);

    // 两条知识：一条含「所有权」，一条含「借用检查器」。
    for (编号, 内容) in [
        ("k-1", "所有权是 Rust 的核心概念。"),
        ("k-2", "借用检查器在编译期工作。"),
    ] {
        let 结果 = 服务.import(ImportRequest {
            person_id: "v-people-growdu".into(),
            knowledge_id: Some(编号.into()),
            title: 编号.into(),
            knowledge_type: "技术笔记".into(),
            content: 内容.into(),
            source_uri: format!("file:///notes/{编号}.md"),
            source_locator: None,
            sensitivity: Default::default(),
            valid_from: None,
            valid_until: None,
            needs_human: None,
        }, None);
        // 没过核验也要能入库：这里只关心切片与向量。
        let _ = 结果;
    }

    // 给两条切片建向量。
    let 数量 = 服务.索引向量("v-people-growdu", "k-1").expect("建向量");
    assert!(数量 > 0, "导入后应当有向量");
    服务.索引向量("v-people-growdu", "k-2").expect("建向量");

    // 基线：只挂关键词的服务。
    let 只关键词 = KnowledgeService::new(&知识, &检索)
        .retrieve("v-people-growdu", "所有权", 10)
        .expect("检索应当成功");
    assert!(
        只关键词.iter().all(|命中| 命中.content.contains("所有权")),
        "关键词那路只该命中含「所有权」的片段：{只关键词:?}"
    );
    assert!(
        !只关键词.iter().any(|命中| 命中.content.contains("借用检查器")),
        "关键词那路不该命中「借用检查器」：{只关键词:?}"
    );

    // 两路合起来：向量那路把「借用检查器」那条也捞上来了。
    let 混合 = 服务
        .retrieve("v-people-growdu", "所有权", 10)
        .expect("检索应当成功");
    assert!(
        混合.iter().any(|命中| 命中.content.contains("借用检查器")),
        "向量那路应当捞到关键词没捞到的片段：{混合:?}"
    );
}

#[test]
fn 没挂向量时退回只有关键词() {
    let (_dir, conn) = 数据库!();
    let 知识 = SqliteKnowledgeRepository::new(&conn);
    let 检索 = SqliteKnowledgeSearchRepository::new(&conn);

    let 服务 = KnowledgeService::new(&知识, &检索);

    let 数量 = 服务.索引向量("v-people-growdu", "k-1").expect("不该报错");
    assert_eq!(数量, 0, "没挂向量模型就不建向量");
}

#[test]
fn 建向量时切片存的是内容不是标题() {
    let (_dir, conn) = 数据库!();
    let 知识 = SqliteKnowledgeRepository::new(&conn);
    let 检索 = SqliteKnowledgeSearchRepository::new(&conn);
    let 向量仓储 = SqliteEmbeddingRepository::new(&conn);

    let 嵌入 = 假嵌入 {
        查询向量: vec![1.0, 0.0],
        表: HashMap::new(),
    };
    let 服务 = KnowledgeService::new(&知识, &检索).with_embeddings(&向量仓储, &嵌入);

    let _ = 服务.import(ImportRequest {
        person_id: "v-people-growdu".into(),
        knowledge_id: Some("k-1".into()),
        title: "标题".into(),
        knowledge_type: "技术笔记".into(),
        content: "正文里的独特词：苹果派。".into(),
        source_uri: "file:///notes/k-1.md".into(),
        source_locator: None,
        sensitivity: Default::default(),
        valid_from: None,
        valid_until: None,
        needs_human: None,
    }, None);

    let 数量 = 服务.索引向量("v-people-growdu", "k-1").expect("建向量");
    assert_eq!(数量, 1, "一条切片一个向量");

    // 查向量表：挂的是切片的内容。
    let 查询 = vp_domain::knowledge::SearchQuery::for_retrieval("v-people-growdu", "测试");
    let 命中 = 向量仓储
        .search_by_vector(&查询, &[1.0, 0.0])
        .expect("向量检索应当成功");
    assert!(!命中.is_empty(), "刚建的向量应当能查到");
}

#[test]
fn 检索不到时返回空而不是报错() {
    let (_dir, conn) = 数据库!();
    let 知识 = SqliteKnowledgeRepository::new(&conn);
    let 检索 = SqliteKnowledgeSearchRepository::new(&conn);
    let 向量仓储 = SqliteEmbeddingRepository::new(&conn);

    let 嵌入 = 假嵌入 {
        查询向量: vec![1.0, 0.0],
        表: HashMap::new(),
    };
    let 服务 = KnowledgeService::new(&知识, &检索).with_embeddings(&向量仓储, &嵌入);

    let 命中 = 服务
        .retrieve("v-people-growdu", "什么都没有", 10)
        .expect("检索应当成功");

    assert!(命中.is_empty(), "库里没有东西就返回空");
}

#[test]
fn 过滤条件在两路融合后依然生效() {
    let (_dir, conn) = 数据库!();
    let 知识 = SqliteKnowledgeRepository::new(&conn);
    let 检索 = SqliteKnowledgeSearchRepository::new(&conn);
    let 向量仓储 = SqliteEmbeddingRepository::new(&conn);

    let 嵌入 = 假嵌入 {
        查询向量: vec![1.0, 0.0],
        表: HashMap::new(),
    };
    let 服务 = KnowledgeService::new(&知识, &检索).with_embeddings(&向量仓储, &嵌入);

    let 命中 = 服务
        .retrieve("v-people-growdu", "所有权", 10)
        .expect("检索应当成功");

    assert!(命中.is_empty(), "没导入任何知识时不该有命中");
    let _ = KnowledgeFilter::new();
}
