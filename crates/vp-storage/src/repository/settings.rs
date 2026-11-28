//! 模型供应方、模型档案与能力配置仓储的 SQLite 实现。
//!
//! 三张表都是「用户配出来的东西」，存取要求一个字段都不丢。
//!
//! `config` 那两列存的是 JSON 文本：`provider_configs.config` 与
//! `capability_configs.config` 都是键值表，序列化成 JSON 对象存，
//! 读回来还是键值表。键里的中文与引号都要原样回来。

use rusqlite::Connection;
use vp_domain::ports::{RepositoryError, SettingsRepository};
use vp_domain::settings::{CapabilityConfig, ModelProfile, ProviderConfig, ProviderKind};

use super::{format_time, parse_time, storage_err};

/// 基于 SQLite 的配置仓储。
pub struct SqliteSettingsRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteSettingsRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl SettingsRepository for SqliteSettingsRepository<'_> {
    fn save_provider(&self, provider: &ProviderConfig) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO provider_configs
                    (provider_id, display_name, kind, endpoint, api_key_ref,
                     enabled, config, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(provider_id) DO UPDATE SET
                    display_name = excluded.display_name,
                    kind         = excluded.kind,
                    endpoint     = excluded.endpoint,
                    api_key_ref  = excluded.api_key_ref,
                    enabled      = excluded.enabled,
                    config       = excluded.config,
                    updated_at   = excluded.updated_at",
                rusqlite::params![
                    provider.provider_id,
                    provider.display_name,
                    provider.kind.as_str(),
                    provider.endpoint,
                    provider.api_key_ref,
                    i64::from(provider.enabled),
                    序列化配置(&provider.config)?,
                    format_time(provider.created_at),
                    format_time(provider.updated_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_provider(&self, provider_id: &str) -> Result<Option<ProviderConfig>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT provider_id, display_name, kind, endpoint, api_key_ref,
                        enabled, config, created_at, updated_at
                 FROM provider_configs WHERE provider_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([provider_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(read_provider(row)?))
    }

    fn list_providers(&self) -> Result<Vec<ProviderConfig>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT provider_id, display_name, kind, endpoint, api_key_ref,
                        enabled, config, created_at, updated_at
                 FROM provider_configs
                 ORDER BY display_name, provider_id",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([]).map_err(storage_err)?;
        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_provider(row)?);
        }
        Ok(结果)
    }

    fn save_model_profile(&self, profile: &ModelProfile) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO model_profiles
                    (model_profile_id, provider_id, model_id, model_version,
                     temperature, context_window, timeout_ms, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(model_profile_id) DO UPDATE SET
                    provider_id    = excluded.provider_id,
                    model_id       = excluded.model_id,
                    model_version  = excluded.model_version,
                    temperature    = excluded.temperature,
                    context_window = excluded.context_window,
                    timeout_ms     = excluded.timeout_ms,
                    updated_at     = excluded.updated_at",
                rusqlite::params![
                    profile.model_profile_id,
                    profile.provider_id,
                    profile.model_id,
                    profile.model_version,
                    profile.temperature,
                    profile.context_window,
                    profile.timeout_ms,
                    format_time(profile.created_at),
                    format_time(profile.updated_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_model_profile(
        &self,
        model_profile_id: &str,
    ) -> Result<Option<ModelProfile>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT model_profile_id, provider_id, model_id, model_version,
                        temperature, context_window, timeout_ms, created_at, updated_at
                 FROM model_profiles WHERE model_profile_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([model_profile_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(read_model_profile(row)?))
    }

    fn list_model_profiles(
        &self,
        provider_id: Option<&str>,
    ) -> Result<Vec<ModelProfile>, RepositoryError> {
        // 筛选条件可选，用两套 SQL 而不在 SQL 里拼条件：
        // 参数化查询要求占位符个数固定。
        let sql = match provider_id {
            Some(_) => {
                "SELECT model_profile_id, provider_id, model_id, model_version,
                        temperature, context_window, timeout_ms, created_at, updated_at
                 FROM model_profiles WHERE provider_id = ?1
                 ORDER BY provider_id, model_id"
            }
            None => {
                "SELECT model_profile_id, provider_id, model_id, model_version,
                        temperature, context_window, timeout_ms, created_at, updated_at
                 FROM model_profiles
                 ORDER BY provider_id, model_id"
            }
        };

        let mut stmt = self.conn.prepare(sql).map_err(storage_err)?;
        let mut rows = match provider_id {
            Some(供应方) => stmt.query([供应方]).map_err(storage_err)?,
            None => stmt.query([]).map_err(storage_err)?,
        };

        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_model_profile(row)?);
        }
        Ok(结果)
    }

    fn save_capability_config(
        &self,
        config: &CapabilityConfig,
    ) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO capability_configs
                    (capability_config_id, person_id, capability, config, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(capability_config_id) DO UPDATE SET
                    person_id  = excluded.person_id,
                    capability = excluded.capability,
                    config     = excluded.config,
                    updated_at = excluded.updated_at",
                rusqlite::params![
                    config.capability_config_id,
                    config.person_id,
                    config.capability,
                    序列化配置(&config.config)?,
                    format_time(config.created_at),
                    format_time(config.updated_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_capability_config(
        &self,
        capability_config_id: &str,
    ) -> Result<Option<CapabilityConfig>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT capability_config_id, person_id, capability, config, created_at, updated_at
                 FROM capability_configs WHERE capability_config_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([capability_config_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(read_capability_config(row)?))
    }

    fn list_capability_configs(
        &self,
        person_id: Option<&str>,
    ) -> Result<Vec<CapabilityConfig>, RepositoryError> {
        let sql = match person_id {
            Some(_) => {
                "SELECT capability_config_id, person_id, capability, config, created_at, updated_at
                 FROM capability_configs WHERE person_id = ?1
                 ORDER BY capability, capability_config_id"
            }
            None => {
                "SELECT capability_config_id, person_id, capability, config, created_at, updated_at
                 FROM capability_configs
                 ORDER BY capability, capability_config_id"
            }
        };

        let mut stmt = self.conn.prepare(sql).map_err(storage_err)?;
        let mut rows = match person_id {
            Some(数字人) => stmt.query([数字人]).map_err(storage_err)?,
            None => stmt.query([]).map_err(storage_err)?,
        };

        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_capability_config(row)?);
        }
        Ok(结果)
    }
}

/// 从一行结果读出供应方配置。
fn read_provider(row: &rusqlite::Row<'_>) -> Result<ProviderConfig, RepositoryError> {
    let enabled: i64 = row.get(5).map_err(storage_err)?;
    let kind: String = row.get(2).map_err(storage_err)?;
    let created_at: String = row.get(7).map_err(storage_err)?;
    let updated_at: String = row.get(8).map_err(storage_err)?;
    let config: String = row.get(6).map_err(storage_err)?;

    Ok(ProviderConfig {
        provider_id: row.get(0).map_err(storage_err)?,
        display_name: row.get(1).map_err(storage_err)?,
        kind: ProviderKind::parse(&kind).ok_or_else(|| {
            RepositoryError::InvalidData(format!("未知的供应方种类：{kind}"))
        })?,
        endpoint: row.get(3).map_err(storage_err)?,
        api_key_ref: row.get(4).map_err(storage_err)?,
        enabled: enabled != 0,
        config: 反序列化配置(&config)?,
        created_at: parse_time(&created_at)?,
        updated_at: parse_time(&updated_at)?,
    })
}

/// 从一行结果读出模型档案。
fn read_model_profile(row: &rusqlite::Row<'_>) -> Result<ModelProfile, RepositoryError> {
    let created_at: String = row.get(7).map_err(storage_err)?;
    let updated_at: String = row.get(8).map_err(storage_err)?;

    Ok(ModelProfile {
        model_profile_id: row.get(0).map_err(storage_err)?,
        provider_id: row.get(1).map_err(storage_err)?,
        model_id: row.get(2).map_err(storage_err)?,
        model_version: row.get(3).map_err(storage_err)?,
        temperature: row.get(4).map_err(storage_err)?,
        context_window: row.get(5).map_err(storage_err)?,
        timeout_ms: row.get(6).map_err(storage_err)?,
        created_at: parse_time(&created_at)?,
        updated_at: parse_time(&updated_at)?,
    })
}

/// 从一行结果读出能力配置。
fn read_capability_config(row: &rusqlite::Row<'_>) -> Result<CapabilityConfig, RepositoryError> {
    let created_at: String = row.get(4).map_err(storage_err)?;
    let updated_at: String = row.get(5).map_err(storage_err)?;
    let config: String = row.get(3).map_err(storage_err)?;

    Ok(CapabilityConfig {
        capability_config_id: row.get(0).map_err(storage_err)?,
        person_id: row.get(1).map_err(storage_err)?,
        capability: row.get(2).map_err(storage_err)?,
        config: 反序列化配置(&config)?,
        created_at: parse_time(&created_at)?,
        updated_at: parse_time(&updated_at)?,
    })
}

/// 键值表序列化成 JSON 文本。
fn 序列化配置(
    配置: &std::collections::BTreeMap<String, String>,
) -> Result<String, RepositoryError> {
    serde_json::to_string(配置).map_err(|错误| RepositoryError::InvalidData(错误.to_string()))
}

/// JSON 文本还原成键值表。
fn 反序列化配置(
    文本: &str,
) -> Result<std::collections::BTreeMap<String, String>, RepositoryError> {
    serde_json::from_str(文本).map_err(|错误| RepositoryError::InvalidData(错误.to_string()))
}
