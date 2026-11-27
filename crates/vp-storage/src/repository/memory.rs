//! 记忆仓储的 SQLite 实现。
//!
//! 记忆分三张表：条目、事件、来源。写入的列与 `migrations/001_initial.sql`
//! 一一对应，状态与类型在库里存的是文档约定的字面量。

use rusqlite::types::Value;
use rusqlite::{Connection, Row};
use vp_domain::memory::{
    MemoryEvent, MemoryEventType, MemoryFilter, MemoryItem, MemoryKind, MemorySource,
    MemoryStatus, Sensitivity,
};
use vp_domain::ports::{MemoryRepository, RepositoryError};

use super::{format_time, parse_time, storage_err};

/// 基于 SQLite 的记忆仓储。
pub struct SqliteMemoryRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteMemoryRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl MemoryRepository for SqliteMemoryRepository<'_> {
    fn save_item(&self, item: &MemoryItem) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO memory_items
                    (memory_id, person_id, memory_type, content, status, confidence,
                     confirmed_by, confirmed_at, created_at, updated_at, version, sensitivity)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(memory_id) DO UPDATE SET
                    person_id    = excluded.person_id,
                    memory_type  = excluded.memory_type,
                    content      = excluded.content,
                    status       = excluded.status,
                    confidence   = excluded.confidence,
                    confirmed_by = excluded.confirmed_by,
                    confirmed_at = excluded.confirmed_at,
                    updated_at   = excluded.updated_at,
                    version      = excluded.version,
                    sensitivity  = excluded.sensitivity",
                rusqlite::params![
                    item.memory_id,
                    item.person_id,
                    item.memory_type.as_str(),
                    item.content,
                    item.status.as_str(),
                    item.confidence,
                    item.confirmed_by,
                    item.confirmed_at.map(format_time),
                    format_time(item.created_at),
                    format_time(item.updated_at),
                    item.version,
                    item.sensitivity.as_str(),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_item(&self, memory_id: &str) -> Result<Option<MemoryItem>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT memory_id, person_id, memory_type, content, status, confidence,
                        confirmed_by, confirmed_at, created_at, updated_at, version, sensitivity
                 FROM memory_items WHERE memory_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([memory_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };
        Ok(Some(item_from_row(row)?))
    }

    fn list_items(
        &self,
        person_id: &str,
        filter: &MemoryFilter,
    ) -> Result<Vec<MemoryItem>, RepositoryError> {
        let mut sql = String::from(
            "SELECT memory_id, person_id, memory_type, content, status, confidence,
                    confirmed_by, confirmed_at, created_at, updated_at, version, sensitivity
             FROM memory_items WHERE person_id = ?1",
        );
        let mut params: Vec<Value> = vec![Value::Text(person_id.to_string())];

        if let Some(memory_type) = filter.memory_type {
            sql.push_str(" AND memory_type = ?");
            params.push(Value::Text(memory_type.as_str().to_string()));
        }
        if let Some(status) = filter.status {
            sql.push_str(" AND status = ?");
            params.push(Value::Text(status.as_str().to_string()));
        }
        sql.push_str(" ORDER BY updated_at DESC, memory_id DESC");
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
        Ok(items)
    }

    fn delete_item(&self, memory_id: &str) -> Result<(), RepositoryError> {
        self.conn
            .execute("DELETE FROM memory_items WHERE memory_id = ?1", [memory_id])
            .map_err(storage_err)?;
        Ok(())
    }

    fn append_event(&self, event: &MemoryEvent) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO memory_events
                    (event_id, memory_id, event_type, payload, actor, occurred_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(event_id) DO UPDATE SET
                    memory_id   = excluded.memory_id,
                    event_type  = excluded.event_type,
                    payload     = excluded.payload,
                    actor       = excluded.actor,
                    occurred_at = excluded.occurred_at",
                rusqlite::params![
                    event.event_id,
                    event.memory_id,
                    event.event_type.as_str(),
                    event.payload,
                    event.actor,
                    format_time(event.occurred_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn list_events(&self, memory_id: &str) -> Result<Vec<MemoryEvent>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT event_id, memory_id, event_type, payload, actor, occurred_at
                 FROM memory_events WHERE memory_id = ?1 ORDER BY occurred_at, event_id",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([memory_id]).map_err(storage_err)?;
        let mut events = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let event_id: String = row.get(0).map_err(storage_err)?;
            let memory_id: String = row.get(1).map_err(storage_err)?;
            let event_type: String = row.get(2).map_err(storage_err)?;
            let payload: Option<String> = row.get(3).map_err(storage_err)?;
            let actor: Option<String> = row.get(4).map_err(storage_err)?;
            let occurred_at: String = row.get(5).map_err(storage_err)?;

            events.push(MemoryEvent {
                event_id,
                memory_id,
                event_type: parse_event_type(&event_type)?,
                payload,
                actor,
                occurred_at: parse_time(&occurred_at)?,
            });
        }
        Ok(events)
    }

    fn save_source(&self, source: &MemorySource) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO memory_sources (source_id, memory_id, kind, ref, occurred_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(source_id) DO UPDATE SET
                    memory_id   = excluded.memory_id,
                    kind        = excluded.kind,
                    ref         = excluded.ref,
                    occurred_at = excluded.occurred_at",
                rusqlite::params![
                    source.source_id,
                    source.memory_id,
                    source.kind,
                    source.reference,
                    source.occurred_at.map(format_time),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn list_sources(&self, memory_id: &str) -> Result<Vec<MemorySource>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT source_id, memory_id, kind, ref, occurred_at
                 FROM memory_sources WHERE memory_id = ?1 ORDER BY source_id",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([memory_id]).map_err(storage_err)?;
        let mut sources = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let source_id: String = row.get(0).map_err(storage_err)?;
            let memory_id: String = row.get(1).map_err(storage_err)?;
            let kind: String = row.get(2).map_err(storage_err)?;
            let reference: Option<String> = row.get(3).map_err(storage_err)?;
            let occurred_at: Option<String> = row.get(4).map_err(storage_err)?;

            sources.push(MemorySource {
                source_id,
                memory_id,
                kind,
                reference,
                occurred_at: occurred_at.as_deref().map(parse_time).transpose()?,
            });
        }
        Ok(sources)
    }
}

/// 从一行结果读出记忆条目。
fn item_from_row(row: &Row<'_>) -> Result<MemoryItem, RepositoryError> {
    let memory_id: String = row.get(0).map_err(storage_err)?;
    let person_id: String = row.get(1).map_err(storage_err)?;
    let memory_type: String = row.get(2).map_err(storage_err)?;
    let content: String = row.get(3).map_err(storage_err)?;
    let status: String = row.get(4).map_err(storage_err)?;
    let confidence: Option<f64> = row.get(5).map_err(storage_err)?;
    let confirmed_by: Option<String> = row.get(6).map_err(storage_err)?;
    let confirmed_at: Option<String> = row.get(7).map_err(storage_err)?;
    let created_at: String = row.get(8).map_err(storage_err)?;
    let updated_at: String = row.get(9).map_err(storage_err)?;
    let version: i64 = row.get(10).map_err(storage_err)?;
    let sensitivity: String = row.get(11).map_err(storage_err)?;

    Ok(MemoryItem {
        memory_id,
        person_id,
        memory_type: MemoryKind::parse(&memory_type)
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
        content,
        status: MemoryStatus::parse(&status)
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
        confidence,
        confirmed_by,
        confirmed_at: confirmed_at.as_deref().map(parse_time).transpose()?,
        created_at: parse_time(&created_at)?,
        updated_at: parse_time(&updated_at)?,
        version: u32::try_from(version)
            .map_err(|_| RepositoryError::InvalidData(format!("版本号不合法：{version}")))?,
        sensitivity: Sensitivity::parse(&sensitivity)
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
    })
}

/// 解析事件类型。
fn parse_event_type(text: &str) -> Result<MemoryEventType, RepositoryError> {
    MemoryEventType::all()
        .into_iter()
        .find(|event_type| event_type.as_str() == text)
        .ok_or_else(|| RepositoryError::InvalidData(format!("未知的记忆事件类型：{text}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 事件类型文本与领域枚举一致() {
        for event_type in MemoryEventType::all() {
            assert_eq!(
                parse_event_type(event_type.as_str()).unwrap(),
                event_type,
                "{} 应当能原样解析",
                event_type.as_str()
            );
        }
    }

    #[test]
    fn 未知事件类型被拒绝() {
        assert!(parse_event_type("不存在的类型").is_err());
    }
}
