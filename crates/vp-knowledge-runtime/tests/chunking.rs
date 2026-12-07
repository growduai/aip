//! 文本清洗、切块与分层核验判据的行为契约。
//!
//! 依据 `docs/kernel.md` §2.7.1 的处理流程与 §2.7.4 的四层核验：
//! 导入要经过「内容提取 → 文本清洗 → 切块 → 元数据提取」，
//! 切出来的片段必须能回溯到原文 span，否则 L0 判不通过。

use vp_knowledge_runtime::checks::{
    deterministic_checks, structural_checks, SourceDigest, PLACEHOLDER_TYPES,
};
use vp_knowledge_runtime::chunk::{chunk_text, ChunkOptions, TextChunk};
use vp_knowledge_runtime::text::clean_text;

fn 片段(text: &str) -> Vec<TextChunk> {
    let chunks = chunk_text(text, &ChunkOptions::default());
    // 每一片都必须是原文的精确切片，否则 L0 的可溯源性无从谈起。
    for chunk in &chunks {
        let slice = text
            .get(chunk.start_offset as usize..chunk.end_offset as usize)
            .expect("片段偏移必须落在原文里");
        assert_eq!(
            slice, chunk.content,
            "片段内容必须是原文对应区间的精确切片"
        );
    }
    chunks
}

#[test]
fn 清洗统一换行并去掉行尾空白() {
    let cleaned = clean_text("第一行  \r\n第二行\t\r\n");
    assert_eq!(cleaned, "第一行\n第二行");
}

#[test]
fn 清洗把连续空行压成一个空行() {
    let cleaned = clean_text("甲\n\n\n\n乙");
    assert_eq!(cleaned, "甲\n\n乙");
}

#[test]
fn 清洗去掉首尾空行() {
    let cleaned = clean_text("\n\n  \n正文\n\n\n");
    assert_eq!(cleaned, "正文");
}

#[test]
fn 短文本切成一片() {
    let text = "只有一段内容。";
    let chunks = 片段(text);

    assert_eq!(chunks.len(), 1);
    assert_eq!(chunks[0].seq, 0);
    assert_eq!(chunks[0].content, text);
    assert_eq!(chunks[0].start_offset, 0);
    assert_eq!(chunks[0].end_offset, text.len() as u64);
}

#[test]
fn 多段文本按段落成组() {
    let text = "第一段。\n\n第二段。\n\n第三段。";
    let chunks = 片段(text);

    assert_eq!(chunks.len(), 1, "三段加起来没到目标长度，应当合成一片");
    assert_eq!(chunks[0].content, text);
}

#[test]
fn 超过目标长度的文本被切成多片() {
    // 单段就超过目标长度（默认 500 字符），三段应当各成一片。
    let para = "这是一段比较长的内容，用来把总长度撑过目标长度。".repeat(20);
    let text = format!("{}\n\n{}\n\n{}", para, para, para);
    let chunks = 片段(&text);

    assert!(chunks.len() > 1, "应当被切成多片");
    for (index, chunk) in chunks.iter().enumerate() {
        assert_eq!(chunk.seq, index as u32, "片段序号必须连续");
    }
}

#[test]
fn 超长单段被按最大长度切开() {
    let long = "长".repeat(120);
    let options = ChunkOptions {
        target_chars: 50,
        max_chars: 60,
    };
    let chunks = chunk_text(&long, &options);

    assert!(chunks.len() >= 2, "超长段落应当被切开");
    for chunk in &chunks {
        assert!(
            chunk.content.chars().count() <= options.max_chars,
            "单片不得超过最大长度"
        );
    }
    let joined: String = chunks.iter().map(|c| c.content.as_str()).collect();
    assert_eq!(joined, long, "切开后的片段拼回去应当是原文");
}

#[test]
fn 空文本切不出片段() {
    assert!(chunk_text("", &ChunkOptions::default()).is_empty());
    assert!(chunk_text("   \n\n  ", &ChunkOptions::default()).is_empty());
}

#[test]
fn 确定性核验在内容一致时全部通过() {
    let text = "所有权是 Rust 的核心概念。";
    let chunks = chunk_text(text, &ChunkOptions::default());
    let digest = SourceDigest::of(text);

    let checks = deterministic_checks(text, &chunks, Some(&digest));

    assert!(checks.parsed_ok);
    assert!(checks.sha256_matches);
    assert!(checks.chunk_traceable);
    assert!(checks.encoding_ok);
    assert!(checks.non_empty);
}

