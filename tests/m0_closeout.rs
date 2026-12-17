//! M0 收尾：写锁（D9）、审计事件（§12.3）、会话管理命令用例。

use std::path::Path;

use vpeople::app::{self, chat, conversation};
use vpeople::core::workspace;
use vpeople::error::VpeopleError;
use vpeople::services::audit;

async fn setup(dir: &Path) -> sqlx::SqlitePool {
    app::workspace::init(dir, false).await.unwrap();
    let pool = app::open_workspace(dir).await.unwrap();
    app::person::create(&pool, &dir.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn writer_lock_is_exclusive_and_released_on_drop() {
    let dir = tempfile::tempdir().unwrap();
    app::workspace::init(dir.path(), false).await.unwrap();
    let g1 = workspace::acquire_writer_lock(dir.path()).unwrap();
    let err = match workspace::acquire_writer_lock(dir.path()) {
        Err(e) => e,
        Ok(_) => panic!("second writer must be rejected"),
    };
    assert_eq!(err.code(), "E_BUSY");
    assert_eq!(err.exit_code(), 6);
    drop(g1);
    // flock 随进程内文件关闭释放，可再次获取
    let g2 = workspace::acquire_writer_lock(dir.path());
    assert!(g2.is_ok(), "lock must be reacquirable after drop");
    assert!(workspace::acquire_writer_lock(dir.path()).is_err());
}

#[tokio::test]
async fn audit_records_person_and_turn_events() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    // workspace.initialized + person.created
    assert!(audit::count(&pool).await.unwrap() >= 2);

    let person = app::person::list(&pool).await.unwrap().remove(0);
    let adapter: std::sync::Arc<dyn vpeople::ports::chat_model::ChatModel> =
        std::sync::Arc::new(vpeople::adapters::model::mock::MockAdapter::new());
    let conv = vpeople::services::conversation::create(
        &pool,
        &person.person_id,
        "mock",
        &chat::m0_policy_hash(),
    )
    .await
    .unwrap();
    let mut sink = |_| {};
    chat::chat_turn(dir.path(), &pool, &adapter, "mock", &conv, "hi", &mut sink)
        .await
        .unwrap();
    chat::chat_turn(
        dir.path(),
        &pool,
        &adapter,
        "mock",
        &conv,
        "again",
        &mut sink,
    )
    .await
    .unwrap();

    let types: Vec<(String,)> =
        sqlx::query_as("SELECT event_type FROM audit_events ORDER BY event_id")
            .fetch_all(&pool)
            .await
            .unwrap();
    let joined: Vec<&str> = types.iter().map(|t| t.0.as_str()).collect();
    assert!(joined.contains(&"workspace.initialized"));
    assert!(joined.contains(&"person.created"));
    assert_eq!(
        joined
            .iter()
            .filter(|t| **t == "chat.turn_completed")
            .count(),
        2
    );
    pool.close().await;
}

#[tokio::test]
async fn conversation_list_show_delete_flow() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let conv = vpeople::services::conversation::create(
        &pool,
        &person.person_id,
        "mock",
        &chat::m0_policy_hash(),
    )
    .await
    .unwrap();
    vpeople::services::conversation::append_message(
        &pool,
        &conv.conversation_id,
        "user",
        Some("问题"),
        None,
        None,
    )
    .await
    .unwrap();
    vpeople::services::conversation::append_message(
        &pool,
        &conv.conversation_id,
        "assistant",
        Some("回答"),
        None,
        None,
    )
    .await
    .unwrap();

    let listed = conversation::list(&pool, Some(&person.person_id))
        .await
        .unwrap();
    assert_eq!(listed.len(), 1);

    let msgs = conversation::messages(&pool, &conv.conversation_id)
        .await
        .unwrap();
    assert_eq!(msgs.len(), 2);
    assert_eq!(msgs[0].content_text.as_deref(), Some("问题"));

    conversation::soft_delete(&pool, &conv.conversation_id)
        .await
        .unwrap();
    let after = conversation::list(&pool, None).await.unwrap();
    assert!(after.is_empty(), "软删后不出现在活跃列表");
    // 历史消息仍在（不物理删除）
    let msgs = conversation::messages(&pool, &conv.conversation_id)
        .await
        .unwrap();
    assert_eq!(msgs.len(), 2);

    let err = conversation::soft_delete(&pool, "nope").await.unwrap_err();
    assert_eq!(err.code(), "E_CONVERSATION_MISSING");
    pool.close().await;
}

#[tokio::test]
async fn init_records_audit_even_for_adopt() {
    let dir = tempfile::tempdir().unwrap();
    app::workspace::init(dir.path(), false).await.unwrap();
    app::workspace::init(dir.path(), true).await.unwrap();
    let pool = app::open_workspace(dir.path()).await.unwrap();
    let types: Vec<(String,)> =
        sqlx::query_as("SELECT event_type FROM audit_events ORDER BY event_id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(types[0].0, "workspace.initialized");
    assert_eq!(types[1].0, "workspace.adopted");
    pool.close().await;
}

#[allow(unused)]
fn _e(_: &VpeopleError) {}
