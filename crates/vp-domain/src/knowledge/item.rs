//! 知识条目、切片与来源结构。
//!
//! 依据 `kernel.md` §2.7.2 与 §2.7.5：知识条目要能回答「来自哪里、是否可信、
//! 什么时候有效、处于生命周期哪一态」。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::lifecycle::KnowledgeLifecycle;
use super::verification::{VerificationOutcome, VerificationStatus, Verifier};

/// 知识条目的敏感级别。
///
/// 依据 `kernel.md` §2.7.4：`sensitivity` 为高是触发 L3 人工裁决的规则之一。
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Sensitivity {
    /// 普通敏感级别，也是默认值。
    #[default]
    Normal,
    High,
}

impl Sensitivity {
    /// 全部敏感级别。
    pub fn all() -> [Sensitivity; 2] {
        [Sensitivity::Normal, Sensitivity::High]
    }

    /// 级别的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            Sensitivity::Normal => "normal",
            Sensitivity::High => "high",
        }
    }

    /// 解析敏感级别。
    pub fn parse(text: &str) -> Result<Self, SensitivityParseError> {
        Sensitivity::all()
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| SensitivityParseError(text.to_string()))
    }
}

/// 敏感级别字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的敏感级别：{0}")]
pub struct SensitivityParseError(pub String);

/// 知识条目参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KnowledgeItemError {
    #[error("知识条目缺少 knowledge_id")]
    EmptyKnowledgeId,
    #[error("知识条目缺少 person_id")]
    EmptyPersonId,
    #[error("知识条目缺少标题")]
    EmptyTitle,
    #[error("知识条目缺少类型")]
    EmptyType,
    #[error("知识条目缺少内容")]
    EmptyContent,
    #[error("知识条目缺少来源")]
    EmptySourceUri,
    #[error("知识切片缺少 chunk_id")]
    EmptyChunkId,
    #[error("知识切片缺少 knowledge_id")]
    EmptyChunkKnowledgeId,
    #[error("知识切片内容为空")]
    EmptyChunkContent,
    #[error("知识切片的起止位置颠倒")]
    InvertedChunkOffsets,
    #[error("知识条目当前状态是 {current:?}，不接受该操作")]
    UnexpectedLifecycle { current: KnowledgeLifecycle },
    #[error("知识条目生命周期流转失败：{0}")]
    Transition(#[from] KnowledgeTransitionError),
}

/// 非法生命周期转移。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("知识条目不能从 {from:?} 转移到 {to:?}")]
pub struct KnowledgeTransitionError {
    pub from: KnowledgeLifecycle,
    pub to: KnowledgeLifecycle,
}

/// 知识条目。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnowledgeItem {
    pub knowledge_id: String,
    pub person_id: String,
    pub title: String,
    #[serde(rename = "type")]
    pub knowledge_type: String,
    pub content: String,
    pub source_uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_locator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_sha256: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<DateTime<Utc>>,
    pub verification_status: VerificationStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification_layers: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verifier: Option<Verifier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub confidence: Option<f64>,
    pub lifecycle: KnowledgeLifecycle,
    pub version: u32,
    pub sensitivity: Sensitivity,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supersedes: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conflicts_with: Option<String>,
}

impl KnowledgeItem {
    /// 新建一条知识条目，初始为 `candidate`、未核验。
    pub fn new(
        person_id: impl Into<String>,
        knowledge_id: impl Into<String>,
        title: impl Into<String>,
        knowledge_type: impl Into<String>,
        content: impl Into<String>,
        source_uri: impl Into<String>,
    ) -> Result<Self, KnowledgeItemError> {
        let person_id = person_id.into();
        let knowledge_id = knowledge_id.into();
        let title = title.into();
        let knowledge_type = knowledge_type.into();
        let content = content.into();
        let source_uri = source_uri.into();

        if knowledge_id.trim().is_empty() {
            return Err(KnowledgeItemError::EmptyKnowledgeId);
        }
        if person_id.trim().is_empty() {
            return Err(KnowledgeItemError::EmptyPersonId);
        }
        if title.trim().is_empty() {
            return Err(KnowledgeItemError::EmptyTitle);
        }
        if knowledge_type.trim().is_empty() {
            return Err(KnowledgeItemError::EmptyType);
        }
        if content.trim().is_empty() {
            return Err(KnowledgeItemError::EmptyContent);
        }
        if source_uri.trim().is_empty() {
            return Err(KnowledgeItemError::EmptySourceUri);
        }

        let now = Utc::now();
        Ok(Self {
            knowledge_id,
            person_id,
            title,
            knowledge_type,
            content,
            source_uri,
            source_locator: None,
            source_sha256: None,
            created_at: now,
            updated_at: now,
            valid_from: None,
            valid_until: None,
            verification_status: VerificationStatus::Unverified,
            verification_layers: None,
            verifier: None,
            verified_at: None,
            confidence: None,
            lifecycle: KnowledgeLifecycle::Candidate,
            version: 1,
            sensitivity: Sensitivity::Normal,
            supersedes: None,
            conflicts_with: None,
        })
    }

