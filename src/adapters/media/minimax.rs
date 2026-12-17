//! MiniMax 媒体适配器（可插拔实现之一，决策 D7 修订）。
//! 端点契约（fixture 固化于契约测试；以供应商实际 API 文档为准校准）：
//! TTS   POST {base}/v1/t2a_v2            → {data:{audio: "<hex>"}}
//! IMAGE POST {base}/v1/image_generation  → {data:{image_urls:[{url}]}}
//! VIDEO POST {base}/v1/video_generation  → {task_id}
//! POLL  GET  {base}/v1/query/video_generation?task_id= → {status, file:{...url}}

use async_trait::async_trait;
use serde_json::json;
use std::error::Error as _;

use crate::config::MediaProviderConfig;
use crate::ports::media::{
    error_code, ImageAdapter, ImageRequest, MediaError, MediaObjectRef, VideoAdapter, VideoRequest,
    VoiceAdapter, VoiceRequest,
};

pub struct MiniMaxAdapter {
    cfg: MediaProviderConfig,
    client: reqwest::Client,
}

impl MiniMaxAdapter {
    pub fn new(cfg: MediaProviderConfig) -> Self {
        Self {
            cfg,
            client: reqwest::Client::new(),
        }
    }

    fn auth(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.cfg.api_key {
            Some(k) => req.header("Authorization", format!("Bearer {k}")),
            None => req,
        }
    }

    fn check_remote(allowed: bool) -> Result<(), MediaError> {
        if allowed {
            Ok(())
        } else {
            Err(MediaError::RemoteSendNotAllowed)
        }
    }

    async fn post(
        &self,
        path: &str,
        body: serde_json::Value,
    ) -> Result<serde_json::Value, MediaError> {
        let resp = self
            .auth(self.client.post(format!("{}{path}", self.cfg.endpoint)))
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

    async fn get(&self, path: &str) -> Result<serde_json::Value, MediaError> {
        let url = format!("{}{path}", self.cfg.endpoint);
        let resp = self.auth(self.client.get(&url)).send().await.map_err(|e| {
            MediaError::Transient(format!(
                "GET {url} → {e} / source: {}",
                e.source().map(|s| s.to_string()).unwrap_or_default()
            ))
        })?;
        let status = resp.status().as_u16();
        let v: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| MediaError::Upstream(e.to_string()))?;
        map_status(status, &v)
    }
}

fn map_status(status: u16, v: &serde_json::Value) -> Result<serde_json::Value, MediaError> {
    match status {
        200 => {
            // MiniMax 惯例：HTTP 200 + 业务错误在 base_resp（status 非零）
            let bs = v["base_resp"]["status_code"]
                .as_i64()
                .or_else(|| {
                    v["base_resp"]["status_code"]
                        .as_str()
                        .and_then(|c| c.parse::<i64>().ok())
                })
                .or_else(|| v["base_resp"]["status"].as_i64())
                .unwrap_or(0);
            if bs != 0 {
                let msg = v["base_resp"]["status_msg"]
                    .as_str()
                    .unwrap_or("unknown")
                    .to_string();
                return Err(match bs {
                    1004 | 2013 => MediaError::UpstreamAuthFailed,
                    1027 | 2068 => MediaError::QuotaExceeded,
                    1029 => MediaError::Transient(msg),
                    _ => MediaError::Upstream(format!("base_resp {bs}: {msg}")),
                });
            }
            Ok(v.clone())
        }
        401 | 403 => Err(MediaError::UpstreamAuthFailed),
        429 => Err(MediaError::QuotaExceeded),
        _ => {
            let msg = v["base_resp"]["status_msg"]
                .as_str()
                .or_else(|| v["message"].as_str())
                .unwrap_or("unknown")
                .to_string();
            Err(MediaError::Upstream(format!("HTTP {status}: {msg}")))
        }
    }
}

