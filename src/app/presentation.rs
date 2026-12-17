//! 表现配置绑定（detailed-design §3.4）：
//! live 工作态 + 提交时进入树快照（versioned，随时间线回滚）。

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;

use crate::error::{Result, VpeopleError};
use crate::ids;

pub const CHANNELS: &[&str] = &["dialogue", "voice", "image", "video"];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Binding {
    /// dialogue: 模型 profile id；voice/image/video: 媒体供应商 id
    pub provider: String,
    /// 通道内模型/资产标识（可选，空则由供应商配置决定）
    #[serde(default)]
    pub model: Option<String>,
}

pub async fn bind(
    pool: &SqlitePool,
    person_id: &str,
    channel: &str,
    binding: &Binding,
) -> Result<()> {
    if !CHANNELS.contains(&channel) {
        return Err(VpeopleError::Usage(format!(
            "未知通道 {channel}（支持：{}）",
            CHANNELS.join(",")
        )));
    }
    let now = ids::now_iso();
    let body = serde_json::to_string(binding)?;
    sqlx::query(
        "INSERT INTO presentations (person_id, revision_id, channel, binding, config_hash, status, updated_at) \
         VALUES (?, 'live', ?, ?, ?, 'ready', ?) \
         ON CONFLICT(person_id, revision_id, channel) DO UPDATE SET \
         binding=excluded.binding, config_hash=excluded.config_hash, status='ready', updated_at=excluded.updated_at",
    )
    .bind(person_id)
    .bind(channel)
    .bind(&body)
    .bind(ids::sha256_hex(body.as_bytes()))
    .bind(&now)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "policy.changed",
        serde_json::json!({"presentation": channel, "binding": binding}),
    )
    .await?;
    Ok(())
}

pub async fn list(pool: &SqlitePool, person_id: &str) -> Result<Vec<(String, Binding)>> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT channel, binding FROM presentations WHERE person_id=? AND revision_id='live' ORDER BY channel",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(c, b)| {
            (
                c,
                serde_json::from_str(&b).unwrap_or(Binding {
                    provider: String::new(),
                    model: None,
                }),
            )
        })
        .collect())
}

/// 媒体通道供应商解析：presentation 绑定（§15.2 优先级：CLI > Person）。
pub async fn media_provider(
    pool: &SqlitePool,
    person_id: &str,
    channel: &str,
) -> Result<Option<String>> {
    let r: Option<(String,)> = sqlx::query_as(
        "SELECT binding FROM presentations WHERE person_id=? AND revision_id='live' AND channel=?",
    )
    .bind(person_id)
    .bind(channel)
    .fetch_optional(pool)
    .await?;
    Ok(r.and_then(|(b,)| serde_json::from_str::<Binding>(&b).ok())
        .map(|b| b.provider))
}

/// 对话模型 profile 解析。
pub async fn chat_profile(pool: &SqlitePool, person_id: &str) -> Result<Option<String>> {
    media_provider(pool, person_id, "dialogue").await
}
