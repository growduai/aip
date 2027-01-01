//! Script-bound narration candidates. Generation is replayable; acceptance is
//! explicit and delegates the WAV contract to the recording workflow.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{FromRow, SqlitePool};
use std::path::Path;

use crate::{
    adapters::objects,
    error::{AipError, Result},
    ids,
};

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Candidate {
    pub candidate_id: String,
    pub task_id: String,
    pub revision: i64,
    pub voice_hash: String,
    pub provider_id: String,
    pub media_type: String,
    pub content_hash: String,
    pub provider_ref: String,
    pub status: String,
    pub request_hash: String,
    pub created_at: String,
    pub decided_at: Option<String>,
    pub note: Option<String>,
}

const SELECT: &str = "SELECT candidate_id,task_id,revision,voice_hash,provider_id,media_type,content_hash,provider_ref,status,request_hash,created_at,decided_at,note FROM narration_candidates";

async fn accepted_script(
    pool: &SqlitePool,
    person: &str,
    task: &str,
) -> Result<(i64, String, String)> {
    super::require_voice(pool, person).await?;
    let row: Option<(i64, String, String)> = sqlx::query_as(
        "SELECT r.revision,r.artifact_sha256,r.body FROM reviews r JOIN tasks t ON t.task_id=r.task_id \
         WHERE t.task_id=? AND t.person_id=? AND t.state='Completed' AND r.status='accepted'",
    )
    .bind(task)
    .bind(person)
    .fetch_optional(pool)
    .await?;
    let (revision, hash, body) =
        row.ok_or_else(|| AipError::PolicyDenied("该人物没有此任务的已审口播".into()))?;
    if ids::sha256_hex(body.as_bytes()) != hash {
        return Err(AipError::Conflict("口播摘要损坏".into()));
    }
    Ok((revision, hash, body))
}

async fn voice_binding(
    pool: &SqlitePool,
    person: &str,
) -> Result<crate::app::presentation::Binding> {
    crate::app::presentation::list(pool, person)
        .await?
        .into_iter()
        .find(|(channel, _binding)| channel == "voice")
        .map(|(_, binding)| binding)
        .filter(|binding| {
            !binding.provider.trim().is_empty()
                && binding
                    .model
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty())
        })
        .ok_or_else(|| {
            AipError::ConfigMissing("先配置 voice 通道的 provider 和音色标识 model".into())
        })
}

async fn voice_key(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    binding: &crate::app::presentation::Binding,
) -> Result<String> {
    let profile = crate::app::identity::current(pool, root, person).await?;
    let key = match profile {
        Some(p) => json!({"binding":binding,"tts":p["tts"],"settings":p["settings"]}),
        None => return Ok(ids::sha256_hex(&serde_json::to_vec(binding)?)),
    };
    Ok(ids::sha256_hex(&serde_json::to_vec(&key)?))
}

fn candidate_json(candidate: &Candidate, script_sha256: &str, replayed: bool) -> Value {
    let mut value = serde_json::to_value(candidate).expect("serialize candidate");
    value["script_sha256"] = json!(script_sha256);
    value["replayed"] = json!(replayed);
    value
}

struct Prepared {
    revision: i64,
    script_sha256: String,
    body: String,
    voice_hash: String,
    configured_provider: String,
    request_hash: String,
    voice: Option<String>,
    service: String,
}

async fn prepare(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    task: &str,
    provider_id: Option<&str>,
) -> Result<Prepared> {
    let (revision, script_sha256, body) = accepted_script(pool, person, task).await?;
    let binding = voice_binding(pool, person).await?;
    let voice_hash = voice_key(pool, root, person, &binding).await?;
    let configured_provider =
        crate::app::media::resolve_provider_id(pool, person, "voice", provider_id).await?;
    let provider_cfg =
        crate::app::providers::media_config(pool, root, &configured_provider).await?;
    let provider_fingerprint = json!({
        "provider": provider_cfg.provider,
        "endpoint": provider_cfg.endpoint,
        "models": provider_cfg.models,
        "scope": provider_cfg.scope,
        "command": provider_cfg.command,
    });
    let provider_hash = ids::sha256_hex(serde_json::to_vec(&provider_fingerprint)?.as_slice());
    let request = json!({
        "script_sha256": script_sha256,
        "voice": binding,
        "voice_hash":voice_hash,
        "provider_override": provider_id,
        "provider_hash": provider_hash,
    });
    let request_hash = ids::sha256_hex(serde_json::to_vec(&request)?.as_slice());
    crate::adapters::media::voice(&provider_cfg)?;
    Ok(Prepared {
        revision,
        script_sha256,
        body,
        voice_hash,
        configured_provider,
        request_hash,
        voice: binding.model,
        service: provider_cfg.provider,
    })
}

