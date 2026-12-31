//! 媒体生成编排（detailed-design §11，决策 D7 修订）：
//! provider 配置（models.json）→ 通道适配器 → 内容/URL 下载入对象库 →
//! artifact 落库 + audit。远程发送许可在编排层统一把关（§11.4）。

use std::path::Path;

use serde::Serialize;
use sqlx::SqlitePool;

use crate::adapters::objects;
use crate::config::{MediaProviderConfig, ModelsConfig};
use crate::error::{AipError, Result};
use crate::ids;

/// 从 config/models.json 取媒体供应商配置。
pub fn load_provider(ws_root: &Path, id: &str) -> Result<MediaProviderConfig> {
    let path = ws_root.join("config/models.json");
    let body = std::fs::read_to_string(&path)
        .map_err(|_| AipError::Usage("config/models.json 不存在".into()))?;
    let cfg: ModelsConfig = serde_json::from_str(&body)?;
    cfg.media_providers
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| AipError::ConfigMissing(format!("媒体供应商未配置：{id}")))
}

/// 保存供应商配置到 config/models.json（D17：api_key 明文）。
pub fn save_provider(ws_root: &Path, cfg: &MediaProviderConfig) -> Result<()> {
    let path = ws_root.join("config/models.json");
    let mut mc: ModelsConfig = match std::fs::read_to_string(&path) {
        Ok(b) => serde_json::from_str(&b)?,
        Err(_) => ModelsConfig::empty(),
    };
    mc.media_providers.retain(|p| p.id != cfg.id);
    mc.media_providers.push(cfg.clone());
    std::fs::write(&path, serde_json::to_string_pretty(&mc)? + "\n")?;
    Ok(())
}

#[derive(Debug, Serialize)]
pub struct GenerationOutcome {
    pub artifact_id: String,
    pub channel: String,
    pub content_hash: String,
    pub media_type: String,
    pub provider_ref: String,
}

pub async fn store_generation(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    channel: &str,
    provider_id: &str,
    bytes: Vec<u8>,
    media_type: &str,
    provider_ref: &str,
    refs: serde_json::Value,
) -> Result<GenerationOutcome> {
    let content_hash = objects::put_object(
        ws_root,
        pool,
        &bytes,
        media_type,
        &format!("media:{provider_id}"),
    )
    .await?;
    // base_refs = 生成器溯源 + 调用方补充引用（ArtifactSet 成员互引、run/revision
    // 绑定，§11.3：组合对象引用全部输入对象哈希；补充键与溯源键重叠时以溯源为准）
    let mut base = serde_json::json!({"provider": provider_id, "channel": channel, "provider_ref": provider_ref});
    if let (Some(dst), Some(add)) = (base.as_object_mut(), refs.as_object()) {
        for (k, v) in add {
            dst.entry(k.clone()).or_insert(v.clone());
        }
    }
    let artifact_id = ids::new_id();
    sqlx::query(
        "INSERT INTO artifacts (artifact_id, person_id, task_id, run_id, kind, content_hash, format, base_refs, created_at) \
         VALUES (?, ?, NULL, NULL, 'media', ?, ?, ?, ?)",
    )
    .bind(&artifact_id)
    .bind(person_id)
    .bind(&content_hash)
    .bind(media_type)
    .bind(base.to_string())
    .bind(ids::now_iso())
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool, None, Some(person_id), "user", "media.generated",
        serde_json::json!({"artifact_id": artifact_id, "channel": channel, "provider": provider_id}),
    )
    .await?;
    Ok(GenerationOutcome {
        artifact_id,
        channel: channel.into(),
        content_hash,
        media_type: media_type.into(),
        provider_ref: provider_ref.into(),
    })
}

pub(super) async fn download(provider_ref: &str) -> Result<Vec<u8>> {
    // provider_ref 是下载 URL（url: 前缀为内部标记）
    let url = provider_ref.strip_prefix("url:").unwrap_or(provider_ref);
    let resp = reqwest::get(url).await.map_err(|e| {
        AipError::Model(crate::ports::chat_model::ModelError::Transient(
            e.to_string(),
        ))
    })?;
    let bytes = resp.bytes().await.map_err(|e| {
        AipError::Model(crate::ports::chat_model::ModelError::Transient(
            e.to_string(),
        ))
    })?;
    Ok(bytes.to_vec())
}

pub async fn speak(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    provider_id: Option<&str>,
    text: &str,
    voice_model: Option<String>,
    production: Option<&Path>,
) -> Result<GenerationOutcome> {
    speak_with_permission(
        pool,
        ws_root,
        person_id,
        provider_id,
        text,
        voice_model,
        production,
        true,
    )
    .await
}

pub(crate) async fn resolve_provider_id(
    pool: &SqlitePool,
    person_id: &str,
    channel: &str,
    provider_id: Option<&str>,
) -> Result<String> {
    resolve_provider(pool, person_id, channel, provider_id).await
}

