//! 外部媒体供应商适配器（vai aip.md §四.1，解 X2/X3）：
//! aip 派生外部进程 `<command> run --request R --result X`，走文件信封交换。
//! **零 import**——外部供应商是独立可执行文件；错误一律映射进 aip 的
//! `MediaError` → `E_*` 词表，不自造码。

use async_trait::async_trait;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::Duration;

use crate::config::MediaProviderConfig;
use crate::ids;
use crate::ports::media::{
    ImageAdapter, ImageRequest, MediaError, MediaObjectRef, Transcript, TranscriptRequest,
    VideoAdapter, VideoRequest, VoiceAdapter, VoiceRequest,
};

/// 同步生成类调用的单次超时；video.wait 的总超时由编排层传入。
const SYNC_TIMEOUT_SECS: u64 = 600;
/// 轮询单次调用的超时。
const POLL_TIMEOUT_SECS: u64 = 60;
/// 轮询间隔。
const POLL_INTERVAL_SECS: u64 = 2;

pub fn is_external(cfg: &MediaProviderConfig) -> bool {
    cfg.scope.as_deref() == Some("external")
}

// ---------- 信封交换 ----------

pub(crate) async fn invoke(
    cfg: &MediaProviderConfig,
    capability: &str,
    input: Value,
    timeout_secs: u64,
) -> Result<Value, MediaError> {
    let command = cfg.command.as_deref().ok_or_else(|| {
        MediaError::NotConfigured(format!(
            "外部供应商 {} 未配置 --command（登记见 vai aip.md §四.1）",
            cfg.id
        ))
    })?;

    let run_id = ids::new_id();
    let req_path = temp_file("aip-ext-req");
    let res_path = temp_file("aip-ext-res");
    let request = json!({
        "schema_version": 1,
        "run_id": run_id,
        "capability": capability,
        "input": input,
    });
    std::fs::write(&req_path, request.to_string())
        .map_err(|e| MediaError::Upstream(format!("请求文件写失败：{e}")))?;

    let output = tokio::time::timeout(
        Duration::from_secs(timeout_secs),
        tokio::process::Command::new(command)
            .args([
                "run",
                "--request",
                req_path.to_string_lossy().as_ref(),
                "--result",
                res_path.to_string_lossy().as_ref(),
            ])
            .output(),
    )
    .await;

    let result = match output {
        Err(_) => {
            cleanup(&[&req_path, &res_path]);
            return Err(MediaError::Timeout);
        }
        Ok(Err(e)) => {
            cleanup(&[&req_path, &res_path]);
            return Err(MediaError::Upstream(format!(
                "外部供应商进程起不来（{}）：{e}",
                command
            )));
        }
        Ok(Ok(o)) => o,
    };
    if !result.status.success() {
        let tail = String::from_utf8_lossy(&result.stderr);
        let tail = tail.lines().last().unwrap_or("").to_string();
        cleanup(&[&req_path, &res_path]);
        return Err(MediaError::Upstream(format!(
            "外部供应商退出码非 0：{tail}"
        )));
    }
    let text = std::fs::read_to_string(&res_path).map_err(|e| {
        cleanup(&[&req_path, &res_path]);
        MediaError::Upstream(format!("结果文件读不到：{e}"))
    })?;
    let v: Value = serde_json::from_str(&text).map_err(|e| {
        cleanup(&[&req_path, &res_path]);
        MediaError::Upstream(format!("结果不是合法 JSON：{e}"))
    })?;
    cleanup(&[&req_path, &res_path]);
    match v["ok"].as_bool() {
        Some(true) => Ok(v["data"].clone()),
        _ => {
            let err = &v["error"];
            Err(map_external_error(
                err["code"].as_str().unwrap_or("upstream"),
                err["message"].as_str().unwrap_or("外部供应商失败"),
            ))
        }
    }
}

fn temp_file(prefix: &str) -> PathBuf {
    std::env::temp_dir().join(format!("{prefix}-{}", ids::new_id()))
}

fn cleanup(paths: &[&PathBuf]) {
    for p in paths {
        let _ = std::fs::remove_file(p);
    }
}

fn map_external_error(code: &str, message: &str) -> MediaError {
    match code {
        "auth" => MediaError::UpstreamAuthFailed,
        "timeout" => MediaError::Timeout,
        "rate_limit" | "transient" => MediaError::Transient(message.to_string()),
        "quota" => MediaError::QuotaExceeded,
        "content_rejected" => MediaError::ContentRejected(message.to_string()),
        _ => MediaError::Upstream(format!("{code}: {message}")),
    }
}

/// data → MediaObjectRef：读 media_path 入内存，哈希 aip 侧算。
pub(crate) fn media_ref_from(
    data: &Value,
    fallback_ref: &str,
) -> Result<MediaObjectRef, MediaError> {
    let path = data["media_path"]
        .as_str()
        .ok_or_else(|| MediaError::GenerationValidationFailed("data 缺 media_path".into()))?;
    let bytes = std::fs::read(path).map_err(|e| {
        MediaError::GenerationValidationFailed(format!("media_path 读不到（{path}）：{e}"))
    })?;
    Ok(MediaObjectRef {
        hash: ids::sha256_hex(&bytes),
        media_type: data["media_type"]
            .as_str()
            .unwrap_or("application/octet-stream")
            .to_string(),
        provider_ref: data["provider_ref"]
            .as_str()
            .unwrap_or(fallback_ref)
            .to_string(),
        bytes: Some(bytes),
    })
}

