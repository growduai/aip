//! 人格仓储的 SQLite 实现。
//!
//! 资产按 `persona_assets` 逐类存放，发布版本引用具体资产版本；
//! 外键约束保证发布版本不会引用不存在的资产。

use rusqlite::Connection;
use sha2::{Digest, Sha256};
use vp_domain::persona::{
    AssetKind, Identity, PersonaAsset, PersonaContract, PersonaRelease, ReleaseItem, ReleaseStatus,
    Stance, Taste, Tone,
};
use vp_domain::ports::{PersonaRepository, RepositoryError};

use super::{format_time, from_json, parse_time, storage_err, to_json};

/// 基于 SQLite 的人格仓储。
pub struct SqlitePersonaRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqlitePersonaRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

/// 单类资产的规范化 JSON。
fn asset_payload(kind: AssetKind, contract: &PersonaContract) -> Result<String, RepositoryError> {
    match kind {
        AssetKind::Identity => to_json(&contract.identity),
        AssetKind::Tone => to_json(&contract.tone),
        AssetKind::Stance => to_json(&contract.stance),
        AssetKind::Taste => to_json(&contract.taste),
    }
}

fn checksum_of(payload: &str) -> String {
    let digest = Sha256::digest(payload.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

fn asset_id(person_id: &str, kind: AssetKind, version: i64) -> String {
    format!("{person_id}:{}:{version}", kind.as_str())
}

impl PersonaRepository for SqlitePersonaRepository<'_> {
    fn save_assets(
        &self,
        contract: &PersonaContract,
        version: i64,
    ) -> Result<(), RepositoryError> {
        contract.validate()?;

        for kind in AssetKind::all() {
            let payload = asset_payload(kind, contract)?;
            let checksum = checksum_of(&payload);
            let now = format_time(chrono::Utc::now());

            self.conn
                .execute(
                    "INSERT INTO persona_assets
                        (asset_id, person_id, asset_kind, version, content, checksum,
                         created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
                     ON CONFLICT(asset_id) DO UPDATE SET
                        content    = excluded.content,
                        checksum   = excluded.checksum,
                        updated_at = excluded.updated_at",
                    rusqlite::params![
                        asset_id(&contract.person_id, kind, version),
                        contract.person_id,
                        kind.as_str(),
                        version,
                        payload,
                        checksum,
                        now,
                    ],
                )
                .map_err(storage_err)?;
        }
        Ok(())
    }

    fn load_contract(
        &self,
        person_id: &str,
        version: i64,
    ) -> Result<Option<PersonaContract>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT asset_kind, content FROM persona_assets
                 WHERE person_id = ?1 AND version = ?2",
            )
            .map_err(storage_err)?;

        let mut rows = stmt
            .query(rusqlite::params![person_id, version])
            .map_err(storage_err)?;

        let mut identity: Option<Identity> = None;
        let mut tone: Option<Tone> = None;
        let mut stance: Option<Stance> = None;
        let mut taste: Option<Taste> = None;

        while let Some(row) = rows.next().map_err(storage_err)? {
            let kind: String = row.get(0).map_err(storage_err)?;
            let content: String = row.get(1).map_err(storage_err)?;
            match kind.as_str() {
                "identity" => identity = Some(from_json(&content)?),
                "tone" => tone = Some(from_json(&content)?),
                "stance" => stance = Some(from_json(&content)?),
                "taste" => taste = Some(from_json(&content)?),
                _ => {}
            }
        }

        // 四类资产缺一不可，否则不算一份完整人格。
        let (Some(identity), Some(tone), Some(stance), Some(taste)) =
            (identity, tone, stance, taste)
        else {
            return Ok(None);
        };

        Ok(Some(PersonaContract {
            schema_version: "1.0".to_string(),
            person_id: person_id.to_string(),
            identity,
            tone,
            stance,
            taste,
        }))
    }

    fn load_asset(
        &self,
        person_id: &str,
        kind: AssetKind,
        version: i64,
    ) -> Result<Option<PersonaAsset>, RepositoryError> {
        let content: Option<String> = self
            .conn
            .query_row(
                "SELECT content FROM persona_assets
                 WHERE person_id = ?1 AND asset_kind = ?2 AND version = ?3",
                rusqlite::params![person_id, kind.as_str(), version],
                |row| row.get::<_, String>(0),
            )
            .ok();

        let Some(content) = content else {
            return Ok(None);
        };

        let asset = match kind {
            AssetKind::Identity => PersonaAsset::Identity(from_json(&content)?),
            AssetKind::Tone => PersonaAsset::Tone(from_json(&content)?),
            AssetKind::Stance => PersonaAsset::Stance(from_json(&content)?),
            AssetKind::Taste => PersonaAsset::Taste(from_json(&content)?),
        };
        Ok(Some(asset))
    }

    fn save_release(&self, release: &PersonaRelease) -> Result<(), RepositoryError> {
        self.conn.execute_batch("BEGIN").map_err(storage_err)?;

        let outcome = (|| -> Result<(), RepositoryError> {
            self.conn
                .execute(
                    "INSERT INTO persona_releases
                        (release_id, person_id, status, previous_release_id, anchor_snapshot,
                         evaluation_id, approved_by, created_at, published_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                     ON CONFLICT(release_id) DO UPDATE SET
                        status              = excluded.status,
                        previous_release_id = excluded.previous_release_id,
                        anchor_snapshot     = excluded.anchor_snapshot,
                        evaluation_id       = excluded.evaluation_id,
                        approved_by         = excluded.approved_by,
                        published_at        = excluded.published_at",
                    rusqlite::params![
                        release.release_id,
                        release.person_id,
                        status_text(release.status),
                        release.previous_release_id,
                        release.anchor_snapshot,
                        release.evaluation_id,
                        release.approved_by,
                        format_time(release.created_at),
                        release.published_at.map(format_time),
                    ],
                )
                .map_err(storage_err)?;

            for item in &release.items {
                self.conn
                    .execute(
                        "INSERT INTO persona_release_items
                            (release_id, asset_kind, asset_id, asset_version, checksum)
                         VALUES (?1, ?2, ?3, ?4, ?5)
                         ON CONFLICT(release_id, asset_kind) DO UPDATE SET
                            asset_id      = excluded.asset_id,
                            asset_version = excluded.asset_version,
                            checksum      = excluded.checksum",
                        rusqlite::params![
                            release.release_id,
                            item.asset_kind.as_str(),
                            item.asset_id,
                            item.asset_version,
                            item.checksum,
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

    fn load_release(&self, release_id: &str) -> Result<Option<PersonaRelease>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT release_id, person_id, status, previous_release_id, anchor_snapshot,
                        evaluation_id, approved_by, created_at, published_at
                 FROM persona_releases WHERE release_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([release_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        let status: String = row.get(2).map_err(storage_err)?;
        let previous_release_id: Option<String> = row.get(3).map_err(storage_err)?;
        let anchor_snapshot: Option<String> = row.get(4).map_err(storage_err)?;
        let evaluation_id: Option<String> = row.get(5).map_err(storage_err)?;
        let approved_by: Option<String> = row.get(6).map_err(storage_err)?;
        let created_at: String = row.get(7).map_err(storage_err)?;
        let published_at: Option<String> = row.get(8).map_err(storage_err)?;

        let release_id: String = row.get(0).map_err(storage_err)?;
        let person_id: String = row.get(1).map_err(storage_err)?;

        let items = self.load_release_items(&release_id)?;

        Ok(Some(PersonaRelease {
            release_id,
            person_id,
            status: parse_status(&status)?,
            previous_release_id,
            anchor_snapshot,
            evaluation_id,
            approved_by,
            created_at: parse_time(&created_at)?,
            published_at: published_at
                .as_deref()
                .map(parse_time)
                .transpose()?,
            items,
        }))
    }

    fn latest_released(&self, person_id: &str) -> Result<Option<PersonaRelease>, RepositoryError> {
        let release_id: Option<String> = self
            .conn
            .query_row(
                "SELECT release_id FROM persona_releases
                 WHERE person_id = ?1 AND status = 'released'
                 ORDER BY COALESCE(published_at, created_at) DESC, release_id DESC
                 LIMIT 1",
                [person_id],
                |row| row.get(0),
            )
            .ok();

        match release_id {
            Some(id) => self.load_release(&id),
            None => Ok(None),
        }
    }

    fn list_releases(&self, person_id: &str) -> Result<Vec<PersonaRelease>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT release_id FROM persona_releases
                 WHERE person_id = ?1
                 ORDER BY COALESCE(published_at, created_at) DESC, release_id DESC",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([person_id]).map_err(storage_err)?;
        let mut release_ids: Vec<String> = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            release_ids.push(row.get::<_, String>(0).map_err(storage_err)?);
        }

        let mut releases = Vec::with_capacity(release_ids.len());
        for release_id in release_ids {
            if let Some(release) = self.load_release(&release_id)? {
                releases.push(release);
            }
        }
        Ok(releases)
    }
}

impl SqlitePersonaRepository<'_> {
    fn load_release_items(&self, release_id: &str) -> Result<Vec<ReleaseItem>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT asset_kind, asset_id, asset_version, checksum
                 FROM persona_release_items WHERE release_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([release_id]).map_err(storage_err)?;
        let mut items = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let kind: String = row.get(0).map_err(storage_err)?;
            items.push(ReleaseItem {
                asset_kind: parse_asset_kind(&kind)?,
                asset_id: row.get(1).map_err(storage_err)?,
                asset_version: row.get(2).map_err(storage_err)?,
                checksum: row.get(3).map_err(storage_err)?,
            });
        }
        // 按资产类别的声明顺序（identity / tone / stance / taste）排列，
        // 与构造发布版本时的顺序一致，读写往返才完全相等。
        items.sort_by_key(|item| item.asset_kind);
        Ok(items)
    }
}

fn status_text(status: ReleaseStatus) -> &'static str {
    match status {
        ReleaseStatus::Draft => "draft",
        ReleaseStatus::Released => "released",
        ReleaseStatus::Archived => "archived",
    }
}

fn parse_status(text: &str) -> Result<ReleaseStatus, RepositoryError> {
    match text {
        "draft" => Ok(ReleaseStatus::Draft),
        "released" => Ok(ReleaseStatus::Released),
        "archived" => Ok(ReleaseStatus::Archived),
        other => Err(RepositoryError::InvalidData(format!(
            "未知的人格发布状态：{other}"
        ))),
    }
}

fn parse_asset_kind(text: &str) -> Result<AssetKind, RepositoryError> {
    match text {
        "identity" => Ok(AssetKind::Identity),
        "tone" => Ok(AssetKind::Tone),
        "stance" => Ok(AssetKind::Stance),
        "taste" => Ok(AssetKind::Taste),
        other => Err(RepositoryError::InvalidData(format!(
            "未知的人格资产类别：{other}"
        ))),
    }
}