#[test]
fn 确定性核验在哈希不符时不通过() {
    let text = "所有权是 Rust 的核心概念。";
    let chunks = chunk_text(text, &ChunkOptions::default());
    let wrong = SourceDigest::of("别的内容");

    let checks = deterministic_checks(text, &chunks, Some(&wrong));

    assert!(!checks.sha256_matches, "哈希不符就不能确认可溯源");
}

#[test]
fn 确定性核验在缺少来源哈希时不通过() {
    let text = "所有权是 Rust 的核心概念。";
    let chunks = chunk_text(text, &ChunkOptions::default());

    let checks = deterministic_checks(text, &chunks, None);

    assert!(
        !checks.sha256_matches,
        "没有来源哈希就没法校验可溯源性，不能算通过"
    );
}

#[test]
fn 确定性核验在片段无法回溯时不通过() {
    let text = "所有权是 Rust 的核心概念。";
    let mut chunks = chunk_text(text, &ChunkOptions::default());
    chunks[0].start_offset = 1;
    chunks[0].end_offset = 3;

    let digest = SourceDigest::of(text);
    let checks = deterministic_checks(text, &chunks, Some(&digest));

    assert!(!checks.chunk_traceable);
}

#[test]
fn 确定性核验在内容为空时不通过() {
    let digest = SourceDigest::of("");
    let checks = deterministic_checks("", &[], Some(&digest));

    assert!(!checks.non_empty);
}

#[test]
fn 确定性核验在出现替换字符时不通过() {
    let text = "解码失败的地方出现了这个符号�。";
    let chunks = chunk_text(text, &ChunkOptions::default());
    let digest = SourceDigest::of(text);

    let checks = deterministic_checks(text, &chunks, Some(&digest));

    assert!(
        !checks.encoding_ok,
        "替换字符说明上游解码出过问题"
    );
}

#[test]
fn 占位类型算不算分类可判定() {
    assert!(PLACEHOLDER_TYPES.contains(&"unknown"));
    assert!(PLACEHOLDER_TYPES.contains(&"未分类"));
}

#[test]
fn 结构核验在元数据齐全时通过() {
    let item = 测试条目();
    let checks = structural_checks(&item, &[]);

    assert!(checks.metadata_complete);
    assert!(checks.not_duplicate);
    assert!(checks.classifiable);
    assert!(checks.validity_fields_present);
}

#[test]
fn 结构核验在标题缺失时不通过() {
    let mut item = 测试条目();
    item.title = String::new();

    let checks = structural_checks(&item, &[]);

    assert!(!checks.metadata_complete);
}

#[test]
fn 结构核验在类型不可判定时不通过() {
    let mut item = 测试条目();
    item.knowledge_type = "unknown".into();

    let checks = structural_checks(&item, &[]);

    assert!(!checks.classifiable);
}

#[test]
fn 结构核验在存在重复条目时不通过() {
    let item = 测试条目();
    let mut existing = item.clone();
    existing.knowledge_id = "k-other".into();

    let checks = structural_checks(&item, &[existing]);

    assert!(!checks.not_duplicate, "同来源同哈希的条目算重复");
}

#[test]
fn 结构核验在时效字段只填一半时不通过() {
    let mut item = 测试条目();
    item.valid_from = Some(chrono::Utc::now());
    item.valid_until = None;

    let checks = structural_checks(&item, &[]);

    assert!(
        !checks.validity_fields_present,
        "时效字段要么都填要么都不填"
    );
}

#[test]
fn 结构核验在时效区间颠倒时不通过() {
    let mut item = 测试条目();
    let now = chrono::Utc::now();
    item.valid_from = Some(now);
    item.valid_until = Some(now - chrono::Duration::days(1));

    let checks = structural_checks(&item, &[]);

    assert!(!checks.validity_fields_present);
}

fn 测试条目() -> vp_domain::knowledge::KnowledgeItem {
    vp_domain::knowledge::KnowledgeItem::new(
        "person-1",
        "k-1",
        "Rust 所有权",
        "技术笔记",
        "所有权是 Rust 的核心概念。",
        "file:///notes/rust.md",
    )
    .expect("条目参数应当合法")
}
