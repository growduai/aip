//! 知识检索的 SQLite 实现。
//!
//! 依据 `docs/kernel.md` §2.7.6：第一阶段用 SQLite FTS5 做全文索引，配合元数据过滤、
//! 关键词匹配与来源追踪；向量检索不在第一阶段。
//!
//! 分词用 FTS5 内置的 trigram：中文整句会被切成一个 token，默认分词下
//! 「内存」这种两字词根本匹配不到。trigram 按子串匹配，短于三个字的词
//! 仍然匹配不到，因此短查询退回子串扫描。
//!
//! 索引表本身是 FTS5 虚拟表，不算业务表：`sqlite::user_tables` 会把它排除，
//! 「33 张核心表」的契约因此保持精确。

use rusqlite::types::Value;
use rusqlite::Connection;
use vp_domain::knowledge::{SearchHit, SearchQuery};
use vp_domain::ports::{KnowledgeSearchRepository, RepositoryError};

use super::storage_err;
use crate::repository::format_time;

/// 全文索引的虚拟表名。
const FTS_TABLE: &str = "knowledge_fts";

/// trigram 至少要三个字才能构成一个词。
const MIN_TRIGRAM_TERM: usize = 3;

/// 基于 SQLite 的知识检索仓储。
pub struct SqliteKnowledgeSearchRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteKnowledgeSearchRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

/// 建立全文索引表（不存在才建）。
fn ensure_fts_table(conn: &Connection) -> Result<(), RepositoryError> {
    conn.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS knowledge_fts USING fts5(
            chunk_id   UNINDEXED,
            knowledge_id UNINDEXED,
            title,
            content,
            tokenize = 'trigram'
         )",
    )
    .map_err(storage_err)
}

/// 把检索词拆成若干个原始词。
///
/// FTS5 的查询语法里 `*`、`(`、`"` 等字符有特殊含义，用户输入不能直接拼进
/// MATCH。这里按空白切开，交给匹配路径各自转义。
pub fn query_terms(text: &str) -> Vec<String> {
    text.split_whitespace()
        .filter(|term| !term.is_empty())
        .map(|term| term.to_string())
        .collect()
}

/// 把一个词变成 FTS5 的字面短语。
///
/// 双引号包起来之后词里的特殊字符就是字面量，引号本身用两个引号转义。
fn fts_phrase(term: &str) -> String {
    format!("\"{}\"", term.replace('"', "\"\""))
}

/// 是否所有词都长到可以用 trigram 匹配。
fn all_terms_indexable(terms: &[String]) -> bool {
    terms.iter().all(|term| term.chars().count() >= MIN_TRIGRAM_TERM)
}

/// 生成子串匹配用的 LIKE 模式。
///
/// `%`、`_` 与 `\` 在 LIKE 里是通配符，用户输入里的这些字符必须转义，
/// 否则搜一个 `%` 会把整库都匹配出来。
fn like_pattern(term: &str) -> String {
    let mut escaped = String::with_capacity(term.len() + 2);
    escaped.push('%');
    for c in term.chars() {
        if matches!(c, '\\' | '%' | '_') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped.push('%');
    escaped
}

impl KnowledgeSearchRepository for SqliteKnowledgeSearchRepository<'_> {
    fn rebuild_index(&self, person_id: &str) -> Result<(), RepositoryError> {
        ensure_fts_table(self.conn)?;
        self.update_index_record(person_id, "building", None)?;

        // 先清掉这个数字人已有的索引行，再按当前数据重建。
        self.conn
            .execute(
                "DELETE FROM knowledge_fts WHERE chunk_id IN (
                    SELECT c.chunk_id FROM knowledge_chunks c
                    JOIN knowledge_items i ON i.knowledge_id = c.knowledge_id
                    WHERE i.person_id = ?1)",
                [person_id],
            )
            .map_err(storage_err)?;

        self.conn
            .execute(
                "INSERT INTO knowledge_fts (chunk_id, knowledge_id, title, content)
                 SELECT c.chunk_id, c.knowledge_id, i.title, c.content
                 FROM knowledge_chunks c
                 JOIN knowledge_items i ON i.knowledge_id = c.knowledge_id
                 WHERE i.person_id = ?1",
                [person_id],
            )
            .map_err(storage_err)?;

        let indexed: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM knowledge_fts WHERE chunk_id IN (
                    SELECT c.chunk_id FROM knowledge_chunks c
                    JOIN knowledge_items i ON i.knowledge_id = c.knowledge_id
                    WHERE i.person_id = ?1)",
                [person_id],
                |row| row.get(0),
            )
            .map_err(storage_err)?;

        self.update_index_record(person_id, "ready", Some(indexed.to_string()))?;
        Ok(())
    }

    fn search(&self, query: &SearchQuery) -> Result<Vec<SearchHit>, RepositoryError> {
        let terms = query_terms(&query.text);
        if terms.is_empty() {
            return Ok(Vec::new());
        }

        if all_terms_indexable(&terms) {
            self.search_by_index(query, &terms)
        } else {
            self.search_by_substring(query, &terms)
        }
    }
}

