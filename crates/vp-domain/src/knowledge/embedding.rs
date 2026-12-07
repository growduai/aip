//! 知识切片的向量。
//!
//! 关键词检索（BM25）只能找到「用词一样」的片段；向量检索能找到
//! 「说法不同、意思相近」的片段。两者合起来才是完整的检索
//! （`docs/kernel.md` §2.7.3 的检索要求）。
//!
//! 向量属于切片：切片是检索的最小单位，向量也挂在切片上。

use serde::{Deserialize, Serialize};

/// 一条切片的向量。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EmbeddingRecord {
    /// 切片标识。
    pub chunk_id: String,
    /// 知识条目标识。
    pub knowledge_id: String,
    /// 数字人标识。
    pub person_id: String,
    /// 算向量的供应方标识。
    pub provider_id: String,
    /// 算向量的模型标识。
    pub model_id: String,
    /// 向量维度。
    pub dimensions: usize,
    /// 向量本身。
    pub vector: Vec<f32>,
}

impl EmbeddingRecord {
    /// 新建一条向量记录。
    pub fn new(
        chunk_id: impl Into<String>,
        knowledge_id: impl Into<String>,
        person_id: impl Into<String>,
        provider_id: impl Into<String>,
        model_id: impl Into<String>,
        vector: Vec<f32>,
    ) -> Self {
        let dimensions = vector.len();
        Self {
            chunk_id: chunk_id.into(),
            knowledge_id: knowledge_id.into(),
            person_id: person_id.into(),
            provider_id: provider_id.into(),
            model_id: model_id.into(),
            dimensions,
            vector,
        }
    }
}

/// 余弦相似度。
///
/// 两个向量都归一化过时，余弦相似度就是点积；没归一化就除以模长。
/// 返回值在 -1 到 1 之间，1 表示同向。
pub fn 余弦相似度(左: &[f32], 右: &[f32]) -> f64 {
    if 左.len() != 右.len() || 左.is_empty() {
        return 0.0;
    }
    let mut 点积 = 0.0f64;
    let mut 左模长 = 0.0f64;
    let mut 右模长 = 0.0f64;
    for (a, b) in 左.iter().zip(右) {
        点积 += *a as f64 * *b as f64;
        左模长 += (*a as f64) * (*a as f64);
        右模长 += (*b as f64) * (*b as f64);
    }
    if 左模长 == 0.0 || 右模长 == 0.0 {
        return 0.0;
    }
    点积 / (左模长.sqrt() * 右模长.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 同样的向量相似度是一() {
        let v = vec![0.6f32, 0.8];
        assert!((余弦相似度(&v, &v) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn 正交的向量相似度是零() {
        let 左 = vec![1.0f32, 0.0];
        let 右 = vec![0.0f32, 1.0];
        assert!(余弦相似度(&左, &右).abs() < 1e-9);
    }

    #[test]
    fn 维度不一样算零而不是报错() {
        // 维度不一样说明向量不是一套，混在一起比出来的数没有意义。
        assert_eq!(余弦相似度(&[1.0, 0.0], &[1.0, 0.0, 0.0]), 0.0);
        assert_eq!(余弦相似度(&[], &[]), 0.0);
    }

    #[test]
    fn 零向量不炸() {
        assert_eq!(余弦相似度(&[0.0, 0.0], &[1.0, 0.0]), 0.0);
    }

    #[test]
    fn 维度从向量长度来() {
        let 记录 = EmbeddingRecord::new("c1", "k1", "p1", "local", "local-bag", vec![0.1; 8]);
        assert_eq!(记录.dimensions, 8);
    }
}
