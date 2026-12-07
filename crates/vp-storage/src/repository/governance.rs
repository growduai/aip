//! 评测、审计与发布记录仓储的 SQLite 实现。
//!
//! 依据 `docs/kernel.md` §2.4.4 人格发布规则、§4.6 治理运行时职责、§12.2 发布门禁：
//! 评测要能追踪版本，治理动作要留痕，发布要留下可回溯的凭据。

use chrono::{DateTime, Utc};
use rusqlite::Connection;
use vp_domain::governance::{
    AuditEvent, Evaluation, ReleaseKind, ReleaseRecord, ReleaseStatus,
};
use vp_domain::ports::{AuditRepository, EvaluationRepository, ReleaseRepository, RepositoryError};

use super::{format_time, parse_time, storage_err};

/// 基于 SQLite 的评测记录仓储。
pub struct SqliteEvaluationRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteEvaluationRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

/// 把一行读成评测记录。
fn 读成评测(row: &rusqlite::Row<'_>) -> Result<Evaluation, RepositoryError> {
    let score: Option<f64> = row.get(6).map_err(storage_err)?;
    let passed: i64 = row.get(7).map_err(storage_err)?;
    let created_at: String = row.get(9).map_err(storage_err)?;

    Ok(Evaluation {
        evaluation_id: row.get(0).map_err(storage_err)?,
        person_id: row.get(1).map_err(storage_err)?,
        proposal_id: row.get(2).map_err(storage_err)?,
        suite_version: row.get(3).map_err(storage_err)?,
        model_id: row.get(4).map_err(storage_err)?,
        criteria_version: row.get(5).map_err(storage_err)?,
        score,
        passed: passed != 0,
        detail: row.get(8).map_err(storage_err)?,
        created_at: parse_time(&created_at)?,
    })
}

impl EvaluationRepository for SqliteEvaluationRepository<'_> {
    fn save_evaluation(&self, evaluation: &Evaluation) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO evaluations
                    (evaluation_id, person_id, proposal_id, suite_version, model_id,
                     criteria_version, score, passed, detail, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(evaluation_id) DO UPDATE SET
                    proposal_id      = excluded.proposal_id,
                    suite_version    = excluded.suite_version,
                    model_id         = excluded.model_id,
                    criteria_version = excluded.criteria_version,
                    score            = excluded.score,
                    passed           = excluded.passed,
                    detail           = excluded.detail",
                rusqlite::params![
                    evaluation.evaluation_id,
                    evaluation.person_id,
                    evaluation.proposal_id,
                    evaluation.suite_version,
                    evaluation.model_id,
                    evaluation.criteria_version,
                    evaluation.score,
                    i64::from(evaluation.passed),
                    evaluation.detail,
                    format_time(evaluation.created_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_evaluation(&self, evaluation_id: &str) -> Result<Option<Evaluation>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT evaluation_id, person_id, proposal_id, suite_version, model_id,
                        criteria_version, score, passed, detail, created_at
                 FROM evaluations WHERE evaluation_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([evaluation_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(读成评测(row)?))
    }

    fn list_evaluations(&self, person_id: &str) -> Result<Vec<Evaluation>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT evaluation_id, person_id, proposal_id, suite_version, model_id,
                        criteria_version, score, passed, detail, created_at
                 FROM evaluations WHERE person_id = ?1
                 ORDER BY created_at DESC, evaluation_id DESC",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([person_id]).map_err(storage_err)?;
        let mut 评测列表 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            评测列表.push(读成评测(row)?);
        }
        Ok(评测列表)
    }
}

/// 基于 SQLite 的审计事件仓储。
pub struct SqliteAuditRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteAuditRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

/// 把一行读成审计事件。
fn 读成审计(row: &rusqlite::Row<'_>) -> Result<AuditEvent, RepositoryError> {
    let occurred_at: String = row.get(6).map_err(storage_err)?;

    Ok(AuditEvent {
        audit_id: row.get(0).map_err(storage_err)?,
        person_id: row.get(1).map_err(storage_err)?,
        action: row.get(2).map_err(storage_err)?,
        target: row.get(3).map_err(storage_err)?,
        detail: row.get(4).map_err(storage_err)?,
        actor: row.get(5).map_err(storage_err)?,
        occurred_at: parse_time(&occurred_at)?,
    })
}

