//! Local PCM recordings belong to one accepted script and voice binding.
use crate::{
    adapters::objects,
    error::{AipError, Result},
    ids,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::path::Path;

fn invalid() -> AipError {
    AipError::Usage("需要非空的 16 位 PCM WAV 录音".into())
}

pub fn validate_wav(data: &[u8]) -> Result<i64> {
    duration_ms(data)
}

fn duration_ms(data: &[u8]) -> Result<i64> {
    fn word(b: &[u8]) -> u32 {
        u32::from(u16::from_le_bytes([b[0], b[1]]))
    }
    fn long(b: &[u8]) -> u32 {
        u32::from_le_bytes([b[0], b[1], b[2], b[3]])
    }
    if data.len() < 12
        || &data[..4] != b"RIFF"
        || &data[8..12] != b"WAVE"
        || long(&data[4..]) as usize != data.len() - 8
    {
        return Err(invalid());
    }
    let mut rest = &data[12..];
    let mut format = None;
    let mut length = None;
    while !rest.is_empty() {
        let header = rest.get(..8).ok_or_else(invalid)?;
        let n = long(&header[4..]) as usize;
        let chunk = rest.get(8..8 + n).ok_or_else(invalid)?;
        match &header[..4] {
            b"fmt " => {
                if format.is_some() || n < 16 || word(chunk) != 1 || word(&chunk[14..]) != 16 {
                    return Err(invalid());
                }
                let channels = word(&chunk[2..]);
                let rate = long(&chunk[4..]);
                let align = word(&chunk[12..]);
                let bytes = long(&chunk[8..]);
                if !(1..=2).contains(&channels)
                    || rate == 0
                    || align != channels * 2
                    || rate.checked_mul(align) != Some(bytes)
                {
                    return Err(invalid());
                }
                format = Some((bytes, align));
            }
            b"data" if length.replace(n).is_some() => {
                return Err(invalid());
            }
            _ => {}
        }
        rest = rest.get(8 + n + n % 2..).ok_or_else(invalid)?;
    }
    let (bytes, align) = format.ok_or_else(invalid)?;
    let size = length.ok_or_else(invalid)?;
    if size == 0 || size % align as usize != 0 {
        return Err(invalid());
    }
    Ok((size as u64 * 1000).div_ceil(u64::from(bytes)) as i64)
}

pub async fn recording(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    task: &str,
    input: Option<&Path>,
    expected: Option<&str>,
) -> Result<Value> {
    super::require_voice(pool, person).await?;
    let (revision,script,body):(i64,String,String)=sqlx::query_as(
        "SELECT r.revision,r.artifact_sha256,r.body FROM reviews r JOIN tasks t ON t.task_id=r.task_id WHERE t.task_id=? AND t.person_id=? AND t.state='Completed' AND r.status='accepted'")
        .bind(task).bind(person).fetch_optional(pool).await?.ok_or_else(||AipError::PolicyDenied("该人物没有此任务的已审口播".into()))?;
    if ids::sha256_hex(body.as_bytes()) != script
        || (input.is_some() && expected != Some(script.as_str()))
    {
        return Err(AipError::Conflict("口播摘要不匹配".into()));
    }
    let binding = crate::app::presentation::list(pool, person)
        .await?
        .into_iter()
        .find(|(c, _)| c == "voice")
        .map(|(_, b)| b)
        .filter(|b| {
            !b.provider.trim().is_empty()
                && b.model.as_deref().is_some_and(|s| !s.trim().is_empty())
        })
        .ok_or_else(|| {
            AipError::ConfigMissing("先配置 voice 通道的 provider 和音色标识 model".into())
        })?;
    let voice = ids::sha256_hex(&serde_json::to_vec(&binding)?);
    if let Some(path) = input {
        if !path.is_file() {
            return Err(invalid());
        }
        let data = std::fs::read(path)?;
        let duration = duration_ms(&data)?;
        let hash = ids::sha256_hex(&data);
        let existing:Option<String>=sqlx::query_scalar(
            "SELECT recording_hash FROM script_recordings WHERE task_id=? AND revision=? AND voice_hash=?")
            .bind(task).bind(revision).bind(&voice).fetch_optional(pool).await?;
        if existing.as_ref().is_some_and(|stored| stored != &hash) {
            return Err(AipError::Conflict("当前版本已有其他录音，不能覆盖".into()));
        }
        objects::put_object(root, pool, &data, "audio/wav", "script:recording").await?;
        if existing.is_none() {
            sqlx::query(
                "INSERT INTO script_recordings(task_id,revision,voice_hash,script_sha256,recording_hash,duration_ms,imported_at) VALUES(?,?,?,?,?,?,?)")
                .bind(task).bind(revision).bind(&voice).bind(&script).bind(&hash)
                .bind(duration).bind(ids::now_iso()).execute(pool).await?;
        }
    }
    let (hash,duration):(String,i64)=sqlx::query_as("SELECT recording_hash,duration_ms FROM script_recordings WHERE task_id=? AND revision=? AND voice_hash=? AND script_sha256=?")
        .bind(task).bind(revision).bind(&voice).bind(&script).fetch_optional(pool).await?.ok_or_else(||AipError::ConfigMissing("当前口播与音色没有匹配录音".into()))?;
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    let bytes = objects::read_object(root, &hash).await?;
    if duration_ms(&bytes)? != duration {
        return Err(AipError::Conflict("录音损坏".into()));
    }
    Ok(
        json!({"task_id":task,"revision":revision,"script_sha256":script,"voice":binding,"recording_sha256":hash,"duration_ms":duration}),
    )
}
