//! 变更提案仓储的 SQLite 实现。
//!
//! 提案是反馈到发布之间的中转站：反馈不能直接改已发布的人格，
//! 只能先变成一条提案（`docs/kernel.md` §2.4.3）。

use rusqlite::Connection;
use vp_domain::governance::{ChangeProposal, ProposalOperation, ProposalRisk, ProposalStatus};
use vp_domain::ports::{ProposalRepository, RepositoryError};

use super::{format_time, parse_time, storage_err};

/// 基于 SQLite 的变更提案仓储。
pub struct SqliteProposalRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteProposalRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

/// 把一行读成变更提案。
fn 读成提案(row: &rusqlite::Row<'_>) -> Result<ChangeProposal, RepositoryError> {
    let operation: String = row.get(4).map_err(storage_err)?;
    let risk: String = row.get(8).map_err(storage_err)?;
    let status: String = row.get(10).map_err(storage_err)?;
    let created_at: String = row.get(11).map_err(storage_err)?;
    let decided_at: Option<String> = row.get(12).map_err(storage_err)?;

    Ok(ChangeProposal {
        proposal_id: row.get(0).map_err(storage_err)?,
        person_id: row.get(1).map_err(storage_err)?,
        scope: row.get(2).map_err(storage_err)?,
        target: row.get(3).map_err(storage_err)?,
        operation: ProposalOperation::parse(&operation).map_err(|e| {
            RepositoryError::InvalidData(format!("变更方式不合法：{operation}（{e}）"))
        })?,
        value: row.get(5).map_err(storage_err)?,
        evidence: row.get(6).map_err(storage_err)?,
        rationale: row.get(7).map_err(storage_err)?,
        risk: ProposalRisk::parse(&risk)
            .map_err(|e| RepositoryError::InvalidData(format!("风险等级不合法：{risk}（{e}）")))?,
        evaluation_id: row.get(9).map_err(storage_err)?,
        status: ProposalStatus::parse(&status)
            .map_err(|e| RepositoryError::InvalidData(format!("提案状态不合法：{status}（{e}）")))?,
        created_at: parse_time(&created_at)?,
        decided_at: decided_at.as_deref().map(parse_time).transpose()?,
        decided_by: row.get(13).map_err(storage_err)?,
    })
}

impl ProposalRepository for SqliteProposalRepository<'_> {
    fn save_proposal(&self, proposal: &ChangeProposal) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO change_proposals
                    (proposal_id, person_id, scope, target, operation, value, evidence,
                     rationale, risk, evaluation_id, status, created_at, decided_at, decided_by)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                 ON CONFLICT(proposal_id) DO UPDATE SET
                    scope         = excluded.scope,
                    target        = excluded.target,
                    operation     = excluded.operation,
                    value         = excluded.value,
                    evidence      = excluded.evidence,
                    rationale     = excluded.rationale,
                    risk          = excluded.risk,
                    evaluation_id = excluded.evaluation_id,
                    status        = excluded.status,
                    decided_at    = excluded.decided_at,
                    decided_by    = excluded.decided_by",
                rusqlite::params![
                    proposal.proposal_id,
                    proposal.person_id,
                    proposal.scope,
                    proposal.target,
                    proposal.operation.as_str(),
                    proposal.value,
                    proposal.evidence,
                    proposal.rationale,
                    proposal.risk.as_str(),
                    proposal.evaluation_id,
                    proposal.status.as_str(),
                    format_time(proposal.created_at),
                    proposal.decided_at.map(format_time),
                    proposal.decided_by,
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_proposal(&self, proposal_id: &str) -> Result<Option<ChangeProposal>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT proposal_id, person_id, scope, target, operation, value, evidence,
                        rationale, risk, evaluation_id, status, created_at, decided_at, decided_by
                 FROM change_proposals WHERE proposal_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([proposal_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(读成提案(row)?))
    }

    fn list_proposals(
        &self,
        person_id: &str,
        statuses: &[ProposalStatus],
    ) -> Result<Vec<ChangeProposal>, RepositoryError> {
        // 状态列表为空表示全部；有状态就只列这些状态。
        let mut sql = String::from(
            "SELECT proposal_id, person_id, scope, target, operation, value, evidence,
                    rationale, risk, evaluation_id, status, created_at, decided_at, decided_by
             FROM change_proposals WHERE person_id = ?1",
        );
        let mut 参数: Vec<String> = vec![person_id.to_string()];

        if !statuses.is_empty() {
            let 占位: Vec<String> = statuses
                .iter()
                .enumerate()
                .map(|(序号, 状态)| {
                    参数.push(状态.as_str().to_string());
                    format!("?{}", 序号 + 2)
                })
                .collect();
            sql.push_str(&format!(" AND status IN ({})", 占位.join(", ")));
        }
        sql.push_str(" ORDER BY created_at DESC, proposal_id DESC");

        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let 参考: Vec<&dyn rusqlite::ToSql> =
            参数.iter().map(|值| 值 as &dyn rusqlite::ToSql).collect();
        let mut rows = stmt.query(参考.as_slice()).map_err(storage_err)?;

        let mut 提案列表 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            提案列表.push(读成提案(row)?);
        }
        Ok(提案列表)
    }
}
