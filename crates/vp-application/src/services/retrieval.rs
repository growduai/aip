//! 检索的混合排序。
//!
//! 关键词（BM25）与向量（余弦相似度）两路各出各的名次，
//! 用 RRF（倒数排名融合）合并。
//!
//! **为什么用 RRF 而不是把两路的分加起来**：BM25 分没有上界，
//! 余弦相似度在 -1 到 1 之间，不是一个量纲，直接相加没有意义；
//! 名次却可以比。常数 60 是文献里的常用值——名次靠后的加分被压得
//! 足够扁，但不为零，两路都排前面的片段要能赢过只有一路排前面的。
//!
//! 关键词那路是**必须**的：没有它，带停用词或特殊符号的查询会查不到
//! 东西。向量那路是加分项：没有它，检索照常工作，只是分不出
//! 「说法不同、意思相近」。

use vp_domain::knowledge::{SearchHit, SearchQuery};
use vp_domain::ports::{EmbeddingRepository, KnowledgeSearchRepository, RepositoryError};
use vp_provider::embedding::{EmbeddingAdapter, 嵌入用途};

/// 融合两路命中的常数。
const 常数: f64 = 60.0;

/// 混合检索：关键词 + 向量。
///
/// 没有向量那路（没挂嵌入模型或向量仓储）时，退回纯关键词。
pub fn 混合检索(
    search: &dyn KnowledgeSearchRepository,
    embeddings: Option<&dyn EmbeddingRepository>,
    embedding: Option<&dyn EmbeddingAdapter>,
    query: &SearchQuery,
) -> Result<Vec<SearchHit>, RepositoryError> {
    let 关键词 = search.search(query)?;

    let (Some(仓储), Some(模型)) = (embeddings, embedding) else {
        return Ok(关键词);
    };

    // 嵌入模型挂了不该让检索整个失败：退回关键词那条路。
    let 查询向量 = match 模型.embed(std::slice::from_ref(&query.text), 嵌入用途::查询) {
        Ok(向量) => 向量.into_iter().next().unwrap_or_default(),
        Err(_) => return Ok(关键词),
    };
    if 查询向量.is_empty() {
        return Ok(关键词);
    }

    let 向量命中 = 仓储.search_by_vector(query, &查询向量)?;
    Ok(融合(关键词, 向量命中, query.limit))
}

/// 融合两路命中。
///
/// 只有一路有结果时不融合：直接按原来的分返回。
fn 融合(关键词: Vec<SearchHit>, 向量: Vec<SearchHit>, limit: usize) -> Vec<SearchHit> {
    if 关键词.is_empty() || 向量.is_empty() {
        let mut 结果 = if 关键词.is_empty() { 向量 } else { 关键词 };
        结果.truncate(limit);
        return 结果;
    }

    let mut 分数: std::collections::BTreeMap<String, (f64, SearchHit)> = std::collections::BTreeMap::new();
    for (名次, 命中) in 关键词.iter().enumerate() {
        let 项 = 分数
            .entry(命中.chunk_id.clone())
            .or_insert_with(|| (0.0, 命中.clone()));
        项.0 += 1.0 / (常数 + 名次 as f64 + 1.0);
    }
    for (名次, 命中) in 向量.iter().enumerate() {
        let 项 = 分数
            .entry(命中.chunk_id.clone())
            .or_insert_with(|| (0.0, 命中.clone()));
        项.0 += 1.0 / (常数 + 名次 as f64 + 1.0);
    }

    let mut 结果: Vec<SearchHit> = 分数
        .into_values()
        .map(|(分, mut 命中)| {
            // score 记的是融合后的排名分：BM25 分与余弦相似度不能混着给。
            命中.score = 分;
            命中
        })
        .collect();
    结果.sort_by(|左, 右| 右.score.partial_cmp(&左.score).unwrap_or(std::cmp::Ordering::Equal));
    结果.truncate(limit);
    结果
}
