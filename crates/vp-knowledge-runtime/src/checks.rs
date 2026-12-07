//! 分层核验判据的计算。
//!
//! 依据 `docs/kernel.md` §2.7.4：L0 判可溯源性（SHA-256 校验、解析成功、chunk 可回溯到
//! 原文 span、编码正常、非空），L1 判元数据与去重（元数据完整度、精确去重、
//! 分类可判定、时效字段齐全）。
//!
//! 这里只做判定，不做处置——处置由 `vp_domain::knowledge::verify` 统一裁决。

use sha2::{Digest, Sha256};
use vp_domain::knowledge::{DeterministicChecks, KnowledgeItem, StructuralChecks};

use crate::chunk::TextChunk;

/// 算不出类型的占位值：这些类型说明「没分类」，不算分类可判定。
pub const PLACEHOLDER_TYPES: &[&str] = &["unknown", "未分类", "待定"];

/// 来源内容的 SHA-256 摘要。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceDigest(String);

impl SourceDigest {
    /// 计算内容的摘要。
    pub fn of(content: &str) -> Self {
        let digest = Sha256::digest(content.as_bytes());
        Self(
            digest
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>(),
        )
    }

    /// 读取已经记录下来的摘要。
    pub fn parse(text: &str) -> Self {
        Self(text.to_string())
    }

    /// 摘要的十六进制字符串。
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// 计算 L0 确定性核验的判据。
///
/// * `source_digest` 是来源侧记录下来的摘要；没有摘要就无从校验可溯源性，
///   判不通过。
/// * 内容进入这里时已经是解析后的正文，所以「解析成功」恒为真；
///   真正会失败的是哈希不符、切片回溯不上、编码异常和内容为空。
pub fn deterministic_checks(
    content: &str,
    chunks: &[TextChunk],
    source_digest: Option<&SourceDigest>,
) -> DeterministicChecks {
    let computed = SourceDigest::of(content);
    let sha256_matches = match source_digest {
        Some(recorded) => recorded.as_str() == computed.as_str(),
        None => false,
    };

    let chunk_traceable = chunks.iter().all(|chunk| {
        content
            .get(chunk.start_offset as usize..chunk.end_offset as usize)
            == Some(chunk.content.as_str())
    });

    DeterministicChecks {
        parsed_ok: true,
        sha256_matches,
        chunk_traceable,
        // 出现替换字符说明上游解码出过问题，内容不可信。
        encoding_ok: !content.contains('\u{FFFD}'),
        non_empty: !content.trim().is_empty(),
    }
}

/// 计算 L1 结构核验的判据。
///
/// * `existing` 是同一个数字人已有的条目，用来判重复。
/// * 时效字段要么都填要么都不填；都填时区间不能颠倒。
pub fn structural_checks(item: &KnowledgeItem, existing: &[KnowledgeItem]) -> StructuralChecks {
    let metadata_complete = !item.title.trim().is_empty()
        && !item.knowledge_type.trim().is_empty()
        && !item.source_uri.trim().is_empty();

    // 精确去重：同来源、同内容、不是自己，就是重复。
    let not_duplicate = !existing.iter().any(|other| {
        other.knowledge_id != item.knowledge_id
            && other.source_uri == item.source_uri
            && other.content == item.content
    });

    let knowledge_type = item.knowledge_type.trim();
    let classifiable = !knowledge_type.is_empty() && !PLACEHOLDER_TYPES.contains(&knowledge_type);

    let validity_fields_present = match (item.valid_from, item.valid_until) {
        (None, None) => true,
        (Some(from), Some(until)) => from < until,
        _ => false,
    };

    StructuralChecks {
        metadata_complete,
        not_duplicate,
        classifiable,
        validity_fields_present,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 条目() -> KnowledgeItem {
        KnowledgeItem::new(
            "person-1",
            "k-1",
            "Rust 所有权",
            "技术笔记",
            "所有权是 Rust 的核心概念。",
            "file:///notes/rust.md",
        )
        .expect("条目参数应当合法")
    }

    #[test]
    fn 摘要可复算() {
        let digest = SourceDigest::of("所有权");
        assert_eq!(digest.as_str().len(), 64);
        assert_eq!(digest, SourceDigest::of("所有权"));
        assert_ne!(digest, SourceDigest::of("借用"));
    }

    #[test]
    fn 已记录的摘要可以直接读取() {
        let recorded = SourceDigest::parse("abc");
        assert_eq!(recorded.as_str(), "abc");
    }

    #[test]
    fn 同来源同内容算重复() {
        let item = 条目();
        let mut other = item.clone();
        other.knowledge_id = "k-2".into();

        assert!(!structural_checks(&item, &[other]).not_duplicate);
        assert!(structural_checks(&item, std::slice::from_ref(&item)).not_duplicate);
    }

    #[test]
    fn 内容不同不算重复() {
        let item = 条目();
        let mut other = item.clone();
        other.knowledge_id = "k-2".into();
        other.content = "另一段内容".into();

        assert!(structural_checks(&item, &[other]).not_duplicate);
    }
}
