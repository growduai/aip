//! 数字人主体仓储的 SQLite 实现。

use rusqlite::Connection;
use vp_domain::ports::{PersonRepository, RepositoryError, VPerson};

use super::{format_time, parse_time, storage_err};

/// 基于 SQLite 的数字人主体仓储。
pub struct SqlitePersonRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqlitePersonRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl PersonRepository for SqlitePersonRepository<'_> {
    fn upsert_person(&self, person: &VPerson) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO v_people
                    (person_id, display_name, positioning, instance_id, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(person_id) DO UPDATE SET
                    display_name = excluded.display_name,
                    positioning  = excluded.positioning,
                    instance_id  = excluded.instance_id,
                    updated_at   = excluded.updated_at",
                rusqlite::params![
                    person.person_id,
                    person.display_name,
                    person.positioning,
                    person.instance_id,
                    format_time(person.created_at),
                    format_time(person.updated_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn get_person(&self, person_id: &str) -> Result<Option<VPerson>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT person_id, display_name, positioning, instance_id, created_at, updated_at
                 FROM v_people WHERE person_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([person_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        let created_at: String = row.get(4).map_err(storage_err)?;
        let updated_at: String = row.get(5).map_err(storage_err)?;

        Ok(Some(VPerson {
            person_id: row.get(0).map_err(storage_err)?,
            display_name: row.get(1).map_err(storage_err)?,
            positioning: row.get(2).map_err(storage_err)?,
            instance_id: row.get(3).map_err(storage_err)?,
            created_at: parse_time(&created_at)?,
            updated_at: parse_time(&updated_at)?,
        }))
    }
}