pub async fn speak_with_permission(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    provider_id: Option<&str>,
    text: &str,
    voice_model: Option<String>,
    production: Option<&Path>,
    allow_remote: bool,
) -> Result<GenerationOutcome> {
    let provider_id = resolve_provider(pool, person_id, "voice", provider_id).await?;
    let cfg = super::providers::media_config(pool, ws_root, &provider_id).await?;
    let adapter = crate::adapters::media::voice(&cfg)?;
    let identity = if production.is_none() {
        super::identity::current(pool, ws_root, person_id).await?
    } else {
        None
    };
    let pinned = identity.as_ref().and_then(|i| i["tts"].as_str());
    if let (Some(expected), Some(actual)) = (pinned, voice_model.as_deref()) {
        if expected != actual {
            return Err(AipError::Conflict("语音模型与已提交配置不一致".into()));
        }
    }
    let voice_model_is_default = voice_model.is_none();
    let model = voice_model
        .or_else(|| pinned.map(str::to_owned))
        .or_else(|| crate::adapters::media::model_for(&cfg, "tts"))
        .ok_or_else(|| AipError::ConfigMissing(format!("供应商 {provider_id} 未配置 tts 模型")))?;
    let request = crate::ports::media::VoiceRequest {
        text: text.to_string(),
        voice_model: model,
        params: match production {
            Some(dir) => crate::app::handoff::voice_settings(pool, dir, person_id).await?,
            None => match identity {
                Some(profile) => {
                    if profile["voice"]["provider"] != provider_id {
                        return Err(AipError::Conflict("供应商与已提交音色不一致".into()));
                    }
                    serde_json::json!({"voice_setting":profile["settings"]})
                }
                None if cfg.provider == "minimax" && voice_model_is_default => {
                    let bound = super::presentation::list(pool, person_id)
                        .await?
                        .into_iter()
                        .find(|(k, b)| k == "voice" && b.provider == provider_id)
                        .and_then(|(_, b)| b.model);
                    match bound {
                        Some(id) => {
                            serde_json::json!({"voice_setting":{"voice_id":id,"speed":1.0,"vol":1.0,"pitch":0}})
                        }
                        None => serde_json::json!({}),
                    }
                }
                None => serde_json::json!({}),
            },
        },
        remote_allowed: allow_remote,
    };
    let key = ids::sha256_hex(&serde_json::to_vec(&serde_json::json!([
        provider_id,
        cfg.endpoint,
        request.voice_model,
        request.text,
        request.params
    ]))?);
    if !request.remote_allowed {
        return Err(AipError::PolicyDenied("未授权语音请求".into()));
    }
    let intent = super::external_calls::begin(pool, person_id, "voice", &provider_id, &key).await?;
    let out = adapter.synthesize(&request).await.map_err(media_err)?;
    let bytes = match out.bytes {
        Some(b) => b,
        None => download(&out.provider_ref).await?,
    };
    let result = store_generation(
        pool,
        ws_root,
        person_id,
        "voice",
        &provider_id,
        bytes,
        &out.media_type,
        &out.provider_ref,
        serde_json::json!({}),
    )
    .await?;
    super::external_calls::finish(pool, &intent).await?;
    Ok(result)
}

pub async fn generate_image(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    provider_id: Option<&str>,
    prompt: &str,
    image_model: Option<String>,
) -> Result<GenerationOutcome> {
    generate_image_with_params(
        pool,
        ws_root,
        person_id,
        provider_id,
        prompt,
        image_model,
        serde_json::json!({}),
    )
    .await
}
pub(super) async fn generate_image_with_params(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    provider_id: Option<&str>,
    prompt: &str,
    image_model: Option<String>,
    params: serde_json::Value,
) -> Result<GenerationOutcome> {
    let provider_id = resolve_provider(pool, person_id, "image", provider_id).await?;
    let cfg = super::providers::media_config(pool, ws_root, &provider_id).await?;
    let adapter = crate::adapters::media::image(&cfg)?;
    let model = image_model
        .or_else(|| crate::adapters::media::model_for(&cfg, "image"))
        .ok_or_else(|| {
            AipError::ConfigMissing(format!("供应商 {provider_id} 未配置 image 模型"))
        })?;
    let request = crate::ports::media::ImageRequest {
        prompt: prompt.to_string(),
        image_model: model,
        params,
        remote_allowed: true,
    };
    let key = ids::sha256_hex(&serde_json::to_vec(&serde_json::json!([
        provider_id,
        cfg.endpoint,
        request.image_model,
        request.prompt,
        request.params
    ]))?);

    let intent = super::external_calls::begin(pool, person_id, "image", &provider_id, &key).await?;
    let out = adapter.generate(&request).await.map_err(media_err)?;
    let bytes = match out.bytes {
        Some(b) => b,
        None => download(&out.provider_ref).await?,
    };
    let result = store_generation(
        pool,
        ws_root,
        person_id,
        "image",
        &provider_id,
        bytes,
        &out.media_type,
        &out.provider_ref,
        serde_json::json!({}),
    )
    .await?;
    super::external_calls::finish(pool, &intent).await?;
    Ok(result)
}