/// Show the reviewed text and binding without sending the script to a provider.
pub async fn review_plan(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    task: &str,
) -> Result<Value> {
    let mut result = list(pool, person, task, None).await?;
    let (_, _, body) = accepted_script(pool, person, task).await?;
    result["script"] = json!(body);
    match prepare(pool, root, person, task, None).await {
        Ok(p) => {
            let token = ids::sha256_hex(&serde_json::to_vec(&(
                person,
                task,
                p.revision,
                &p.request_hash,
            ))?);
            result["plan"] = json!({"token":token,"voice":p.voice,"provider":p.configured_provider,"service":p.service,
                "pending":result["candidates"].as_array().is_some_and(|rows|rows.iter().any(|r|r["status"]=="pending" && r["request_hash"]==p.request_hash))});
        }
        Err(AipError::ConfigMissing(_) | AipError::Usage(_)) => {
            result["issue"] = json!("请在基础完善中保存音色，并检查对应的语音服务配置。");
        }
        Err(e) => return Err(e),
    }
    Ok(result)
}

pub async fn generate(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    task: &str,
    provider_id: Option<&str>,
    allow_remote: bool,
    force: bool,
) -> Result<Value> {
    let Prepared {
        revision,
        script_sha256,
        body,
        voice_hash,
        configured_provider,
        request_hash,
        ..
    } = prepare(pool, root, person, task, provider_id).await?;
    if !force {
        let existing = sqlx::query_as::<_, Candidate>(
            &format!("{SELECT} WHERE task_id=? AND request_hash=? AND status='pending' ORDER BY created_at DESC LIMIT 1"),
        )
        .bind(task)
        .bind(&request_hash)
        .fetch_optional(pool)
        .await?;
        if let Some(candidate) = existing {
            return Ok(candidate_json(&candidate, &script_sha256, true));
        }
    }
    let generation = crate::app::media::speak_with_permission(
        pool,
        root,
        person,
        provider_id,
        &body,
        None,
        None,
        allow_remote,
    )
    .await?;
    if !generation.media_type.starts_with("audio/") || generation.media_type == "audio/*" {
        return Err(AipError::FormatNotAllowed(format!(
            "供应商返回的不是可核对音频：{}",
            generation.media_type
        )));
    }
    let bytes = objects::read_object(root, &generation.content_hash).await?;
    if bytes.is_empty() {
        return Err(AipError::FormatNotAllowed("供应商返回空音频".into()));
    }
    let candidate_id = ids::new_id();
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO narration_candidates(candidate_id,task_id,revision,voice_hash,provider_id,media_type,content_hash,provider_ref,status,request_hash,created_at) \
         VALUES(?,?,?,?,?,?,?,?,?,?,?)",
    )
    .bind(&candidate_id)
    .bind(task)
    .bind(revision)
    .bind(&voice_hash)
    .bind(&configured_provider)
    .bind(&generation.media_type)
    .bind(&generation.content_hash)
    .bind(&generation.provider_ref)
    .bind("pending")
    .bind(&request_hash)
    .bind(&now)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        Some(task),
        Some(person),
        "user",
        "narration.generated",
        json!({"candidate_id":candidate_id,"script_sha256":script_sha256,"provider":generation.channel,"content_hash":generation.content_hash}),
    )
    .await?;
    Ok(json!({
        "task_id":task,
        "revision":revision,
        "script_sha256":script_sha256,
        "candidate_id":candidate_id,
        "provider_id":configured_provider,
        "media_type":generation.media_type,
        "content_hash":generation.content_hash,
        "provider_ref":generation.provider_ref,
        "status":"pending",
        "replayed":false,
    }))
}

async fn load(
    pool: &SqlitePool,
    person: &str,
    task: &str,
    candidate: &str,
) -> Result<(Candidate, String, String)> {
    let (revision, script_sha256, _) = accepted_script(pool, person, task).await?;
    let candidate = sqlx::query_as::<_, Candidate>(&format!(
        "{SELECT} WHERE candidate_id=? AND task_id=? AND revision=?"
    ))
    .bind(candidate)
    .bind(task)
    .bind(revision)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AipError::Usage("当前人物和口播版本没有该候选".into()))?;
    Ok((candidate, revision.to_string(), script_sha256))
}

pub async fn list(
    pool: &SqlitePool,
    person: &str,
    task: &str,
    status: Option<&str>,
) -> Result<Value> {
    let (_, script_sha256, _) = accepted_script(pool, person, task).await?;
    let sql = if status.is_some() {
        format!("{SELECT} WHERE task_id=? AND status=? ORDER BY created_at DESC")
    } else {
        format!("{SELECT} WHERE task_id=? ORDER BY created_at DESC")
    };
    let mut q = sqlx::query_as::<_, Candidate>(&sql).bind(task);
    if let Some(status) = status {
        q = q.bind(status);
    }
    let candidates = q.fetch_all(pool).await?;
    Ok(json!({
        "task_id":task,
        "script_sha256":script_sha256,
        "candidates":candidates,
    }))
}