    /// 是否必须经过人工裁决。
    ///
    /// 依据 `kernel.md` §2.7.4：`sensitivity` 为高是 L3 的规则化触发条件之一。
    pub fn requires_human_review(&self) -> bool {
        self.sensitivity == Sensitivity::High
    }

    /// 推进到下一个生命周期状态。
    ///
    /// 非法转移会被拒绝并保持原状态不变。
    pub fn transition_to(&mut self, next: KnowledgeLifecycle) -> Result<(), KnowledgeTransitionError> {
        if !self.lifecycle.can_transition_to(next) {
            return Err(KnowledgeTransitionError {
                from: self.lifecycle,
                to: next,
            });
        }
        self.lifecycle = next;
        self.updated_at = Utc::now();
        Ok(())
    }

    /// 记录一次核验结果。
    ///
    /// 处置动作与生命周期同步推进：生效、驳回、退回候选各自落到对应状态；
    /// 转人工复核时停在 `validating` 等 L3 裁决。
    pub fn apply_verification(&mut self, outcome: &VerificationOutcome) -> Result<(), KnowledgeItemError> {
        if self.lifecycle != KnowledgeLifecycle::Validating {
            return Err(KnowledgeItemError::UnexpectedLifecycle {
                current: self.lifecycle,
            });
        }

        self.verification_status = outcome.decision.verification_status();
        self.verification_layers = Some(outcome.summary());
        self.confidence = outcome.confidence;
        self.verified_at = Some(Utc::now());
        self.verifier = Some(if outcome.layers.iter().any(|record| {
            record.layer == super::verification::VerificationLayer::L2
                && record.outcome != super::verification::LayerOutcome::Skipped
        }) {
            Verifier::Model
        } else {
            Verifier::Deterministic
        });
        self.updated_at = Utc::now();

        let next = match outcome.decision {
            super::verification::VerificationDecision::Activate => KnowledgeLifecycle::Active,
            super::verification::VerificationDecision::Reject => KnowledgeLifecycle::Rejected,
            super::verification::VerificationDecision::ReturnToCandidate => {
                KnowledgeLifecycle::Candidate
            }
            // 待人工裁决：停在核验中，等 L3 出结论。
            super::verification::VerificationDecision::FlagForReview => return Ok(()),
        };
        self.transition_to(next)?;
        Ok(())
    }

    /// 记录人工裁决结果（L3）。
    pub fn record_human_review(
        &mut self,
        approved: bool,
        editor_id: Option<&str>,
    ) -> Result<(), KnowledgeItemError> {
        if self.lifecycle != KnowledgeLifecycle::Validating {
            return Err(KnowledgeItemError::UnexpectedLifecycle {
                current: self.lifecycle,
            });
        }

        self.verifier = Some(match editor_id {
            Some(editor_id) if !editor_id.trim().is_empty() => {
                Verifier::HumanBy(editor_id.to_string())
            }
            _ => Verifier::Human,
        });
        self.verified_at = Some(Utc::now());
        self.updated_at = Utc::now();

        if approved {
            self.verification_status = VerificationStatus::Passed;
            self.transition_to(KnowledgeLifecycle::Active)?;
        } else {
            self.verification_status = VerificationStatus::Rejected;
            self.transition_to(KnowledgeLifecycle::Rejected)?;
        }
        Ok(())
    }
}

/// 知识切片。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeChunk {
    pub chunk_id: String,
    pub knowledge_id: String,
    pub seq: u32,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_offset: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token_count: Option<u32>,
}