/// 提交视频生成任务：task 引用立即持久化（超时后 poll 恢复，不丢任务）。
pub async fn submit_video(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    provider_id: Option<&str>,
    prompt: &str,
    video_model: Option<String>,
) -> Result<(String, String)> {
    submit_video_with_params(
        pool,
        ws_root,
        person_id,
        provider_id,
        prompt,
        video_model,
        serde_json::json!({}),
    )
    .await
}
pub(super) async fn submit_video_with_params(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    provider_id: Option<&str>,
    prompt: &str,
    video_model: Option<String>,
    params: serde_json::Value,
) -> Result<(String, String)> {
    let provider_id = resolve_provider(pool, person_id, "video", provider_id).await?;
    let cfg = super::providers::media_config(pool, ws_root, &provider_id).await?;
    let adapter = crate::adapters::media::video(&cfg)?;
    let model = video_model
        .or_else(|| crate::adapters::media::model_for(&cfg, "video"))
        .ok_or_else(|| {
            AipError::ConfigMissing(format!("供应商 {provider_id} 未配置 video 模型"))
        })?;
    let request = crate::ports::media::VideoRequest {
        prompt: prompt.to_string(),
        video_model: model,
        params,
        remote_allowed: true,
    };
    let key = ids::sha256_hex(&serde_json::to_vec(&serde_json::json!([
        provider_id,
        cfg.endpoint,
        request.video_model,
        request.prompt,
        request.params
    ]))?);
    if let Some(reference) = super::external_calls::resume_video(pool, person_id, &key).await? {
        return Ok((provider_id, reference));
    }
    let intent = super::external_calls::begin(pool, person_id, "video", &provider_id, &key).await?;
    let submitted = adapter.generate(&request).await.map_err(media_err)?;
    super::external_calls::submitted(pool, &intent, &submitted.provider_ref).await?;
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "media.task_submitted",
        serde_json::json!({"provider": provider_id, "task_id": submitted.provider_ref, "prompt": prompt}),
    )
    .await?;
    Ok((provider_id, submitted.provider_ref))
}

/// 等待任务完成并存库（`aip video poll` 恢复入口共用）。
pub async fn wait_video(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    provider_id: &str,
    task_ref: &str,
    timeout_secs: u64,
) -> Result<GenerationOutcome> {
    let cfg = super::providers::media_config(pool, ws_root, provider_id).await?;
    let adapter = crate::adapters::media::video(&cfg)?;
    let done = adapter
        .wait(task_ref, timeout_secs)
        .await
        .map_err(media_err)?;
    let bytes = match done.bytes {
        Some(b) => b,
        None => {
            // provider_ref 可能是 file:（MiniMax 需二次检索）或 url:
            let url = adapter
                .resolve_url(&done.provider_ref)
                .await
                .map_err(media_err)?;
            download(&url).await?
        }
    };
    let result = store_generation(
        pool,
        ws_root,
        person_id,
        "video",
        provider_id,
        bytes,
        &done.media_type,
        &done.provider_ref,
        serde_json::json!({}),
    )
    .await?;
    super::external_calls::delivered(pool, person_id, provider_id, task_ref).await?;
    Ok(result)
}

/// 供应商解析（§15.2）：CLI 显式 > Person presentation 绑定 > 未配置报错。
async fn resolve_provider(
    pool: &SqlitePool,
    person_id: &str,
    channel: &str,
    explicit: Option<&str>,
) -> Result<String> {
    if let Some(id) = explicit {
        return Ok(id.to_string());
    }
    crate::app::presentation::media_provider(pool, person_id, channel)
        .await?
        .ok_or_else(|| {
            AipError::ConfigMissing(format!(
                "通道 {channel} 未绑定供应商（aip presentation configure --channel {channel} 或 --provider 显式指定）"
            ))
        })
}

pub(super) fn media_err(e: crate::ports::media::MediaError) -> AipError {
    let code = crate::ports::media::error_code(&e);
    AipError::Media {
        code,
        message: e.to_string(),
    }
}

/// ASR 转写：provider（显式或 voice 绑定）→ 适配器 transcribe → 文本。
pub async fn transcribe_audio(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    provider_id: Option<&str>,
    audio_path: &str,
    asr_model: Option<String>,
) -> Result<String> {
    let provider_id = resolve_provider(pool, person_id, "voice", provider_id).await?;
    let cfg = load_provider(ws_root, &provider_id)?;
    let adapter = crate::adapters::media::voice(&cfg)?;
    let model = asr_model
        .or_else(|| crate::adapters::media::model_for(&cfg, "asr"))
        .ok_or_else(|| {
            AipError::ConfigMissing(format!(
                "供应商 {provider_id} 未配置 asr 模型（models JSON 加 \"asr\": \"<model>\"）"
            ))
        })?;
    let t = adapter
        .transcribe(&crate::ports::media::TranscriptRequest {
            audio_path: audio_path.to_string(),
            asr_model: model,
            remote_allowed: true,
        })
        .await
        .map_err(|e| {
            let code = crate::ports::media::error_code(&e);
            AipError::Media {
                code,
                message: e.to_string(),
            }
        })?;
    Ok(t.text)
}
