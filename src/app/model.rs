//! 模型 profile 用例（detailed-design §15.1、§14.1、configuration.md §4）。
//! 密钥永不入参数/数据库；只允许 credential_ref。连通性测试 ≠ 质量评测。

use sqlx::SqlitePool;

use crate::config::ModelProfile;
use crate::error::{Result, VpeopleError};
use crate::ids;

pub const DEFAULT_MOCK: &str = "mock";

pub async fn list(pool: &SqlitePool) -> Result<Vec<ModelProfile>> {
    let rows: Vec<(
        String,
        String,
        Option<String>,
        String,
        String,
        String,
        String,
    )> = sqlx::query_as(
        "SELECT profile_id, provider, endpoint, model, capabilities, api_key, extra_json \
         FROM model_profiles ORDER BY profile_id",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(id, provider, endpoint, model, capabilities, api_key, extra_json)| {
                let capabilities =
                    serde_json::from_str::<Vec<String>>(&capabilities).unwrap_or_default();
                ModelProfile {
                    id,
                    provider,
                    endpoint,
                    model,
                    capabilities,
                    api_key: if api_key.is_empty() {
                        None
                    } else {
                        Some(api_key)
                    },
                    extra_json: if extra_json.is_empty() {
                        None
                    } else {
                        Some(extra_json)
                    },
                }
            },
        )
        .collect())
}

pub async fn upsert(pool: &SqlitePool, profile: &ModelProfile) -> Result<()> {
    if !crate::adapters::model::PROVIDERS.contains(&profile.provider.as_str()) {
        return Err(VpeopleError::Usage(format!(
            "未知 provider：{}（支持：{}）",
            profile.provider,
            crate::adapters::model::PROVIDERS.join(", ")
        )));
    }
    if profile.id.trim().is_empty() || profile.model.trim().is_empty() {
        return Err(VpeopleError::Usage("profile id 与 model 不能为空".into()));
    }
    let now = ids::now_iso();
    let caps = serde_json::to_string(&profile.capabilities)?;
    sqlx::query(
        "INSERT INTO model_profiles (profile_id, provider, endpoint, model, capabilities, api_key, extra_json, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON CONFLICT(profile_id) DO UPDATE SET provider=excluded.provider, endpoint=excluded.endpoint, \
         model=excluded.model, capabilities=excluded.capabilities, api_key=excluded.api_key, extra_json=excluded.extra_json, updated_at=excluded.updated_at",
    )
    .bind(&profile.id)
    .bind(&profile.provider)
    .bind(&profile.endpoint)
    .bind(&profile.model)
    .bind(&caps)
    .bind(profile.api_key.clone().unwrap_or_default())
    .bind(profile.extra_json.clone().unwrap_or_default())
    .bind(&now)
    .bind(&now)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        None,
        None,
        "user",
        "model.profile_changed",
        serde_json::json!({"profile_id": profile.id, "provider": profile.provider}),
    )
    .await?;
    Ok(())
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<ModelProfile> {
    list(pool)
        .await?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| VpeopleError::ConfigMissing(format!("模型 profile 未配置：{id}")))
}

#[derive(Debug, serde::Serialize)]
pub struct TestReport {
    pub profile_id: String,
    pub provider: String,
    pub reachable: bool,
    pub note: String,
}

/// 连通性检查：只证明服务可达，不代表模型质量（configuration.md §3.2）。
pub async fn test(pool: &SqlitePool, id: &str) -> Result<TestReport> {
    let profile = get(pool, id).await?;
    let client = reqwest::Client::new();
    match profile.provider.as_str() {
        "mock" => Ok(TestReport {
            profile_id: profile.id,
            provider: profile.provider,
            reachable: true,
            note: "mock 适配器始终可用（仅用于离线开发/测试）".into(),
        }),
        "ollama" => {
            let base = profile
                .endpoint
                .clone()
                .unwrap_or_else(|| crate::adapters::model::ollama::DEFAULT_ENDPOINT.to_string());
            match client.get(format!("{base}/api/tags")).send().await {
                Ok(resp) if resp.status().is_success() => Ok(TestReport {
                    profile_id: profile.id,
                    provider: profile.provider,
                    reachable: true,
                    note: "Ollama 服务可达（连通性 ≠ 质量评测）".into(),
                }),
                Ok(resp) => Ok(TestReport {
                    profile_id: profile.id,
                    provider: profile.provider,
                    reachable: false,
                    note: format!("Ollama 返回 HTTP {}", resp.status()),
                }),
                Err(e) => Ok(TestReport {
                    profile_id: profile.id,
                    provider: profile.provider,
                    reachable: false,
                    note: format!("无法连接：{e}"),
                }),
            }
        }
        "openai-compatible" => {
            let base = profile.endpoint.clone().ok_or_else(|| {
                VpeopleError::Usage("openai-compatible 需要 --endpoint（到 /v1 的 base）".into())
            })?;
            // 探测用真实 chat 请求（部分供应方无 /models 端点，如 open.bigmodel.cn）
            let ping = serde_json::json!({
                "model": profile.model,
                "messages": [{"role": "user", "content": "ping"}],
                "max_tokens": 1,
                "stream": false,
            });
            let mut probe = client.post(format!("{base}/chat/completions")).json(&ping);
            if let Some(k) = profile.api_key.as_deref().filter(|k| !k.is_empty()) {
                probe = probe.header("Authorization", format!("Bearer {k}"));
            }
            match probe.send().await {
                Ok(resp) if resp.status().is_success() => Ok(TestReport {
                    profile_id: profile.id,
                    provider: profile.provider,
                    reachable: true,
                    note: format!("chat 端点可达（模型 {}；连通性 ≠ 质量评测）", profile.model),
                }),
                Ok(resp) => {
                    let code = resp.status().as_u16();
                    let detail = resp.text().await.unwrap_or_default();
                    let note = match code {
                        401 | 403 => "认证失败：检查 api_key".to_string(),
                        404 => "模型不存在或端点路径不符".to_string(),
                        _ => {
                            let msg = serde_json::from_str::<serde_json::Value>(&detail)
                                .ok()
                                .and_then(|v| v["error"]["message"].as_str().map(|s| s.to_string()))
                                .unwrap_or_else(|| detail.chars().take(120).collect());
                            format!("HTTP {code}：{msg}")
                        }
                    };
                    Ok(TestReport {
                        profile_id: profile.id,
                        provider: profile.provider,
                        reachable: false,
                        note,
                    })
                }
                Err(e) => Ok(TestReport {
                    profile_id: profile.id,
                    provider: profile.provider,
                    reachable: false,
                    note: format!("无法连接：{e}"),
                }),
            }
        }
        other => Err(VpeopleError::Usage(format!("未知 provider：{other}"))),
    }
}