#[async_trait]
impl VoiceAdapter for MiniMaxAdapter {
    async fn synthesize(&self, req: &VoiceRequest) -> Result<MediaObjectRef, MediaError> {
        Self::check_remote(req.remote_allowed)?;
        let voice_setting = req
            .params
            .get("voice_setting")
            .cloned()
            .filter(|v| v.get("voice_id").is_some())
            .unwrap_or_else(
                || json!({"voice_id": "male-qn-qingse", "speed": 1.0, "vol": 1.0, "pitch": 0}),
            );
        let audio_setting = req.params.get("audio_setting").cloned().unwrap_or_else(
            || json!({"sample_rate": 32000, "bitrate": 128000, "format": "mp3", "channel": 1}),
        );
        let body = json!({
            "model": req.voice_model,
            "text": req.text,
            "stream": false,
            "voice_setting": voice_setting,
            "audio_setting": audio_setting,
        });
        let v = self.post("/v1/t2a_v2", body).await?;
        parse_tts(&v)
    }
}

/// 契约面（F-10）：TTS 响应 → 音频（hex 编码）引用。
pub fn parse_tts(v: &serde_json::Value) -> Result<MediaObjectRef, MediaError> {
    let audio_hex = v["data"]["audio"]
        .as_str()
        .ok_or_else(|| MediaError::GenerationValidationFailed("响应缺少 data.audio".into()))?;
    let bytes = decode_hex(audio_hex)?;
    let hash = sha(&bytes);
    let bytes = decode_hex(audio_hex)?;
    Ok(MediaObjectRef {
        hash,
        media_type: "audio/mpeg".into(),
        provider_ref: v["data"]["extra_info"]["audio_sha256"]
            .as_str()
            .unwrap_or("")
            .to_string(),
        bytes: Some(bytes),
    })
}

fn decode_hex(s: &str) -> Result<Vec<u8>, MediaError> {
    (0..s.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&s[i..i + 2], 16)
                .map_err(|e| MediaError::GenerationValidationFailed(format!("audio 非法 hex：{e}")))
        })
        .collect()
}

pub struct MiniMaxImage {
    cfg: MediaProviderConfig,
    client: reqwest::Client,
}

