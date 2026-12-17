//! `vp document` 命令渲染（cli.md：workspace add / add / list / show）。

use crate::app::document::{DocumentInfo, Grant, ImportOutcome, SearchHit};
use crate::cli::print_ok;
use crate::services::parser::DocumentBlock;
use crate::services::patch::PatchSet;

pub fn print_grant(g: &Grant, json: bool) {
    if json {
        print_ok(serde_json::to_value(g).expect("serialize"), true);
        return;
    }
    println!("授权已添加：{} → {}", g.grant_id, g.root_path);
    println!(
        "级别：{}  格式：{}",
        g.access_levels.join(","),
        g.formats.join(",")
    );
    println!("下一步：vp document add <文件> --person <person>");
}

pub fn print_grants(gs: &[Grant], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                gs.iter()
                    .map(|g| serde_json::to_value(g).expect("serialize"))
                    .collect(),
            ),
            true,
        );
        return;
    }
    if gs.is_empty() {
        println!("（未授权任何目录）");
        return;
    }
    for g in gs {
        println!(
            "{}  {}  [{}]  格式 {}  [{}]",
            g.grant_id,
            g.root_path,
            g.access_levels.join(","),
            g.formats.join(","),
            g.status
        );
    }
}

pub fn print_import(o: &ImportOutcome, json: bool) {
    if json {
        print_ok(serde_json::to_value(o).expect("serialize"), true);
        return;
    }
    println!("已导入：{}（revision {}）", o.document_id, o.revision);
    println!("块：{}  分块：{}", o.blocks, o.chunks);
    println!("下一步：vp document show {}", o.document_id);
}

pub fn print_docs(docs: &[DocumentInfo], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                docs.iter()
                    .map(|d| serde_json::to_value(d).expect("serialize"))
                    .collect(),
            ),
            true,
        );
        return;
    }
    if docs.is_empty() {
        println!("（该 Person 无导入文档）");
        return;
    }
    println!("{:<28}  {:<10}  {}", "文档 ID", "revision", "相对路径");
    for d in docs {
        println!(
            "{:<28}  {:<10}  {}",
            d.document_id, d.current_revision, d.rel_path
        );
    }
}

pub fn print_blocks(document_id: &str, revision: i64, blocks: &[DocumentBlock], json: bool) {
    if json {
        print_ok(
            serde_json::json!({"document_id": document_id, "revision": revision, "blocks": blocks}),
            true,
        );
        return;
    }
    println!("文档：{} @ rev {}", document_id, revision);
    for b in blocks {
        println!(
            "[{}] {:<12} L{}  {}..{}  {}",
            b.block_id,
            b.kind,
            b.level,
            b.span_start,
            b.span_end,
            b.text.lines().next().unwrap_or("").to_string()
        );
    }
}

pub fn print_hits(hits: &[SearchHit], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                hits.iter()
                    .map(|h| serde_json::to_value(h).expect("serialize"))
                    .collect(),
            ),
            true,
        );
        return;
    }
    if hits.is_empty() {
        println!("（无命中）");
        return;
    }
    for h in hits {
        println!(
            "{}@{}  {}..{}  [{}]  {}",
            h.source_id,
            h.source_revision,
            h.span_start,
            h.span_end,
            h.heading_path,
            h.text.lines().next().unwrap_or("")
        );
    }
}

pub fn print_patch(patch: &PatchSet, json: bool) {
    if json {
        print_ok(serde_json::to_value(patch).expect("serialize"), true);
        return;
    }
    println!("PatchSet 提案（未生效）：{}", patch.patch_id);
    println!("目标：{} @ rev {}", patch.document_id, patch.base_revision);
    println!("操作数：{}", patch.ops.len());
    println!(
        "确认后应用：vp document apply {} --patch-file <本文件>",
        patch.document_id
    );
}

pub fn print_diff(d: &[(char, String)], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                d.iter()
                    .map(|(t, line)| serde_json::json!({"tag": t.to_string(), "line": line}))
                    .collect(),
            ),
            true,
        );
        return;
    }
    for (t, line) in d {
        println!("{t} {line}");
    }
}
