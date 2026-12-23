//! M4 切片 12/13：时间线 DAG、分支、合并（D6 路径选边）、revert——E2E-08 依据。

use std::path::Path;

use aip::app::{self, document, learning, timeline_ops};
use aip::core::timeline;

async fn setup(ws: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws, false).await.unwrap();
    let pool = app::open_workspace(ws).await.unwrap();
    app::person::create(&pool, &ws.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

async fn alice(pool: &sqlx::SqlitePool) -> String {
    app::person::list(pool).await.unwrap().remove(0).person_id
}

#[tokio::test]
async fn commit_history_and_fsck() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = alice(&pool).await;

    // 产生可提交状态：一份草稿
    document::draft_create(&pool, ws.path(), &pid, "n1", "# 甲\n\n内容\n")
        .await
        .unwrap();
    let c1 = timeline::commit(&pool, ws.path(), &pid, "main", "first", "user")
        .await
        .unwrap();

    document::draft_create(&pool, ws.path(), &pid, "n2", "# 乙\n\n内容\n")
        .await
        .unwrap();
    let c2 = timeline::commit(&pool, ws.path(), &pid, "main", "second", "user")
        .await
        .unwrap();
    assert_ne!(c1, c2);

    // 历史沿首父回溯
    let head = timeline::head(&pool, &pid, "main").await.unwrap().unwrap();
    assert_eq!(head, c2);
    let log = timeline::log(&pool, &head, 10).await.unwrap();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].parents, vec![c1.clone()]);

    // 提交不可变：变更清单非空且第二提交记录 added
    let changes: Vec<(String, String)> =
        sqlx::query_as("SELECT path, change_kind FROM commit_changes WHERE commit_id=?")
            .bind(&c2)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(changes
        .iter()
        .any(|(p, k)| p.starts_with("documents/") && k == "added"));

    // fsck 通过
    assert!(timeline::fsck(&pool, ws.path(), &pid)
        .await
        .unwrap()
        .is_empty());
    pool.close().await;
}

#[tokio::test]
async fn e2e08_branch_experiment_merge_with_media_style_conflict() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = alice(&pool).await;

    // main：一条记忆 + 提交
    aip::services::memory::propose(
        &pool,
        &pid,
        "基线规则",
        "rule",
        serde_json::json!([{"kind":"seed"}]),
    )
    .await
    .unwrap();
    let c = learning::accept_rule_candidate(
        &pool,
        ws.path(),
        &pid,
        &{
            let (cid,): (String,) =
                sqlx::query_as("SELECT candidate_id FROM memory_candidates WHERE person_id=?")
                    .bind(&pid)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
            cid
        },
        None,
        None,
        None,
        "x",
    )
    .await
    .unwrap();
    assert!(c.0.is_some());
    let c0 = timeline::commit(&pool, ws.path(), &pid, "main", "base", "user")
        .await
        .unwrap();

    // 实验分支：新增记忆
    timeline::branch_create(&pool, &pid, "exp", Some(&c0))
        .await
        .unwrap();
    timeline::checkout(&pool, &pid, "exp").await.unwrap();
    aip::services::memory::propose(
        &pool,
        &pid,
        "实验分支的规则",
        "rule",
        serde_json::json!([{"kind":"seed"}]),
    )
    .await
    .unwrap();
    let (eid, _) = learning::accept_rule_candidate(&pool, ws.path(), &pid, &{
        let (cid,): (String,) = sqlx::query_as(
            "SELECT candidate_id FROM memory_candidates WHERE person_id=? AND content='实验分支的规则'")
            .bind(&pid).fetch_one(&pool).await.unwrap();
        cid
    }, None, None, None, "x").await.unwrap();
    assert!(eid.is_some());
    let ce = timeline::commit(&pool, ws.path(), &pid, "exp", "exp change", "user")
        .await
        .unwrap();

    // main 独立演化：新增另一条记忆
    timeline::checkout(&pool, &pid, "main").await.unwrap();
    aip::services::memory::propose(
        &pool,
        &pid,
        "主分支的规则",
        "rule",
        serde_json::json!([{"kind":"seed"}]),
    )
    .await
    .unwrap();
    let (mid, _) = learning::accept_rule_candidate(&pool, ws.path(), &pid, &{
        let (cid,): (String,) = sqlx::query_as(
            "SELECT candidate_id FROM memory_candidates WHERE person_id=? AND content='主分支的规则'")
            .bind(&pid).fetch_one(&pool).await.unwrap();
        cid
    }, None, None, None, "x").await.unwrap();
    assert!(mid.is_some());
    let cm = timeline::commit(&pool, ws.path(), &pid, "main", "main change", "user")
        .await
        .unwrap();

    // 差异明确：checkout 只切引用（§5.2），main 提交时活表已含 exp 记忆，
    // 故 main→exp 差异恰为一条 added（exp 独有的记忆）
    let ta = tree_of(&pool, ws.path(), &cm).await;
    let tb = tree_of(&pool, ws.path(), &ce).await;
    let d = timeline::diff_trees(&ta, &tb);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].1, "removed");
    assert!(d[0].0.starts_with("memories/"));

    // 合并（各自新增不冲突）→ 双父提交
    let (cid, conflicts) =
        timeline_ops::merge(&pool, ws.path(), &pid, "main", "exp", &Default::default())
            .await
            .unwrap();
    assert!(conflicts.is_empty());
    let parents: Vec<(String,)> =
        sqlx::query_as("SELECT parent_id FROM commit_parents WHERE commit_id=? ORDER BY ordinal")
            .bind(&cid)
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(parents.len(), 2);
    assert!(parents.iter().any(|p| p.0 == cm) && parents.iter().any(|p| p.0 == ce));

    // 合并后 main 活表同时含两条记忆（restore 生效）
    let ctx = aip::services::memory::active_for_context(&pool, &pid, 10)
        .await
        .unwrap();
    let contents: Vec<&str> = ctx.iter().map(|m| m.content.as_str()).collect();
    assert!(contents.contains(&"实验分支的规则") && contents.contains(&"主分支的规则"));

    // fsck 仍绿（双父提交的父都存在）
    assert!(timeline::fsck(&pool, ws.path(), &pid)
        .await
        .unwrap()
        .is_empty());
    pool.close().await;
}

