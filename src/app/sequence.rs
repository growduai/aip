//! Freeze the ordered catalog supplied by the author for each Person and collection.
use crate::{
    error::{AipError, Result},
    ids,
};
use serde_json::Value;
use sqlx::{SqliteConnection, SqlitePool};
use std::collections::HashSet;

fn invalid() -> AipError {
    AipError::Usage("需要同一合集的完整有序队列，篇目编号不可为空或重复".into())
}

pub struct Queue<'a> {
    rows: &'a [Value],
    collection: &'a str,
    hash: String,
}

impl<'a> Queue<'a> {
    pub fn parse(value: &'a Value) -> Result<Self> {
        let rows = value
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or_else(invalid)?;
        let collection = rows[0]["collection"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(invalid)?;
        let mut seen = HashSet::new();
        for row in rows {
            let id = row["id"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(invalid)?;
            if row["collection"] != collection || !seen.insert(id) || row["archived"] == true {
                return Err(invalid());
            }
        }
        Ok(Self {
            rows,
            collection,
            hash: ids::sha256_hex(&serde_json::to_vec(value)?),
        })
    }

    async fn cursor(&self, conn: &mut SqliteConnection, person: &str) -> Result<usize> {
        let last:Option<(i64,String)>=sqlx::query_as("SELECT position,queue_sha256 FROM reviewed_drafts WHERE person_id=? AND collection_id=? ORDER BY position DESC LIMIT 1")
            .bind(person).bind(self.collection).fetch_optional(conn).await?;
        match last {
            None => Ok(0),
            Some((pos, hash)) if hash == self.hash => Ok(pos as usize + 1),
            _ => Err(AipError::Conflict("队列版本已变化，请核对原始队列".into())),
        }
    }

    pub async fn next(&self, pool: &SqlitePool, person: &str) -> Result<Option<&Value>> {
        let mut conn = pool.acquire().await?;
        Ok(self.rows.get(self.cursor(&mut conn, person).await?))
    }

    pub async fn record(
        &self,
        conn: &mut SqliteConnection,
        person: &str,
        task: &str,
        item: &str,
        draft: &[u8],
    ) -> Result<()> {
        let pos = self.cursor(conn, person).await?;
        if self.rows.get(pos).is_none_or(|r| r["id"] != item) {
            return Err(AipError::Conflict("该篇不是当前待审核篇目".into()));
        }
        sqlx::query("INSERT INTO reviewed_drafts(task_id,person_id,collection_id,position,item_id,queue_sha256,draft_sha256,draft,accepted_at) VALUES(?,?,?,?,?,?,?,?,?)")
        .bind(task).bind(person).bind(self.collection).bind(pos as i64).bind(item).bind(&self.hash).bind(ids::sha256_hex(draft)).bind(draft).bind(ids::now_iso()).execute(conn).await?;
        Ok(())
    }
}
