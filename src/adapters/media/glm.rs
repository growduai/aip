//! GLM/智谱 媒体适配器（可插拔实现之二，决策 D7 修订）。
//! 端点契约（fixture 固化于契约测试；以 open.bigmodel.cn 实际文档为准校准）：
//! TTS   POST {base}/paas/v4/audio/speech        → 音频字节流
//! IMAGE POST {base}/paas/v4/images/generations  → {data:[{url}]}
//! VIDEO POST {base}/paas/v4/videos/generations  → {id}
//! POLL  GET  {base}/paas/v4/videos/generations/{id} → {task_status, video_result:[{url}]}

use async_trait::async_trait;
use serde_json::json;

use crate::config::MediaProviderConfig;
use crate::ports::media::{
    ImageAdapter, ImageRequest, MediaError, MediaObjectRef, Transcript, TranscriptRequest,
    VideoAdapter, VideoRequest, VoiceAdapter, VoiceRequest,
};

fn auth(cfg: &MediaProviderConfig, rb: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
    match &cfg.api_key {
        Some(k) => rb.header("Authorization", format!("Bearer {k}")),
        None => rb,
    }
}

/// 端点归一化：适配器自行拼 /paas/v4 路径，配置里带了同前缀则剥掉（防双重前缀 404）。
fn base(cfg: &MediaProviderConfig) -> String {
    let e = cfg.endpoint.trim_end_matches('/');
    e.strip_suffix("/paas/v4").unwrap_or(e).to_string()
}

fn check_remote(allowed: bool) -> Result<(), MediaError> {
    if allowed {
        Ok(())
    } else {
        Err(MediaError::RemoteSendNotAllowed)
    }
}

async fn post_json(
    cfg: &MediaProviderConfig,
    path: &str,
    body: serde_json::Value,
) -> Result<serde_json::Value, MediaError> {
    let client = reqwest::Client::new();
    let resp = auth(cfg, client.post(format!("{}{path}", base(cfg))))
        .json(&body)
        .send()
        .await
        .map_err(|e| MediaError::Transient(e.to_string()))?;
    let status = resp.status().as_u16();
    let v: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| MediaError::Upstream(e.to_string()))?;
    map_status(status, &v)
}

async fn get_json(cfg: &MediaProviderConfig, path: &str) -> Result<serde_json::Value, MediaError> {
    let client = reqwest::Client::new();
    let resp = auth(cfg, client.get(format!("{}{path}", base(cfg))))
        .send()
        .await
        .map_err(|e| MediaError::Transient(e.to_string()))?;
    let status = resp.status().as_u16();
    let v: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| MediaError::Upstream(e.to_string()))?;
    map_status(status, &v)
}

fn map_status(status: u16, v: &serde_json::Value) -> Result<serde_json::Value, MediaError> {
    match status {
        200 => Ok(v.clone()),
        401 | 403 => Err(MediaError::UpstreamAuthFailed),
        429 => Err(MediaError::QuotaExceeded),
        _ => {
            let msg = v["error"]["message"]
                .as_str()
                .or_else(|| v["message"].as_str())
                .unwrap_or("unknown")
                .to_string();
            Err(MediaError::Upstream(format!("HTTP {status}: {msg}")))
        }
    }
}

pub struct GlmAdapter {
    cfg: MediaProviderConfig,
}

impl GlmAdapter {
    pub fn new(cfg: MediaProviderConfig) -> Self {
        Self { cfg }
    }
}

#[async_trait]
impl VoiceAdapter for GlmAdapter {
    /// GLM-4-ASR：POST /paas/v4/audio/transcriptions（multipart：file + model）。
    /// 契约 fixture 固化于测试；真实字段以 open.bigmodel.cn 文档为准校准。
    async fn transcribe(&self, req: &TranscriptRequest) -> Result<Transcript, MediaError> {
        check_remote(req.remote_allowed)?;
        let bytes = tokio::fs::read(&req.audio_path)
            .await
            .map_err(|e| MediaError::UnsupportedFormat(format!("读取音频失败：{e}")))?;
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name("audio.wav")
            .mime_str("audio/wav")
            .map_err(|e| MediaError::Transient(e.to_string()))?;
        let form = reqwest::multipart::Form::new()
            .text("model", req.asr_model.clone())
            .part("file", part);
        let client = reqwest::Client::new();
        let resp = auth(
            &self.cfg,
            client.post(format!("{}/paas/v4/audio/transcriptions", base(&self.cfg))),
        )
        .multipart(form)
        .send()
        .await
        .map_err(|e| MediaError::Transient(e.to_string()))?;
        let status = resp.status().as_u16();
        let v: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| MediaError::Upstream(e.to_string()))?;
        map_status(status, &v)?;
        parse_transcription(&v)
    }

    async fn synthesize(&self, req: &VoiceRequest) -> Result<MediaObjectRef, MediaError> {
        check_remote(req.remote_allowed)?;
        let client = reqwest::Client::new();
        let resp = auth(
            &self.cfg,
            client.post(format!("{}/paas/v4/audio/speech", base(&self.cfg))),
        )
        .json(&json!({"model": req.voice_model, "input": req.text}))
        .send()
        .await
        .map_err(|e| MediaError::Transient(e.to_string()))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let v: serde_json::Value = resp.json().await.unwrap_or_default();
            return map_status(status, &v).map(|_| unreachable!());
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| MediaError::Transient(e.to_string()))?;
        Ok(parse_audio_bytes(&bytes))
    }
}

