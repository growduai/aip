//! 知识仓储的 SQLite 实现。
//!
//! 条目、切片与来源分表存放，写入的列与 `migrations/001_initial.sql` 一一对应。
//! 生命周期与核验状态在库里存的是文档约定的字面量（见 `docs/kernel.md` §2.7.3
//! 与 `docs/ui.md` §3.4），不是枚举变体名。

use rusqlite::types::Value;
use rusqlite::{Connection, Row};
use vp_domain::knowledge::{
    KnowledgeChunk, KnowledgeFilter, KnowledgeItem, KnowledgeLifecycle, KnowledgeSnapshot,
    KnowledgeSource, LayerOutcome, Sensitivity, VerificationLayer, VerificationRecord,
    VerificationStatus, Verifier,
};
use vp_domain::ports::{KnowledgeRepository, RepositoryError};

use super::{format_time, from_json, parse_time, storage_err, to_json};

/// 基于 SQLite 的知识仓储。
pub struct SqliteKnowledgeRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteKnowledgeRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// 写某个条目的逐层核验明细。
    ///
    /// **先删后写**：明细是条目的全量状态，不是增量日志——
    /// 旧行留着就是假的（条目重新核验过，旧结论还在库里）。
    fn save_verification_details(
        &self,
        knowledge_id: &str,
        records: &[VerificationRecord],
    ) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "DELETE FROM verification_layer_records WHERE knowledge_id = ?1",
                [knowledge_id],
            )
            .map_err(storage_err)?;

        for record in records {
            self.conn
                .execute(
                    "INSERT INTO verification_layer_records
                        (knowledge_id, layer, outcome, note, verifier, verified_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    rusqlite::params![
                        knowledge_id,
                        record.layer.as_str(),
                        record.outcome.as_str(),
                        record.note,
                        record.verifier.as_ref().map(|v| v.as_str()),
                        record.verified_at.map(format_time),
                    ],
                )
                .map_err(storage_err)?;
        }
        Ok(())
    }

    /// 读一批条目的逐层核验明细。
    ///
    /// **一次查完，不按条目来回查**：列一次知识要几十上百条，
    /// 一条一条查就是几十上百次往返——库里慢，界面也跟着卡。
    fn load_verification_details(
        &self,
        knowledge_ids: &[String],
    ) -> Result<Vec<(String, VerificationRecord)>, RepositoryError> {
        if knowledge_ids.is_empty() {
            return Ok(Vec::new());
        }

        let 占位符 = (1..=knowledge_ids.len())
            .map(|序号| format!("?{序号}"))
            .collect::<Vec<String>>()
            .join(", ");
        let sql = format!(
            "SELECT knowledge_id, layer, outcome, note, verifier, verified_at
             FROM verification_layer_records
             WHERE knowledge_id IN ({占位符})
             ORDER BY knowledge_id,
                      CASE layer WHEN 'L0' THEN 0 WHEN 'L1' THEN 1
                                 WHEN 'L2' THEN 2 ELSE 3 END"
        );

        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt
            .query(rusqlite::params_from_iter(knowledge_ids.iter()))
            .map_err(storage_err)?;

        let mut 明细 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            明细.push((row.get(0).map_err(storage_err)?, detail_from_row(row)?));
        }
        Ok(明细)
    }
}

/// 条目表的可写列，顺序即插入语句里的占位符顺序。
///
/// 查询与插入都用这一份清单，避免两处漂移；单元测试会拿它跟迁移脚本对照。
const ITEM_COLUMNS: &[&str] = &[
    "knowledge_id",
    "person_id",
    "title",
    "type",
    "content",
    "source_uri",
    "source_locator",
    "source_sha256",
    "created_at",
    "updated_at",
    "valid_from",
    "valid_until",
    "verification_status",
    "verification_layers",
    "verifier",
    "verified_at",
    "confidence",
    "lifecycle",
    "version",
    "sensitivity",
    "supersedes",
    "conflicts_with",
];

/// 条目列清单的 SQL 片段。
fn item_columns() -> String {
    ITEM_COLUMNS.join(", ")
}

