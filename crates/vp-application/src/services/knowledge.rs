//! 知识编排服务。
//!
//! 应用层通过仓储接口协调知识的导入、检索与治理，
//! 并**不直接依赖具体存储实现**（`kernel.md` §8.1 约束 3）。

use vp_domain::knowledge::{KnowledgeFilter, KnowledgeItem, KnowledgeItemError, SearchHit};
use vp_domain::ports::{KnowledgeRepository, KnowledgeSearchRepository, RepositoryError};
use vp_knowledge_runtime::{
    ImportOutcome, ImportRequest, KnowledgeError as RuntimeError, KnowledgeRuntime,
};

/// 知识编排错误。
#[derive(Debug, thiserror::Error)]
pub enum KnowledgeError {
    #[error("知识运行时错误：{0}")]
    Runtime(#[from] RuntimeError),

    #[error("仓储错误：{0}")]
    Repository(#[from] RepositoryError),

    #[error("找不到知识条目：{0}")]
    NotFound(String),

    #[error("知识条目不合法：{0}")]
    InvalidItem(#[from] KnowledgeItemError),
}

/// 知识编排服务。
pub struct KnowledgeService<'a> {
    knowledge: &'a dyn KnowledgeRepository,
    search: &'a dyn KnowledgeSearchRepository,
}

impl<'a> KnowledgeService<'a> {
    pub fn new(
        knowledge: &'a dyn KnowledgeRepository,
        search: &'a dyn KnowledgeSearchRepository,
    ) -> Self {
        Self { knowledge, search }
    }

    /// 知识运行时。
    fn runtime(&self) -> KnowledgeRuntime<'_> {
        KnowledgeRuntime::new(self.knowledge, self.search)
    }

    /// 导入一份资料：清洗、切块、核验、入库并建索引。
    pub fn import(&self, request: ImportRequest) -> Result<ImportOutcome, KnowledgeError> {
        Ok(self.runtime().import(request)?)
    }

    /// 列出知识条目。
    pub fn list(
        &self,
        person_id: &str,
        filter: &KnowledgeFilter,
    ) -> Result<Vec<KnowledgeItem>, KnowledgeError> {
        Ok(self.knowledge.list_items(person_id, filter)?)
    }

    /// 检索知识，默认只取生效且核验通过的条目。
    pub fn retrieve(
        &self,
        person_id: &str,
        text: &str,
        limit: usize,
    ) -> Result<Vec<SearchHit>, KnowledgeError> {
        Ok(self.runtime().retrieve(person_id, text, limit)?)
    }

    /// 删除知识条目，并重建索引。
    pub fn remove(&self, knowledge_id: &str) -> Result<(), KnowledgeError> {
        let item = self
            .knowledge
            .load_item(knowledge_id)?
            .ok_or_else(|| KnowledgeError::NotFound(knowledge_id.to_string()))?;
        self.knowledge.delete_item(knowledge_id)?;
        self.runtime().reindex(&item.person_id)?;
        Ok(())
    }

    /// 人工裁决待复核条目（L3）。
    ///
    /// 通过则条目生效，不通过则驳回；裁决结果写进核验人与核验时间。
    pub fn human_review(
        &self,
        knowledge_id: &str,
        approved: bool,
        editor_id: &str,
    ) -> Result<KnowledgeItem, KnowledgeError> {
        let mut item = self
            .knowledge
            .load_item(knowledge_id)?
            .ok_or_else(|| KnowledgeError::NotFound(knowledge_id.to_string()))?;
        item.record_human_review(approved, Some(editor_id))?;
        self.knowledge.save_item(&item)?;
        Ok(item)
    }

    /// 重建某个数字人的全文索引。
    pub fn reindex(&self, person_id: &str) -> Result<(), KnowledgeError> {
        self.runtime().reindex(person_id)?;
        Ok(())
    }
}
