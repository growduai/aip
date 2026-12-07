//! 检索的混合排序与精排。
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
//!
//! 重排（`docs/kernel.md` §2.7.6 第二阶段的最后一项）在融合之后：
//! 名次丢掉了分数的大小关系，重排用更细的相关性判断再排一遍。
//! 它是**可选的**：没挂重排器就还是融合后的顺序。

use vp_domain::knowledge::{SearchHit, SearchQuery};
use vp_domain::ports::{EmbeddingRepository, KnowledgeSearchRepository, RepositoryError};
use vp_provider::embedding::{EmbeddingAdapter, 嵌入用途};
use vp_provider::rerank::RerankAdapter;

/// 融合两路命中的常数。
const 常数: f64 = 60.0;

/// 召回池至少要有多少候选。
///
/// 重排要在**比要返回的条数更多**的候选里挑，否则池子跟结果一样大，
/// 重排就是个摆设。
const 池下限: usize = 20;

/// 召回池最多有多少候选。
///
/// 再多就是白花钱：重排要发模型，候选越多越贵。
const 池上限: usize = 100;

/// 召回池的大小。
///
/// **有重排器时才多取**：重排要在比要返回的条数更多的候选里挑，
/// 否则池子跟结果一样大，重排就是个摆设。
///
/// 没有重排器时不多取——默认路径的行为跟以前一模一样。
fn 召回池(limit: usize, 有重排: bool) -> usize {
    if 有重排 {
        limit.saturating_mul(3).clamp(池下限, 池上限)
    } else {
        limit
    }
}

/// 混合检索：关键词 + 向量（+ 重排）。
///
/// 没有向量那路（没挂嵌入模型或向量仓储）时，退回纯关键词。
/// 没有重排器时，顺序还是融合后的名次。
pub fn 混合检索(
    search: &dyn KnowledgeSearchRepository,
    embeddings: Option<&dyn EmbeddingRepository>,
    embedding: Option<&dyn EmbeddingAdapter>,
    rerank: Option<&dyn RerankAdapter>,
    query: &SearchQuery,
) -> Result<Vec<SearchHit>, RepositoryError> {
    // 召回的池子要比要返回的多：重排要在更大的候选里挑。
    let 池 = 召回池(query.limit, rerank.is_some());
    let 召回查询 = query.clone().with_limit(池);

    let 关键词 = search.search(&召回查询)?;

    let 命中 = match 向量命中(embeddings, embedding, &召回查询, &query.text) {
        Some(向量) => 融合(关键词, 向量, 池),
        None => 关键词,
    };

    let 命中 = match rerank {
        Some(重排器) => 重排(命中, 重排器, &query.text),
        None => 命中,
    };

    let mut 命中 = 命中;
    命中.truncate(query.limit);
    Ok(命中)
}

/// 走向量那路取命中。
///
/// 任何一步失败都返回 `None`：退回关键词那条路，而不是让检索整个失败。
fn 向量命中(
    embeddings: Option<&dyn EmbeddingRepository>,
    embedding: Option<&dyn EmbeddingAdapter>,
    query: &SearchQuery,
    文本: &str,
) -> Option<Vec<SearchHit>> {
    let 仓储 = embeddings?;
    let 模型 = embedding?;

    let 查询向量 = 模型
        .embed(&[文本.to_string()], 嵌入用途::查询)
        .ok()?
        .into_iter()
        .next()
        .unwrap_or_default();
    if 查询向量.is_empty() {
        return None;
    }

    仓储.search_by_vector(query, &查询向量).ok()
}

/// 融合两路命中。
///
/// 只有一路有结果时不融合：直接按原来的分返回。
fn 融合(关键词: Vec<SearchHit>, 向量: Vec<SearchHit>, 上限: usize) -> Vec<SearchHit> {
    if 关键词.is_empty() || 向量.is_empty() {
        let mut 结果 = if 关键词.is_empty() { 向量 } else { 关键词 };
        结果.truncate(上限);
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
    结果.truncate(上限);
    结果
}

/// 精排：按重排器给的相关性分重排候选。
///
/// 三条规矩：
///
/// - **只换顺序，不换候选**：重排在前，召回在后，一个都不丢
/// - **重排坏了就退回融合后的顺序**：不能因为精排失败就让检索失败
/// - **重排分相同看召回分**：重排器给不出差别时，融合的名次说了算
///
/// `score` 的含义随排序步骤变：没重排时是融合分，重排后是重排分；
/// 没被重排器打分的候选保持召回分，排在所有被打分的候选之后。
fn 重排(命中: Vec<SearchHit>, 重排器: &dyn RerankAdapter, 查询: &str) -> Vec<SearchHit> {
    if 命中.len() < 2 {
        return 命中;
    }

    let 候选: Vec<String> = 命中.iter().map(|命中| 命中.content.clone()).collect();
    let 打分 = match 重排器.rerank(查询, &候选) {
        Ok(打分) => 打分,
        // 重排器坏了：保留原来的顺序。
        Err(_) => return 命中,
    };
    if 打分.is_empty() {
        return 命中;
    }

    let 召回分: Vec<f64> = 命中.iter().map(|命中| 命中.score).collect();
    let mut 已排 = vec![false; 命中.len()];
    let mut 新序: Vec<(usize, f64)> = Vec::with_capacity(命中.len());

    for (下标, 分) in 打分 {
        if 下标 < 命中.len() && !已排[下标] {
            已排[下标] = true;
            新序.push((下标, 分));
        }
    }
    // 同分看召回分。
    新序.sort_by(|左, 右| {
        右.1.partial_cmp(&左.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(
                召回分[右.0]
                    .partial_cmp(&召回分[左.0])
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    // 没被重排的候选按原顺序跟在后面。
    for (下标, 已) in 已排.iter().enumerate() {
        if !已 {
            新序.push((下标, 召回分[下标]));
        }
    }

    新序
        .into_iter()
        .map(|(下标, 分)| {
            let mut 命中 = 命中[下标].clone();
            命中.score = 分;
            命中
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 没有重排器时不多召回() {
        assert_eq!(
            召回池(10, false),
            10,
            "没重排器就按原来的条数召回，默认行为不能变"
        );
    }

    #[test]
    fn 有重排器时召回池更大() {
        assert!(
            召回池(10, true) > 10,
            "重排要有得挑，池子得比结果大"
        );
        assert_eq!(召回池(1, true), 池下限, "至少这么多");
        assert_eq!(召回池(1000, true), 池上限, "最多这么多");
    }
}
