//! 技能与技能版本仓储的 SQLite 实现。
//!
//! 技能表描述「这个能力是什么」，版本表描述「某次执行具体用了哪一版」。
//! 技能升级不影响已经跑完的任务——执行上下文固定的是版本，
//! 所以旧版本即使停用也还留在库里。
//!
//! 版本号大小按点分数字比较（`1.10.0` 比 `1.2.0` 新），
//! 这套规则在领域层，实现直接复用，不在存储层另立一套。

use std::cmp::Ordering;

use rusqlite::Connection;
use vp_domain::ports::{RepositoryError, SkillRepository};
use vp_domain::skill::{Skill, SkillVersion};

use super::{format_time, parse_time, storage_err};

/// 基于 SQLite 的技能仓储。
pub struct SqliteSkillRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteSkillRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl SkillRepository for SqliteSkillRepository<'_> {
    fn save_skill(&self, skill: &Skill) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO skills
                    (skill_id, display_name, description, input_schema, output_schema,
                     permissions, enabled, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(skill_id) DO UPDATE SET
                    display_name  = excluded.display_name,
                    description   = excluded.description,
                    input_schema  = excluded.input_schema,
                    output_schema = excluded.output_schema,
                    permissions   = excluded.permissions,
                    enabled       = excluded.enabled,
                    updated_at    = excluded.updated_at",
                rusqlite::params![
                    skill.skill_id,
                    skill.display_name,
                    skill.description,
                    skill.input_schema,
                    skill.output_schema,
                    skill.permissions,
                    i64::from(skill.enabled),
                    format_time(skill.created_at),
                    format_time(skill.updated_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_skill(&self, skill_id: &str) -> Result<Option<Skill>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT skill_id, display_name, description, input_schema, output_schema,
                        permissions, enabled, created_at, updated_at
                 FROM skills WHERE skill_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([skill_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(read_skill(row)?))
    }

    fn list_skills(&self, enabled_only: bool) -> Result<Vec<Skill>, RepositoryError> {
        // 筛选条件可选，用两套 SQL 而不在 SQL 里拼条件：
        // 参数化查询要求占位符个数固定。
        let sql = if enabled_only {
            "SELECT skill_id, display_name, description, input_schema, output_schema,
                    permissions, enabled, created_at, updated_at
             FROM skills WHERE enabled = 1
             ORDER BY created_at DESC, skill_id"
        } else {
            "SELECT skill_id, display_name, description, input_schema, output_schema,
                    permissions, enabled, created_at, updated_at
             FROM skills
             ORDER BY created_at DESC, skill_id"
        };

        let mut stmt = self.conn.prepare(sql).map_err(storage_err)?;
        let mut rows = stmt.query([]).map_err(storage_err)?;

        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_skill(row)?);
        }
        Ok(结果)
    }

    fn save_version(&self, version: &SkillVersion) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO skill_versions
                    (skill_version_id, skill_id, version, workflow, enabled, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(skill_version_id) DO UPDATE SET
                    version  = excluded.version,
                    workflow = excluded.workflow,
                    enabled  = excluded.enabled",
                rusqlite::params![
                    version.skill_version_id,
                    version.skill_id,
                    version.version,
                    version.workflow,
                    i64::from(version.enabled),
                    format_time(version.created_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_version(&self, skill_version_id: &str) -> Result<Option<SkillVersion>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT skill_version_id, skill_id, version, workflow, enabled, created_at
                 FROM skill_versions WHERE skill_version_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([skill_version_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(read_version(row)?))
    }

    fn list_versions(&self, skill_id: &str) -> Result<Vec<SkillVersion>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT skill_version_id, skill_id, version, workflow, enabled, created_at
                 FROM skill_versions WHERE skill_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([skill_id]).map_err(storage_err)?;
        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_version(row)?);
        }

        // 版本号大小不是字符串大小，SQL 排不了，交给领域层那套规则排。
        结果.sort_by(比较版本从新到旧);
        Ok(结果)
    }

    fn latest_version(&self, skill_id: &str) -> Result<Option<SkillVersion>, RepositoryError> {
        // 停用的版本不算可用，但仍然留在库里——历史任务要能复现。
        Ok(self
            .list_versions(skill_id)?
            .into_iter()
            .find(|v| v.enabled))
    }
}

/// 从一行结果读出技能。
fn read_skill(row: &rusqlite::Row<'_>) -> Result<Skill, RepositoryError> {
    let enabled: i64 = row.get(6).map_err(storage_err)?;
    let created_at: String = row.get(7).map_err(storage_err)?;
    let updated_at: String = row.get(8).map_err(storage_err)?;

    Ok(Skill {
        skill_id: row.get(0).map_err(storage_err)?,
        display_name: row.get(1).map_err(storage_err)?,
        description: row.get(2).map_err(storage_err)?,
        input_schema: row.get(3).map_err(storage_err)?,
        output_schema: row.get(4).map_err(storage_err)?,
        permissions: row.get(5).map_err(storage_err)?,
        enabled: enabled != 0,
        created_at: parse_time(&created_at)?,
        updated_at: parse_time(&updated_at)?,
    })
}

/// 从一行结果读出技能版本。
fn read_version(row: &rusqlite::Row<'_>) -> Result<SkillVersion, RepositoryError> {
    let enabled: i64 = row.get(4).map_err(storage_err)?;
    let created_at: String = row.get(5).map_err(storage_err)?;

    Ok(SkillVersion {
        skill_version_id: row.get(0).map_err(storage_err)?,
        skill_id: row.get(1).map_err(storage_err)?,
        version: row.get(2).map_err(storage_err)?,
        workflow: row.get(3).map_err(storage_err)?,
        enabled: enabled != 0,
        created_at: parse_time(&created_at)?,
    })
}

/// 版本从新到旧的比较：左边更新时返回 `Less`。
fn 比较版本从新到旧(left: &SkillVersion, right: &SkillVersion) -> Ordering {
    if left.is_newer_than(right) {
        Ordering::Less
    } else if right.is_newer_than(left) {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}
