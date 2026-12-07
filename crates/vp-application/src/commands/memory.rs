//! 记忆命令：记忆的提议、确认、治理与冲突处理。
//!
//! 记忆相关的 JSON 字段沿用领域模型的 snake_case。
//!
//! 写入长期记忆必须带确认人（`docs/kernel.md` §2.2.5）：
//! 确认命令拿不到确认人就会失败，前端也不该把这条路走通。
//!
//! 依赖走仓储接口——具体实现由桌面壳这个组合根注入
//! （`docs/kernel.md` §8.1 约束 3）。

use serde::{Deserialize, Serialize};
use vp_domain::memory::{MemoryEvent, MemoryItem, MemoryKind, MemorySource};
use vp_domain::ports::{MemoryRepository, RepositoryError};
use vp_memory_runtime::{MemoryProposal, MemoryTriage};

use crate::services::memory::{MemoryError, MemoryService};

/// 默认操作人：本地用户在界面上做的动作。
const 默认操作人: &str = "user";

/// 记忆候选请求（来自前端）。
#[derive(Debug, Clone, Deserialize)]
pub struct ProposeMemoryRequest {
    /// 记忆类型（六类之一）。
    #[serde(rename = "type")]
    pub memory_type: MemoryKind,
    /// 记忆内容。
    pub content: String,
    /// 提取时给出的置信度。
    #[serde(default)]
    pub confidence: Option<f64>,
    /// 分类结果：`experience` 进记忆，`external_fact` 走知识库。
    #[serde(default)]
    pub triage: MemoryTriage,
    /// 来源类别。
    pub source_kind: String,
    /// 来源内的具体指向。
    #[serde(default)]
    pub source_reference: Option<String>,
}

/// 记忆冲突候选（前端展示用）。
#[derive(Debug, Clone, Serialize)]
pub struct MemoryConflictDto {
    /// 左侧记忆。
    pub left: MemoryItem,
    /// 右侧记忆。
    pub right: MemoryItem,
    /// 冲突种类：`polarity` 或 `value`。
    pub kind: String,
    /// 相似度。
    pub similarity: f64,
    /// 为什么判为冲突。
    pub note: String,
}

/// 记忆命令。
///
/// 只拿记忆仓储一个依赖：记忆这一摊事不牵涉别的仓储。
pub struct 记忆命令<'a> {
    memory: &'a dyn MemoryRepository,
    person_id: String,
}

impl<'a> 记忆命令<'a> {
    /// 造一个记忆命令。
    pub fn new(memory: &'a dyn MemoryRepository, person_id: &str) -> Self {
        Self {
            memory,
            person_id: person_id.to_string(),
        }
    }

    /// 记忆编排服务。
    fn service(&self) -> MemoryService<'a> {
        MemoryService::new(self.memory)
    }

    /// 列出当前数字人的全部记忆。
    pub fn 列出记忆(&self) -> Result<Vec<MemoryItem>, MemoryError> {
        self.service().list(&self.person_id, &Default::default())
    }

    /// 生成记忆候选。
    pub fn 提议记忆(&self, request: ProposeMemoryRequest) -> Result<MemoryItem, MemoryError> {
        self.service().propose(MemoryProposal {
            person_id: self.person_id.clone(),
            memory_type: request.memory_type,
            content: request.content,
            confidence: request.confidence,
            triage: request.triage,
            source: MemorySource {
                source_id: String::new(),
                memory_id: String::new(),
                kind: request.source_kind,
                reference: request.source_reference,
                occurred_at: None,
            },
        })
    }

    /// 人工确认记忆，写入长期记忆。
    pub fn 确认记忆(
        &self,
        memory_id: &str,
        confirmed_by: Option<&str>,
    ) -> Result<MemoryItem, MemoryError> {
        self.service().confirm(memory_id, confirmed_by.unwrap_or(默认操作人))
    }

    /// 拒绝记忆候选。
    pub fn 拒绝记忆(&self, memory_id: &str, actor: Option<&str>) -> Result<(), MemoryError> {
        self.service().reject(memory_id, actor.unwrap_or(默认操作人))
    }

    /// 修订记忆内容。
    pub fn 修订记忆(
        &self,
        memory_id: &str,
        content: &str,
        actor: Option<&str>,
    ) -> Result<MemoryItem, MemoryError> {
        self.service()
            .revise(memory_id, content, actor.unwrap_or(默认操作人))
    }

    /// 标记记忆失效。
    pub fn 失效记忆(&self, memory_id: &str, actor: Option<&str>) -> Result<(), MemoryError> {
        self.service().expire(memory_id, actor.unwrap_or(默认操作人))
    }

    /// 删除一条记忆。
    ///
    /// **删除落在「已失效」状态上，不物理删行**：记忆事件与来源对条目
    /// 是级联删除的（`migrations/001_initial.sql`），硬删会把
    /// 「谁在什么时候删的」一起抹掉。事件类型记 `deleted`，
    /// 跟「标记失效」的 `expired` 区分得开。
    pub fn 删除记忆(
        &self,
        memory_id: &str,
        actor: Option<&str>,
    ) -> Result<MemoryItem, MemoryError> {
        self.service().delete(memory_id, actor.unwrap_or(默认操作人))
    }

    /// 合并记忆：把一条记忆标记为被另一条取代。
    pub fn 合并记忆(
        &self,
        memory_id: &str,
        into_id: &str,
        actor: Option<&str>,
    ) -> Result<(), MemoryError> {
        self.service()
            .merge(memory_id, into_id, actor.unwrap_or(默认操作人))
    }

    /// 找出互相矛盾的记忆候选对。
    ///
    /// 只做召回：冲突判定权归人，系统不自动改写也不自动删除任何记忆。
    pub fn 检出冲突(&self) -> Result<Vec<MemoryConflictDto>, MemoryError> {
        let 冲突 = self.service().detect_conflicts(&self.person_id)?;
        let mut 结果 = Vec::with_capacity(冲突.len());
        for 命中 in 冲突 {
            let 左边 = self
                .memory
                .load_item(&命中.left_id)?
                .ok_or_else(|| RepositoryError::NotFound {
                    entity: "记忆",
                    id: 命中.left_id.clone(),
                })?;
            let 右边 = self
                .memory
                .load_item(&命中.right_id)?
                .ok_or_else(|| RepositoryError::NotFound {
                    entity: "记忆",
                    id: 命中.right_id.clone(),
                })?;
            结果.push(MemoryConflictDto {
                left: 左边,
                right: 右边,
                kind: 命中.kind.as_str().to_string(),
                similarity: 命中.similarity,
                note: 命中.note,
            });
        }
        Ok(结果)
    }

    /// 裁决一对冲突：保留 keep_id，处置另一条。
    pub fn 裁决冲突(
        &self,
        keep_id: &str,
        drop_id: &str,
        actor: Option<&str>,
    ) -> Result<(), MemoryError> {
        self.service()
            .resolve_conflict(keep_id, drop_id, actor.unwrap_or(默认操作人))
    }

    /// 读取记忆事件。
    pub fn 读取事件(&self, memory_id: &str) -> Result<Vec<MemoryEvent>, MemoryError> {
        self.service().events(memory_id)
    }

    /// 读取记忆来源。
    pub fn 读取来源(&self, memory_id: &str) -> Result<Vec<MemorySource>, MemoryError> {
        self.service().sources(memory_id)
    }
}
