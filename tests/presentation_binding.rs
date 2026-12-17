//! M5 切片 17：表现绑定——live 绑定 → 提交快照 → revert 回滚绑定。

use std::path::Path;

use vpeople::app::{self, presentation, timeline_ops};
use vpeople::core::timeline;

async fn setup(ws: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws, false).await.unwrap();
    let pool = app::open_workspace(ws).await.unwrap();
    app::person::create(&pool, &ws.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn bind_snapshot_and_revert_restores_binding() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 基线：绑定 voice → minimax，提交
    presentation::bind(
        &pool,
        &pid,
        "voice",
        &presentation::Binding {
            provider: "minimax".into(),
            model: Some("speech-2.5".into()),
        },
    )
    .await
    .unwrap();
    let c1 = timeline::commit(&pool, ws.path(), &pid, "main", "bind minimax", "user")
        .await
        .unwrap();

    // 改绑 glm，提交
    presentation::bind(
        &pool,
        &pid,
        "voice",
        &presentation::Binding {
            provider: "glm".into(),
            model: None,
        },
    )
    .await
    .unwrap();
    let _c2 = timeline::commit(&pool, ws.path(), &pid, "main", "switch glm", "user")
        .await
        .unwrap();
    let b = presentation::media_provider(&pool, &pid, "voice")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(b, "glm");

    // revert 到 c1 → 绑定回滚为 minimax（绑定随时间线版本化）
    timeline_ops::revert(&pool, ws.path(), &pid, "main", &c1)
        .await
        .unwrap();
    let b = presentation::media_provider(&pool, &pid, "voice")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(b, "minimax", "revert 必须恢复历史绑定");

    // 解析顺序：media 生成在无 --provider 时用绑定（此处只验证 resolve）
    let resolved = presentation::media_provider(&pool, &pid, "image")
        .await
        .unwrap();
    assert!(
        resolved.is_none(),
        "未绑定通道返回 None（CLI 显式传入才可用）"
    );
    pool.close().await;
}

#[tokio::test]
async fn dialogue_binding_resolves_chat_profile() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    presentation::bind(
        &pool,
        &pid,
        "dialogue",
        &presentation::Binding {
            provider: "remote".into(),
            model: Some("gpt-x".into()),
        },
    )
    .await
    .unwrap();
    let profile = presentation::chat_profile(&pool, &pid)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(profile, "remote");
    pool.close().await;
}
