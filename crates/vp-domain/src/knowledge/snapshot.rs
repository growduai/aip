//! 知识快照。
//!
//! 依据 `docs/kernel.md` §2.3.3：任务开始时必须固定知识快照。
//! 快照记的是「这次执行能看到哪些知识条目」——
//! 条目之后被改动、被停用，都不影响已经跑完的那次执行。
//!
//! 快照里记条目标识，不记条目内容：内容变了就是另一个快照，
//! 否则同一个标识会指向两份不同的内容。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 知识快照参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum KnowledgeSnapshotError {
    #[error("知识快照缺少 snapshot_id")]
    EmptySnapshotId,

    #[error("知识快照缺少 person_id")]
    EmptyPersonId,
}

/// 知识快照。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnowledgeSnapshot {
    pub snapshot_id: String,
    pub person_id: String,
    /// 快照覆盖的知识条目标识。
    pub item_ids: Vec<String>,
    pub created_at: DateTime<Utc>,
}

impl KnowledgeSnapshot {
    /// 建一个快照。
    pub fn new(
        snapshot_id: impl Into<String>,
        person_id: impl Into<String>,
        item_ids: Vec<String>,
    ) -> Result<Self, KnowledgeSnapshotError> {
        let snapshot_id = snapshot_id.into();
        let person_id = person_id.into();

        if snapshot_id.trim().is_empty() {
            return Err(KnowledgeSnapshotError::EmptySnapshotId);
        }
        if person_id.trim().is_empty() {
            return Err(KnowledgeSnapshotError::EmptyPersonId);
        }

        Ok(Self {
            snapshot_id,
            person_id,
            item_ids,
            created_at: Utc::now(),
        })
    }

    /// 快照是否覆盖某个条目。
    pub fn covers(&self, knowledge_id: &str) -> bool {
        self.item_ids.iter().any(|id| id == knowledge_id)
    }
}