impl KnowledgeChunk {
    /// 新建一条切片。
    pub fn new(
        chunk_id: impl Into<String>,
        knowledge_id: impl Into<String>,
        seq: u32,
        content: impl Into<String>,
        start_offset: Option<u64>,
        end_offset: Option<u64>,
    ) -> Result<Self, KnowledgeItemError> {
        let chunk_id = chunk_id.into();
        let knowledge_id = knowledge_id.into();
        let content = content.into();

        if chunk_id.trim().is_empty() {
            return Err(KnowledgeItemError::EmptyChunkId);
        }
        if knowledge_id.trim().is_empty() {
            return Err(KnowledgeItemError::EmptyChunkKnowledgeId);
        }
        if content.trim().is_empty() {
            return Err(KnowledgeItemError::EmptyChunkContent);
        }
        if let (Some(start), Some(end)) = (start_offset, end_offset) {
            if end < start {
                return Err(KnowledgeItemError::InvertedChunkOffsets);
            }
        }

        Ok(Self {
            chunk_id,
            knowledge_id,
            seq,
            content,
            start_offset,
            end_offset,
            token_count: None,
        })
    }

    /// 切片是否可回溯到原文位置。
    ///
    /// 这是 L0 核验「chunk 可回溯到原文 span」的判据。
    pub fn is_traceable(&self) -> bool {
        match (self.start_offset, self.end_offset) {
            (Some(start), Some(end)) => end >= start,
            _ => false,
        }
    }
}

/// 知识来源。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeSource {
    pub source_id: String,
    pub knowledge_id: String,
    pub uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    pub imported_at: DateTime<Utc>,
}

