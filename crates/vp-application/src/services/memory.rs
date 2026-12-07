//! 记忆编排服务。
//!
//! 应用层通过仓储接口协调记忆的候选、确认与治理动作，
//! 并**不直接依赖具体存储实现**（`docs/kernel.md` §8.1 约束 3）。
//!
//! 候选与确认是两条分开的路：自动提取只产出待确认候选，
//! 写入长期记忆必须由人工确认（`docs/kernel.md` §2.2.5）。

use vp_domain::conversation::Message;
use vp_domain::memory::{MemoryEvent, MemoryFilter, MemoryItem, MemoryKind, MemorySource};
use vp_domain::ports::{MemoryRepository, RepositoryError};
use vp_memory_runtime::{
    MemoryConflict, MemoryError as RuntimeError, MemoryExtraction, MemoryProposal, MemoryRuntime,
};

/// 记忆编排错误。
#[derive(Debug, thiserror::Error)]
pub enum MemoryError {
    #[error("记忆运行时错误：{0}")]
    Runtime(#[from] RuntimeError),

    #[error("仓储错误：{0}")]
    Repository(#[from] RepositoryError),
}

/// 记忆编排服务。
pub struct MemoryService<'a> {
    memory: &'a dyn MemoryRepository,
}

impl<'a> MemoryService<'a> {
    pub fn new(memory: &'a dyn MemoryRepository) -> Self {
        Self { memory }
    }

    /// 记忆运行时。
    fn runtime(&self) -> MemoryRuntime<'_> {
        MemoryRuntime::new(self.memory)
    }

    /// 列出记忆条目。
    pub fn list(
        &self,
        person_id: &str,
        filter: &MemoryFilter,
    ) -> Result<Vec<MemoryItem>, MemoryError> {
        Ok(self.memory.list_items(person_id, filter)?)
    }

    /// 生成记忆候选。
    pub fn propose(&self, proposal: MemoryProposal) -> Result<MemoryItem, MemoryError> {
        Ok(self.runtime().propose(proposal)?)
    }

    /// 人工确认候选，写入长期记忆。
    pub fn confirm(&self, memory_id: &str, confirmed_by: &str) -> Result<MemoryItem, MemoryError> {
        Ok(self.runtime().confirm(memory_id, confirmed_by)?)
    }

    /// 拒绝候选。
    pub fn reject(&self, memory_id: &str, actor: &str) -> Result<(), MemoryError> {
        self.runtime().reject(memory_id, actor)?;
        Ok(())
    }

    /// 修订记忆内容。
    pub fn revise(
        &self,
        memory_id: &str,
        content: &str,
        actor: &str,
    ) -> Result<MemoryItem, MemoryError> {
        Ok(self.runtime().revise(memory_id, content, actor)?)
    }

    /// 标记记忆失效。
    pub fn expire(&self, memory_id: &str, actor: &str) -> Result<(), MemoryError> {
        self.runtime().expire(memory_id, actor)?;
        Ok(())
    }

    /// 删除一条记忆。
    ///
    /// 删除落在「已失效」状态上并留一条删除事件，条目行留着——
    /// 硬删会把事件与来源级联清掉，留不下「谁在什么时候删的」。
    pub fn delete(&self, memory_id: &str, actor: &str) -> Result<MemoryItem, MemoryError> {
        Ok(self.runtime().delete(memory_id, actor)?)
    }

    /// 合并记忆。
    pub fn merge(&self, memory_id: &str, into_id: &str, actor: &str) -> Result<(), MemoryError> {
        self.runtime().merge(memory_id, into_id, actor)?;
        Ok(())
    }

    /// 找出互相矛盾的记忆候选对。
    ///
    /// 只做召回，判定权归人：系统不自动改写也不自动删除任何记忆。
    pub fn detect_conflicts(&self, person_id: &str) -> Result<Vec<MemoryConflict>, MemoryError> {
        Ok(self.runtime().detect_conflicts(person_id)?)
    }

    /// 裁决一对冲突：保留 keep_id，处置另一条。
    pub fn resolve_conflict(
        &self,
        keep_id: &str,
        drop_id: &str,
        actor: &str,
    ) -> Result<(), MemoryError> {
        self.runtime().resolve_conflict(keep_id, drop_id, actor)?;
        Ok(())
    }

    /// 选出进入上下文的记忆：只取已确认的。
    pub fn select(
        &self,
        person_id: &str,
        types: &[MemoryKind],
        limit: usize,
    ) -> Result<Vec<MemoryItem>, MemoryError> {
        Ok(self.runtime().select(person_id, types, limit)?)
    }

    /// 读取记忆事件。
    pub fn events(&self, memory_id: &str) -> Result<Vec<MemoryEvent>, MemoryError> {
        Ok(self.memory.list_events(memory_id)?)
    }

    /// 读取记忆来源。
    pub fn sources(&self, memory_id: &str) -> Result<Vec<MemorySource>, MemoryError> {
        Ok(self.memory.list_sources(memory_id)?)
    }

    /// 从一段会话里提取记忆候选。
    ///
    /// 依据 `docs/kernel.md` §2.2.5：自动提取只产出待确认候选，
    /// 进长期记忆仍然要人工确认。
    pub fn 从消息提取(
        &self,
        person_id: &str,
        messages: &[Message],
    ) -> Result<Vec<MemoryExtraction>, MemoryError> {
        Ok(self.runtime().从消息提取(person_id, messages)?)
    }
}
