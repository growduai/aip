//! 文档解析服务（detailed-design §8.2）：Markdown/TXT → DocumentBlock（含原文字节偏移）。
//! 不识别的构造保留原文标记 `raw`，绝不静默丢弃（testing.md §4.3）。
//! 解析器版本 `md@2` / `txt@1`；版本升级产生新解析批次，不改旧批次。

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::ids;

pub const MD_PARSE_VERSION: &str = "md@2";
pub const TXT_PARSE_VERSION: &str = "txt@1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DocumentBlock {
    pub block_id: String,
    pub kind: String,
    pub level: u32,
    pub text: String,
    pub span_start: usize,
    pub span_end: usize,
    #[serde(default)]
    pub attrs: serde_json::Value,
}

fn block_id(kind: &str, span_start: usize, text: &str) -> String {
    format!(
        "b_{}",
        &ids::sha256_hex(format!("{kind}:{span_start}:{text}").as_bytes())[..12]
    )
}

/// 为 PatchSet 生成的新块构造 block_id（§8.3；span 未重排前以 0 占位）。
pub fn reblock(kind: &str, span_start: usize, text: &str) -> String {
    block_id(kind, span_start, text)
}

/// Markdown 解析（CommonMark 子集 + 表格扩展）。
pub fn parse_markdown(source: &str) -> Result<Vec<DocumentBlock>> {
    let mut blocks = Vec::new();
    let mut heading_stack: Vec<(u32, String)> = Vec::new();

    // frontmatter（文件头 `--- ... ---`）先行识别，避免进入段落
    let mut body_start = 0;
    if source.starts_with("---\n") || source.starts_with("---\r\n") {
        if let Some(end) = source[4..].find("\n---") {
            let span_end = source[..4].len() + end + 4;
            let text = source[..span_end.min(source.len())].to_string();
            blocks.push(DocumentBlock {
                block_id: block_id("frontmatter", 0, &text),
                kind: "frontmatter".into(),
                level: 0,
                text,
                span_start: 0,
                span_end: span_end.min(source.len()),
                attrs: serde_json::json!({}),
            });
            body_start = span_end.min(source.len());
        }
    }

    let body = &source[body_start..];
    let parser = pulldown_cmark::Parser::new_ext(
        body,
        pulldown_cmark::Options::ENABLE_TABLES | pulldown_cmark::Options::ENABLE_STRIKETHROUGH,
    );
    // current: (kind, level, text_buffer, inner_text_start, inner_text_end)
    let mut current: Option<(String, u32, String, usize, usize)> = None;
    for (event, range) in parser.into_offset_iter() {
        match event {
            pulldown_cmark::Event::Start(tag) => {
                let (kind, level) = match &tag {
                    pulldown_cmark::Tag::Heading { level, .. } => ("heading", *level as u32),
                    pulldown_cmark::Tag::Paragraph => ("paragraph", 0),
                    pulldown_cmark::Tag::List(_) => ("list", 0),
                    pulldown_cmark::Tag::Table(_) => ("table", 0),
                    pulldown_cmark::Tag::CodeBlock(_) => ("code_block", 0),
                    pulldown_cmark::Tag::BlockQuote(_) => ("quote", 0),
                    pulldown_cmark::Tag::Item => ("list_item", 1),
                    _ => continue,
                };
                // Item 优先：列表内的条目按 list_item 成块（外层 List 仅作容器）
                if kind == "list_item" || current.is_none() {
                    current = Some((kind.into(), level, String::new(), 0, 0));
                }
            }
            pulldown_cmark::Event::Text(t) => {
                if let Some((_, _, text, ts, te)) = current.as_mut() {
                    if *te == 0 {
                        *ts = body_start + range.start;
                    }
                    *te = body_start + range.end;
                    text.push_str(&t);
                }
            }
            pulldown_cmark::Event::Code(c) => {
                if let Some((_, _, text, ts, te)) = current.as_mut() {
                    if *te == 0 {
                        *ts = body_start + range.start;
                    }
                    *te = body_start + range.end;
                    text.push_str(&c);
                }
            }
            pulldown_cmark::Event::End(tag) => {
                if let Some((kind, level, text, ts, te)) = current.take() {
                    let kind_matches = matches!(
                        (kind.as_str(), &tag),
                        ("heading", pulldown_cmark::TagEnd::Heading(_))
                            | ("paragraph", pulldown_cmark::TagEnd::Paragraph)
                            | ("list", pulldown_cmark::TagEnd::List(_))
                            | ("table", pulldown_cmark::TagEnd::Table)
                            | ("code_block", pulldown_cmark::TagEnd::CodeBlock)
                            | ("quote", pulldown_cmark::TagEnd::BlockQuote(_))
                            | ("list_item", pulldown_cmark::TagEnd::Item)
                    );
                    if !kind_matches {
                        current = Some((kind, level, text, ts, te));
                        continue;
                    }
                    if te > ts {
                        if kind == "heading" {
                            heading_stack.push((level, text.trim().to_string()));
                        }
                        let trimmed = text.trim().to_string();
                        blocks.push(DocumentBlock {
                            block_id: block_id(&kind, ts, &trimmed),
                            kind,
                            level,
                            text: trimmed,
                            span_start: ts,
                            span_end: te,
                            attrs: serde_json::json!({}),
                        });
                    }
                }
            }
            pulldown_cmark::Event::Rule => {
                let abs_start = body_start + range.start;
                let abs_end = body_start + range.end;
                blocks.push(DocumentBlock {
                    block_id: block_id("hr", abs_start, source[abs_start..abs_end].trim()),
                    kind: "hr".into(),
                    level: 0,
                    text: source[abs_start..abs_end].trim().to_string(),
                    span_start: abs_start,
                    span_end: abs_end,
                    attrs: serde_json::json!({}),
                });
            }
            pulldown_cmark::Event::Html(_) => {
                let abs_start = body_start + range.start;
                let abs_end = body_start + range.end;
                let text = source[abs_start..abs_end].to_string();
                blocks.push(DocumentBlock {
                    block_id: block_id("raw", abs_start, &text),
                    kind: "raw".into(),
                    level: 0,
                    text,
                    span_start: abs_start,
                    span_end: abs_end,
                    attrs: serde_json::json!({"reason": "html"}),
                });
            }
            _ => {}
        }
    }
    Ok(blocks)
}