impl AuditRepository for SqliteAuditRepository<'_> {
    fn append_event(&self, event: &AuditEvent) -> Result<(), RepositoryError> {
        // 审计只追加不覆盖：同一个 audit_id 再写一次会撞主键，
        // 让它报错，好过悄悄改掉一条已经发生的记录。
        self.conn
            .execute(
                "INSERT INTO audit_events
                    (audit_id, person_id, action, target, detail, actor, occurred_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![
                    event.audit_id,
                    event.person_id,
                    event.action,
                    event.target,
                    event.detail,
                    event.actor,
                    format_time(event.occurred_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn list_events(&self, person_id: &str) -> Result<Vec<AuditEvent>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT audit_id, person_id, action, target, detail, actor, occurred_at
                 FROM audit_events WHERE person_id = ?1
                 ORDER BY occurred_at ASC, audit_id ASC",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([person_id]).map_err(storage_err)?;
        let mut 事件列表 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            事件列表.push(读成审计(row)?);
        }
        Ok(事件列表)
    }

    fn count_events(
        &self,
        person_id: &str,
        action: &str,
        target: &str,
        since: DateTime<Utc>,
    ) -> Result<u64, RepositoryError> {
        // **按发生时间比，不按插入顺序**：事件可以补写，补写的那条
        // 发生时间在窗口外，就不该算进这个窗口。
        let 次数: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM audit_events
                 WHERE person_id = ?1 AND action = ?2 AND target = ?3
                   AND occurred_at >= ?4",
                rusqlite::params![
                    person_id,
                    action,
                    target,
                    format_time(since),
                ],
                |row| row.get(0),
            )
            .map_err(storage_err)?;
        Ok(次数.max(0) as u64)
    }
}

/// 基于 SQLite 的发布记录仓储。
pub struct SqliteReleaseRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteReleaseRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

/// 把一行读成发布记录。
fn 读成发布(row: &rusqlite::Row<'_>) -> Result<ReleaseRecord, RepositoryError> {
    let kind: String = row.get(2).map_err(storage_err)?;
    let status: String = row.get(7).map_err(storage_err)?;
    let created_at: String = row.get(8).map_err(storage_err)?;

    Ok(ReleaseRecord {
        release_id: row.get(0).map_err(storage_err)?,
        person_id: row.get(1).map_err(storage_err)?,
        kind: ReleaseKind::parse(&kind)
            .map_err(|e| RepositoryError::InvalidData(format!("发布种类不合法：{kind}（{e}）")))?,
        target_id: row.get(3).map_err(storage_err)?,
        previous_release_id: row.get(4).map_err(storage_err)?,
        evaluation_id: row.get(5).map_err(storage_err)?,
        approved_by: row.get(6).map_err(storage_err)?,
        status: ReleaseStatus::parse(&status).map_err(|e| {
            RepositoryError::InvalidData(format!("发布状态不合法：{status}（{e}）"))
        })?,
        created_at: parse_time(&created_at)?,
    })
}

impl ReleaseRepository for SqliteReleaseRepository<'_> {
    fn save_release(&self, record: &ReleaseRecord) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO releases
                    (release_id, person_id, kind, target_id, previous_release_id,
                     evaluation_id, approved_by, status, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(release_id) DO UPDATE SET
                    kind                = excluded.kind,
                    target_id           = excluded.target_id,
                    previous_release_id = excluded.previous_release_id,
                    evaluation_id       = excluded.evaluation_id,
                    approved_by         = excluded.approved_by,
                    status              = excluded.status",
                rusqlite::params![
                    record.release_id,
                    record.person_id,
                    record.kind.as_str(),
                    record.target_id,
                    record.previous_release_id,
                    record.evaluation_id,
                    record.approved_by,
                    record.status.as_str(),
                    format_time(record.created_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_release(&self, release_id: &str) -> Result<Option<ReleaseRecord>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT release_id, person_id, kind, target_id, previous_release_id,
                        evaluation_id, approved_by, status, created_at
                 FROM releases WHERE release_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([release_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(读成发布(row)?))
    }

    fn list_releases(&self, person_id: &str) -> Result<Vec<ReleaseRecord>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT release_id, person_id, kind, target_id, previous_release_id,
                        evaluation_id, approved_by, status, created_at
                 FROM releases WHERE person_id = ?1
                 ORDER BY created_at DESC, release_id DESC",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([person_id]).map_err(storage_err)?;
        let mut 发布列表 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            发布列表.push(读成发布(row)?);
        }
        Ok(发布列表)
    }
}
