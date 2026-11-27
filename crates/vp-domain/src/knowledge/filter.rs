//! 知识条目的查询过滤条件。
//!
//! 过滤条件是存储层与调用方之间的共同词汇：调用方描述「要哪一批条目」，
//! 存储层决定怎么取，不把 SQL 细节泄漏到领域层。

use super::lifecycle::KnowledgeLifecycle;
use super::verification::VerificationStatus;

/// 知识条目过滤条件。
///
/// 所有条件都可为空，为空表示不按该维度过滤。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnowledgeFilter {
    /// 生命周期状态。
    pub lifecycle: Option<KnowledgeLifecycle>,
    /// 核验状态。
    pub verification_status: Option<VerificationStatus>,
    /// 知识类型。
    pub knowledge_type: Option<String>,
    /// 最多返回多少条。
    pub limit: Option<usize>,
}

impl KnowledgeFilter {
    /// 不带任何条件的过滤器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 按生命周期状态过滤。
    pub fn with_lifecycle(mut self, lifecycle: KnowledgeLifecycle) -> Self {
        self.lifecycle = Some(lifecycle);
        self
    }

    /// 按核验状态过滤。
    pub fn with_verification_status(mut self, status: VerificationStatus) -> Self {
        self.verification_status = Some(status);
        self
    }

    /// 按知识类型过滤。
    pub fn with_type(mut self, knowledge_type: impl Into<String>) -> Self {
        self.knowledge_type = Some(knowledge_type.into());
        self
    }

    /// 限制返回条数。
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = Some(limit);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 默认过滤器不过滤任何维度() {
        let filter = KnowledgeFilter::new();
        assert_eq!(filter.lifecycle, None);
        assert_eq!(filter.verification_status, None);
        assert_eq!(filter.knowledge_type, None);
        assert_eq!(filter.limit, None);
    }

    #[test]
    fn 链式设置互不覆盖() {
        let filter = KnowledgeFilter::new()
            .with_lifecycle(KnowledgeLifecycle::Active)
            .with_verification_status(VerificationStatus::Passed)
            .with_type("技术笔记")
            .with_limit(5);

        assert_eq!(filter.lifecycle, Some(KnowledgeLifecycle::Active));
        assert_eq!(
            filter.verification_status,
            Some(VerificationStatus::Passed)
        );
        assert_eq!(filter.knowledge_type.as_deref(), Some("技术笔记"));
        assert_eq!(filter.limit, Some(5));
    }
}
