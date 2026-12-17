//! M2 切片 9：审批协议（§12.2）与 L3 覆盖路径（§8.4）——E2E-03 完整版。

use std::path::Path;

use vpeople::app::{self, approval, document};
use vpeople::error::VpeopleError;
use vpeople::services::patch::{PatchOp, PatchSet};

async fn setup(ws: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws, false).await.unwrap();
    let pool = app::open_workspace(ws).await.unwrap();
    app::person::create(&pool, &ws.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

async fn imported(ws: &Path, pool: &sqlx::SqlitePool) -> (String, std::path::PathBuf, String) {
    let corpus = ws.join("corpus");
    std::fs::create_dir_all(&corpus).unwrap();
    let src = corpus.join("doc.md");
    std::fs::write(
        &src,
        "# 原件\n\n第一段，不要动。\n\n要覆盖的段落。\n\n尾段。\n",
    )
    .unwrap();
    document::grant_add(
        pool,
        &corpus,
        &["read".into(), "overwrite".into()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    let pid = app::person::list(pool).await.unwrap().remove(0).person_id;
    let o = document::import(pool, ws, &pid, &src).await.unwrap();
    (pid, src, o.document_id)
}

fn replace_first_para(
    doc_id: &str,
    blocks: &[vpeople::services::parser::DocumentBlock],
    text: &str,
) -> PatchSet {
    let target = blocks.iter().find(|b| b.text == "要覆盖的段落。").unwrap();
    vpeople::services::patch::new_patch(
        doc_id,
        1,
        vec![PatchOp::ReplaceBlock {
            block_id: target.block_id.clone(),
            new_text: text.into(),
            reason: String::new(),
        }],
    )
}

#[tokio::test]
async fn e2e03_overwrite_without_approval_denied_source_untouched() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let (pid, src, doc) = imported(ws.path(), &pool).await;
    let before = std::fs::read(&src).unwrap();

    let blocks = document::doc_blocks(&pool, ws.path(), &pid, &doc, Some(1))
        .await
        .unwrap();
    let patch = replace_first_para(&doc, &blocks, "未授权的覆盖。");

    // 无审批 → 拒绝
    let err = document::overwrite_source(&pool, ws.path(), &pid, &patch, "no-approval")
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_POLICY_DENIED");
    assert_eq!(err.exit_code(), 4);
    assert_eq!(std::fs::read(&src).unwrap(), before, "源文件必须原封不动");
    pool.close().await;
}

#[tokio::test]
async fn approved_overwrite_updates_source_with_backup_and_audit() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let (pid, src, doc) = imported(ws.path(), &pool).await;
    let before = std::fs::read(&src).unwrap();

    let blocks = document::doc_blocks(&pool, ws.path(), &pid, &doc, Some(1))
        .await
        .unwrap();
    let patch = replace_first_para(&doc, &blocks, "已批准的覆盖段落。");
    let target_hash = vpeople::ids::sha256_hex(&before);
    let req = approval::create(
        &pool,
        &pid,
        "overwrite",
        &src.display().to_string(),
        &target_hash,
        "测试覆盖",
    )
    .await
    .unwrap();
    approval::approve(&pool, &req.approval_id).await.unwrap();

    let new_rev = document::overwrite_source(&pool, ws.path(), &pid, &patch, &req.approval_id)
        .await
        .unwrap();
    assert_eq!(new_rev, 2);

    // 源文件已更新且未触及段落逐字节保留
    let after = std::fs::read_to_string(&src).unwrap();
    assert!(after.contains("已批准的覆盖段落。"));
    assert!(after.contains("第一段，不要动。\n\n"));
    assert!(after.contains("尾段。\n"));

    // 前版备份在对象库（撤销依据）
    let audit_backup: Vec<(String,)> = sqlx::query_as(
        "SELECT subject_refs FROM audit_events WHERE event_type='document.overwritten'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(audit_backup.len(), 1);
    let refs: serde_json::Value = serde_json::from_str(&audit_backup[0].0).unwrap();
    let backup_hash = refs["backup_hash"].as_str().unwrap();
    let backup = vpeople::adapters::objects::read_object(ws.path(), backup_hash)
        .await
        .unwrap();
    assert_eq!(backup, before, "备份必须等于覆盖前内容");

    // 审批已消费（一次性）
    let (status,): (String,) =
        sqlx::query_as("SELECT status FROM approval_requests WHERE approval_id=?")
            .bind(&req.approval_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(status, "consumed");
    pool.close().await;
}

#[tokio::test]
async fn target_drift_invalidates_approval() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let (pid, src, doc) = imported(ws.path(), &pool).await;

    let blocks = document::doc_blocks(&pool, ws.path(), &pid, &doc, Some(1))
        .await
        .unwrap();
    let patch = replace_first_para(&doc, &blocks, "x");
    let target_hash = vpeople::ids::sha256_hex(std::fs::read(&src).unwrap().as_slice());
    let req = approval::create(
        &pool,
        &pid,
        "overwrite",
        &src.display().to_string(),
        &target_hash,
        "t",
    )
    .await
    .unwrap();
    approval::approve(&pool, &req.approval_id).await.unwrap();

    // 批准后源文件被外部修改 → 审批失效，覆盖被拒
    std::fs::write(&src, "# 原件\n\n外部新内容。\n").unwrap();
    let err = document::overwrite_source(&pool, ws.path(), &pid, &patch, &req.approval_id)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_POLICY_DENIED");
    assert!(err.to_string().contains("漂移"));
    let (status,): (String,) =
        sqlx::query_as("SELECT status FROM approval_requests WHERE approval_id=?")
            .bind(&req.approval_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(status, "invalidated");
    pool.close().await;
}

#[tokio::test]
async fn denied_request_cannot_be_approved() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let (pid, src, _doc) = imported(ws.path(), &pool).await;
    let req = approval::create(
        &pool,
        &pid,
        "overwrite",
        &src.display().to_string(),
        "h",
        "t",
    )
    .await
    .unwrap();
    approval::deny(&pool, &req.approval_id, "not appropriate")
        .await
        .unwrap();
    let err = approval::approve(&pool, &req.approval_id)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_POLICY_DENIED");
    pool.close().await;
}

#[tokio::test]
async fn draft_overwrite_rejected() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let draft = document::draft_create(&pool, ws.path(), &pid, "d", "x\n")
        .await
        .unwrap();
    let patch = vpeople::services::patch::new_patch(&draft.document_id, 1, vec![]);
    let err = document::overwrite_source(&pool, ws.path(), &pid, &patch, "x")
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_POLICY_DENIED");
    pool.close().await;
}
