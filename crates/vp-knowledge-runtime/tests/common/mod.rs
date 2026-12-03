//! 知识运行时的测试替身。
//!
//! 这里刻意不依赖任何存储实现：知识运行时只认 `vp_domain::ports` 里的
//! 仓储接口，换成任何实现都应当能工作。

#![allow(dead_code)]

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use vp_domain::knowledge::{
    KnowledgeChunk, KnowledgeFilter, KnowledgeItem, KnowledgeSnapshot, KnowledgeSource, SearchHit,
    SearchQuery,
};
use vp_domain::ports::{KnowledgeRepository, KnowledgeSearchRepository, RepositoryError};

/// 知识条目表。
pub type 条目表 = Rc<RefCell<BTreeMap<String, KnowledgeItem>>>;

/// 切片表。
pub type 切片表 = Rc<RefCell<BTreeMap<String, Vec<KnowledgeChunk>>>>;

/// 内存知识仓储。
pub struct 假知识仓储 {
    条目: 条目表,
    切片: 切片表,
    来源: RefCell<BTreeMap<String, Vec<KnowledgeSource>>>,
    快照: RefCell<BTreeMap<String, KnowledgeSnapshot>>,
}

impl 假知识仓储 {
    pub fn new() -> Self {
        Self {
            条目: Rc::new(RefCell::new(BTreeMap::new())),
            切片: Rc::new(RefCell::new(BTreeMap::new())),
            来源: RefCell::new(BTreeMap::new()),
            快照: RefCell::new(BTreeMap::new()),
        }
    }

    /// 取出条目表，交给检索替身共用。
    pub fn 条目表(&self) -> 条目表 {
        Rc::clone(&self.条目)
    }

    /// 取出切片表，交给检索替身共用。
    pub fn 切片表(&self) -> 切片表 {
        Rc::clone(&self.切片)
    }
}

impl Default for 假知识仓储 {
    fn default() -> Self {
        Self::new()
    }
}

impl KnowledgeRepository for 假知识仓储 {
    fn save_item(&self, item: &KnowledgeItem) -> Result<(), RepositoryError> {
        self.条目
            .borrow_mut()
            .insert(item.knowledge_id.clone(), item.clone());
        Ok(())
    }

    fn load_item(&self, knowledge_id: &str) -> Result<Option<KnowledgeItem>, RepositoryError> {
        Ok(self.条目.borrow().get(knowledge_id).cloned())
    }

    fn list_items(
        &self,
        person_id: &str,
        filter: &KnowledgeFilter,
    ) -> Result<Vec<KnowledgeItem>, RepositoryError> {
        let mut items: Vec<KnowledgeItem> = self
            .条目
            .borrow()
            .values()
            .filter(|item| item.person_id == person_id)
            .filter(|item| {
                filter
                    .lifecycle
                    .map(|lifecycle| item.lifecycle == lifecycle)
                    .unwrap_or(true)
            })
            .filter(|item| {
                filter
                    .verification_status
                    .map(|status| item.verification_status == status)
                    .unwrap_or(true)
            })
            .filter(|item| {
                filter
                    .knowledge_type
                    .as_ref()
                    .map(|kind| &item.knowledge_type == kind)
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

    fn delete_item(&self, knowledge_id: &str) -> Result<(), RepositoryError> {
        self.条目.borrow_mut().remove(knowledge_id);
        self.切片.borrow_mut().remove(knowledge_id);
        self.来源.borrow_mut().remove(knowledge_id);
        Ok(())
    }

    fn save_chunks(&self, chunks: &[KnowledgeChunk]) -> Result<(), RepositoryError> {
        for chunk in chunks {
            let mut table = self.切片.borrow_mut();
            let entry = table.entry(chunk.knowledge_id.clone()).or_default();
            entry.retain(|existing| existing.chunk_id != chunk.chunk_id);
            entry.push(chunk.clone());
        }
        Ok(())
    }

    fn list_chunks(&self, knowledge_id: &str) -> Result<Vec<KnowledgeChunk>, RepositoryError> {
        let mut chunks = self
            .切片
            .borrow()
            .get(knowledge_id)
            .cloned()
            .unwrap_or_default();
        chunks.sort_by_key(|chunk| chunk.seq);
        Ok(chunks)
    }

    fn save_source(&self, source: &KnowledgeSource) -> Result<(), RepositoryError> {
        self.来源
            .borrow_mut()
            .entry(source.knowledge_id.clone())
            .or_default()
            .push(source.clone());
        Ok(())
    }

    fn list_sources(&self, knowledge_id: &str) -> Result<Vec<KnowledgeSource>, RepositoryError> {
        Ok(self
            .来源
            .borrow()
            .get(knowledge_id)
            .cloned()
            .unwrap_or_default())
    }

    fn save_snapshot(&self, snapshot: &KnowledgeSnapshot) -> Result<(), RepositoryError> {
        self.快照
            .borrow_mut()
            .insert(snapshot.snapshot_id.clone(), snapshot.clone());
        Ok(())
    }

    fn load_snapshot(
        &self,
        snapshot_id: &str,
    ) -> Result<Option<KnowledgeSnapshot>, RepositoryError> {
        Ok(self.快照.borrow().get(snapshot_id).cloned())
    }
}

/// 内存检索仓储。
pub struct 假检索仓储 {
    条目: 条目表,
    切片: 切片表,
    重建次数: Cell<usize>,
}

impl 假检索仓储 {
    pub fn new(条目: 条目表, 切片: 切片表) -> Self {
        Self {
            条目,
            切片,
            重建次数: Cell::new(0),
        }
    }

    /// 索引被重建过几次。
    pub fn 重建次数(&self) -> usize {
        self.重建次数.get()
    }
}

impl KnowledgeSearchRepository for 假检索仓储 {
    fn rebuild_index(&self, _person_id: &str) -> Result<(), RepositoryError> {
        self.重建次数.set(self.重建次数.get() + 1);
        Ok(())
    }

    fn search(&self, query: &SearchQuery) -> Result<Vec<SearchHit>, RepositoryError> {
        let mut hits = Vec::new();

        for (knowledge_id, item) in self.条目.borrow().iter() {
            if item.person_id != query.person_id {
                continue;
            }
            if let Some(lifecycle) = query.lifecycle {
                if item.lifecycle != lifecycle {
                    continue;
                }
            }
            if let Some(status) = query.verification_status {
                if item.verification_status != status {
                    continue;
                }
            }

            let chunks = self.切片.borrow().get(knowledge_id).cloned().unwrap_or_default();
            for chunk in chunks {
                if !chunk.content.contains(&query.text) && !item.title.contains(&query.text) {
                    continue;
                }
                hits.push(SearchHit {
                    chunk_id: chunk.chunk_id.clone(),
                    knowledge_id: item.knowledge_id.clone(),
                    title: item.title.clone(),
                    content: chunk.content.clone(),
                    seq: chunk.seq,
                    source_uri: item.source_uri.clone(),
                    source_locator: item.source_locator.clone(),
                    source_sha256: item.source_sha256.clone(),
                    score: 1.0,
                    knowledge_type: item.knowledge_type.clone(),
                });
            }
        }

        hits.truncate(query.limit);
        Ok(hits)
    }
}
