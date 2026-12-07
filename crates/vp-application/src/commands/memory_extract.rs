//! 记忆提取命令：从一段会话里认出潜在记忆，落成待确认候选。
//!
//! 依据 `docs/kernel.md` §2.2.5：记忆的**自动提取**允许，**自动写入**必须经人工确认。
//! 这个命令只做前半截——把候选落成 `candidate` 状态的记忆条目；
//! 进不进长期记忆由人在记忆页上点「确认」决定。
//!
//! 依据 `docs/kernel.md` §2.2.2：可独立核验的外部事实归知识库，
//! 提取器遇到这类句子不产候选。
//!
//! 规则与理由写在 `docs/kernel.md` §2.2.6，实现住在
//! `vp_memory_runtime::extract`。
//!
//! 依赖走仓储接口——具体实现由桌面壳这个组合根注入
//! （`docs/kernel.md` §8.1 约束 3）。

use serde::Serialize;
use vp_domain::memory::MemoryItem;
use vp_domain::ports::{ConversationRepository, MemoryRepository};

use crate::services::memory::{MemoryError, MemoryService};

/// 提取出来的记忆候选。
///
/// 类型名与字段名保持英文：这是前后端之间的词汇
/// （`apps/desktop/contract/memory.json`），改名要连着改契约。
#[derive(Debug, Clone, Serialize)]
pub struct ExtractedMemoryCandidate {
    /// 候选条目本身：类型、置信度、状态都在里头。
    #[serde(flatten)]
    pub item: MemoryItem,
    /// 命中的提取规则名。
    pub rule: String,
    /// 来源消息标识：这条候选出自哪条消息。
    pub source_message_id: String,
}

/// 记忆提取命令。
///
/// 依赖两个仓储：会话仓储读消息，记忆仓储落候选。
pub struct 记忆提取命令<'a> {
    conversations: &'a dyn ConversationRepository,
    memory: &'a dyn MemoryRepository,
    person_id: String,
}

impl<'a> 记忆提取命令<'a> {
    /// 造一个记忆提取命令。
    pub fn new(
        conversations: &'a dyn ConversationRepository,
        memory: &'a dyn MemoryRepository,
        person_id: &str,
    ) -> Self {
        Self {
            conversations,
            memory,
            person_id: person_id.to_string(),
        }
    }

    /// 从一段会话提取记忆候选。
    ///
    /// 返回的每一条都落在待确认态：自动提取不写长期记忆。
    pub fn 从会话提取(
        &self,
        conversation_id: &str,
    ) -> Result<Vec<ExtractedMemoryCandidate>, MemoryError> {
        let 消息 = self.conversations.list_messages(conversation_id)?;
        let 提取 = MemoryService::new(self.memory).从消息提取(&self.person_id, &消息)?;

        Ok(提取
            .into_iter()
            .map(|一条| ExtractedMemoryCandidate {
                item: 一条.item,
                rule: 一条.rule,
                source_message_id: 一条.source_message_id,
            })
            .collect())
    }
}
