//! 迭代第 1 轮 T05（vai docs/iteration.md §三）：
//! 两个 Person 使用同名项目（同名文档），互不泄露独有标记；
//! 未审核规则不进入对话上下文；导出包不携带另一人的标记。

use std::path::Path;

use aip::app::{self, document, exchange};
use aip::services::memory;

async fn setup(ws_dir: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws_dir, false).await.unwrap();
    let pool = app::open_workspace(ws_dir).await.unwrap();
    pool
}

#[tokio::test]
async fn t05_same_named_projects_isolated_and_pending_rules_inert() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let people_root = ws.path().join("people");
    let a = app::person::create(&pool, &people_root, "甲", "")
        .await
        .unwrap();
    let b = app::person::create(&pool, &people_root, "乙", "")
        .await
        .unwrap();

    // 同名项目（同名草稿），各写独有标记
    document::draft_create(
        &pool,
        ws.path(),
        &a.person_id,
        "内核笔记",
        "甲的独有标记 ALPHA-MARK-A\n",
    )
    .await
    .unwrap();
    document::draft_create(
        &pool,
        ws.path(),
        &b.person_id,
        "内核笔记",
        "乙的独有标记 BETA-MARK-B\n",
    )
    .await
    .unwrap();

    // 产物隔离：各自的文档列表与内容只含自己的标记
    for (pid, own, other) in [
        (&a.person_id, "ALPHA-MARK-A", "BETA-MARK-B"),
        (&b.person_id, "BETA-MARK-B", "ALPHA-MARK-A"),
    ] {
        let docs = document::doc_list(&pool, pid).await.unwrap();
        assert_eq!(docs.len(), 1, "同名项目互不可见：{pid}");
        let text =
            std::fs::read_to_string(ws.path().join("people").join(pid).join(&docs[0].rel_path))
                .unwrap();
        assert!(text.contains(own), "自己的标记可见");
        assert!(!text.contains(other), "另一人的标记不得出现");
    }

    // 未审核规则不参与：pending 候选不进入 active 上下文（对话检索同源）
    let cand = memory::propose(
        &pool,
        &a.person_id,
        "甲的项目规则：并发结论必须列出会话交错顺序（MARK-A-RULE）",
        "rule",
        serde_json::json!([{"source_id": "draft-alpha", "revision": 1}]),
    )
    .await
    .unwrap();
    let ctx_a = memory::active_for_context(&pool, &a.person_id, 10)
        .await
        .unwrap();
    assert!(
        !ctx_a.iter().any(|m| m.content.contains("MARK-A-RULE")),
        "未审核候选不得进入上下文"
    );
    let ctx_b = memory::active_for_context(&pool, &b.person_id, 10)
        .await
        .unwrap();
    assert!(ctx_b.is_empty(), "B 的上下文为空，不泄露 A 的候选");

    // 审核通过后：A 生效、B 仍不可见
    let memory_id = memory::accept(&pool, &a.person_id, &cand.candidate_id, None)
        .await
        .unwrap();
    let ctx_a = memory::active_for_context(&pool, &a.person_id, 10)
        .await
        .unwrap();
    assert!(ctx_a.iter().any(|m| m.memory_id == memory_id));
    let ctx_b = memory::active_for_context(&pool, &b.person_id, 10)
        .await
        .unwrap();
    assert!(
        !ctx_b.iter().any(|m| m.content.contains("MARK-A-RULE")),
        "A 的规则不得进入 B 的上下文"
    );

    // 导出隔离：A 的导出包逐条目解压扫描，不含 B 的标记与身份
    let out = ws.path().join("export-a.aip");
    let m = exchange::export(&pool, ws.path(), &a.person_id, &out)
        .await
        .unwrap();
    let f = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(f).unwrap();
    let mut bundled = String::new();
    for i in 0..archive.len() {
        let mut e = archive.by_index(i).unwrap();
        std::io::Read::read_to_string(&mut e, &mut bundled).ok();
    }
    assert!(bundled.contains("甲的独有标记"), "自己的内容在包内");
    assert!(
        !bundled.contains("乙的独有标记") && !bundled.contains("BETA-MARK-B"),
        "导出包不得携带另一人的标记"
    );
    assert!(
        !bundled.contains(&b.person_id),
        "导出包不得携带另一人的 Person ID"
    );
    assert!(
        m.entries.iter().all(|e| !e.path.contains(&b.person_id)),
        "清单条目不得引用另一人的对象"
    );

    pool.close().await;
}
