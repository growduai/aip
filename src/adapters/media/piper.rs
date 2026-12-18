//! Piper 本地 TTS 适配器（离线兜底，决策 D7 修订的可插拔实现之一）。
//! 经外部进程调用（§7.4 协议族）：
//!   echo "<text>" | piper --model <voice.onnx> --output_file <out.wav>
//! 二进制或模型缺失时如实报 E_CHANNEL_NOT_READY（不伪造成功）。

use async_trait::async_trait;
use std::process::Stdio;

use crate::config::MediaProviderConfig;
use crate::ports::media::{
    ImageAdapter, MediaError, MediaObjectRef, Transcript, TranscriptRequest, VideoAdapter,
    VoiceAdapter, VoiceRequest,
};

pub struct PiperAdapter {
    cfg: MediaProviderConfig,
}

impl PiperAdapter {
    pub fn new(cfg: MediaProviderConfig) -> Self {
        Self { cfg }
    }

    fn binary(&self) -> &str {
        if self.cfg.endpoint.is_empty() {
            "piper"
        } else {
            &self.cfg.endpoint
        }
    }

    fn voice_model(&self) -> Option<String> {
        crate::adapters::media::model_for(&self.cfg, "tts")
    }
}

fn run_piper(binary: &str, model: &str, text: &str) -> Result<Vec<u8>, MediaError> {
    use std::io::Write as _;
    let tmp_guard = tempfile::tempdir().map_err(|e| MediaError::Transient(e.to_string()))?;
    let out = tmp_guard.path().join("out.wav");
    let mut child = std::process::Command::new(binary)
        .arg("--model")
        .arg(model)
        .arg("--output_file")
        .arg(&out)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            MediaError::NotConfigured(format!(
                "piper 二进制不可用（{e}）；安装 piper 或用 --endpoint 指定完整路径"
            ))
        })?;
    child
        .stdin
        .take()
        .expect("stdin piped")
        .write_all(text.as_bytes())
        .map_err(|e| MediaError::Transient(format!("写入 stdin 失败：{e}")))?;
    let status = child
        .wait()
        .map_err(|e| MediaError::Transient(e.to_string()))?;
    if !status.success() {
        return Err(MediaError::GenerationValidationFailed(format!(
            "piper 退出码非零：{status}"
        )));
    }
    let bytes =
        std::fs::read(&out).map_err(|e| MediaError::Transient(format!("读取产物失败：{e}")))?;
    drop(tmp_guard);
    Ok(bytes)
}

#[async_trait]
impl VoiceAdapter for PiperAdapter {
    async fn synthesize(&self, req: &VoiceRequest) -> Result<MediaObjectRef, MediaError> {
        let Some(model) = self.voice_model() else {
            return Err(MediaError::NotConfigured(
                "models.tts 未配置 piper 语音模型（.onnx 路径）".into(),
            ));
        };
        // Piper 是本地进程：无远程发送问题；remote_allowed 仅记录语义
        let text = req.text.clone();
        let (binary, model) = (self.binary().to_string(), model);
        let bytes = tokio::task::spawn_blocking(move || run_piper(&binary, &model, &text))
            .await
            .map_err(|e| MediaError::Transient(e.to_string()))??;
        let hash = format!("sha256:{}", crate::ids::sha256_hex(&bytes));
        Ok(MediaObjectRef {
            hash,
            media_type: "audio/wav".into(),
            provider_ref: format!("piper:{}@{}", req.voice_model, req.text.len()),
            bytes: Some(bytes),
        })
    }

    async fn transcribe(&self, _req: &TranscriptRequest) -> Result<Transcript, MediaError> {
        Err(MediaError::NotConfigured(
            "Piper 只提供 TTS，不含 ASR".into(),
        ))
    }
}

// Piper 只提供 TTS；image/video 显式不可用（§11.4 不伪造）
pub struct PiperUnsupported;

#[async_trait]
impl ImageAdapter for PiperUnsupported {
    async fn generate(
        &self,
        _req: &crate::ports::media::ImageRequest,
    ) -> Result<MediaObjectRef, MediaError> {
        Err(MediaError::NotConfigured("Piper 不提供图片生成".into()))
    }
}

#[async_trait]
impl VideoAdapter for PiperUnsupported {
    async fn generate(
        &self,
        _req: &crate::ports::media::VideoRequest,
    ) -> Result<MediaObjectRef, MediaError> {
        Err(MediaError::NotConfigured("Piper 不提供视频生成".into()))
    }
    async fn wait(
        &self,
        _provider_ref: &str,
        _timeout_secs: u64,
    ) -> Result<MediaObjectRef, MediaError> {
        Err(MediaError::NotConfigured("Piper 不提供视频生成".into()))
    }
}
