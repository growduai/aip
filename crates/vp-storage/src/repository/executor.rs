//! 执行批准的 SQLite 实现。
//!
//! 依据 `docs/kernel.md` §2.9.1：批准是**一次性**的。
//! 「批准发这一篇」不等于「批准以后都发」——用掉的批准不能复用。
//!
//! 查「还没用掉的批准」时取最新的一条：同一个人对同一件事点头多次，
//! 也就只够用一次。

use chrono::{DateTime, Utc};
use rusqlite::Connection;
use vp_domain::executor::ExecutorApproval;
use vp_domain::ports::{ApprovalRepository, RepositoryError};

use super::{format_time, parse_time, storage_err};

/// 基于 SQLite 的批准仓储。
pub struct SqliteApprovalRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteApprovalRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl ApprovalRepository for SqliteApprovalRepository<'_> {
    fn save_approval(&self, approval: &ExecutorApproval) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO executor_approvals
                    (approval_id, person_id, channel_id, subject_id,
                     approved_by, approved_at, consumed_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(approval_id) DO UPDATE SET
                    approved_by = excluded.approved_by,
                    consumed_at = excluded.consumed_at",
                rusqlite::params![
                    approval.approval_id,
                    approval.person_id,
                    approval.channel_id,
                    approval.subject_id,
                    approval.approved_by,
                    format_time(approval.approved_at),
                    approval.consumed_at.map(format_time),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn find_unconsumed_approval(
        &self,
        person_id: &str,
        channel_id: &str,
        subject_id: &str,
    ) -> Result<Option<ExecutorApproval>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT approval_id, person_id, channel_id, subject_id,
                        approved_by, approved_at, consumed_at
                 FROM executor_approvals
                 WHERE person_id = ?1 AND channel_id = ?2 AND subject_id = ?3
                   AND consumed_at IS NULL
                 ORDER BY approved_at DESC
                 LIMIT 1",
            )
            .map_err(storage_err)?;

        let mut 行们 = stmt
            .query(rusqlite::params![person_id, channel_id, subject_id])
            .map_err(storage_err)?;

        let Some(行) = 行们.next().map_err(storage_err)? else {
            return Ok(None);
        };

        let approved_at: String = 行.get(5).map_err(storage_err)?;
        let consumed_at: Option<String> = 行.get(6).map_err(storage_err)?;

        Ok(Some(ExecutorApproval {
            approval_id: 行.get(0).map_err(storage_err)?,
            person_id: 行.get(1).map_err(storage_err)?,
            channel_id: 行.get(2).map_err(storage_err)?,
            subject_id: 行.get(3).map_err(storage_err)?,
            approved_by: 行.get(4).map_err(storage_err)?,
            approved_at: parse_time(&approved_at)?,
            consumed_at: consumed_at.as_deref().map(parse_time).transpose()?,
        }))
    }

    fn list_subject_approvals(
        &self,
        person_id: &str,
        channel_id: &str,
        subject_id: &str,
        上限: usize,
    ) -> Result<Vec<ExecutorApproval>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT approval_id, person_id, channel_id, subject_id,
                        approved_by, approved_at, consumed_at
                 FROM executor_approvals
                 WHERE person_id = ?1 AND channel_id = ?2 AND subject_id = ?3
                 ORDER BY approved_at DESC
                 LIMIT ?4",
            )
            .map_err(storage_err)?;
        let mut 行们 = stmt
            .query(rusqlite::params![
                person_id,
                channel_id,
                subject_id,
                上限 as i64,
            ])
            .map_err(storage_err)?;
        let mut 记录: Vec<ExecutorApproval> = Vec::new();
        while let Some(行) = 行们.next().map_err(storage_err)? {
            let approved_at: String = 行.get(5).map_err(storage_err)?;
            let consumed_at: Option<String> = 行.get(6).map_err(storage_err)?;
            记录.push(ExecutorApproval {
                approval_id: 行.get(0).map_err(storage_err)?,
                person_id: 行.get(1).map_err(storage_err)?,
                channel_id: 行.get(2).map_err(storage_err)?,
                subject_id: 行.get(3).map_err(storage_err)?,
                approved_by: 行.get(4).map_err(storage_err)?,
                approved_at: parse_time(&approved_at)?,
                consumed_at: consumed_at.as_deref().map(parse_time).transpose()?,
            });
        }
        Ok(记录)
    }

    fn consume_approval(
        &self,
        approval_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "UPDATE executor_approvals SET consumed_at = ?2 WHERE approval_id = ?1",
                rusqlite::params![approval_id, format_time(at)],
            )
            .map_err(storage_err)?;
        Ok(())
    }
}
