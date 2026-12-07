//! 知识检索的条件与命中。
//!
//! 依据 `docs/kernel.md` §2.7.6：第一阶段检索用 SQLite FTS5、元数据过滤、
//! 关键词匹配与来源追踪。

use serde::{Deserialize, Serialize};

use super::lifecycle::KnowledgeLifecycle;
use super::verification::VerificationStatus;

/// 默认返回条数。
pub const DEFAULT_SEARCH_LIMIT: usize = 10;

/// 检索条件。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchQuery {
    /// 检索范围：只在这个数字人的知识里找。
    pub person_id: String,
    /// 检索词。
    pub text: String,
    /// 生命周期过滤。
    pub lifecycle: Option<KnowledgeLifecycle>,
    /// 核验状态过滤。
    pub verification_status: Option<VerificationStatus>,
    /// 知识分类范围：只取这些分类的条目。空表示不限制。
    pub knowledge_types: Vec<String>,
    /// 最多返回多少条。
    pub limit: usize,
}

impl SearchQuery {
    /// 不带过滤条件的检索。
    pub fn new(person_id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            person_id: person_id.into(),
            text: text.into(),
            lifecycle: None,
            verification_status: None,
            knowledge_types: Vec::new(),
            limit: DEFAULT_SEARCH_LIMIT,
        }
    }

    /// 限定只检索这些知识分类。
    ///
    /// 没给范围就是什么都不限——用户没选，系统不该替他划边界。
    pub fn with_knowledge_types(mut self, types: Vec<String>) -> Self {
        self.knowledge_types = types;
        self
    }

    /// 对话检索的默认口径：只取生效且核验通过的条目。
    ///
    /// 未生效或未核验的内容不进对话上下文——没核验过的内容可能不准确，
    /// 宁可少答也不能拿不准的内容作答。
    pub fn for_retrieval(person_id: impl Into<String>, text: impl Into<String>) -> Self {
        Self::new(person_id, text)
            .with_lifecycle(KnowledgeLifecycle::Active)
            .with_verification_status(VerificationStatus::Passed)
    }

    /// 按生命周期过滤。
    pub fn with_lifecycle(mut self, lifecycle: KnowledgeLifecycle) -> Self {
        self.lifecycle = Some(lifecycle);
        self
    }

    /// 按核验状态过滤。
    pub fn with_verification_status(mut self, status: VerificationStatus) -> Self {
        self.verification_status = Some(status);
        self
    }

    /// 限制返回条数。
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit;
        self
    }
}

/// 检索命中。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    /// 命中的切片标识。
    pub chunk_id: String,
    /// 命中的知识条目标识。
    pub knowledge_id: String,
    /// 条目标题。
    pub title: String,
    /// 切片内容。
    pub content: String,
    /// 切片在条目内的序号。
    pub seq: u32,
    /// 来源位置——回答要能指回原文。
    pub source_uri: String,
    /// 来源内的具体定位。
    pub source_locator: Option<String>,
    /// 来源内容的校验和。
    pub source_sha256: Option<String>,
    /// 相关度，越大越相关。
    ///
    /// 走子串兜底时没有相关度，记 0。
    pub score: f64,
    /// 这条命中来自哪一类知识。
    pub knowledge_type: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 新建的检索条件不带过滤() {
        let query = SearchQuery::new("p-1", "所有权");
        assert_eq!(query.person_id, "p-1");
        assert_eq!(query.text, "所有权");
        assert_eq!(query.lifecycle, None);
        assert_eq!(query.verification_status, None);
        assert_eq!(query.limit, DEFAULT_SEARCH_LIMIT);
    }

    #[test]
    fn 对话检索只取生效且核验通过的条目() {
        let query = SearchQuery::for_retrieval("p-1", "所有权");
        assert_eq!(query.lifecycle, Some(KnowledgeLifecycle::Active));
        assert_eq!(
            query.verification_status,
            Some(VerificationStatus::Passed)
        );
    }

    #[test]
    fn 链式设置互不覆盖() {
        let query = SearchQuery::new("p-1", "所有权")
            .with_lifecycle(KnowledgeLifecycle::Archived)
            .with_verification_status(VerificationStatus::Rejected)
            .with_limit(3);

        assert_eq!(query.lifecycle, Some(KnowledgeLifecycle::Archived));
        assert_eq!(
            query.verification_status,
            Some(VerificationStatus::Rejected)
        );
        assert_eq!(query.limit, 3);
    }
}
