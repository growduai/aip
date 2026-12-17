//! M5 切片 15：媒体适配器契约测试（F-10 fixture 形态；不访问真实供应商）。

use vpeople::adapters::media;
use vpeople::config::MediaProviderConfig;

fn cfg(provider: &str) -> MediaProviderConfig {
    MediaProviderConfig {
        id: "t".into(),
        provider: provider.into(),
        endpoint: "https://x".into(),
        api_key: Some("k".into()),
        models: serde_json::json!({"tts": "tts-m", "image": "img-m", "video": "vid-m"}),
    }
}

#[test]
fn registry_binds_channel_adapters_per_provider() {
    for provider in ["minimax", "glm"] {
        let c = cfg(provider);
        assert!(media::voice(&c).is_ok(), "{provider} voice");
        assert!(media::image(&c).is_ok(), "{provider} image");
        assert!(media::video(&c).is_ok(), "{provider} video");
        assert_eq!(media::model_for(&c, "tts").as_deref(), Some("tts-m"));
    }
    let err = match media::voice(&cfg("unknown")) {
        Err(e) => e,
        Ok(_) => panic!("unknown provider must fail"),
    };
    assert_eq!(err.code(), "E_USAGE");
}

#[test]
fn minimax_contract_parse() {
    use vpeople::adapters::media::minimax;
    // TTS：hex 音频 → 内联字节 + 哈希
    let tts = minimax::parse_tts(&serde_json::json!({
        "data": {"audio": "aabb", "extra_info": {"audio_sha256": "vendor-hash"}}
    }))
    .unwrap();
    assert_eq!(tts.bytes, Some(vec![0xaa, 0xbb]));
    assert_eq!(tts.media_type, "audio/mpeg");

    // 图片：首个 URL
    let img = minimax::parse_image_url(&serde_json::json!({
        "data": {"image_urls": [{"url": "https://cdn/x.png"}]}
    }))
    .unwrap();
    assert_eq!(img.provider_ref, "https://cdn/x.png");
    assert!(img.bytes.is_none(), "URL 型由编排层下载");

    // 视频：提交返回 task_id；轮询状态机
    let task = minimax::parse_video_task(&serde_json::json!({"task_id": "t-1"})).unwrap();
    assert_eq!(task.provider_ref, "t-1");
    assert!(
        minimax::parse_video_status(&serde_json::json!({"status": "Queueing"}))
            .unwrap()
            .is_none()
    );
    let done = minimax::parse_video_status(&serde_json::json!({
        "status": "FileReady", "file": {"download_url": "https://cdn/v.mp4"}
    }))
    .unwrap()
    .unwrap();
    assert_eq!(done.provider_ref, "url:https://cdn/v.mp4");
    // 真实响应形态（联调实测）：Success + 顶层 file_id → file: 前缀待检索
    let by_id = minimax::parse_video_status(&serde_json::json!({
        "status": "Success", "file_id": "474978705052215"
    }))
    .unwrap()
    .unwrap();
    assert_eq!(by_id.provider_ref, "file:474978705052215");
    let err = minimax::parse_video_status(
        &serde_json::json!({"status": "Fail", "fail_reason": "policy"}),
    )
    .unwrap_err();
    assert_eq!(
        vpeople::ports::media::error_code(&err),
        "E_CONTENT_REJECTED"
    );
}

#[test]
fn glm_contract_parse() {
    use vpeople::adapters::media::glm;
    // TTS：音频字节流
    let a = glm::parse_audio_bytes(b"RIFF....");
    assert_eq!(a.bytes, Some(b"RIFF....".to_vec()));
    assert_eq!(a.media_type, "audio/wav");

    let img =
        glm::parse_image_url(&serde_json::json!({"data": [{"url": "https://cdn/y.png"}]})).unwrap();
    assert_eq!(img.provider_ref, "https://cdn/y.png");

    let task = glm::parse_video_task(&serde_json::json!({"id": "vid-9"})).unwrap();
    assert_eq!(task.provider_ref, "vid-9");
    assert!(
        glm::parse_video_status(&serde_json::json!({"task_status": "PROCESSING"}))
            .unwrap()
            .is_none()
    );
    let done = glm::parse_video_status(&serde_json::json!({
        "task_status": "SUCCESS", "video_result": [{"url": "https://cdn/z.mp4"}]
    }))
    .unwrap()
    .unwrap();
    assert_eq!(done.provider_ref, "https://cdn/z.mp4");
    let err =
        glm::parse_video_status(&serde_json::json!({"task_status": "FAIL", "fail_reason": "x"}))
            .unwrap_err();
    assert_eq!(
        vpeople::ports::media::error_code(&err),
        "E_CONTENT_REJECTED"
    );
}

#[tokio::test]
async fn remote_send_not_allowed_is_enforced_in_adapters() {
    use vpeople::ports::media::{VoiceAdapter, VoiceRequest};
    let adapter = media::voice(&cfg("minimax")).unwrap();
    let err = match adapter
        .synthesize(&VoiceRequest {
            text: "x".into(),
            voice_model: "m".into(),
            params: serde_json::json!({}),
            remote_allowed: false,
        })
        .await
    {
        Err(e) => e,
        Ok(_) => panic!("remote_not_allowed must fail"),
    };
    assert_eq!(
        vpeople::ports::media::error_code(&err),
        "E_REMOTE_SEND_NOT_ALLOWED",
        "§11.4：远程许可拒绝时不得发请求"
    );
}

#[tokio::test]
async fn store_generation_creates_artifact_and_object() {
    let ws = tempfile::tempdir().unwrap();
    vpeople::app::workspace::init(ws.path(), false)
        .await
        .unwrap();
    let pool = vpeople::app::open_workspace(ws.path()).await.unwrap();
    app_person(&pool, ws.path()).await;
    let pid = vpeople::app::person::list(&pool)
        .await
        .unwrap()
        .remove(0)
        .person_id;

    // 直接走存储层（供应商 HTTP 由契约测试覆盖）
    let o = vpeople::app::media::store_generation(
        &pool,
        ws.path(),
        &pid,
        "voice",
        "piper",
        b"fake wav bytes".to_vec(),
        "audio/wav",
        "ref-1",
        serde_json::json!({}),
    )
    .await
    .unwrap();
    assert_eq!(o.channel, "voice");
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT artifact_id FROM artifacts WHERE person_id=?")
            .bind(&pid)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(rows.len(), 1);
    // 对象可读回且哈希一致
    let bytes = vpeople::adapters::objects::read_object(ws.path(), &o.content_hash)
        .await
        .unwrap();
    assert_eq!(bytes, b"fake wav bytes");
    pool.close().await;
}

async fn app_person(pool: &sqlx::SqlitePool, ws: &std::path::Path) {
    vpeople::app::person::create(pool, &ws.join("people"), "A", "")
        .await
        .unwrap();
}
