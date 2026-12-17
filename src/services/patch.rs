//! PatchSet（detailed-design §8.3）：模型产出修订的唯一形态，
//! 模型永远不直接写文件。校验失败整包拒绝（不部分应用）。

use serde::{Deserialize, Serialize};

use crate::services::parser::DocumentBlock;
use crate::{
    error::{Result, VpeopleError},
    ids,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum PatchOp {
    /// 替换既有块文本（保留块 ID 语义变化 → 新块）
    ReplaceBlock {
        block_id: String,
        new_text: String,
        #[serde(default)]
        reason: String,
    },
    /// 在锚点块后插入新块；锚点为空串时插入到文档开头
    InsertBlock {
        after_block_id: String,
        kind: String,
        #[serde(default)]
        level: u32,
        text: String,
        #[serde(default)]
        reason: String,
    },
    DeleteBlock {
        block_id: String,
        #[serde(default)]
        reason: String,
    },
    /// 追加到文档末尾（insert 的语法糖）
    AppendBlock {
        kind: String,
        #[serde(default)]
        level: u32,
        text: String,
        #[serde(default)]
        reason: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PatchSet {
    pub patch_id: String,
    pub document_id: String,
    pub base_revision: i64,
    pub ops: Vec<PatchOp>,
}

pub fn new_patch(document_id: &str, base_revision: i64, ops: Vec<PatchOp>) -> PatchSet {
    PatchSet {
        patch_id: ids::new_id(),
        document_id: document_id.to_string(),
        base_revision,
        ops,
    }
}

/// 校验清单（§8.3）：引用块存在、目标不重复、锚点存在、kind 合法。
pub fn validate(base: &[DocumentBlock], patch: &PatchSet) -> Result<()> {
    let ids_in_base: std::collections::HashSet<&str> =
        base.iter().map(|b| b.block_id.as_str()).collect();
    let mut touched: std::collections::HashSet<&str> = std::collections::HashSet::new();
    let allowed_kinds = [
        "heading",
        "paragraph",
        "list_item",
        "ordered_item",
        "table_row",
        "code_block",
        "quote",
        "hr",
        "raw",
    ];
    for (i, op) in patch.ops.iter().enumerate() {
        // 目标占用检查只针对 Replace/Delete（修改类目标不得重复）；
        // Insert 锚点是对位置的引用，可与替换/删除组合使用
        let targets: Vec<&String> = match op {
            PatchOp::ReplaceBlock { block_id, .. } | PatchOp::DeleteBlock { block_id, .. } => {
                vec![block_id]
            }
            _ => vec![],
        };
        for t in targets {
            if !ids_in_base.contains(t.as_str()) {
                return Err(VpeopleError::Usage(format!(
                    "op #{i}：块 {t} 不存在于 base revision"
                )));
            }
            if !touched.insert(t.as_str()) {
                return Err(VpeopleError::Usage(format!(
                    "op #{i}：块 {t} 被多个操作作为目标（重叠冲突，整包拒绝）"
                )));
            }
        }
        let anchors: Vec<&String> = match op {
            PatchOp::InsertBlock { after_block_id, .. } => vec![after_block_id],
            _ => vec![],
        };
        for a in anchors {
            if !a.is_empty() && !ids_in_base.contains(a.as_str()) {
                return Err(VpeopleError::Usage(format!(
                    "op #{i}：插入锚点 {a} 不存在于 base revision"
                )));
            }
        }
        let kind = match op {
            PatchOp::InsertBlock { kind, .. } | PatchOp::AppendBlock { kind, .. } => kind,
            _ => continue,
        };
        if !allowed_kinds.contains(&kind.as_str()) {
            return Err(VpeopleError::Usage(format!("op #{i}：非法块类型 {kind}")));
        }
    }
    Ok(())
}

/// 应用：按 base 文档序重放，生成新块序列。预览与提交使用同一算法（§8.3）。
pub fn apply(base: &[DocumentBlock], patch: &PatchSet) -> Result<Vec<DocumentBlock>> {
    validate(base, patch)?;
    let mut out: Vec<DocumentBlock> = Vec::with_capacity(base.len());
    let mut appended = false;
    let insert_after: Vec<(&String, &PatchOp)> = patch
        .ops
        .iter()
        .filter_map(|op| match op {
            PatchOp::InsertBlock { after_block_id, .. } if !after_block_id.is_empty() => {
                Some((after_block_id, op))
            }
            _ => None,
        })
        .collect();
    let insert_at_head: Vec<&PatchOp> = patch
        .ops
        .iter()
        .filter(|op| matches!(op, PatchOp::InsertBlock { after_block_id, .. } if after_block_id.is_empty()))
        .collect();

    for op in insert_at_head {
        out.push(op_to_block(op)?);
    }
    for b in base {
        let handled = patch.ops.iter().any(|op| match op {
            PatchOp::ReplaceBlock {
                block_id, new_text, ..
            } if block_id == &b.block_id => {
                out.push(DocumentBlock {
                    block_id: crate::services::parser::reblock(
                        b.kind.as_str(),
                        b.span_start,
                        new_text,
                    ),
                    kind: b.kind.clone(),
                    level: b.level,
                    text: new_text.clone(),
                    span_start: b.span_start,
                    span_end: b.span_start + new_text.len(),
                    attrs: b.attrs.clone(),
                });
                true
            }
            PatchOp::DeleteBlock { block_id, .. } if block_id == &b.block_id => true,
            _ => false,
        });
        if !handled {
            out.push(b.clone());
        }
        for (anchor, op) in &insert_after {
            if anchor.as_str() == b.block_id.as_str() {
                out.push(op_to_block(op)?);
            }
        }
    }
    for op in &patch.ops {
        if matches!(op, PatchOp::AppendBlock { .. }) {
            if appended {
                return Err(VpeopleError::Usage("AppendBlock 只能出现一次".into()));
            }
            out.push(op_to_block(op)?);
            appended = true;
        }
    }
    Ok(out)
}

fn op_to_block(op: &PatchOp) -> Result<DocumentBlock> {
    match op {
        PatchOp::InsertBlock {
            after_block_id: _,
            kind,
            level,
            text,
            ..
        }
        | PatchOp::AppendBlock {
            kind, level, text, ..
        } => Ok(DocumentBlock {
            block_id: crate::services::parser::reblock(kind.as_str(), 0, text),
            kind: kind.clone(),
            level: *level,
            text: text.clone(),
            span_start: 0,
            span_end: 0,
            attrs: serde_json::json!({}),
        }),
        _ => Err(VpeopleError::Usage(
            "内部错误：op_to_block 用于插入类操作".into(),
        )),
    }
}

/// 两个 revision 的行级差异（仅展示；文档协作 diff 走 PatchSet 体系，§5.3）。
pub fn line_diff(a: &str, b: &str) -> Vec<(char, String)> {
    use similar::{ChangeTag, TextDiff};
    let diff = TextDiff::from_lines(a, b);
    diff.iter_all_changes()
        .map(|c| {
            let tag = match c.tag() {
                ChangeTag::Delete => '-',
                ChangeTag::Insert => '+',
                ChangeTag::Equal => ' ',
            };
            (tag, c.to_string_lossy().trim_end_matches('\n').to_string())
        })
        .collect()
}

/// 基于 span 的源文本编辑（§8.4 L3 覆盖路径）：
/// 未触及段落原文逐字节保留；替换/删除按块 span 切换；插入在锚点 span 后；
/// 前提是源文本与解析 base 时的哈希一致（审批目标哈希绑定保证）。
pub fn apply_ops_to_source_text(
    source: &str,
    blocks: &[DocumentBlock],
    patch: &PatchSet,
) -> Result<String> {
    validate(blocks, patch)?;
    use std::fmt::Write as _;
    let mut out = String::with_capacity(source.len() + 256);
    let mut cursor = 0usize;
    for b in blocks {
        let op = patch.ops.iter().find(|op| {
            matches!(op,
            PatchOp::ReplaceBlock { block_id, .. } | PatchOp::DeleteBlock { block_id, .. }
            if block_id == &b.block_id)
        });
        match op {
            Some(PatchOp::ReplaceBlock { new_text, .. }) => {
                let _ = write!(out, "{}", &source[cursor..b.span_start]);
                let _ = write!(out, "{new_text}");
                cursor = b.span_end;
            }
            Some(PatchOp::DeleteBlock { .. }) => {
                let _ = write!(out, "{}", &source[cursor..b.span_start]);
                cursor = b.span_end;
            }
            _ => {}
        }
        // 锚点插入：在该块 span 结束处、跳过紧随的换行前插入（保持段落结构）
        for op in patch.ops.iter() {
            if let PatchOp::InsertBlock {
                after_block_id,
                kind,
                level: _,
                text,
                ..
            } = op
            {
                if after_block_id == &b.block_id {
                    let _ = write!(out, "{}", &source[cursor..b.span_end]);
                    cursor = b.span_end;
                    match kind.as_str() {
                        "heading" => {
                            let _ =
                                write!(out, "\n\n{} {}", "#".repeat(b.level.max(1) as usize), text);
                        }
                        "hr" => {
                            let _ = write!(out, "\n\n---");
                        }
                        _ => {
                            let _ = write!(out, "\n\n{text}");
                        }
                    }
                }
            }
        }
        // 原文保留到块尾（未触及部分逐字节不动）
        if b.span_end > cursor {
            let _ = write!(out, "{}", &source[cursor..b.span_end]);
            cursor = b.span_end;
        }
    }
    let _ = write!(out, "{}", &source[cursor..]);
    for op in &patch.ops {
        if let PatchOp::AppendBlock { kind, text, .. } = op {
            match kind.as_str() {
                "heading" => {
                    let _ = write!(out, "\n\n## {text}");
                }
                "hr" => {
                    let _ = write!(out, "\n\n---");
                }
                _ => {
                    let _ = write!(out, "\n\n{text}");
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(kind: &str, text: &str) -> DocumentBlock {
        DocumentBlock {
            block_id: crate::services::parser::reblock(kind, 0, text),
            kind: kind.into(),
            level: if kind == "heading" { 2 } else { 0 },
            text: text.into(),
            span_start: 0,
            span_end: 0,
            attrs: serde_json::json!({}),
        }
    }

    #[test]
    fn replace_delete_insert_append_apply_in_order() {
        let base = vec![
            mk("heading", "标题"),
            mk("paragraph", "旧段"),
            mk("paragraph", "尾段"),
        ];
        let patch = new_patch(
            "d",
            1,
            vec![
                PatchOp::ReplaceBlock {
                    block_id: base[1].block_id.clone(),
                    new_text: "新段".into(),
                    reason: String::new(),
                },
                PatchOp::DeleteBlock {
                    block_id: base[0].block_id.clone(),
                    reason: String::new(),
                },
                PatchOp::InsertBlock {
                    after_block_id: base[1].block_id.clone(),
                    kind: "paragraph".into(),
                    level: 0,
                    text: "插入段".into(),
                    reason: String::new(),
                },
            ],
        );
        let out = apply(&base, &patch).unwrap();
        let texts: Vec<&str> = out.iter().map(|b| b.text.as_str()).collect();
        assert_eq!(texts, vec!["新段", "插入段", "尾段"]);
    }

    #[test]
    fn unknown_block_rejects_whole_patch() {
        let base = vec![mk("paragraph", "a")];
        let patch = new_patch(
            "d",
            1,
            vec![PatchOp::DeleteBlock {
                block_id: "b_missing".into(),
                reason: String::new(),
            }],
        );
        let err = apply(&base, &patch).unwrap_err();
        assert_eq!(err.code(), "E_USAGE");
    }

    #[test]
    fn duplicate_target_rejects() {
        let base = vec![mk("paragraph", "a")];
        let patch = new_patch(
            "d",
            1,
            vec![
                PatchOp::ReplaceBlock {
                    block_id: base[0].block_id.clone(),
                    new_text: "x".into(),
                    reason: String::new(),
                },
                PatchOp::DeleteBlock {
                    block_id: base[0].block_id.clone(),
                    reason: String::new(),
                },
            ],
        );
        assert_eq!(apply(&base, &patch).unwrap_err().code(), "E_USAGE");
    }

    #[test]
    fn append_adds_at_end_once() {
        let base = vec![mk("paragraph", "a")];
        let patch = new_patch(
            "d",
            1,
            vec![PatchOp::AppendBlock {
                kind: "paragraph".into(),
                level: 0,
                text: "末尾".into(),
                reason: String::new(),
            }],
        );
        let out = apply(&base, &patch).unwrap();
        assert_eq!(out.last().unwrap().text, "末尾");
    }

    #[test]
    fn line_diff_marks_changes() {
        let d = line_diff("a\nb\n", "a\nc\n");
        assert!(d.contains(&('+', "c".into())));
        assert!(d.contains(&('-', "b".into())));
    }

    #[test]
    fn source_edit_preserves_untouched_bytes() {
        let src = "# 笔记\n\n第一段不动。\n\n要改的段落。\n\n结尾不动。\n";
        let blocks = crate::services::parser::parse_markdown(src).unwrap();
        let target = blocks.iter().find(|b| b.text == "要改的段落。").unwrap();
        let patch = new_patch(
            "d",
            1,
            vec![PatchOp::ReplaceBlock {
                block_id: target.block_id.clone(),
                new_text: "已修改的段落。".into(),
                reason: String::new(),
            }],
        );
        let out = apply_ops_to_source_text(src, &blocks, &patch).unwrap();
        assert!(out.contains("第一段不动。\n\n已修改的段落。\n\n结尾不动。"));
        assert!(out.contains("# 笔记"));
        assert!(out.starts_with("# 笔记\n\n第一段不动。\n\n"));
        assert!(out.ends_with("结尾不动。\n"));
    }

    #[test]
    fn source_delete_and_insert_at_anchor() {
        let src = "# T\n\n删我。\n\n留我。\n";
        let blocks = crate::services::parser::parse_markdown(src).unwrap();
        let del = blocks.iter().find(|b| b.text == "删我。").unwrap();
        let keep = blocks.iter().find(|b| b.text == "留我。").unwrap();
        let patch = new_patch(
            "d",
            1,
            vec![
                PatchOp::DeleteBlock {
                    block_id: del.block_id.clone(),
                    reason: String::new(),
                },
                PatchOp::InsertBlock {
                    after_block_id: keep.block_id.clone(),
                    kind: "paragraph".into(),
                    level: 0,
                    text: "新插入。".into(),
                    reason: String::new(),
                },
            ],
        );
        let out = apply_ops_to_source_text(src, &blocks, &patch).unwrap();
        assert!(out.contains("留我。\n\n新插入。"));
        assert!(!out.contains("删我。"));
    }
}
