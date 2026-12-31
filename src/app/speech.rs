//! Person-bound speech for local renderers. Only the host can access the provider.
use super::{capability, identity, media, providers};
use crate::{
    adapters::{media as adapters, objects},
    error::{AipError, Result},
    ids,
    ports::media::VoiceRequest,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::path::Path;

fn required<'a>(profile: &'a Value, path: &str) -> Result<&'a str> {
    profile
        .pointer(path)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| AipError::ConfigMissing("请先保存人物的语音服务、模型和音色。".into()))
}

pub struct SpeechPlan {
    person: String,
    cfg: crate::config::MediaProviderConfig,
    settings: Value,
    model: String,
    lines: Vec<String>,
    summary: Value,
}

pub async fn prepare(
    pool: &SqlitePool,
    root: &Path,
    person: &str,
    lines: Vec<String>,
) -> Result<SpeechPlan> {
    for feature in ["aip.voice", "aip.narration"] {
        capability::ensure_person_feature(pool, person, feature).await?;
    }
    if lines.is_empty()
        || lines.len() > 64
        || lines
            .iter()
            .any(|s| s.trim().is_empty() || s.chars().count() > 500)
    {
        return Err(AipError::Usage(
            "请提供 1 至 64 段讲解，每段最多 500 字。".into(),
        ));
    }
    let profile = identity::current(pool, root, person)
        .await?
        .ok_or_else(|| AipError::ConfigMissing("请先保存完整人物版本。".into()))?;
    let provider = required(&profile, "/voice/provider")?;
    let voice = required(&profile, "/settings/voice_id")?;
    if required(&profile, "/voice/model")? != voice {
        return Err(AipError::Conflict("音色绑定与人物版本不一致。".into()));
    }
    let cfg = providers::media_config(pool, root, provider).await?;
    // Only this adapter currently honours the identity's voice_setting contract.
    if cfg.provider != "minimax" || crate::adapters::external::is_external(&cfg) {
        return Err(AipError::ConfigMissing(
            "当前分段配音仅支持 MiniMax 人物音色。".into(),
        ));
    }
    if cfg.api_key.as_deref().is_none_or(|k| k.trim().is_empty()) {
        return Err(AipError::ConfigMissing(
            "请在全局模型中补全语音服务凭据。".into(),
        ));
    }
    let model = required(&profile, "/tts")?.to_string();
    let settings = profile["settings"].clone();
    let digest = ids::sha256_hex(&serde_json::to_vec(&json!([
        person,
        provider,
        cfg.endpoint,
        model,
        settings,
        lines,
        profile["assets"],
        profile["brand"]
    ]))?);
    let summary = json!({"provider":provider,"voice_id":voice,"model":model,"lines":lines,"digest":digest,
        "brand":profile["brand"],"assets":profile["assets"],"characters":lines.iter().map(|x|x.chars().count()).sum::<usize>()});
    Ok(SpeechPlan {
        person: person.into(),
        cfg,
        settings,
        model,
        lines,
        summary,
    })
}

impl SpeechPlan {
    pub fn summary(&self) -> &Value {
        &self.summary
    }

    /// Call under the person's runtime reservation. A changed plan always requires fresh approval.
    pub async fn render(
        &self,
        pool: &SqlitePool,
        root: &Path,
        confirmed: &str,
        allow_remote: bool,
    ) -> Result<Vec<Vec<u8>>> {
        if !allow_remote || self.summary["digest"] != confirmed {
            return Err(AipError::PolicyDenied(
                "请核对当前讲解稿和音色，确认远程配音。".into(),
            ));
        }
        let adapter = adapters::voice(&self.cfg)?;
        let mut clips = Vec::new();
        for (i, text) in self.lines.iter().enumerate() {
            let key = ids::sha256_hex(&serde_json::to_vec(&json!([
                self.person,
                self.cfg.id,
                self.cfg.endpoint,
                self.model,
                self.settings,
                text
            ]))?);
            let cached:Option<String>=sqlx::query_scalar("SELECT content_hash FROM artifacts WHERE person_id=? AND kind='media' AND json_extract(base_refs,'$.speech_key')=? ORDER BY created_at DESC LIMIT 1")
            .bind(&self.person).bind(&key).fetch_optional(pool).await?;
            let bytes = if let Some(hash) = cached {
                let data = objects::read_object(root, &hash).await?;
                if ids::sha256_hex(&data) != hash {
                    return Err(AipError::Conflict("配音缓存校验失败。".into()));
                }
                data
            } else {
                let intent =
                    super::external_calls::begin(pool, &self.person, "speech", &self.cfg.id, &key)
                        .await?;
                let out=adapter.synthesize(&VoiceRequest{text:text.clone(),voice_model:self.model.clone(),params:json!({"voice_setting":self.settings}),remote_allowed:allow_remote}).await
                    .map_err(|e|AipError::Usage(format!("第 {} 段配音失败（{}），请检查语音服务、额度和音色。已完成的片段会保留。",i+1,crate::ports::media::error_code(&e))))?;
                let data = match out.bytes {
                    Some(b) => b,
                    None => media::download(&out.provider_ref).await?,
                };
                if data.is_empty() || !out.media_type.starts_with("audio/") {
                    return Err(AipError::Conflict("语音服务没有返回音频。".into()));
                }
                media::store_generation(pool,root,&self.person,"voice",&self.cfg.id,data.clone(),&out.media_type,&out.provider_ref,json!({"speech_key":key,"model":self.model,"voice_id":self.settings["voice_id"],"segment":i,"plan":confirmed})).await?;
                super::external_calls::finish(pool, &intent).await?;
                data
            };
            clips.push(bytes);
        }
        Ok(clips)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn no_request_without_exact_consent() {
        let pool = SqlitePool::connect_lazy("sqlite::memory:").unwrap();
        let plan = SpeechPlan {
            person: "a".into(),
            cfg: crate::config::MediaProviderConfig {
                id: "test".into(),
                provider: "minimax".into(),
                endpoint: "https://invalid.invalid".into(),
                api_key: None,
                models: json!({}),
                scope: None,
                command: None,
            },
            settings: json!({"voice_id":"test"}),
            model: "test".into(),
            lines: vec!["one".into()],
            summary: json!({"digest":"current"}),
        };
        for (token, allow) in [("old", true), ("current", false)] {
            assert!(matches!(
                plan.render(&pool, Path::new("."), token, allow).await,
                Err(AipError::PolicyDenied(_))
            ));
        }
    }
}
