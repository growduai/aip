#![cfg(unix)]
// 可执行位语义仅 Unix 具备，Windows 上不适用。
//! Piper 本地 TTS 的子进程协议测试（决策 D7 修订；离线可验）：
//! 用假 piper 脚本验证协议——`<bin> --model <onnx> --output_file <out>` + stdin 文本。
//! 真机联调（真实 piper 二进制与 .onnx 模型）仍属运维事项；协议本身在此钉死。

use aip::adapters::media;
use aip::config::MediaProviderConfig;
use aip::ports::media::{MediaError, VoiceRequest};
use serde_json::json;

fn piper_cfg(fake_bin: &std::path::Path, model: &std::path::Path) -> MediaProviderConfig {
    MediaProviderConfig {
        id: "piper-local".into(),
        provider: "piper".into(),
        // endpoint 非空 = 二进制完整路径（piper.rs 的 binary() 约定）
        endpoint: fake_bin.display().to_string(),
        api_key: None,
        models: json!({ "tts": model.display().to_string() }),
        scope: None,
        command: None,
    }
}

fn fake_piper(dir: &std::path::Path) -> (PathBuf, PathBuf) {
    let bin = dir.join("fake-piper.sh");
    std::fs::write(
        &bin,
        r#"#!/bin/sh
# 约定：$1=--model $2=<onnx> $3=--output_file $4=<out>；文本从 stdin 读入
cat > "$4"
"#,
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    let model = dir.join("voice.onnx");
    std::fs::write(&model, b"onnx-placeholder").unwrap();
    (bin, model)
}

use std::path::PathBuf;

#[tokio::test]
async fn piper_synthesize_follows_subprocess_protocol() {
    let dir = tempfile::tempdir().unwrap();
    let (bin, model) = fake_piper(dir.path());
    let adapter = media::voice(&piper_cfg(&bin, &model)).unwrap();

    let out = adapter
        .synthesize(&VoiceRequest {
            text: "你好，我是 Alice".into(),
            voice_model: model.display().to_string(),
            params: json!({}),
            // Piper 是本地进程：无远程发送问题
            remote_allowed: false,
        })
        .await
        .unwrap();

    // 产物字节 = stdin 透传的文本（假 piper 的 cat 行为）
    assert_eq!(out.bytes.as_deref(), Some("你好，我是 Alice".as_bytes()));
    assert_eq!(out.media_type, "audio/wav");
    assert!(
        out.hash.starts_with("sha256:"),
        "piper 哈希带 sha256: 前缀（既有口径）"
    );
    assert_eq!(
        out.hash,
        format!(
            "sha256:{}",
            aip::ids::sha256_hex(out.bytes.as_ref().unwrap())
        )
    );
}

#[tokio::test]
async fn piper_without_tts_model_is_honest() {
    let dir = tempfile::tempdir().unwrap();
    let (bin, _model) = fake_piper(dir.path());
    let mut cfg = piper_cfg(&bin, &dir.path().join("unused.onnx"));
    cfg.models = json!({});
    let adapter = media::voice(&cfg).unwrap();
    let err = adapter
        .synthesize(&VoiceRequest {
            text: "x".into(),
            voice_model: String::new(),
            params: json!({}),
            remote_allowed: false,
        })
        .await
        .unwrap_err();
    assert!(matches!(err, MediaError::NotConfigured(_)));
}

#[tokio::test]
async fn piper_missing_binary_reports_channel_not_ready() {
    let dir = tempfile::tempdir().unwrap();
    let model = dir.path().join("voice.onnx");
    std::fs::write(&model, b"x").unwrap();
    // endpoint 指向不存在的二进制 → E_CHANNEL_NOT_READY（不伪造成功）
    let adapter = media::voice(&piper_cfg(&dir.path().join("no-such-piper"), &model)).unwrap();
    let err = adapter
        .synthesize(&VoiceRequest {
            text: "x".into(),
            voice_model: model.display().to_string(),
            params: json!({}),
            remote_allowed: false,
        })
        .await
        .unwrap_err();
    assert!(matches!(err, MediaError::NotConfigured(_)));
}
