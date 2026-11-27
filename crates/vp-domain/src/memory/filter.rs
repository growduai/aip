//! 记忆条目的查询过滤条件。

use super::kind::MemoryKind;
use super::status::MemoryStatus;

/// 记忆条目过滤条件。
///
/// 所有条件都可为空，为空表示不按该维度过滤。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryFilter {
    /// 记忆类型。
    pub memory_type: Option<MemoryKind>,
    /// 记忆状态。
    pub status: Option<MemoryStatus>,
    /// 最多返回多少条。
    pub limit: Option<usize>,
}

impl MemoryFilter {
    /// 不带任何条件的过滤器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 按记忆类型过滤。
    pub fn with_type(mut self, memory_type: MemoryKind) -> Self {
        self.memory_type = Some(memory_type);
        self
    }

    /// 按记忆状态过滤。
    pub fn with_status(mut self, status: MemoryStatus) -> Self {
        self.status = Some(status);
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
        let filter = MemoryFilter::new();
        assert_eq!(filter.memory_type, None);
        assert_eq!(filter.status, None);
        assert_eq!(filter.limit, None);
    }

    #[test]
    fn 链式设置互不覆盖() {
        let filter = MemoryFilter::new()
            .with_type(MemoryKind::Preference)
            .with_status(MemoryStatus::Confirmed)
            .with_limit(5);

        assert_eq!(filter.memory_type, Some(MemoryKind::Preference));
        assert_eq!(filter.status, Some(MemoryStatus::Confirmed));
        assert_eq!(filter.limit, Some(5));
    }
}