/// 契约面：音频字节 → 引用。
/// 契约面：ASR 响应 → 文本。
pub fn parse_transcription(v: &serde_json::Value) -> Result<Transcript, MediaError> {
    let text = v["text"]
        .as_str()
        .ok_or_else(|| MediaError::GenerationValidationFailed("ASR 响应缺少 text".into()))?
        .to_string();
    Ok(Transcript {
        text,
        asr_model: String::new(),
        provider_ref: v["id"].as_str().unwrap_or("").to_string(),
    })
}

pub fn parse_audio_bytes(bytes: &[u8]) -> MediaObjectRef {
    MediaObjectRef {
        hash: format!("sha256:{}", crate::ids::sha256_hex(bytes)),
        media_type: "audio/wav".into(),
        provider_ref: String::new(),
        bytes: Some(bytes.to_vec()),
    }
}

pub struct GlmImage {
    cfg: MediaProviderConfig,
}

impl GlmImage {
    pub fn new(cfg: MediaProviderConfig) -> Self {
        Self { cfg }
    }
}

#[async_trait]
impl ImageAdapter for GlmImage {
    async fn generate(&self, req: &ImageRequest) -> Result<MediaObjectRef, MediaError> {
        check_remote(req.remote_allowed)?;
        let v = post_json(
            &self.cfg,
            "/paas/v4/images/generations",
            json!({"model": req.image_model, "prompt": req.prompt}),
        )
        .await?;
        parse_image_url(&v)
    }
}

/// 契约面：图片响应 → 首个 URL。
pub fn parse_image_url(v: &serde_json::Value) -> Result<MediaObjectRef, MediaError> {
    let url = v["data"][0]["url"]
        .as_str()
        .ok_or_else(|| MediaError::GenerationValidationFailed("响应缺少 data[0].url".into()))?;
    Ok(MediaObjectRef {
        hash: format!("url:{}", crate::ids::sha256_hex(url.as_bytes())),
        media_type: "image/*".into(),
        provider_ref: url.to_string(),
        bytes: None,
    })
}

pub struct GlmVideo {
    cfg: MediaProviderConfig,
}

impl GlmVideo {
    pub fn new(cfg: MediaProviderConfig) -> Self {
        Self { cfg }
    }
}

#[async_trait]
impl VideoAdapter for GlmVideo {
    async fn generate(&self, req: &VideoRequest) -> Result<MediaObjectRef, MediaError> {
        check_remote(req.remote_allowed)?;
        let v = post_json(
            &self.cfg,
            "/paas/v4/videos/generations",
            json!({"model": req.video_model, "prompt": req.prompt}),
        )
        .await?;
        parse_video_task(&v)
    }

    async fn wait(
        &self,
        provider_ref: &str,
        timeout_secs: u64,
    ) -> Result<MediaObjectRef, MediaError> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);
        loop {
            let v = get_json(
                &self.cfg,
                &format!("/paas/v4/videos/generations/{provider_ref}"),
            )
            .await?;
            if let Some(done) = parse_video_status(&v)? {
                return Ok(done);
            }
            if std::time::Instant::now() > deadline {
                return Err(MediaError::Timeout);
            }
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        }
    }
}

/// 契约面：视频提交响应 → id。
pub fn parse_video_task(v: &serde_json::Value) -> Result<MediaObjectRef, MediaError> {
    let id = v["id"]
        .as_str()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| MediaError::GenerationValidationFailed("提交失败：id 缺失或为空".into()))?;
    Ok(MediaObjectRef {
        hash: String::new(),
        media_type: "video/*".into(),
        provider_ref: id.to_string(),
        bytes: None,
    })
}

/// 契约面：轮询状态 → SUCCESS（url）/失败（Err）/处理中（None）。
pub fn parse_video_status(v: &serde_json::Value) -> Result<Option<MediaObjectRef>, MediaError> {
    match v["task_status"].as_str() {
        Some("SUCCESS") => {
            let url = v["video_result"][0]["url"].as_str().ok_or_else(|| {
                MediaError::GenerationValidationFailed("成功但缺少 video_result".into())
            })?;
            Ok(Some(MediaObjectRef {
                hash: format!("url:{}", crate::ids::sha256_hex(url.as_bytes())),
                media_type: "video/*".into(),
                provider_ref: url.to_string(),
                bytes: None,
            }))
        }
        Some("FAIL") => Err(MediaError::ContentRejected(
            v["fail_reason"].as_str().unwrap_or("unknown").into(),
        )),
        _ => Ok(None),
    }
}