/// 条目插入语句：列与占位符都由 `ITEM_COLUMNS` 生成。
fn item_insert_sql() -> String {
    let placeholders = (1..=ITEM_COLUMNS.len())
        .map(|index| format!("?{index}"))
        .collect::<Vec<String>>()
        .join(", ");

    format!(
        "INSERT INTO knowledge_items ({}) VALUES ({})
         ON CONFLICT(knowledge_id) DO UPDATE SET
            person_id           = excluded.person_id,
            title               = excluded.title,
            type                = excluded.type,
            content             = excluded.content,
            source_uri          = excluded.source_uri,
            source_locator      = excluded.source_locator,
            source_sha256       = excluded.source_sha256,
            updated_at          = excluded.updated_at,
            valid_from          = excluded.valid_from,
            valid_until         = excluded.valid_until,
            verification_status = excluded.verification_status,
            verification_layers = excluded.verification_layers,
            verifier            = excluded.verifier,
            verified_at         = excluded.verified_at,
            confidence          = excluded.confidence,
            lifecycle           = excluded.lifecycle,
            version             = excluded.version,
            sensitivity         = excluded.sensitivity,
            supersedes          = excluded.supersedes,
            conflicts_with      = excluded.conflicts_with",
        item_columns(),
        placeholders
    )
}