impl MiniMaxImage {
    pub fn new(cfg: MediaProviderConfig) -> Self {
        Self {
            cfg,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl ImageAdapter for MiniMaxImage {
    async fn generate(&self, req: &ImageRequest) -> Result<MediaObjectRef, MediaError> {
        MiniMaxAdapter::check_remote(req.remote_allowed)?;
        let resp = self
            .client
            .post(format!("{}/v1/image_generation", self.cfg.endpoint))
            .header(
                "Authorization",
                self.cfg
                    .api_key
                    .as_deref()
                    .map(|k| format!("Bearer {k}"))
                    .unwrap_or_default(),
            )
            .json(&json!({"model": req.image_model, "prompt": req.prompt}))
            .send()
            .await
            .map_err(|e| MediaError::Transient(e.to_string()))?;
        let status = resp.status().as_u16();
        let v: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| MediaError::Upstream(e.to_string()))?;
        let v = map_status(status, &v)?;
        parse_image_url(&v)
    }
}

/// 契约面：图片响应 → 取首个 URL（内容由编排层下载入对象库）。
pub fn parse_image_url(v: &serde_json::Value) -> Result<MediaObjectRef, MediaError> {
    let first = &v["data"]["image_urls"][0];
    let url = first
        .as_str()
        .or_else(|| first["url"].as_str())
        .ok_or_else(|| MediaError::GenerationValidationFailed("响应缺少 image_urls".into()))?;
    Ok(MediaObjectRef {
        hash: url_hash(url),
        media_type: "image/*".into(),
        provider_ref: url.to_string(),
        bytes: None,
    })
}

pub struct MiniMaxVideo {
    cfg: MediaProviderConfig,
    client: reqwest::Client,
}

impl MiniMaxVideo {
    pub fn new(cfg: MediaProviderConfig) -> Self {
        Self {
            cfg,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl VideoAdapter for MiniMaxVideo {
    async fn generate(&self, req: &VideoRequest) -> Result<MediaObjectRef, MediaError> {
        MiniMaxAdapter::check_remote(req.remote_allowed)?;
        let resp = self
            .client
            .post(format!("{}/v1/video_generation", self.cfg.endpoint))
            .header(
                "Authorization",
                self.cfg
                    .api_key
                    .as_deref()
                    .map(|k| format!("Bearer {k}"))
                    .unwrap_or_default(),
            )
            .json(&json!({"model": req.video_model, "prompt": req.prompt}))
            .send()
            .await
            .map_err(|e| {
                MediaError::Transient(format!(
                    "{e} / source: {}",
                    e.source().map(|s| s.to_string()).unwrap_or_default()
                ))
            })?;
        let status = resp.status().as_u16();
        let v: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| MediaError::Upstream(e.to_string()))?;
        let v = map_status(status, &v)?;
        parse_video_task(&v)
    }

    async fn wait(
        &self,
        provider_ref: &str,
        timeout_secs: u64,
    ) -> Result<MediaObjectRef, MediaError> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(timeout_secs);
        loop {
            let url = format!("/v1/query/video_generation?task_id={provider_ref}");
            let v = MiniMaxAdapter {
                cfg: self.cfg.clone(),
                client: self.client.clone(),
            }
            .get(&url)
            .await
            .map_err(|e| {
                MediaError::Transient(format!(
                    "{e} / source: {:?}",
                    e.source().map(|s| s.to_string())
                ))
            })?;
            if let Some(done) = parse_video_status(&v)? {
                return Ok(done);
            }
            if std::time::Instant::now() > deadline {
                return Err(MediaError::Timeout);
            }
            tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        }
    }

    async fn resolve_url(&self, provider_ref: &str) -> Result<String, MediaError> {
        if let Some(file_id) = provider_ref.strip_prefix("file:") {
            let v = MiniMaxAdapter {
                cfg: self.cfg.clone(),
                client: self.client.clone(),
            }
            .get(&format!("/v1/files/retrieve?file_id={file_id}"))
            .await?;
            let url = v["file"]["download_url"].as_str().ok_or_else(|| {
                MediaError::GenerationValidationFailed("files/retrieve 缺少 download_url".into())
            })?;
            Ok(url.to_string())
        } else {
            Ok(provider_ref.trim_start_matches("url:").to_string())
        }
    }
}

/// 契约面：视频提交响应 → task_id。
pub fn parse_video_task(v: &serde_json::Value) -> Result<MediaObjectRef, MediaError> {
    let task_id = v["task_id"]
        .as_str()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| {
            MediaError::GenerationValidationFailed("提交失败：task_id 缺失或为空".into())
        })?;
    Ok(MediaObjectRef {
        hash: String::new(),
        media_type: "video/*".into(),
        provider_ref: task_id.to_string(),
        bytes: None,
    })
}

/// 契约面：轮询状态 → 完成（下载引用）/未完成（None）/失败（Err）。
/// 真实响应（联调实测）：Success + 顶层 file_id（无 file.download_url）——
/// 下载 URL 需经 /v1/files/retrieve 二次获取（file: 前缀标记）。
pub fn parse_video_status(v: &serde_json::Value) -> Result<Option<MediaObjectRef>, MediaError> {
    match v["status"].as_str() {
        Some("FileReady") | Some("Success") => {
            if let Some(url) = v["file"]["download_url"].as_str() {
                return Ok(Some(MediaObjectRef {
                    hash: url_hash(url),
                    media_type: "video/*".into(),
                    provider_ref: format!("url:{url}"),
                    bytes: None,
                }));
            }
            let file_id = v["file_id"]
                .as_str()
                .filter(|t| !t.is_empty())
                .ok_or_else(|| {
                    MediaError::GenerationValidationFailed("完成但缺少 file_id".into())
                })?;
            Ok(Some(MediaObjectRef {
                hash: String::new(),
                media_type: "video/*".into(),
                provider_ref: format!("file:{file_id}"),
                bytes: None,
            }))
        }
        Some("Fail") => Err(MediaError::ContentRejected(
            v["fail_reason"].as_str().unwrap_or("unknown").into(),
        )),
        _ => Ok(None),
    }
}

fn sha(bytes: &[u8]) -> String {
    format!("sha256:{}", crate::ids::sha256_hex(bytes))
}

fn url_hash(url: &str) -> String {
    format!("url:{}", crate::ids::sha256_hex(url.as_bytes()))
}

#[allow(unused)]
fn _ec(e: &MediaError) -> &'static str {
    error_code(e)
}
