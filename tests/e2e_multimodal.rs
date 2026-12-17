//! E2E-07（离线骨架）：多模态身份一致性——四通道绑定与解析、ArtifactSet
//! 四成员哈希互引可解析、输出绑定 run/revision/生成器、换音色后旧引用与旧
//! revision 快照不变、重生成产生新对象不覆盖历史（testing.md §5；
//! detailed-design §17.3：四成员哈希互相引用、换音色后旧 Run 引用不变；
//! INV-09；kernel.md：重新生成为新对象）。

use std::path::Path;
use std::sync::Arc;

use serde_json::json;
use vpeople::adapters::objects;
use vpeople::app::{self, chat, media, presentation};
use vpeople::core::timeline;
use vpeople::ports::chat_model::{
    ChatModel, FinishReason, ModelCapabilities, ModelError, ModelRequest,
};
use vpeople::services::conversation;

/// 固定回复的脚本适配器（stub 通道）：对话成员由真实回合管线产生。
struct Scripted(String);

#[async_trait::async_trait]
impl ChatModel for Scripted {
    async fn complete(
        &self,
        _req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> std::result::Result<FinishReason, ModelError> {
        sink(self.0.clone());
        Ok(FinishReason::Stop)
    }
    fn capabilities(&self) -> ModelCapabilities {
        ModelCapabilities {
            chat: true,
            streaming: true,
            tool_calls: false,
            context_window: 8192,
            multimodal_input: false,
        }
    }
}

async fn setup(ws: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws, false).await.unwrap();
    let pool = app::open_workspace(ws).await.unwrap();
    app::person::create(&pool, &ws.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

fn bind_of(provider: &str, model: &str) -> presentation::Binding {
    presentation::Binding {
        provider: provider.into(),
        model: Some(model.into()),
    }
}

/// 引用成员哈希必须能从对象库读回成员原文（互引可解析，不只是字符串在场）。
async fn assert_ref_resolves(ws: &Path, refs: &serde_json::Value, key: &str, want: &[u8]) {
    let h = refs
        .get(key)
        .and_then(|v| v.as_str())
        .unwrap_or_else(|| panic!("base_refs 缺少成员引用 {key}"));
    let got = objects::read_object(ws, h).await.unwrap();
    assert_eq!(&got, want, "引用 {key} 解析出的对象与成员原文不一致");
}

#[tokio::test]
async fn e2e07_four_channel_set_hash_cross_refs() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 四通道表现绑定（§3.4）随提交进入树快照
    presentation::bind(&pool, &pid, "dialogue", &bind_of("remote", "glm-4.6"))
        .await
        .unwrap();
    presentation::bind(&pool, &pid, "voice", &bind_of("stub", "voice-v1"))
        .await
        .unwrap();
    presentation::bind(&pool, &pid, "image", &bind_of("stub", "img-v1"))
        .await
        .unwrap();
    presentation::bind(&pool, &pid, "video", &bind_of("stub", "vid-v1"))
        .await
        .unwrap();
    let c1 = timeline::commit(&pool, ws.path(), &pid, "main", "绑定四通道", "user")
        .await
        .unwrap();

    // 通道可用性：四通道全部解析成功（testing.md §5 通过条件 1）
    assert_eq!(
        presentation::chat_profile(&pool, &pid)
            .await
            .unwrap()
            .as_deref(),
        Some("remote")
    );
    for ch in ["voice", "image", "video"] {
        assert_eq!(
            presentation::media_provider(&pool, &pid, ch)
                .await
                .unwrap()
                .as_deref(),
            Some("stub"),
            "{ch} 通道应可用"
        );
    }

    // 对话通道：真实回合管线产生 Run（stub 模型）
    let adapter: Arc<dyn ChatModel> = Arc::new(Scripted(
        "# 会议纪要\n\n- 周五发布（来源：meeting.md@rev1）\n".to_string(),
    ));
    let conv = conversation::create(&pool, &pid, "scripted", &chat::m0_policy_hash())
        .await
        .unwrap();
    let mut sink = |_| {};
    let out = chat::chat_turn(
        ws.path(),
        &pool,
        &adapter,
        "scripted",
        &conv,
        "起草纪要",
        &mut sink,
    )
    .await
    .unwrap();
    let (run_status,): (String,) = sqlx::query_as("SELECT status FROM runs WHERE run_id=?")
        .bind(&out.run_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(run_status, "succeeded");

    // 输出绑定 Person revision：当前 head 即绑定提交
    let head = timeline::head(&pool, &pid, "main").await.unwrap().unwrap();
    assert_eq!(head, c1, "run 后 head 未移动（对话回合不产生提交）");

    // ArtifactSet 四成员（§11.2：转录/字幕/音频/视频）按合成顺序入库，
    // 后续成员引用先行成员哈希（§11.3：组合对象引用全部输入对象哈希）
    let set_id = format!("set-{}", out.run_id);
    let transcript_bytes = out.reply.clone().into_bytes();
    let subtitle_bytes = "WEBVTT\n\n00:00.000 --> 00:02.000\n周五发布\n"
        .as_bytes()
        .to_vec();
    let audio_bytes = b"RIFF-stub-audio".to_vec();
    let video_bytes = b"\x00\x00\x00 stub-mp4".to_vec();

    let tr = media::store_generation(
        &pool,
        ws.path(),
        &pid,
        "transcript",
        "remote",
        transcript_bytes.clone(),
        "text/markdown",
        &out.run_id,
        json!({"set_id": set_id, "run_id": out.run_id, "person_revision": c1}),
    )
    .await
    .unwrap();
    let sub = media::store_generation(
        &pool,
        ws.path(),
        &pid,
        "subtitle",
        "compose",
        subtitle_bytes.clone(),
        "text/vtt",
        "compose-1",
        json!({"set_id": set_id, "run_id": out.run_id, "transcript": tr.content_hash}),
    )
    .await
    .unwrap();
    let au = media::store_generation(
        &pool, ws.path(), &pid, "audio", "stub", audio_bytes.clone(), "audio/wav",
        "task-a1", json!({"set_id": set_id, "run_id": out.run_id, "transcript": tr.content_hash, "subtitle": sub.content_hash}),
    ).await.unwrap();
    let vid = media::store_generation(
        &pool, ws.path(), &pid, "video", "stub", video_bytes.clone(), "video/mp4",
        "task-v1", json!({"set_id": set_id, "run_id": out.run_id, "transcript": tr.content_hash, "subtitle": sub.content_hash, "audio": au.content_hash}),
    ).await.unwrap();

    // 关键断言 1：四成员互引可解析——组合根（video）引用的每个哈希都读回成员原文
    let vid_refs: (String,) = sqlx::query_as("SELECT base_refs FROM artifacts WHERE artifact_id=?")
        .bind(&vid.artifact_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let vid_refs: serde_json::Value = serde_json::from_str(&vid_refs.0).unwrap();
    assert_ref_resolves(ws.path(), &vid_refs, "transcript", &transcript_bytes).await;
    assert_ref_resolves(ws.path(), &vid_refs, "subtitle", &subtitle_bytes).await;
    assert_ref_resolves(ws.path(), &vid_refs, "audio", &audio_bytes).await;
    // 音频→转录互引同样可解析
    let au_refs: (String,) = sqlx::query_as("SELECT base_refs FROM artifacts WHERE artifact_id=?")
        .bind(&au.artifact_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let au_refs: serde_json::Value = serde_json::from_str(&au_refs.0).unwrap();
    assert_ref_resolves(ws.path(), &au_refs, "transcript", &transcript_bytes).await;

    // 关键断言 2：输出绑定 Run、revision、生成器（INV-09 溯源三要素）
    for a in [&tr, &sub, &au, &vid] {
        let (refs,): (String,) =
            sqlx::query_as("SELECT base_refs FROM artifacts WHERE artifact_id=?")
                .bind(&a.artifact_id)
                .fetch_one(&pool)
                .await
                .unwrap();
        let refs: serde_json::Value = serde_json::from_str(&refs).unwrap();
        assert_eq!(
            refs.get("set_id").and_then(|v| v.as_str()),
            Some(set_id.as_str()),
            "{} 应属于同一 ArtifactSet",
            a.channel
        );
        assert_eq!(
            refs.get("run_id").and_then(|v| v.as_str()),
            Some(out.run_id.as_str()),
            "{} 应绑定 Run",
            a.channel
        );
        assert!(
            !refs
                .get("provider")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .is_empty(),
            "{} 应记录生成器供应商",
            a.channel
        );
        assert!(
            !refs
                .get("provider_ref")
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .is_empty(),
            "{} 应记录生成器任务引用",
            a.channel
        );
    }
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&{
            let (r,): (String,) =
                sqlx::query_as("SELECT base_refs FROM artifacts WHERE artifact_id=?")
                    .bind(&tr.artifact_id)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            r
        })
        .unwrap()
        .get("person_revision")
        .and_then(|v| v.as_str()),
        Some(c1.as_str()),
        "转录成员绑定 Person revision"
    );
    assert_ne!(tr.content_hash, au.content_hash);
    assert_ne!(au.content_hash, vid.content_hash, "四成员为不同对象");

    // 生成审计：四次 media.generated 留痕
    let (n_gen,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM audit_events WHERE person_id=? AND event_type='media.generated'",
    )
    .bind(&pid)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(n_gen, 4);
    pool.close().await;
}

#[tokio::test]
async fn e2e07_voice_swap_keeps_old_references_and_history() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 音色 v1：绑定 + 提交 + 生成（引用该 revision）
    presentation::bind(&pool, &pid, "voice", &bind_of("p1", "voice-v1"))
        .await
        .unwrap();
    let c1 = timeline::commit(&pool, ws.path(), &pid, "main", "绑定音色 v1", "user")
        .await
        .unwrap();
    let v1 = media::store_generation(
        &pool,
        ws.path(),
        &pid,
        "voice",
        "p1",
        b"RIFF-voice-v1".to_vec(),
        "audio/wav",
        "task-1",
        json!({"voice_version": "v1", "person_revision": c1}),
    )
    .await
    .unwrap();
    let v1_refs_before: (String,) =
        sqlx::query_as("SELECT base_refs FROM artifacts WHERE artifact_id=?")
            .bind(&v1.artifact_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    let v1_object_before = objects::read_object(ws.path(), &v1.content_hash)
        .await
        .unwrap();

    // 换音色 v2：改绑 + 新提交 + 重新生成
    presentation::bind(&pool, &pid, "voice", &bind_of("p2", "voice-v2"))
        .await
        .unwrap();
    let c2 = timeline::commit(&pool, ws.path(), &pid, "main", "换绑音色 v2", "user")
        .await
        .unwrap();
    let v2 = media::store_generation(
        &pool,
        ws.path(),
        &pid,
        "voice",
        "p2",
        b"RIFF-voice-v2".to_vec(),
        "audio/wav",
        "task-2",
        json!({"voice_version": "v2", "person_revision": c2}),
    )
    .await
    .unwrap();

    // 重新生成 = 新对象（kernel：不覆盖历史）
    assert_ne!(v2.content_hash, v1.content_hash, "换音色后必须产生新对象");
    assert_eq!(
        objects::read_object(ws.path(), &v1.content_hash)
            .await
            .unwrap(),
        v1_object_before,
        "旧音色对象必须原样可读"
    );

    // 旧 Run/产物引用不变：v1 行原封未动，仍指向 voice_version v1 与 revision c1
    let v1_refs_after: (String,) =
        sqlx::query_as("SELECT base_refs FROM artifacts WHERE artifact_id=?")
            .bind(&v1.artifact_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        v1_refs_after.0, v1_refs_before.0,
        "旧产物 base_refs 不得被改写"
    );
    let v1_refs: serde_json::Value = serde_json::from_str(&v1_refs_after.0).unwrap();
    assert_eq!(
        v1_refs.get("voice_version").and_then(|v| v.as_str()),
        Some("v1")
    );
    assert_eq!(
        v1_refs.get("person_revision").and_then(|v| v.as_str()),
        Some(c1.as_str())
    );
    let (v1_hash_now,): (String,) =
        sqlx::query_as("SELECT content_hash FROM artifacts WHERE artifact_id=?")
            .bind(&v1.artifact_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(v1_hash_now, v1.content_hash);

    // 绑定历史可追溯：两个 revision 的树快照各保留当时的音色绑定（§3.4）
    for (commit, want) in [(&c1, "p1"), (&c2, "p2")] {
        let (tree,): (String,) = sqlx::query_as("SELECT tree_hash FROM commits WHERE commit_id=?")
            .bind(commit)
            .fetch_one(&pool)
            .await
            .unwrap();
        let entries = timeline::tree_entries(&pool, ws.path(), &tree)
            .await
            .unwrap();
        let voice = entries
            .iter()
            .find(|e| e.path == "presentation/voice")
            .unwrap_or_else(|| panic!("revision {commit} 树快照缺 presentation/voice"));
        assert_eq!(
            voice.meta.get("provider").and_then(|v| v.as_str()),
            Some(want),
            "revision {commit} 快照的音色绑定应可追溯"
        );
    }
    assert_eq!(
        presentation::media_provider(&pool, &pid, "voice")
            .await
            .unwrap()
            .as_deref(),
        Some("p2")
    );
    pool.close().await;
}