// ---------- 三通道适配器 ----------

pub struct ExternalVoice(pub MediaProviderConfig);

#[async_trait]
impl VoiceAdapter for ExternalVoice {
    async fn synthesize(
        &self,
        req: &VoiceRequest,
    ) -> std::result::Result<MediaObjectRef, MediaError> {
        if !req.remote_allowed {
            return Err(MediaError::RemoteSendNotAllowed);
        }
        let input = json!({
            "text": req.text,
            "model": req.voice_model,
            "params": req.params,
        });
        let data = invoke(&self.0, "voice.generate", input, SYNC_TIMEOUT_SECS).await?;
        media_ref_from(&data, "external:voice")
    }

    async fn transcribe(
        &self,
        req: &TranscriptRequest,
    ) -> std::result::Result<Transcript, MediaError> {
        if !req.remote_allowed {
            return Err(MediaError::RemoteSendNotAllowed);
        }
        if req.audio_path.trim().is_empty() {
            return Err(MediaError::UnsupportedFormat("audio_path 为空".into()));
        }
        let input = json!({
            "audio_path": req.audio_path,
            "model": req.asr_model,
        });
        let data = invoke(&self.0, "voice.transcribe", input, SYNC_TIMEOUT_SECS).await?;
        let text = data["text"]
            .as_str()
            .ok_or_else(|| {
                MediaError::GenerationValidationFailed("voice.transcribe 的 data 缺 text".into())
            })?
            .to_string();
        Ok(Transcript {
            text,
            asr_model: req.asr_model.clone(),
            provider_ref: data["provider_ref"]
                .as_str()
                .unwrap_or("external:asr")
                .to_string(),
        })
    }
}

pub struct ExternalImage(pub MediaProviderConfig);

#[async_trait]
impl ImageAdapter for ExternalImage {
    async fn generate(
        &self,
        req: &ImageRequest,
    ) -> std::result::Result<MediaObjectRef, MediaError> {
        if !req.remote_allowed {
            return Err(MediaError::RemoteSendNotAllowed);
        }
        let input = json!({
            "prompt": req.prompt,
            "model": req.image_model,
            "params": req.params,
        });
        let data = invoke(&self.0, "image.generate", input, SYNC_TIMEOUT_SECS).await?;
        media_ref_from(&data, "external:image")
    }
}

pub struct ExternalVideo(pub MediaProviderConfig);

#[async_trait]
impl VideoAdapter for ExternalVideo {
    async fn generate(
        &self,
        req: &VideoRequest,
    ) -> std::result::Result<MediaObjectRef, MediaError> {
        if !req.remote_allowed {
            return Err(MediaError::RemoteSendNotAllowed);
        }
        let input = json!({
            "prompt": req.prompt,
            "model": req.video_model,
            "params": req.params,
        });
        let data = invoke(&self.0, "video.generate", input, SYNC_TIMEOUT_SECS).await?;
        if data["done"].as_bool() == Some(true) {
            return media_ref_from(&data, "external:video");
        }
        // 异步：返回任务引用（provider_ref 即 task_id）
        let task_id = data["task_id"]
            .as_str()
            .ok_or_else(|| {
                MediaError::GenerationValidationFailed(
                    "video.generate 的 data 缺 task_id（异步）与 media_path（同步）之一".into(),
                )
            })?
            .to_string();
        Ok(MediaObjectRef {
            hash: String::new(),
            media_type: String::new(),
            provider_ref: task_id,
            bytes: None,
        })
    }

    async fn wait(
        &self,
        provider_ref: &str,
        timeout_secs: u64,
    ) -> std::result::Result<MediaObjectRef, MediaError> {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(timeout_secs);
        loop {
            let input = json!({"task_id": provider_ref});
            let data = match invoke(&self.0, "video.poll", input, POLL_TIMEOUT_SECS).await {
                Ok(d) => d,
                Err(e) if matches!(e, MediaError::Transient(_)) => {
                    // 瞬时错误：轮询语义下不立刻放弃，受总超时约束
                    if tokio::time::Instant::now() >= deadline {
                        return Err(e);
                    }
                    tokio::time::sleep(Duration::from_secs(POLL_INTERVAL_SECS)).await;
                    continue;
                }
                Err(e) => return Err(e),
            };
            if data["done"].as_bool() == Some(true) {
                return media_ref_from(&data, provider_ref);
            }
            if tokio::time::Instant::now() >= deadline {
                return Err(MediaError::Timeout);
            }
            tokio::time::sleep(Duration::from_secs(POLL_INTERVAL_SECS)).await;
        }
    }
}
