#![cfg(unix)]
// 可执行位语义仅 Unix 具备，Windows 上不适用。
//! 外部媒体供应商适配器（vai aip.md §四.1 契约）：
//! 用一个 shell 脚本扮演外部 provider，验证进程 + 文件信封、
//! 错误映射、视频异步（generate → task_id → poll → media）。

use aip::adapters::{external, media};
use aip::config::MediaProviderConfig;
use aip::ports::media::{
    error_code, ImageRequest, MediaError, TranscriptRequest, VideoRequest, VoiceRequest,
};
use serde_json::json;
use std::path::PathBuf;

/// 写一个可执行的外部 provider 脚本：按 capability 分支返回罐头结果。
fn fake_provider(dir: &std::path::Path) -> PathBuf {
    let p = dir.join("fake-provider.sh");
    std::fs::write(
        &p,
        r#"#!/bin/sh
# $1=run $2=--request $3=R $4=--result $5=X
R="$3"; X="$5"
CAP=$(grep -o '"capability":"[^"]*"' "$R" | cut -d'"' -f4)
M="${X}.media"
if [ "$CAP" = "video.generate" ]; then
  printf '{"schema_version":1,"ok":true,"data":{"done":false,"task_id":"task-77"}}' > "$X"
elif [ "$CAP" = "voice.transcribe" ]; then
  printf '{"schema_version":1,"ok":true,"data":{"text":"这是转写文本","provider_ref":"asr-1"}}' > "$X"
elif [ "$CAP" = "video.poll" ]; then
  printf 'mp4-bytes-poll' > "$M"
  printf '{"schema_version":1,"ok":true,"data":{"done":true,"media_path":"%s","media_type":"video/mp4","provider_ref":"task-77"}}' "$M" > "$X"
elif [ "$CAP" = "voice.generate" ]; then
  printf 'wav-bytes-external' > "$M"
  printf '{"schema_version":1,"ok":true,"data":{"media_path":"%s","media_type":"audio/wav","provider_ref":"ref-1"}}' "$M" > "$X"
else
  printf '{"schema_version":1,"ok":false,"error":{"code":"auth","message":"key bad"}}' > "$X"
fi
"#,
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

fn ext_cfg(command: &std::path::Path) -> MediaProviderConfig {
    MediaProviderConfig {
        id: "aim-assets".into(),
        provider: "aim".into(),
        endpoint: String::new(),
        api_key: None,
        models: json!({}),
        scope: Some("external".into()),
        command: Some(command.display().to_string()),
    }
}

#[tokio::test]
async fn external_voice_returns_hashed_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = ext_cfg(&fake_provider(dir.path()));
    assert!(external::is_external(&cfg));
    let adapter = media::voice(&cfg).unwrap();
    let out = adapter
        .synthesize(&VoiceRequest {
            text: "你好".into(),
            voice_model: "v1".into(),
            params: json!({}),
            remote_allowed: true,
        })
        .await
        .unwrap();
    assert_eq!(
        out.hash,
        aip::ids::sha256_hex(b"wav-bytes-external"),
        "哈希由 aip 侧按内容计算"
    );
    assert_eq!(out.media_type, "audio/wav");
    assert_eq!(out.provider_ref, "ref-1");
    assert_eq!(out.bytes.as_deref(), Some(b"wav-bytes-external".as_slice()));
}

#[tokio::test]
async fn external_blocks_when_remote_not_allowed() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = media::voice(&ext_cfg(&fake_provider(dir.path()))).unwrap();
    let err = adapter
        .synthesize(&VoiceRequest {
            text: "x".into(),
            voice_model: "v".into(),
            params: json!({}),
            remote_allowed: false,
        })
        .await
        .unwrap_err();
    assert!(matches!(err, MediaError::RemoteSendNotAllowed));
}

#[tokio::test]
async fn external_errors_map_into_aip_vocabulary() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = media::image(&ext_cfg(&fake_provider(dir.path()))).unwrap();
    // 脚本对 image.generate 返回 ok:false code=auth → 映射 E_AUTH_FAILED
    let err = adapter
        .generate(&ImageRequest {
            prompt: "p".into(),
            image_model: "m".into(),
            params: json!({}),
            remote_allowed: true,
        })
        .await
        .unwrap_err();
    assert!(matches!(err, MediaError::UpstreamAuthFailed));
    assert_eq!(error_code(&err), "E_AUTH_FAILED");
}

#[tokio::test]
async fn external_video_async_flow_generate_then_poll() {
    let dir = tempfile::tempdir().unwrap();
    let adapter = media::video(&ext_cfg(&fake_provider(dir.path()))).unwrap();
    let submitted = adapter
        .generate(&VideoRequest {
            prompt: "挥手".into(),
            video_model: "v".into(),
            params: json!({}),
            remote_allowed: true,
        })
        .await
        .unwrap();
    // 提交阶段：只回任务引用
    assert_eq!(submitted.provider_ref, "task-77");
    assert!(submitted.bytes.is_none());

    let done = adapter.wait("task-77", 10).await.unwrap();
    assert_eq!(done.hash, aip::ids::sha256_hex(b"mp4-bytes-poll"));
    assert_eq!(done.provider_ref, "task-77");
}

#[tokio::test]
async fn external_without_command_is_not_configured() {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = ext_cfg(&fake_provider(dir.path()));
    cfg.command = None;
    let adapter = media::voice(&cfg).unwrap();
    let err = adapter
        .synthesize(&VoiceRequest {
            text: "x".into(),
            voice_model: "v".into(),
            params: json!({}),
            remote_allowed: true,
        })
        .await
        .unwrap_err();
    assert!(matches!(err, MediaError::NotConfigured(_)));
}

#[tokio::test]
async fn external_transcribe_returns_text() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = ext_cfg(&fake_provider(dir.path()));
    let adapter = media::voice(&cfg).unwrap();
    let audio = dir.path().join("question.wav");
    std::fs::write(&audio, b"wav-bytes").unwrap();
    let t = adapter
        .transcribe(&TranscriptRequest {
            audio_path: audio.display().to_string(),
            asr_model: "asr-m".into(),
            remote_allowed: true,
        })
        .await
        .unwrap();
    assert_eq!(t.text, "这是转写文本");
    assert_eq!(t.provider_ref, "asr-1");
    assert_eq!(t.asr_model, "asr-m");
}
