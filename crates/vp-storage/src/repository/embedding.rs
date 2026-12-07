//! 知识向量仓储。
//!
//! 向量挂在切片表上：切片是检索的最小单位，向量也挂在切片上，
//! 不另起一张表（33 张核心表的清单是 `docs/kernel.md` §6.1 的裁定）。
//!
//! 余弦相似度在 Rust 这边算：SQLite 没有向量扩展，
//! 本机知识量也不大，把向量读上来算一遍更直白。

use rusqlite::Connection;
use vp_domain::knowledge::{EmbeddingRecord, SearchHit, SearchQuery, 余弦相似度};
use vp_domain::ports::{EmbeddingRepository, RepositoryError};

/// SQLite 知识向量仓储。
pub struct SqliteEmbeddingRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteEmbeddingRepository<'a> {
    /// 建一个仓储。
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl EmbeddingRepository for SqliteEmbeddingRepository<'_> {
    fn save_embedding(&self, record: &EmbeddingRecord) -> Result<(), RepositoryError> {
        let 字节 = 打包(&record.vector);
        let 影响 = self
            .conn
            .execute(
                "UPDATE knowledge_chunks
                 SET embedding = ?1, embedding_provider = ?2, embedding_model = ?3, embedding_dim = ?4
                 WHERE chunk_id = ?5",
                rusqlite::params![
                    字节,
                    record.provider_id,
                    record.model_id,
                    record.dimensions as i64,
                    record.chunk_id
                ],
            )
            .map_err(storage_err)?;

        if 影响 == 0 {
            return Err(RepositoryError::InvalidData(format!(
                "找不到切片：{}",
                record.chunk_id
            )));
        }
        Ok(())
    }

    fn search_by_vector(
        &self,
        query: &SearchQuery,
        vector: &[f32],
    ) -> Result<Vec<SearchHit>, RepositoryError> {
        if vector.is_empty() || query.limit == 0 {
            return Ok(Vec::new());
        }

        // 过滤条件与关键词那路一致：生命周期、核验状态、知识分类。
        let mut sql = String::from(
            "SELECT c.chunk_id, c.knowledge_id, i.title, c.content, c.seq,
                    i.source_uri, i.source_locator, i.source_sha256, i.type, c.embedding
             FROM knowledge_chunks c
             JOIN knowledge_items i ON i.knowledge_id = c.knowledge_id
             WHERE i.person_id = ?1 AND c.embedding IS NOT NULL AND c.embedding_dim = ?2",
        );
        let mut 参数: Vec<rusqlite::types::Value> = vec![
            rusqlite::types::Value::Text(query.person_id.clone()),
            rusqlite::types::Value::Integer(vector.len() as i64),
        ];

        if let Some(生命周期) = query.lifecycle {
            sql.push_str(" AND i.lifecycle = ?");
            参数.push(rusqlite::types::Value::Text(生命周期.as_str().to_string()));
        }
        if let Some(状态) = query.verification_status {
            sql.push_str(" AND i.verification_status = ?");
            参数.push(rusqlite::types::Value::Text(状态.as_str().to_string()));
        }
        if !query.knowledge_types.is_empty() {
            let 占位 = query
                .knowledge_types
                .iter()
                .map(|_| "?".to_string())
                .collect::<Vec<_>>()
                .join(", ");
            sql.push_str(&format!(" AND i.type IN ({占位})"));
            for 分类 in &query.knowledge_types {
                参数.push(rusqlite::types::Value::Text(分类.clone()));
            }
        }

        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let mut 行 = stmt
            .query(rusqlite::params_from_iter(参数.iter()))
            .map_err(storage_err)?;

        let mut 结果: Vec<(f64, SearchHit)> = Vec::new();
        while let Some(row) = 行.next().map_err(storage_err)? {
            let 字节: Vec<u8> = row.get(9).map_err(storage_err)?;
            let 向量 = 解包(&字节);
            let 相似度 = 余弦相似度(vector, &向量);
            // 负分不算命中：方向相反的片段不是「意思相近」。
            if 相似度 <= 0.0 {
                continue;
            }
            let mut 命中 = hit_from_row(row)?;
            // 相关度就是余弦相似度：命中要带着自己的分数回去。
            命中.score = 相似度;
            结果.push((相似度, 命中));
        }

        结果.sort_by(|左, 右| {
            右.0
                .partial_cmp(&左.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        结果.truncate(query.limit);
        Ok(结果.into_iter().map(|(_, 命中)| 命中).collect())
    }

    fn delete_embeddings(&self, knowledge_id: &str) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "UPDATE knowledge_chunks
                 SET embedding = NULL, embedding_provider = NULL, embedding_model = NULL, embedding_dim = NULL
                 WHERE knowledge_id = ?1",
                [knowledge_id],
            )
            .map_err(storage_err)?;
        Ok(())
    }
}

/// 把向量打包成字节。
fn 打包(向量: &[f32]) -> Vec<u8> {
    let mut 字节 = Vec::with_capacity(向量.len() * 4);
    for 值 in 向量 {
        字节.extend_from_slice(&值.to_le_bytes());
    }
    字节
}

/// 把字节解回向量。
fn 解包(字节: &[u8]) -> Vec<f32> {
    字节
        .as_chunks::<4>()
        .0
        .iter()
        .map(|块| f32::from_le_bytes(*块))
        .collect()
}

/// 命中记录。
fn hit_from_row(row: &rusqlite::Row<'_>) -> Result<SearchHit, RepositoryError> {
    let chunk_id: String = row.get(0).map_err(storage_err)?;
    let knowledge_id: String = row.get(1).map_err(storage_err)?;
    let title: String = row.get(2).map_err(storage_err)?;
    let content: String = row.get(3).map_err(storage_err)?;
    let seq: i64 = row.get(4).map_err(storage_err)?;
    let source_uri: String = row.get(5).map_err(storage_err)?;
    let source_locator: Option<String> = row.get(6).map_err(storage_err)?;
    let source_sha256: Option<String> = row.get(7).map_err(storage_err)?;
    let knowledge_type: String = row.get(8).map_err(storage_err)?;

    Ok(SearchHit {
        chunk_id,
        knowledge_id,
        title,
        content,
        seq: u32::try_from(seq)
            .map_err(|_| RepositoryError::InvalidData(format!("切片序号不合法：{seq}")))?,
        source_uri,
        source_locator,
        source_sha256,
        score: 0.0,
        knowledge_type,
    })
}

/// 数据库错误转成仓储错误。
fn storage_err(error: rusqlite::Error) -> RepositoryError {
    RepositoryError::Storage(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 向量打包解包是对称的() {
        let 原 = vec![0.5f32, -0.25, 1.0];
        let 解 = 解包(&打包(&原));
        assert_eq!(原, 解);
    }

    #[test]
    fn 长度不对的字节解出来是空的或截断的() {
        assert_eq!(解包(&[1, 2, 3]), Vec::<f32>::new());
        assert_eq!(解包(&[0, 0, 0, 0, 0]).len(), 1);
    }
}