impl KnowledgeSource {
    /// 新建一条来源记录。
    pub fn new(
        source_id: impl Into<String>,
        knowledge_id: impl Into<String>,
        uri: impl Into<String>,
        locator: Option<String>,
        title: Option<String>,
        sha256: Option<String>,
    ) -> Self {
        Self {
            source_id: source_id.into(),
            knowledge_id: knowledge_id.into(),
            uri: uri.into(),
            locator,
            title,
            sha256,
            imported_at: Utc::now(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::verification::{
        verify, DeterministicChecks, SemanticOutcome, SemanticVerdict, StructuralChecks,
        VerificationDecision,
    };

    fn 条目() -> KnowledgeItem {
        KnowledgeItem::new(
            "person-1",
            "k-1",
            "标题",
            "note",
            "正文内容",
            "file:///a.md",
        )
        .unwrap()
    }

    #[test]
    fn 新建条目落在候选态且未核验() {
        let item = 条目();
        assert_eq!(item.lifecycle, KnowledgeLifecycle::Candidate);
        assert_eq!(item.verification_status, VerificationStatus::Unverified);
        assert_eq!(item.version, 1);
        assert_eq!(item.sensitivity, Sensitivity::Normal);
        assert!(item.confidence.is_none());
    }

    #[test]
    fn 空字段被拒绝() {
        assert_eq!(
            KnowledgeItem::new("p", "", "t", "note", "c", "u").unwrap_err(),
            KnowledgeItemError::EmptyKnowledgeId
        );
        assert_eq!(
            KnowledgeItem::new("", "k", "t", "note", "c", "u").unwrap_err(),
            KnowledgeItemError::EmptyPersonId
        );
        assert_eq!(
            KnowledgeItem::new("p", "k", " ", "note", "c", "u").unwrap_err(),
            KnowledgeItemError::EmptyTitle
        );
        assert_eq!(
            KnowledgeItem::new("p", "k", "t", "note", " ", "u").unwrap_err(),
            KnowledgeItemError::EmptyContent
        );
        assert_eq!(
            KnowledgeItem::new("p", "k", "t", "note", "c", "").unwrap_err(),
            KnowledgeItemError::EmptySourceUri
        );
    }

    #[test]
    fn 类型字段序列化为文档约定的名称() {
        let json = serde_json::to_value(条目()).unwrap();
        assert_eq!(json.get("type").unwrap(), "note");
        assert!(json.get("knowledge_type").is_none());
    }

    #[test]
    fn 高敏感条目要求人工裁决() {
        let mut item = 条目();
        assert!(!item.requires_human_review());
        item.sensitivity = Sensitivity::High;
        assert!(item.requires_human_review());
    }

    #[test]
    fn 核验通过后条目生效并写入核验摘要() {
        let mut item = 条目();
        item.transition_to(KnowledgeLifecycle::Validating).unwrap();

        let outcome = verify(
            &DeterministicChecks::all_passed(),
            &StructuralChecks::all_passed(),
            None,
            false,
        );
        item.apply_verification(&outcome).unwrap();

        assert_eq!(item.lifecycle, KnowledgeLifecycle::Active);
        assert_eq!(item.verification_status, VerificationStatus::Passed);
        assert_eq!(item.verification_layers.as_deref(), Some("L0:pass,L1:pass,L2:skip,L3:n/a"));
        assert_eq!(item.verifier, Some(Verifier::Deterministic));
        assert!(item.verified_at.is_some());
    }

    #[test]
    fn 核验驳回后条目进入终态() {
        let mut item = 条目();
        item.transition_to(KnowledgeLifecycle::Validating).unwrap();

        let mut deterministic = DeterministicChecks::all_passed();
        deterministic.sha256_matches = false;
        let outcome = verify(&deterministic, &StructuralChecks::all_passed(), None, false);
        item.apply_verification(&outcome).unwrap();

        assert_eq!(item.lifecycle, KnowledgeLifecycle::Rejected);
        assert_eq!(item.verification_status, VerificationStatus::Rejected);
        assert!(item.lifecycle.is_terminal());
    }

    #[test]
    fn 结构核验不过退回候选() {
        let mut item = 条目();
        item.transition_to(KnowledgeLifecycle::Validating).unwrap();

        let mut structural = StructuralChecks::all_passed();
        structural.metadata_complete = false;
        let outcome = verify(&DeterministicChecks::all_passed(), &structural, None, false);
        item.apply_verification(&outcome).unwrap();

        assert_eq!(item.lifecycle, KnowledgeLifecycle::Candidate);
        assert_eq!(item.verification_status, VerificationStatus::Unverified);
    }

    #[test]
    fn 转人工复核时停在核验中() {
        let mut item = 条目();
        item.transition_to(KnowledgeLifecycle::Validating).unwrap();

        let outcome = verify(
            &DeterministicChecks::all_passed(),
            &StructuralChecks::all_passed(),
            Some(SemanticOutcome {
                verdict: SemanticVerdict::Inconsistent,
                confidence: None,
            }),
            false,
        );
        item.apply_verification(&outcome).unwrap();

        assert_eq!(item.lifecycle, KnowledgeLifecycle::Validating);
        assert_eq!(item.verification_status, VerificationStatus::Flagged);
        assert_eq!(outcome.decision, VerificationDecision::FlagForReview);
    }

    #[test]
    fn 人工裁决后条目生效或驳回() {
        let mut item = 条目();
        item.transition_to(KnowledgeLifecycle::Validating).unwrap();
        item.record_human_review(true, Some("editor-1")).unwrap();
        assert_eq!(item.lifecycle, KnowledgeLifecycle::Active);
        assert_eq!(item.verifier, Some(Verifier::HumanBy("editor-1".to_string())));

        let mut item = 条目();
        item.transition_to(KnowledgeLifecycle::Validating).unwrap();
        item.record_human_review(false, None).unwrap();
        assert_eq!(item.lifecycle, KnowledgeLifecycle::Rejected);
        assert_eq!(item.verifier, Some(Verifier::Human));
    }

    #[test]
    fn 未进入核验态不接受核验结果() {
        let mut item = 条目();
        let outcome = verify(
            &DeterministicChecks::all_passed(),
            &StructuralChecks::all_passed(),
            None,
            false,
        );
        assert!(matches!(
            item.apply_verification(&outcome),
            Err(KnowledgeItemError::UnexpectedLifecycle { .. })
        ));
    }

    #[test]
    fn 非法流转不改变状态() {
        let mut item = 条目();
        assert!(item.transition_to(KnowledgeLifecycle::Active).is_err());
        assert_eq!(item.lifecycle, KnowledgeLifecycle::Candidate);
    }

    #[test]
    fn 切片需要可回溯的起止位置() {
        let chunk = KnowledgeChunk::new("c-1", "k-1", 0, "内容", Some(0), Some(10)).unwrap();
        assert!(chunk.is_traceable());

        let chunk = KnowledgeChunk::new("c-1", "k-1", 0, "内容", None, None).unwrap();
        assert!(!chunk.is_traceable(), "没有位置信息的切片不可回溯");

        assert_eq!(
            KnowledgeChunk::new("c-1", "k-1", 0, "内容", Some(10), Some(2)).unwrap_err(),
            KnowledgeItemError::InvertedChunkOffsets
        );
    }
}
