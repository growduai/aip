//! 知识检索支持分类范围的测试。
//!
//! 依据 `docs/ui.md` §4.6.3：用户能选知识范围。
//! 范围就是「这次只用哪几类知识」——没选就是全都用，
//! 选了就不该把别的分类混进来。

use vp_domain::knowledge::{SearchHit, SearchQuery};

fn 命中(知识类型: &str) -> SearchHit {
    SearchHit {
        chunk_id: format!("chunk-{知识类型}"),
        knowledge_id: format!("kn-{知识类型}"),
        title: "标题".to_string(),
        content: "内容".to_string(),
        seq: 0,
        source_uri: "file:///notes.md".to_string(),
        source_locator: None,
        source_sha256: None,
        score: 1.0,
        knowledge_type: 知识类型.to_string(),
    }
}

#[test]
fn 检索默认不限制知识分类() {
    let 查询 = SearchQuery::new("v-people-growdu", "逻辑解码");

    assert!(查询.knowledge_types.is_empty(), "没选范围就是什么都不限");
}

#[test]
fn 检索可以带知识分类范围() {
    let 查询 = SearchQuery::new("v-people-growdu", "逻辑解码")
        .with_knowledge_types(vec!["技术".to_string()]);

    assert_eq!(查询.knowledge_types, vec!["技术".to_string()]);
}

#[test]
fn 命中的知识分类要带出来() {
    let 命中 = 命中("技术");

    assert_eq!(命中.knowledge_type, "技术");
}