pub async fn show(pool: &SqlitePool, person: &str, task: &str, candidate: &str) -> Result<Value> {
    let (row, _, script_sha256) = load(pool, person, task, candidate).await?;
    Ok(candidate_json(&row, &script_sha256, false))
}

pub async fn reject(
    pool: &SqlitePool,
    person: &str,
    task: &str,
    candidate: &str,
    note: &str,
) -> Result<Value> {
    if note.trim().is_empty() {
        return Err(AipError::Usage("拒绝候选需要原因".into()));
    }
    let (row, _, _script_sha256) = load(pool, person, task, candidate).await?;
    if row.status != "pending" {
        return Err(AipError::Conflict("候选已处理".into()));
    }
    let updated = sqlx::query(
        "UPDATE narration_candidates SET status='rejected',note=?,decided_at=? WHERE candidate_id=? AND status='pending'",
    )
    .bind(note.trim())
    .bind(ids::now_iso())
    .bind(&row.candidate_id)
    .execute(pool)
    .await?;
    if updated.rows_affected() != 1 {
        return Err(AipError::Conflict("候选状态已变化".into()));
    }
    crate::services::audit::record(
        pool,
        Some(task),
        Some(person),
        "user",
        "narration.rejected",
        json!({"candidate_id":row.candidate_id,"note":note.trim()}),
    )
    .await?;
    Ok(json!({"candidate_id":row.candidate_id,"status":"rejected"}))
}

pub async fn preview(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    task: &str,
    candidate: &str,
    output: &Path,
) -> Result<Value> {
    let (row, _, _) = load(pool, person, task, candidate).await?;
    if row.content_hash.len() != 64 || !row.content_hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(AipError::FormatNotAllowed("候选对象摘要无效".into()));
    }
    if output.is_symlink() || output.exists() {
        return Err(AipError::Conflict("预览文件已存在".into()));
    }
    let bytes = objects::read_object(root, &row.content_hash).await?;
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)?;
    use std::io::Write;
    file.write_all(&bytes)?;
    Ok(
        json!({"candidate_id":row.candidate_id,"path":output,"sha256":row.content_hash,"media_type":row.media_type}),
    )
}

pub async fn accept(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    task: &str,
    candidate: &str,
) -> Result<Value> {
    let (row, _, script_sha256) = load(pool, person, task, candidate).await?;
    if row.status != "pending" {
        return Err(AipError::Conflict("候选已处理".into()));
    }
    let binding = voice_binding(pool, person).await?;
    let current_voice = voice_key(pool, root, person, &binding).await?;
    if current_voice != row.voice_hash {
        return Err(AipError::Conflict("音色绑定已在生成后变化".into()));
    }
    let bytes = objects::read_object(root, &row.content_hash).await?;
    let recording_dir = tempfile::tempdir()?;
    let source = recording_dir.path().join("candidate-audio");
    std::fs::write(&source, &bytes)?;
    let wav = if crate::app::recording::validate_wav(&bytes).is_ok() {
        source
    } else {
        let output = recording_dir.path().join("candidate.wav");
        let status = std::process::Command::new("ffmpeg")
            .arg("-y")
            .arg("-loglevel")
            .arg("error")
            .arg("-i")
            .arg(&source)
            .arg("-vn")
            .arg("-acodec")
            .arg("pcm_s16le")
            .arg(&output)
            .status()
            .map_err(|e| {
                AipError::ConfigMissing(format!("非 WAV 候选需要 FFmpeg 转换为 16 位 PCM WAV：{e}"))
            })?;
        if !status.success() || !output.is_file() {
            return Err(AipError::FormatNotAllowed("候选音频转换为 WAV 失败".into()));
        }
        output
    };
    let recording = crate::app::recording::recording(
        pool,
        root,
        person,
        task,
        Some(&wav),
        Some(&script_sha256),
    )
    .await?;
    let updated = sqlx::query(
        "UPDATE narration_candidates SET status='accepted',decided_at=? WHERE candidate_id=? AND status='pending'",
    )
    .bind(ids::now_iso())
    .bind(&row.candidate_id)
    .execute(pool)
    .await?;
    if updated.rows_affected() != 1 {
        return Err(AipError::Conflict("候选状态已变化".into()));
    }
    crate::services::audit::record(
        pool,
        Some(task),
        Some(person),
        "user",
        "narration.accepted",
        json!({"candidate_id":row.candidate_id,"recording_sha256":recording["recording_sha256"]}),
    )
    .await?;
    Ok(json!({"candidate_id":row.candidate_id,"status":"accepted","recording":recording}))
}
