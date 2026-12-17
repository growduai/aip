//! M1 切片 7：PatchSet/冲突/外部修改（§8.3–8.5、E2E-04 依据）。

use std::path::Path;

use vpeople::app::{self, document};
use vpeople::services::parser;
use vpeople::services::patch::{PatchOp, PatchSet};

async fn setup(dir: &Path) -> sqlx::SqlitePool {
    app::workspace::init(dir, false).await.unwrap();
    let pool = app::open_workspace(dir).await.unwrap();
    app::person::create(&pool, &dir.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

async fn imported_doc(ws: &Path, pool: &sqlx::SqlitePool) -> String {
    let corpus = ws.join("corpus");
    std::fs::create_dir_all(&corpus).unwrap();
    std::fs::write(corpus.join("note.md"), "# 笔记\n\n第一段。\n\n第二段。\n").unwrap();
    document::grant_add(
        pool,
        &corpus,
        &["read".into()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    let person = app::person::list(pool).await.unwrap().remove(0);
    let o = document::import(pool, ws, &person.person_id, &corpus.join("note.md"))
        .await
        .unwrap();
    o.document_id
}

async fn alice_id(pool: &sqlx::SqlitePool) -> String {
    app::person::list(pool).await.unwrap().remove(0).person_id
}

#[tokio::test]
async fn draft_patch_apply_produces_new_revision() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = alice_id(&pool).await;

    let draft =
        document::draft_create(&pool, ws.path(), &pid, "纪要草稿", "# 纪要\n\n初稿内容。\n")
            .await
            .unwrap();
    let docs = document::doc_list(&pool, &pid).await.unwrap();
    assert!(docs
        .iter()
        .any(|d| d.rel_path.starts_with("documents/drafts/")));
    assert_eq!(docs.len(), 1);

    // base 块里找初稿段落并替换
    let blocks = document::doc_blocks(&pool, ws.path(), &pid, &draft.document_id, None)
        .await
        .unwrap();
    let target = blocks.iter().find(|b| b.text == "初稿内容。").unwrap();
    let patch = document::patch_propose(
        &pool,
        ws.path(),
        &pid,
        &draft.document_id,
        1,
        vec![PatchOp::ReplaceBlock {
            block_id: target.block_id.clone(),
            new_text: "修订后的内容。".into(),
            reason: "按规范修订".into(),
        }],
    )
    .await
    .unwrap();
    let new_rev = document::patch_apply(&pool, ws.path(), &pid, &patch)
        .await
        .unwrap();
    assert_eq!(new_rev, 2);

    let blocks2 = document::doc_blocks(&pool, ws.path(), &pid, &draft.document_id, Some(2))
        .await
        .unwrap();
    assert!(blocks2.iter().any(|b| b.text == "修订后的内容。"));
    // 旧 revision 不可变
    let blocks1 = document::doc_blocks(&pool, ws.path(), &pid, &draft.document_id, Some(1))
        .await
        .unwrap();
    assert!(blocks1.iter().any(|b| b.text == "初稿内容。"));
    pool.close().await;
}

#[tokio::test]
async fn patch_on_stale_base_conflicts_e2e04() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = alice_id(&pool).await;
    let doc = imported_doc(ws.path(), &pool).await;

    // 基于 rev1 的补丁
    let blocks1 = document::doc_blocks(&pool, ws.path(), &pid, &doc, Some(1))
        .await
        .unwrap();
    let target = blocks1.iter().find(|b| b.text == "第一段。").unwrap();
    let patch = document::patch_propose(
        &pool,
        ws.path(),
        &pid,
        &doc,
        1,
        vec![PatchOp::ReplaceBlock {
            block_id: target.block_id.clone(),
            new_text: "基于 rev1 的修改。".into(),
            reason: String::new(),
        }],
    )
    .await
    .unwrap();

    // 外部程序修改源文件 → sync 生成 rev2
    let (rel, grant): (String, String) = sqlx::query_as(
        "SELECT rel_path, grant_id FROM documents WHERE person_id=? AND document_id=?",
    )
    .bind(&pid)
    .bind(&doc)
    .fetch_one(&pool)
    .await
    .unwrap();
    let (root_path,): (String,) =
        sqlx::query_as("SELECT root_path FROM workspace_grants WHERE grant_id=?")
            .bind(&grant)
            .fetch_one(&pool)
            .await
            .unwrap();
    std::fs::write(
        Path::new(&root_path).join(&rel),
        "# 笔记\n\n外部改写的内容。\n\n第二段。\n",
    )
    .unwrap();
    let new_rev = document::sync_external(&pool, ws.path(), &pid, &doc)
        .await
        .unwrap();
    assert_eq!(new_rev, Some(2));

    // 应用基于 rev1 的补丁 → E_CONFLICT，外部内容不被覆盖（INV-06）
    let err = document::patch_apply(&pool, ws.path(), &pid, &patch)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_CONFLICT");
    assert_eq!(err.exit_code(), 7);
    let blocks2 = document::doc_blocks(&pool, ws.path(), &pid, &doc, Some(2))
        .await
        .unwrap();
    assert!(blocks2.iter().any(|b| b.text == "外部改写的内容。"));
    pool.close().await;
}

#[tokio::test]
async fn patch_validation_rejects_unknown_block_whole() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = alice_id(&pool).await;
    let draft = document::draft_create(&pool, ws.path(), &pid, "d", "内容\n")
        .await
        .unwrap();
    let err = document::patch_propose(
        &pool,
        ws.path(),
        &pid,
        &draft.document_id,
        1,
        vec![PatchOp::DeleteBlock {
            block_id: "b_nope".into(),
            reason: String::new(),
        }],
    )
    .await
    .unwrap_err();
    assert_eq!(err.code(), "E_USAGE");
    // 无 revision 产生
    assert_eq!(
        document::doc_blocks(&pool, ws.path(), &pid, &draft.document_id, Some(2))
            .await
            .is_err(),
        true
    );
    pool.close().await;
}

#[tokio::test]
async fn diff_shows_line_changes_between_revisions() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = alice_id(&pool).await;
    let draft = document::draft_create(&pool, ws.path(), &pid, "dd", "# T\n\n旧文本\n")
        .await
        .unwrap();
    let blocks = document::doc_blocks(&pool, ws.path(), &pid, &draft.document_id, Some(1))
        .await
        .unwrap();
    let t = blocks.iter().find(|b| b.text == "旧文本").unwrap();
    let patch = document::patch_propose(
        &pool,
        ws.path(),
        &pid,
        &draft.document_id,
        1,
        vec![PatchOp::ReplaceBlock {
            block_id: t.block_id.clone(),
            new_text: "新文本".into(),
            reason: String::new(),
        }],
    )
    .await
    .unwrap();
    document::patch_apply(&pool, ws.path(), &pid, &patch)
        .await
        .unwrap();
    let d = document::doc_diff(&pool, ws.path(), &pid, &draft.document_id, 1, 2)
        .await
        .unwrap();
    assert!(d.contains(&('-', "旧文本".into())));
    assert!(d.contains(&('+', "新文本".into())));
    pool.close().await;
}

#[tokio::test]
async fn sync_on_draft_is_noop_and_import_unchanged_is_noop() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = alice_id(&pool).await;
    let draft = document::draft_create(&pool, ws.path(), &pid, "n", "x\n")
        .await
        .unwrap();
    assert_eq!(
        document::sync_external(&pool, ws.path(), &pid, &draft.document_id)
            .await
            .unwrap(),
        None
    );
    let doc = imported_doc(ws.path(), &pool).await;
    assert_eq!(
        document::sync_external(&pool, ws.path(), &pid, &doc)
            .await
            .unwrap(),
        None
    );
    pool.close().await;
}

#[allow(unused)]
fn _typecheck(p: &PatchSet, b: &parser::DocumentBlock) {}