/// TXT：按空行分段。
pub fn parse_txt(source: &str) -> Result<Vec<DocumentBlock>> {
    let mut blocks = Vec::new();
    let mut para: Vec<&str> = Vec::new();
    let mut para_start = 0usize;
    let mut offset = 0usize;
    {
        let flush = |para: &mut Vec<&str>, s: usize, blocks: &mut Vec<DocumentBlock>| {
            if !para.is_empty() {
                let text = para.join("\n");
                blocks.push(DocumentBlock {
                    block_id: block_id("paragraph", s, &text),
                    kind: "paragraph".into(),
                    level: 0,
                    text: text.clone(),
                    span_start: s,
                    span_end: s + text.len(),
                    attrs: serde_json::json!({}),
                });
                para.clear();
            }
        };
        for line in source.lines() {
            let line_len = line.len() + 1;
            if line.trim().is_empty() {
                flush(&mut para, para_start, &mut blocks);
                offset += line_len;
                para_start = offset;
            } else {
                if para.is_empty() {
                    para_start = offset;
                }
                para.push(line);
                offset += line_len;
            }
        }
        flush(&mut para, para_start, &mut blocks);
    }
    Ok(blocks)
}

/// 生成知识分块：一个非空块一个 chunk（D11 简单形态）。
pub fn chunks_from_blocks(
    blocks: &[DocumentBlock],
    source: &str,
) -> Vec<(String, usize, usize, usize, String, String)> {
    // (chunk_id, ordinal, span_start, span_end, heading_path, text)
    let mut out = Vec::new();
    let mut headings: Vec<String> = Vec::new();
    for b in blocks {
        if b.kind == "heading" {
            headings = headings
                .clone()
                .into_iter()
                .take((b.level as usize).saturating_sub(1))
                .collect();
            headings.push(b.text.clone());
        }
        if b.kind == "raw" || b.kind == "hr" || b.text.trim().is_empty() {
            continue;
        }
        out.push((
            format!("c_{}", &ids::sha256_hex(b.block_id.as_bytes())[..12]),
            out.len(),
            b.span_start,
            b.span_end,
            headings.join(" > "),
            b.text.clone(),
        ));
    }
    let _ = source;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_blocks_carry_byte_spans() {
        let src = "# 标题一\n\n第一段内容。\n\n## 小节\n\n第二段。\n";
        let blocks = parse_markdown(src).unwrap();
        let h = blocks.iter().find(|b| b.kind == "heading").unwrap();
        assert_eq!(h.text, "标题一");
        assert_eq!(&src[h.span_start..h.span_end], "标题一");
        let paras: Vec<_> = blocks.iter().filter(|b| b.kind == "paragraph").collect();
        assert_eq!(paras.len(), 2);
        assert_eq!(&src[paras[0].span_start..paras[0].span_end], "第一段内容。");
    }

    #[test]
    fn html_block_kept_as_raw_not_dropped() {
        let src = "正文。\n\n<div>自定义块</div>\n";
        let blocks = parse_markdown(src).unwrap();
        assert!(blocks
            .iter()
            .any(|b| b.kind == "raw" && b.text.contains("<div>")));
    }

    #[test]
    fn txt_splits_on_blank_lines_with_spans() {
        let src = "段一第一行\n段一第二行\n\n段二\n";
        let blocks = parse_txt(src).unwrap();
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].text, "段一第一行\n段一第二行");
        assert_eq!(
            &src[blocks[0].span_start..blocks[0].span_end],
            "段一第一行\n段一第二行"
        );
    }

    #[test]
    fn chunks_skip_raw_and_hr() {
        let blocks = parse_markdown("正文一\n\n---\n\n<div>x</div>\n\n正文二\n").unwrap();
        let chunks = chunks_from_blocks(&blocks, "");
        assert_eq!(chunks.len(), 2);
        assert!(chunks.iter().all(|c| c.5.starts_with("正文")));
    }
}

#[test]
fn table_cells_keep_inline_references() {
    let blocks =
        parse_markdown("| symbol | reference |\n|---|---|\n| **entry** | `lib.c:17` |").unwrap();
    assert!(blocks
        .iter()
        .any(|b| b.kind == "table" && b.text.contains("lib.c:17")));
}
