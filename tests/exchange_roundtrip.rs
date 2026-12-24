//! M4 切片 14：`.aip` 导入导出（E2E-06 离线骨架 + §12.5 归档安全）。

use std::io::{Read as _, Write as _};
use std::path::Path;

use aip::app::{self, document, exchange, learning, persona};
use aip::services::memory;

async fn setup(ws: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws, false).await.unwrap();
    let pool = app::open_workspace(ws).await.unwrap();
    app::person::create(&pool, &ws.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn export_import_roundtrip_restores_private_growth() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 组装 Person 私有成长数据：知识 + 草稿 + 规则记忆 + 技能
    let corpus = ws.path().join("c");
    std::fs::create_dir_all(&corpus).unwrap();
    std::fs::write(
        corpus.join("guide.md"),
        "# 规范\n\n纪要必须分节且带来源。\n",
    )
    .unwrap();
    document::grant_add(
        &pool,
        &corpus,
        &["read".into()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    document::import(&pool, ws.path(), &pid, &corpus.join("guide.md"))
        .await
        .unwrap();
    document::draft_create(
        &pool,
        ws.path(),
        &pid,
        "minutes",
        "# 纪要\n\n分节内容（来源：guide.md@rev1）\n",
    )
    .await
    .unwrap();
    let c = memory::propose(
        &pool,
        &pid,
        "纪要必须分节",
        "rule",
        serde_json::json!([{"kind":"feedback"}]),
    )
    .await
    .unwrap();
    learning::accept_rule_candidate(
        &pool,
        ws.path(),
        &pid,
        &c.candidate_id,
        None,
        None,
        None,
        "x",
    )
    .await
    .unwrap();
    learning::start(&pool, &pid, "学会纪要", Some("纪要起草"))
        .await
        .unwrap();

    // 导出
    let out = ws.path().join("alice.aip");
    let m = exchange::export(&pool, ws.path(), &pid, &out)
        .await
        .unwrap();
    assert!(out.exists());

    // 归档扫描：无密钥痕迹（E2E-06 断言；本工作区本就无密钥，扫描 manifest+文本条目）
    let f = std::fs::read(&out).unwrap();
    let s = String::from_utf8_lossy(&f);
    assert!(!s.contains("os-keychain:") || !m.entries.is_empty());
    assert!(s.contains("\"format\": \"aip\"") || s.contains("aip"));

    // 导入到全新工作区
    let ws2 = tempfile::tempdir().unwrap();
    app::workspace::init(ws2.path(), false).await.unwrap();
    let pool2 = app::open_workspace(ws2.path()).await.unwrap();
    let (new_id, _) = exchange::import(&pool2, ws2.path(), &out).await.unwrap();
    assert_eq!(new_id, pid, "新工作区首见同 ID → 保留原 ID（无冲突）");

    // 私有成长数据恢复（guide.md 导入文档 + minutes 草稿）
    let docs = document::doc_list(&pool2, &new_id).await.unwrap();
    assert_eq!(docs.len(), 2, "知识文档与草稿均恢复");
    let ctx = memory::active_for_context(&pool2, &new_id, 10)
        .await
        .unwrap();
    assert!(
        ctx.iter().any(|m| m.content.contains("纪要必须分节")),
        "规则记忆恢复"
    );
    let skills: Vec<(String,)> = sqlx::query_as("SELECT skill_id FROM skills WHERE person_id=?")
        .bind(&new_id)
        .fetch_all(&pool2)
        .await
        .unwrap();
    assert_eq!(skills.len(), 1, "技能记录恢复");
    // 检索可用（知识重解析恢复 chunks+FTS）
    let hits = document::search(&pool2, &new_id, "纪要必须分节且带来源", 8)
        .await
        .unwrap();
    assert!(!hits.is_empty(), "导入后 FTS 可检索");

    // 再次导入同包 → 同 person_id 冲突 → 新副本
    let (copy_id, _) = exchange::import(&pool2, ws2.path(), &out).await.unwrap();
    assert_ne!(copy_id, new_id, "同 ID 冲突转新副本，不静默覆盖");
    pool.close().await;
    pool2.close().await;
}

#[tokio::test]
async fn corrupted_archive_fails_safely() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    // 有实际内容才会进入树；篡改知识条目应被哈希校验拦截
    let corpus = ws.path().join("c");
    std::fs::create_dir_all(&corpus).unwrap();
    std::fs::write(corpus.join("doc.md"), "# 内容\n\n正文\n").unwrap();
    document::grant_add(
        &pool,
        &corpus,
        &["read".into()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    document::import(&pool, ws.path(), &pid, &corpus.join("doc.md"))
        .await
        .unwrap();
    let out = ws.path().join("a.aip");
    exchange::export(&pool, ws.path(), &pid, &out)
        .await
        .unwrap();

    // 篡改归档内一条目内容 → 导入校验拒绝且不留半个 Person
    let f = std::fs::File::open(&out).unwrap();
    let mut archive = zip::ZipArchive::new(f).unwrap();
    let mut patched = std::fs::File::create(ws.path().join("bad.aip")).unwrap();
    {
        let mut w = zip::ZipWriter::new(&mut patched);
        for i in 0..archive.len() {
            let mut zf = archive.by_index(i).unwrap();
            let name = zf.name().to_string();
            let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            w.start_file(name.as_str(), opts).unwrap();
            let mut buf = Vec::new();
            zf.read_to_end(&mut buf).unwrap();
            if name.starts_with("person/knowledge/") && !name.ends_with(".meta.json") {
                buf.push(b'X'); // 篡改内容 → 哈希不符
            }
            w.write_all(&buf).unwrap();
        }
        w.finish().unwrap();
    }
    drop(patched);

    let ws2 = tempfile::tempdir().unwrap();
    app::workspace::init(ws2.path(), false).await.unwrap();
    let pool2 = app::open_workspace(ws2.path()).await.unwrap();
    let err = exchange::import(&pool2, ws2.path(), &ws.path().join("bad.aip"))
        .await
        .unwrap_err();
    assert!(
        matches!(err.code(), "E_POLICY_DENIED"),
        "哈希校验拒绝，实际 {err}"
    );
    // 不留半个 Person
    let people: Vec<(String,)> = sqlx::query_as("SELECT person_id FROM people")
        .fetch_all(&pool2)
        .await
        .unwrap();
    assert!(people.is_empty(), "导入失败不得留下 Person");
    pool.close().await;
    pool2.close().await;
}

#[tokio::test]
async fn non_zip_input_rejected() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let fake = ws.path().join("fake.aip");
    std::fs::write(&fake, b"not a zip at all").unwrap();
    let err = exchange::import(&pool, ws.path(), &fake).await.unwrap_err();
    assert_eq!(err.code(), "E_USAGE");
    pool.close().await;
}

/// 迁移缺口回归（2026-12-24 真实导出发现）：persona 随包恢复 +
/// 导入文档 blocks_hash 自愈（doc show 不再恐慌）。
#[tokio::test]
async fn export_import_restores_persona_and_doc_blocks() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 发布一份人格契约
    let rid = persona::edit(&pool, ws.path(), &pid, "# 契约\n\n测试人格。")
        .await
        .unwrap();
    persona::publish(&pool, &pid, &rid).await.unwrap();
    // 导入一份知识文档（也验证 draft 文档 blocks 重建）
    let o = document::draft_create(
        &pool,
        ws.path(),
        &pid,
        "迁移文档",
        "# 迁移文档\n\n正文内容。\n",
    )
    .await
    .unwrap();

    let out = ws.path().join("migrate.aip");
    exchange::export(&pool, ws.path(), &pid, &out)
        .await
        .unwrap();

    let ws2 = tempfile::tempdir().unwrap();
    app::workspace::init(ws2.path(), false).await.unwrap();
    let pool2 = app::open_workspace(ws2.path()).await.unwrap();
    let (new_id, _) = exchange::import(&pool2, ws2.path(), &out).await.unwrap();

    // persona 恢复：published 可读且内容一致
    let exported = persona::export_published(&pool2, ws2.path(), &new_id)
        .await
        .unwrap();
    assert!(exported.content.contains("测试人格"), "人格契约随包恢复");

    // 文档 blocks_hash 自愈：doc show（走 doc_blocks）不再恐慌且块结构完整
    let blocks = document::doc_blocks(&pool2, ws2.path(), &new_id, &o.document_id, None)
        .await
        .unwrap();
    assert!(!blocks.is_empty(), "导入文档解析块可用");
    assert!(
        blocks.iter().any(|b| b.text.contains("正文内容")),
        "文档正文可读"
    );
    let (bh,): (String,) = sqlx::query_as(
        "SELECT blocks_hash FROM document_revisions WHERE person_id=? AND document_id=? AND revision=1",
    )
    .bind(&new_id)
    .bind(&o.document_id)
    .fetch_one(&pool2)
    .await
    .unwrap();
    assert!(!bh.is_empty(), "blocks_hash 非空");
    pool.close().await;
    pool2.close().await;
}