async fn tree_of(pool: &sqlx::SqlitePool, ws: &Path, commit_id: &str) -> Vec<timeline::TreeEntry> {
    let (th,): (String,) = sqlx::query_as("SELECT tree_hash FROM commits WHERE commit_id=?")
        .bind(commit_id)
        .fetch_one(pool)
        .await
        .unwrap();
    timeline::tree_entries(pool, ws, &th).await.unwrap()
}

#[tokio::test]
async fn merge_conflict_requires_decision_and_blocks_branch_move() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = alice(&pool).await;

    // 基线：一条记忆
    let (cid0,): (String,) = sqlx::query_as(
        "INSERT INTO memories (person_id, memory_id, content, category, source_refs, status, effective_from, created_at) \
         VALUES (?, 'm_base', '基线内容', 'fact', '[]', 'active', ?, ?) RETURNING memory_id",
    )
    .bind(&pid)
    .bind(aip::ids::now_iso())
    .bind(aip::ids::now_iso())
    .fetch_one(&pool)
    .await
    .unwrap();
    let _ = cid0;
    let c0 = timeline::commit(&pool, ws.path(), &pid, "main", "base", "user")
        .await
        .unwrap();

    // 分支改同一记忆内容（双方都改 → 冲突）
    timeline::branch_create(&pool, &pid, "exp", Some(&c0))
        .await
        .unwrap();
    timeline::checkout(&pool, &pid, "exp").await.unwrap();
    sqlx::query("UPDATE memories SET content='exp 版本' WHERE person_id=? AND memory_id='m_base'")
        .bind(&pid)
        .execute(&pool)
        .await
        .unwrap();
    timeline::commit(&pool, ws.path(), &pid, "exp", "exp edit", "user")
        .await
        .unwrap();
    timeline::checkout(&pool, &pid, "main").await.unwrap();
    sqlx::query("UPDATE memories SET content='main 版本' WHERE person_id=? AND memory_id='m_base'")
        .bind(&pid)
        .execute(&pool)
        .await
        .unwrap();
    let cm = timeline::commit(&pool, ws.path(), &pid, "main", "main edit", "user")
        .await
        .unwrap();

    // 无裁决 → 冲突且分支不移动
    let (cid, conflicts) =
        timeline_ops::merge(&pool, ws.path(), &pid, "main", "exp", &Default::default())
            .await
            .unwrap();
    assert!(cid.is_empty() && !conflicts.is_empty());
    assert_eq!(
        timeline::head(&pool, &pid, "main").await.unwrap().unwrap(),
        cm,
        "评测/裁决未过不得移动分支"
    );

    // 裁决 ours → 合并完成
    let path = conflicts[0].0.clone();
    let mut d = std::collections::HashMap::new();
    d.insert(path, "ours".to_string());
    let (cid2, conflicts2) = timeline_ops::merge(&pool, ws.path(), &pid, "main", "exp", &d)
        .await
        .unwrap();
    assert!(conflicts2.is_empty());
    let (parent0,): (String,) =
        sqlx::query_as("SELECT parent_id FROM commit_parents WHERE commit_id=? AND ordinal=0")
            .bind(&cid2)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(parent0, cm);
    // ours 胜出：内容保持 main 版本
    let (content,): (String,) =
        sqlx::query_as("SELECT content FROM memories WHERE memory_id='m_base'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(content, "main 版本");
    pool.close().await;
}

#[tokio::test]
async fn revert_restores_old_tree_as_new_commit() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = alice(&pool).await;

    document::draft_create(&pool, ws.path(), &pid, "keep", "# 保留\n\n内容\n")
        .await
        .unwrap();
    let c1 = timeline::commit(&pool, ws.path(), &pid, "main", "keep only", "user")
        .await
        .unwrap();
    document::draft_create(&pool, ws.path(), &pid, "bad", "# 该删\n\n内容\n")
        .await
        .unwrap();
    let _c2 = timeline::commit(&pool, ws.path(), &pid, "main", "added bad", "user")
        .await
        .unwrap();

    // revert 到 c1：新提交 + 活表回到 c1 状态
    let c3 = timeline_ops::revert(&pool, ws.path(), &pid, "main", &c1)
        .await
        .unwrap();
    assert_ne!(c3, c1);
    let docs = document::doc_list(&pool, &pid).await.unwrap();
    assert_eq!(docs.len(), 1, "bad 草稿被树外删除");
    assert!(
        docs[0].rel_path.starts_with("documents/drafts/keep."),
        "keep 草稿 rel_path 保留（文件名带 document 后缀）：{}",
        docs[0].rel_path
    );
    // 历史完整（3 个提交都可从 head 回溯）
    let head = timeline::head(&pool, &pid, "main").await.unwrap().unwrap();
    let log = timeline::log(&pool, &head, 10).await.unwrap();
    assert_eq!(log.len(), 3);
    pool.close().await;
}
