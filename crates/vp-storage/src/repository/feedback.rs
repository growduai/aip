//! 反馈事件仓储的 SQLite 实现。
//!
//! 反馈是人格进化的入口：先落成事件，再按分类决定归谁管
//! （`docs/kernel.md` §2.4.2、§2.4.3）。

use rusqlite::Connection;
use vp_domain::feedback::{FeedbackCategory, FeedbackEvent};
use vp_domain::ports::{FeedbackRepository, RepositoryError};

use super::{format_time, parse_time, storage_err};

/// 基于 SQLite 的反馈事件仓储。
pub struct SqliteFeedbackRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteFeedbackRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

/// 把一行读成反馈事件。
fn 读成事件(row: &rusqlite::Row<'_>) -> Result<FeedbackEvent, RepositoryError> {
    let category: String = row.get(5).map_err(storage_err)?;
    let source: String = row.get(6).map_err(storage_err)?;
    let owner: String = row.get(7).map_err(storage_err)?;
    let occurred_at: String = row.get(14).map_err(storage_err)?;

    Ok(FeedbackEvent {
        event_id: row.get(0).map_err(storage_err)?,
        person_id: row.get(1).map_err(storage_err)?,
        task_id: row.get(2).map_err(storage_err)?,
        artifact_id: row.get(3).map_err(storage_err)?,
        event_type: row.get(4).map_err(storage_err)?,
        category: FeedbackCategory::parse(&category).map_err(|e| {
            RepositoryError::InvalidData(format!("反馈分类不合法：{category}（{e}）"))
        })?,
        source: vp_domain::feedback::FeedbackSource::parse(&source).map_err(|e| {
            RepositoryError::InvalidData(format!("反馈来源不合法：{source}（{e}）"))
        })?,
        owner: vp_domain::feedback::FeedbackOwner::parse(&owner).map_err(|e| {
            RepositoryError::InvalidData(format!("反馈归属不合法：{owner}（{e}）"))
        })?,
        persona_release_id: row.get(8).map_err(storage_err)?,
        modality: row.get(9).map_err(storage_err)?,
        edits: row.get(10).map_err(storage_err)?,
        draft_ref: row.get(11).map_err(storage_err)?,
        final_ref: row.get(12).map_err(storage_err)?,
        actor: row.get(13).map_err(storage_err)?,
        occurred_at: parse_time(&occurred_at)?,
    })
}

impl FeedbackRepository for SqliteFeedbackRepository<'_> {
    fn save_event(&self, event: &FeedbackEvent) -> Result<(), RepositoryError> {
        // 归属由分类决定。两者对不上，说明这条反馈会走错治理通路，
        // 与其把它存进去再让人去查，不如当场拒绝。
        if event.owner != event.category.owner() {
            return Err(RepositoryError::InvalidData(format!(
                "反馈 {} 的归属 {:?} 与分类 {:?} 不一致",
                event.event_id, event.owner, event.category
            )));
        }

        self.conn
            .execute(
                "INSERT INTO feedback_events
                    (event_id, person_id, task_id, artifact_id, event_type, category,
                     source, owner, persona_release_id, modality, edits,
                     draft_ref, final_ref, actor, occurred_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                 ON CONFLICT(event_id) DO UPDATE SET
                    task_id           = excluded.task_id,
                    artifact_id       = excluded.artifact_id,
                    event_type        = excluded.event_type,
                    category          = excluded.category,
                    source            = excluded.source,
                    owner             = excluded.owner,
                    persona_release_id = excluded.persona_release_id,
                    modality          = excluded.modality,
                    edits             = excluded.edits,
                    draft_ref         = excluded.draft_ref,
                    final_ref         = excluded.final_ref,
                    actor             = excluded.actor,
                    occurred_at       = excluded.occurred_at",
                rusqlite::params![
                    event.event_id,
                    event.person_id,
                    event.task_id,
                    event.artifact_id,
                    event.event_type,
                    event.category.as_str(),
                    event.source.as_str(),
                    event.owner.as_str(),
                    event.persona_release_id,
                    event.modality,
                    event.edits,
                    event.draft_ref,
                    event.final_ref,
                    event.actor,
                    format_time(event.occurred_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_event(&self, event_id: &str) -> Result<Option<FeedbackEvent>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT event_id, person_id, task_id, artifact_id, event_type, category,
                        source, owner, persona_release_id, modality, edits,
                        draft_ref, final_ref, actor, occurred_at
                 FROM feedback_events WHERE event_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([event_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(读成事件(row)?))
    }

    fn list_events(
        &self,
        person_id: &str,
        categories: &[FeedbackCategory],
    ) -> Result<Vec<FeedbackEvent>, RepositoryError> {
        // 分类列表为空表示全部；有分类就只列这些分类。
        let mut sql = String::from(
            "SELECT event_id, person_id, task_id, artifact_id, event_type, category,
                    source, owner, persona_release_id, modality, edits,
                    draft_ref, final_ref, actor, occurred_at
             FROM feedback_events WHERE person_id = ?1",
        );
        let mut 参数: Vec<String> = vec![person_id.to_string()];

        if !categories.is_empty() {
            let 占位: Vec<String> = categories
                .iter()
                .enumerate()
                .map(|(序号, 分类)| {
                    参数.push(分类.as_str().to_string());
                    format!("?{}", 序号 + 2)
                })
                .collect();
            sql.push_str(&format!(" AND category IN ({})", 占位.join(", ")));
        }
        sql.push_str(" ORDER BY occurred_at DESC, event_id DESC");

        let mut stmt = self.conn.prepare(&sql).map_err(storage_err)?;
        let 参考: Vec<&dyn rusqlite::ToSql> =
            参数.iter().map(|值| 值 as &dyn rusqlite::ToSql).collect();
        let mut rows = stmt.query(参考.as_slice()).map_err(storage_err)?;

        let mut 事件列表 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            事件列表.push(读成事件(row)?);
        }
        Ok(事件列表)
    }
}