impl KnowledgeRepository for SqliteKnowledgeRepository<'_> {
    fn save_item(&self, item: &KnowledgeItem) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                &item_insert_sql(),
                rusqlite::params![
                    item.knowledge_id,
                    item.person_id,
                    item.title,
                    item.knowledge_type,
                    item.content,
                    item.source_uri,
                    item.source_locator,
                    item.source_sha256,
                    format_time(item.created_at),
                    format_time(item.updated_at),
                    item.valid_from.map(format_time),
                    item.valid_until.map(format_time),
                    item.verification_status.as_str(),
                    item.verification_layers,
                    item.verifier.as_ref().map(|v| v.as_str()),
                    item.verified_at.map(format_time),
                    item.confidence,
                    item.lifecycle.as_str(),
                    item.version,
                    item.sensitivity.as_str(),
                    item.supersedes,
                    item.conflicts_with,
                ],
            )
            .map_err(storage_err)?;
        // 逐层明细跟着条目一起写：它们是同一次核验的两面
        // （摘要串是结论，明细是依据），分开写就会出现只有一面在的情况。
        self.save_verification_details(&item.knowledge_id, &item.verification_details)?;
        Ok(())
    }

    fn load_item(&self, knowledge_id: &str) -> Result<Option<KnowledgeItem>, RepositoryError> {
        let sql = format!(
            "SELECT {} FROM knowledge_items WHERE knowledge_id = ?1",
            item_columns()
        );
        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;

        let mut rows = stmt.query([knowledge_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };
        let mut item = item_from_row(row)?;
        item.verification_details = self
            .load_verification_details(std::slice::from_ref(&item.knowledge_id))?
            .into_iter()
            .map(|(_, 明细)| 明细)
            .collect();
        Ok(Some(item))
    }

    fn list_items(
        &self,
        person_id: &str,
        filter: &KnowledgeFilter,
    ) -> Result<Vec<KnowledgeItem>, RepositoryError> {
        let mut sql = format!(
            "SELECT {} FROM knowledge_items WHERE person_id = ?1",
            item_columns()
        );
        let mut params: Vec<Value> = vec![Value::Text(person_id.to_string())];

        if let Some(lifecycle) = filter.lifecycle {
            sql.push_str(" AND lifecycle = ?");
            params.push(Value::Text(lifecycle.as_str().to_string()));
        }
        if let Some(status) = filter.verification_status {
            sql.push_str(" AND verification_status = ?");
            params.push(Value::Text(status.as_str().to_string()));
        }
        if let Some(knowledge_type) = &filter.knowledge_type {
            sql.push_str(" AND type = ?");
            params.push(Value::Text(knowledge_type.clone()));
        }
        sql.push_str(" ORDER BY updated_at DESC, knowledge_id DESC");
        if let Some(limit) = filter.limit {
            sql.push_str(" LIMIT ?");
            params.push(Value::Integer(limit as i64));
        }

        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let mut rows = stmt
            .query(rusqlite::params_from_iter(params.iter()))
            .map_err(storage_err)?;

        let mut items = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            items.push(item_from_row(row)?);
        }

        // 明细一次查完再挂到各条目上：按条目来回查是 N+1，
        // 知识一多界面就卡。
        let 标识: Vec<String> = items.iter().map(|条目| 条目.knowledge_id.clone()).collect();
        let 明细表 = self.load_verification_details(&标识)?;
        for 条目 in items.iter_mut() {
            条目.verification_details = 明细表
                .iter()
                .filter(|(knowledge_id, _)| knowledge_id == &条目.knowledge_id)
                .map(|(_, 明细)| 明细.clone())
                .collect();
        }
        Ok(items)
    }

    fn delete_item(&self, knowledge_id: &str) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "DELETE FROM knowledge_items WHERE knowledge_id = ?1",
                [knowledge_id],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn save_chunks(&self, chunks: &[KnowledgeChunk]) -> Result<(), RepositoryError> {
        self.conn.execute_batch("BEGIN").map_err(storage_err)?;

        let outcome = (|| -> Result<(), RepositoryError> {
            for chunk in chunks {
                self.conn
                    .execute(
                        "INSERT INTO knowledge_chunks
                            (chunk_id, knowledge_id, seq, content, start_offset, end_offset, token_count)
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                         ON CONFLICT(chunk_id) DO UPDATE SET
                            knowledge_id = excluded.knowledge_id,
                            seq          = excluded.seq,
                            content      = excluded.content,
                            start_offset = excluded.start_offset,
                            end_offset   = excluded.end_offset,
                            token_count  = excluded.token_count",
                        rusqlite::params![
                            chunk.chunk_id,
                            chunk.knowledge_id,
                            chunk.seq,
                            chunk.content,
                            chunk.start_offset,
                            chunk.end_offset,
                            chunk.token_count,
                        ],
                    )
                    .map_err(storage_err)?;
            }
            Ok(())
        })();

        match outcome {
            Ok(()) => {
                self.conn.execute_batch("COMMIT").map_err(storage_err)?;
                Ok(())
            }
            Err(error) => {
                let _ = self.conn.execute_batch("ROLLBACK");
                Err(error)
            }
        }
    }

    fn list_chunks(&self, knowledge_id: &str) -> Result<Vec<KnowledgeChunk>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT chunk_id, knowledge_id, seq, content, start_offset, end_offset, token_count
                 FROM knowledge_chunks WHERE knowledge_id = ?1 ORDER BY seq",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([knowledge_id]).map_err(storage_err)?;
        let mut chunks = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            chunks.push(chunk_from_row(row)?);
        }
        Ok(chunks)
    }

    fn save_source(&self, source: &KnowledgeSource) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO knowledge_sources
                    (source_id, knowledge_id, uri, locator, title, sha256, imported_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(source_id) DO UPDATE SET
                    knowledge_id = excluded.knowledge_id,
                    uri          = excluded.uri,
                    locator      = excluded.locator,
                    title        = excluded.title,
                    sha256       = excluded.sha256,
                    imported_at  = excluded.imported_at",
                rusqlite::params![
                    source.source_id,
                    source.knowledge_id,
                    source.uri,
                    source.locator,
                    source.title,
                    source.sha256,
                    format_time(source.imported_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn list_sources(&self, knowledge_id: &str) -> Result<Vec<KnowledgeSource>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT source_id, knowledge_id, uri, locator, title, sha256, imported_at
                 FROM knowledge_sources WHERE knowledge_id = ?1 ORDER BY imported_at, source_id",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([knowledge_id]).map_err(storage_err)?;
        let mut sources = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let source_id: String = row.get(0).map_err(storage_err)?;
            let knowledge_id: String = row.get(1).map_err(storage_err)?;
            let uri: String = row.get(2).map_err(storage_err)?;
            let locator: Option<String> = row.get(3).map_err(storage_err)?;
            let title: Option<String> = row.get(4).map_err(storage_err)?;
            let sha256: Option<String> = row.get(5).map_err(storage_err)?;
            let imported_at: String = row.get(6).map_err(storage_err)?;

            sources.push(KnowledgeSource {
                source_id,
                knowledge_id,
                uri,
                locator,
                title,
                sha256,
                imported_at: parse_time(&imported_at)?,
            });
        }
        Ok(sources)
    }

    fn save_snapshot(&self, snapshot: &KnowledgeSnapshot) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO knowledge_snapshots
                    (snapshot_id, person_id, item_ids, created_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(snapshot_id) DO UPDATE SET
                    person_id  = excluded.person_id,
                    item_ids   = excluded.item_ids,
                    created_at = excluded.created_at",
                rusqlite::params![
                    snapshot.snapshot_id,
                    snapshot.person_id,
                    to_json(&snapshot.item_ids)?,
                    format_time(snapshot.created_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_snapshot(
        &self,
        snapshot_id: &str,
    ) -> Result<Option<KnowledgeSnapshot>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT snapshot_id, person_id, item_ids, created_at
                 FROM knowledge_snapshots WHERE snapshot_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([snapshot_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        let item_ids: String = row.get(2).map_err(storage_err)?;
        let created_at: String = row.get(3).map_err(storage_err)?;

        Ok(Some(KnowledgeSnapshot {
            snapshot_id: row.get(0).map_err(storage_err)?,
            person_id: row.get(1).map_err(storage_err)?,
            item_ids: from_json(&item_ids)?,
            created_at: parse_time(&created_at)?,
        }))
    }
}

/// 从一行结果读出知识条目。
fn item_from_row(row: &Row<'_>) -> Result<KnowledgeItem, RepositoryError> {
    let knowledge_id: String = row.get(0).map_err(storage_err)?;
    let person_id: String = row.get(1).map_err(storage_err)?;
    let title: String = row.get(2).map_err(storage_err)?;
    let knowledge_type: String = row.get(3).map_err(storage_err)?;
    let content: String = row.get(4).map_err(storage_err)?;
    let source_uri: String = row.get(5).map_err(storage_err)?;
    let source_locator: Option<String> = row.get(6).map_err(storage_err)?;
    let source_sha256: Option<String> = row.get(7).map_err(storage_err)?;
    let created_at: String = row.get(8).map_err(storage_err)?;
    let updated_at: String = row.get(9).map_err(storage_err)?;
    let valid_from: Option<String> = row.get(10).map_err(storage_err)?;
    let valid_until: Option<String> = row.get(11).map_err(storage_err)?;
    let verification_status: String = row.get(12).map_err(storage_err)?;
    let verification_layers: Option<String> = row.get(13).map_err(storage_err)?;
    let verifier: Option<String> = row.get(14).map_err(storage_err)?;
    let verified_at: Option<String> = row.get(15).map_err(storage_err)?;
    let confidence: Option<f64> = row.get(16).map_err(storage_err)?;
    let lifecycle: String = row.get(17).map_err(storage_err)?;
    let version: i64 = row.get(18).map_err(storage_err)?;
    let sensitivity: String = row.get(19).map_err(storage_err)?;
    let supersedes: Option<String> = row.get(20).map_err(storage_err)?;
    let conflicts_with: Option<String> = row.get(21).map_err(storage_err)?;

    Ok(KnowledgeItem {
        knowledge_id,
        person_id,
        title,
        knowledge_type,
        content,
        source_uri,
        source_locator,
        source_sha256,
        created_at: parse_time(&created_at)?,
        updated_at: parse_time(&updated_at)?,
        valid_from: valid_from.as_deref().map(parse_time).transpose()?,
        valid_until: valid_until.as_deref().map(parse_time).transpose()?,
        verification_status: VerificationStatus::parse(&verification_status)
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
        verification_layers,
        // 逐层明细单独存一张表，这里先留空——读出来的时候再挂上。
        verification_details: Vec::new(),
        verifier: verifier
            .as_deref()
            .map(Verifier::parse)
            .transpose()
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
        verified_at: verified_at.as_deref().map(parse_time).transpose()?,
        confidence,
        lifecycle: KnowledgeLifecycle::parse(&lifecycle)
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
        version: u32::try_from(version)
            .map_err(|_| RepositoryError::InvalidData(format!("版本号不合法：{version}")))?,
        sensitivity: Sensitivity::parse(&sensitivity)
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
        supersedes,
        conflicts_with,
    })
}

/// 从一行结果读出逐层核验明细。
fn detail_from_row(row: &Row<'_>) -> Result<VerificationRecord, RepositoryError> {
    let layer: String = row.get(1).map_err(storage_err)?;
    let outcome: String = row.get(2).map_err(storage_err)?;
    let note: Option<String> = row.get(3).map_err(storage_err)?;
    let verifier: Option<String> = row.get(4).map_err(storage_err)?;
    let verified_at: Option<String> = row.get(5).map_err(storage_err)?;

    Ok(VerificationRecord {
        layer: VerificationLayer::parse(&layer)
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
        outcome: LayerOutcome::parse(&outcome)
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
        note,
        verifier: verifier
            .as_deref()
            .map(Verifier::parse)
            .transpose()
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
        verified_at: verified_at.as_deref().map(parse_time).transpose()?,
    })
}

/// 从一行结果读出知识切片。
fn chunk_from_row(row: &Row<'_>) -> Result<KnowledgeChunk, RepositoryError> {
    let chunk_id: String = row.get(0).map_err(storage_err)?;
    let knowledge_id: String = row.get(1).map_err(storage_err)?;
    let seq: i64 = row.get(2).map_err(storage_err)?;
    let content: String = row.get(3).map_err(storage_err)?;
    let start_offset: Option<i64> = row.get(4).map_err(storage_err)?;
    let end_offset: Option<i64> = row.get(5).map_err(storage_err)?;
    let token_count: Option<i64> = row.get(6).map_err(storage_err)?;

    Ok(KnowledgeChunk {
        chunk_id,
        knowledge_id,
        seq: u32::try_from(seq)
            .map_err(|_| RepositoryError::InvalidData(format!("切片序号不合法：{seq}")))?,
        content,
        start_offset: start_offset
            .map(u64::try_from)
            .transpose()
            .map_err(|_| RepositoryError::InvalidData("切片起始位置不合法".to_string()))?,
        end_offset: end_offset
            .map(u64::try_from)
            .transpose()
            .map_err(|_| RepositoryError::InvalidData("切片结束位置不合法".to_string()))?,
        token_count: token_count
            .map(u32::try_from)
            .transpose()
            .map_err(|_| RepositoryError::InvalidData("切片词数不合法".to_string()))?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 取出迁移脚本里某张表的列名。
    fn schema_columns(table: &str) -> Vec<String> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../migrations/001_initial.sql");
        let sql = std::fs::read_to_string(&path).expect("读取迁移脚本");
        let body = sql
            .split_once(&format!("CREATE TABLE {table} ("))
            .expect("迁移脚本里应当有这张表")
            .1
            .split_once(");")
            .expect("建表语句应当闭合")
            .0;

        body.lines()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty() && !line.starts_with('(') && !line.starts_with(')'))
            .map(|line| {
                line.split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .trim_end_matches(',')
                    .to_string()
            })
            .filter(|name| !name.is_empty() && !name.starts_with("CHECK") && !name.starts_with("UNIQUE"))
            .collect()
    }

    #[test]
    fn 写入的列都在迁移脚本的表定义里() {
        // 期望值写成字面量：迁移脚本改了列，这里必须先改这里。
        let expected = vec![
            "knowledge_id",
            "person_id",
            "title",
            "type",
            "content",
            "source_uri",
            "source_locator",
            "source_sha256",
            "created_at",
            "updated_at",
            "valid_from",
            "valid_until",
            "verification_status",
            "verification_layers",
            "verifier",
            "verified_at",
            "confidence",
            "lifecycle",
            "version",
            "sensitivity",
            "supersedes",
            "conflicts_with",
        ];
        let actual = schema_columns("knowledge_items");

        assert_eq!(
            actual, expected,
            "迁移脚本的 knowledge_items 列与写入清单不一致"
        );
        assert_eq!(
            ITEM_COLUMNS,
            expected.as_slice(),
            "写入列清单与表定义列不一致"
        );
    }

    #[test]
    fn 切片表的列与写入语句一致() {
        let actual = schema_columns("knowledge_chunks");
        for column in [
            "chunk_id",
            "knowledge_id",
            "seq",
            "content",
            "start_offset",
            "end_offset",
            "token_count",
        ] {
            assert!(
                actual.contains(&column.to_string()),
                "迁移脚本的 knowledge_chunks 缺少列 {column}"
            );
        }
    }

    #[test]
    fn 来源表的列与写入语句一致() {
        let actual = schema_columns("knowledge_sources");
        for column in [
            "source_id",
            "knowledge_id",
            "uri",
            "locator",
            "title",
            "sha256",
            "imported_at",
        ] {
            assert!(
                actual.contains(&column.to_string()),
                "迁移脚本的 knowledge_sources 缺少列 {column}"
            );
        }
    }
}