impl SqliteKnowledgeSearchRepository<'_> {
    /// 用 FTS5 全文索引检索。
    fn search_by_index(
        &self,
        query: &SearchQuery,
        terms: &[String],
    ) -> Result<Vec<SearchHit>, RepositoryError> {
        // 索引表可能还没建过；没有索引就没有结果，不算错误。
        let exists: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [FTS_TABLE],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        if exists == 0 {
            return Ok(Vec::new());
        }

        let mut sql = format!(
            "SELECT c.chunk_id, c.knowledge_id, i.title, c.content, c.seq,
                    i.source_uri, i.source_locator, i.source_sha256,
                    -bm25({FTS_TABLE}, 0.0, 0.0, 1.0, 1.0) AS score, i.type
             FROM {FTS_TABLE} f
             JOIN knowledge_chunks c ON c.chunk_id = f.chunk_id
             JOIN knowledge_items i ON i.knowledge_id = c.knowledge_id
             WHERE {FTS_TABLE} MATCH ?1 AND i.person_id = ?2"
        );
        let expression = terms
            .iter()
            .map(|term| fts_phrase(term))
            .collect::<Vec<String>>()
            .join(" ");
        let mut params: Vec<Value> = vec![
            Value::Text(expression),
            Value::Text(query.person_id.clone()),
        ];

        if let Some(lifecycle) = query.lifecycle {
            sql.push_str(" AND i.lifecycle = ?");
            params.push(Value::Text(lifecycle.as_str().to_string()));
        }
        if let Some(status) = query.verification_status {
            sql.push_str(" AND i.verification_status = ?");
            params.push(Value::Text(status.as_str().to_string()));
        }

        // 知识分类范围：用户选了就只取这些分类，没选就什么都不限。
        if !query.knowledge_types.is_empty() {
            let 占位 = query
                .knowledge_types
                .iter()
                .map(|_| "?".to_string())
                .collect::<Vec<_>>()
                .join(", ");
            sql.push_str(&format!(" AND i.type IN ({占位})"));
            for 分类 in &query.knowledge_types {
                params.push(Value::Text(分类.clone()));
            }
        }
        sql.push_str(" ORDER BY score DESC LIMIT ?");
        params.push(Value::Integer(query.limit as i64));

        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt
            .query(rusqlite::params_from_iter(params.iter()))
            .map_err(storage_err)?;

        let mut hits = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            hits.push(hit_from_row(row)?);
        }
        Ok(hits)
    }

    /// 短词走子串扫描。
    ///
    /// trigram 匹配不到三个字以内的词，短查询改用 `LIKE` 逐词包含匹配。
    /// 这条路径没有相关度，命中按条目更新时间倒序。
    fn search_by_substring(
        &self,
        query: &SearchQuery,
        terms: &[String],
    ) -> Result<Vec<SearchHit>, RepositoryError> {
        let mut sql = String::from(
            "SELECT c.chunk_id, c.knowledge_id, i.title, c.content, c.seq,
                    i.source_uri, i.source_locator, i.source_sha256,
                    0.0 AS score, i.type
             FROM knowledge_chunks c
             JOIN knowledge_items i ON i.knowledge_id = c.knowledge_id
             WHERE i.person_id = ?1",
        );
        let mut params: Vec<Value> = vec![Value::Text(query.person_id.clone())];

        for term in terms {
            sql.push_str(" AND (c.content LIKE ? ESCAPE '\\' OR i.title LIKE ? ESCAPE '\\')");
            let pattern = like_pattern(term);
            params.push(Value::Text(pattern.clone()));
            params.push(Value::Text(pattern));
        }

        if let Some(lifecycle) = query.lifecycle {
            sql.push_str(" AND i.lifecycle = ?");
            params.push(Value::Text(lifecycle.as_str().to_string()));
        }
        if let Some(status) = query.verification_status {
            sql.push_str(" AND i.verification_status = ?");
            params.push(Value::Text(status.as_str().to_string()));
        }

        // 知识分类范围：用户选了就只取这些分类，没选就什么都不限。
        if !query.knowledge_types.is_empty() {
            let 占位 = query
                .knowledge_types
                .iter()
                .map(|_| "?".to_string())
                .collect::<Vec<_>>()
                .join(", ");
            sql.push_str(&format!(" AND i.type IN ({占位})"));
            for 分类 in &query.knowledge_types {
                params.push(Value::Text(分类.clone()));
            }
        }
        sql.push_str(" ORDER BY i.updated_at DESC, c.seq LIMIT ?");
        params.push(Value::Integer(query.limit as i64));

        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt
            .query(rusqlite::params_from_iter(params.iter()))
            .map_err(storage_err)?;

        let mut hits = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            hits.push(hit_from_row(row)?);
        }
        Ok(hits)
    }

    /// 登记索引状态。
    fn update_index_record(
        &self,
        person_id: &str,
        status: &str,
        detail: Option<String>,
    ) -> Result<(), RepositoryError> {
        let index_id = format!("{person_id}:fts");
        self.conn
            .execute(
                "INSERT INTO knowledge_indexes
                    (index_id, person_id, index_kind, status, detail, updated_at)
                 VALUES (?1, ?2, 'fts', ?3, ?4, ?5)
                 ON CONFLICT(index_id) DO UPDATE SET
                    status     = excluded.status,
                    detail     = excluded.detail,
                    updated_at = excluded.updated_at",
                rusqlite::params![
                    index_id,
                    person_id,
                    status,
                    detail,
                    format_time(chrono::Utc::now()),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }
}

/// 从一行结果读出检索命中。
fn hit_from_row(row: &rusqlite::Row<'_>) -> Result<SearchHit, RepositoryError> {
    let chunk_id: String = row.get(0).map_err(storage_err)?;
    let knowledge_id: String = row.get(1).map_err(storage_err)?;
    let title: String = row.get(2).map_err(storage_err)?;
    let content: String = row.get(3).map_err(storage_err)?;
    let seq: i64 = row.get(4).map_err(storage_err)?;
    let source_uri: String = row.get(5).map_err(storage_err)?;
    let source_locator: Option<String> = row.get(6).map_err(storage_err)?;
    let source_sha256: Option<String> = row.get(7).map_err(storage_err)?;
    let score: f64 = row.get(8).map_err(storage_err)?;
    let knowledge_type: String = row.get(9).map_err(storage_err)?;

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
        score,
        knowledge_type,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 检索词按空白拆开() {
        assert_eq!(query_terms("所有权 内存"), vec!["所有权", "内存"]);
        assert_eq!(query_terms("  "), Vec::<String>::new());
        assert_eq!(query_terms(""), Vec::<String>::new());
    }

    #[test]
    fn 字面短语里的引号被转义不会破坏查询() {
        assert_eq!(fts_phrase("a\"b"), "\"a\"\"b\"");
        assert_eq!(fts_phrase("所有权"), "\"所有权\"");
    }

    #[test]
    fn 通配符在子串模式里被转义() {
        assert_eq!(like_pattern("a%b"), "%a\\%b%");
        assert_eq!(like_pattern("a_b"), "%a\\_b%");
        assert_eq!(like_pattern("普通"), "%普通%");
    }

    #[test]
    fn 短词走子串兜底长词走索引() {
        assert!(all_terms_indexable(&query_terms("所有权 并发安全")));
        assert!(!all_terms_indexable(&query_terms("内存")));
        assert!(!all_terms_indexable(&query_terms("Rust 的 所有权")));
    }
}
