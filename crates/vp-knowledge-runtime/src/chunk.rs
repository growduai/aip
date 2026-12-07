//! 切块。
//!
//! 依据 `docs/kernel.md` §2.7.1：清洗之后切块，切块要能回溯到原文 span
//! （`docs/kernel.md` §2.7.4 的 L0 判据之一）。
//!
//! 切块规则是确定的：按空行分段，段落攒到目标长度就成片；
//! 单段超过最大长度时按字符切开。每一片都是原文的精确切片，
//! 也就是 `原文[start..end] == 片内容`，这条不变量由测试守着。

/// 目标切片长度（字符数）。
pub const TARGET_CHUNK_CHARS: usize = 500;

/// 单片最大长度（字符数）。
pub const MAX_CHUNK_CHARS: usize = 1000;

/// 切块参数。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkOptions {
    /// 攒到多少字符就成片。
    pub target_chars: usize,
    /// 单片最多多少字符。
    pub max_chars: usize,
}

impl Default for ChunkOptions {
    fn default() -> Self {
        Self {
            target_chars: TARGET_CHUNK_CHARS,
            max_chars: MAX_CHUNK_CHARS,
        }
    }
}

/// 文本片段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextChunk {
    /// 片段序号，从 0 开始。
    pub seq: u32,
    /// 片段内容。
    pub content: String,
    /// 片段在原文中的起始字节偏移。
    pub start_offset: u64,
    /// 片段在原文中的结束字节偏移（不含）。
    pub end_offset: u64,
}

/// 把文本切成可回溯的片段。
pub fn chunk_text(text: &str, options: &ChunkOptions) -> Vec<TextChunk> {
    let mut chunks: Vec<TextChunk> = Vec::new();
    let mut pending: Vec<(usize, usize)> = Vec::new();
    let mut pending_len = 0usize;

    for (start, end) in paragraph_ranges(text) {
        let paragraph_len = text[start..end].chars().count();

        // 超长段落：先落盘已有段落，再把这一段切开。
        if paragraph_len > options.max_chars {
            flush(text, &mut pending, &mut pending_len, &mut chunks);
            for (piece_start, piece_end) in split_by_chars(&text[start..end], options.max_chars) {
                let absolute_start = start + piece_start;
                let absolute_end = start + piece_end;
                chunks.push(TextChunk {
                    seq: chunks.len() as u32,
                    content: text[absolute_start..absolute_end].to_string(),
                    start_offset: absolute_start as u64,
                    end_offset: absolute_end as u64,
                });
            }
            continue;
        }

        // 再加一段就超目标长度：先把已有的落盘。
        let separator = if pending.is_empty() { 0 } else { 2 };
        if !pending.is_empty() && pending_len + separator + paragraph_len > options.target_chars {
            flush(text, &mut pending, &mut pending_len, &mut chunks);
        }

        pending.push((start, end));
        pending_len += paragraph_len + if pending.len() > 1 { 2 } else { 0 };
    }

    flush(text, &mut pending, &mut pending_len, &mut chunks);
    chunks
}

/// 把攒着的段落落成一片。
fn flush(
    text: &str,
    pending: &mut Vec<(usize, usize)>,
    pending_len: &mut usize,
    chunks: &mut Vec<TextChunk>,
) {
    let Some((first_start, _)) = pending.first().copied() else {
        return;
    };
    let Some((_, last_end)) = pending.last().copied() else {
        return;
    };

    chunks.push(TextChunk {
        seq: chunks.len() as u32,
        content: text[first_start..last_end].to_string(),
        start_offset: first_start as u64,
        end_offset: last_end as u64,
    });

    pending.clear();
    *pending_len = 0;
}

/// 找出各段落的字节区间。
///
/// 段落之间以空行分隔；段落首尾的空白不算内容。
fn paragraph_ranges(text: &str) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut ranges = Vec::new();
    let mut start = 0usize;
    let mut index = 0usize;

    while index < bytes.len() {
        if bytes[index] == b'\n' && index + 1 < bytes.len() && bytes[index + 1] == b'\n' {
            push_paragraph(bytes, start, index, &mut ranges);
            start = index + 2;
            index += 2;
        } else {
            index += 1;
        }
    }
    push_paragraph(bytes, start, bytes.len(), &mut ranges);
    ranges
}

/// 收下一段（去掉首尾空白）。
fn push_paragraph(
    bytes: &[u8],
    start: usize,
    end: usize,
    ranges: &mut Vec<(usize, usize)>,
) {
    let mut start = start;
    while start < end && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    let mut end = end;
    while end > start && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    if end > start {
        ranges.push((start, end));
    }
}

/// 按字符数把一段切成若干块，返回块内字节区间。
fn split_by_chars(text: &str, max_chars: usize) -> Vec<(usize, usize)> {
    let mut pieces = Vec::new();
    let mut start = 0usize;
    let mut count = 0usize;

    for (index, _) in text.char_indices() {
        if count == max_chars {
            pieces.push((start, index));
            start = index;
            count = 0;
        }
        count += 1;
    }
    if start < text.len() {
        pieces.push((start, text.len()));
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 片段序号连续() {
        let para = "内容。".repeat(200);
        let text = format!("{}\n\n{}\n\n{}", para, para, para);
        let chunks = chunk_text(&text, &ChunkOptions::default());

        for (index, chunk) in chunks.iter().enumerate() {
            assert_eq!(chunk.seq, index as u32);
        }
    }

    #[test]
    fn 片段是原文的精确切片() {
        let text = "第一段内容。\n\n第二段内容。\n\n第三段内容。";
        for chunk in chunk_text(text, &ChunkOptions::default()) {
            let slice = &text[chunk.start_offset as usize..chunk.end_offset as usize];
            assert_eq!(slice, chunk.content);
        }
    }

    #[test]
    fn 切开的长段拼回去还是原文() {
        let long = "长内容".repeat(100);
        let options = ChunkOptions {
            target_chars: 30,
            max_chars: 40,
        };
        let chunks = chunk_text(&long, &options);
        let joined: String = chunks.iter().map(|c| c.content.as_str()).collect();
        assert_eq!(joined, long);
    }
}
