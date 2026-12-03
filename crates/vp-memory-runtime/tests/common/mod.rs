//! 记忆运行时的测试替身。
//!
//! 这里刻意不依赖任何存储实现：记忆运行时只认 `vp_domain::ports` 里的
//! 仓储接口，换成任何实现都应当能工作。

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use vp_domain::memory::{
    MemoryEvent, MemoryFilter, MemoryItem, MemorySource,
};
use vp_domain::ports::{MemoryRepository, RepositoryError};

/// 内存记忆仓储。
pub struct 假记忆仓储 {
    条目: RefCell<BTreeMap<String, MemoryItem>>,
    事件: RefCell<Vec<MemoryEvent>>,
    来源: RefCell<BTreeMap<String, Vec<MemorySource>>>,
}

impl 假记忆仓储 {
    pub fn new() -> Self {
        Self {
            条目: RefCell::new(BTreeMap::new()),
            事件: RefCell::new(Vec::new()),
            来源: RefCell::new(BTreeMap::new()),
        }
    }

    /// 全部事件。
    pub fn 事件列表(&self) -> Vec<MemoryEvent> {
        self.事件.borrow().clone()
    }
}

impl Default for 假记忆仓储 {
    fn default() -> Self {
        Self::new()
    }
}

impl MemoryRepository for 假记忆仓储 {
    fn save_item(&self, item: &MemoryItem) -> Result<(), RepositoryError> {
        self.条目
            .borrow_mut()
            .insert(item.memory_id.clone(), item.clone());
        Ok(())
    }

    fn load_item(&self, memory_id: &str) -> Result<Option<MemoryItem>, RepositoryError> {
        Ok(self.条目.borrow().get(memory_id).cloned())
    }

    fn list_items(
        &self,
        person_id: &str,
        filter: &MemoryFilter,
    ) -> Result<Vec<MemoryItem>, RepositoryError> {
        let mut items: Vec<MemoryItem> = self
            .条目
            .borrow()
            .values()
            .filter(|item| item.person_id == person_id)
            .filter(|item| {
                filter
                    .memory_type
                    .map(|kind| item.memory_type == kind)
                    .unwrap_or(true)
            })
            .filter(|item| {
                filter
                    .status
                    .map(|status| item.status == status)
                    .unwrap_or(true)
            })
            .cloned()
            .collect();
        items.sort_by_key(|item| std::cmp::Reverse(item.updated_at));
        if let Some(limit) = filter.limit {
            items.truncate(limit);
        }
        Ok(items)
    }

    fn delete_item(&self, memory_id: &str) -> Result<(), RepositoryError> {
        self.条目.borrow_mut().remove(memory_id);
        self.来源.borrow_mut().remove(memory_id);
        Ok(())
    }

    fn append_event(&self, event: &MemoryEvent) -> Result<(), RepositoryError> {
        self.事件.borrow_mut().push(event.clone());
        Ok(())
    }

    fn list_events(&self, memory_id: &str) -> Result<Vec<MemoryEvent>, RepositoryError> {
        Ok(self
            .事件
            .borrow()
            .iter()
            .filter(|event| event.memory_id == memory_id)
            .cloned()
            .collect())
    }

    fn save_source(&self, source: &MemorySource) -> Result<(), RepositoryError> {
        self.来源
            .borrow_mut()
            .entry(source.memory_id.clone())
            .or_default()
            .push(source.clone());
        Ok(())
    }

    fn list_sources(&self, memory_id: &str) -> Result<Vec<MemorySource>, RepositoryError> {
        Ok(self
            .来源
            .borrow()
            .get(memory_id)
            .cloned()
            .unwrap_or_default())
    }
}
