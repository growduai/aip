//! 执行上下文快照。
//!
//! 依据 `kernel.md` §7.3：任务启动时必须固定人格版本、知识快照、实际使用的
//! 记忆条目、模型与工具版本，使长时间任务的结果可解释。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 实际使用的一条长期记忆及其版本。
///
/// 快照记录条目标识与版本，而不是检索查询文本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemorySelection {
    pub memory_id: String,
    pub version: i64,
}

/// 实际使用的技能版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillVersionRef {
    pub skill_id: String,
    pub version: String,
}

/// 实际使用的工具版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolVersionRef {
    pub tool_id: String,
    pub version: String,
}

/// 快照校验失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TaskContextError {
    #[error("快照缺少 task_id")]
    EmptyTaskId,
    #[error("快照缺少人格版本")]
    EmptyPersonaReleaseId,
    #[error("快照缺少知识快照")]
    EmptyKnowledgeSnapshotId,
    #[error("快照缺少提示模板版本")]
    EmptyPromptTemplateVersion,
    #[error("快照缺少模型供应方")]
    EmptyProviderId,
    #[error("快照缺少模型标识")]
    EmptyModelId,
    #[error("快照缺少隐私策略版本")]
    EmptyPrivacyPolicyVersion,
    #[error("记忆选择缺少条目标识")]
    EmptyMemoryId,
}

/// 任务启动时冻结的执行上下文。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskContextSnapshot {
    pub task_id: String,
    pub persona_release_id: String,
    pub knowledge_snapshot_id: String,
    #[serde(default)]
    pub memory_selection: Vec<MemorySelection>,
    #[serde(default)]
    pub skill_versions: Vec<SkillVersionRef>,
    pub prompt_template_version: String,
    pub provider_id: String,
    pub model_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_version: Option<String>,
    #[serde(default)]
    pub model_parameters: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub tool_versions: Vec<ToolVersionRef>,
    pub privacy_policy_version: String,
    /// 内容中间表示标识。P5 之前保持为空（`kernel.md` §2.10）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_ir_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl TaskContextSnapshot {
    /// 校验快照是否可用于复现。
    ///
    /// 缺失的必填项都会让任务结果无法追溯，因此一律拒绝。
    pub fn validate(&self) -> Result<(), TaskContextError> {
        if self.task_id.trim().is_empty() {
            return Err(TaskContextError::EmptyTaskId);
        }
        if self.persona_release_id.trim().is_empty() {
            return Err(TaskContextError::EmptyPersonaReleaseId);
        }
        if self.knowledge_snapshot_id.trim().is_empty() {
            return Err(TaskContextError::EmptyKnowledgeSnapshotId);
        }
        if self.prompt_template_version.trim().is_empty() {
            return Err(TaskContextError::EmptyPromptTemplateVersion);
        }
        if self.provider_id.trim().is_empty() {
            return Err(TaskContextError::EmptyProviderId);
        }
        if self.model_id.trim().is_empty() {
            return Err(TaskContextError::EmptyModelId);
        }
        if self.privacy_policy_version.trim().is_empty() {
            return Err(TaskContextError::EmptyPrivacyPolicyVersion);
        }
        if self
            .memory_selection
            .iter()
            .any(|m| m.memory_id.trim().is_empty())
        {
            return Err(TaskContextError::EmptyMemoryId);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 合法快照() -> TaskContextSnapshot {
        TaskContextSnapshot {
            task_id: "task-001".into(),
            persona_release_id: "rel-001".into(),
            knowledge_snapshot_id: "ks-001".into(),
            memory_selection: Vec::new(),
            skill_versions: Vec::new(),
            prompt_template_version: "article-2.0".into(),
            provider_id: "provider-x".into(),
            model_id: "model-x".into(),
            model_version: None,
            model_parameters: Default::default(),
            tool_versions: Vec::new(),
            privacy_policy_version: "privacy-1".into(),
            content_ir_id: None,
            created_at: Utc::now(),
        }
    }

    #[test]
    fn 合法快照通过校验() {
        assert!(合法快照().validate().is_ok());
    }

    #[test]
    fn 记忆条目标识为空时被拒绝() {
        let mut s = 合法快照();
        s.memory_selection.push(MemorySelection {
            memory_id: "  ".into(),
            version: 1,
        });
        assert_eq!(s.validate(), Err(TaskContextError::EmptyMemoryId));
    }

    #[test]
    fn 缺少工具与技能版本不构成错误() {
        // 工具与技能是可选的：并非每个任务都要用工具或技能。
        let mut s = 合法快照();
        s.skill_versions.clear();
        s.tool_versions.clear();
        assert!(s.validate().is_ok());
    }

    #[test]
    fn 模型版本可以缺省但模型标识不能缺省() {
        let mut s = 合法快照();
        s.model_version = None;
        assert!(s.validate().is_ok());
        s.model_id.clear();
        assert_eq!(s.validate(), Err(TaskContextError::EmptyModelId));
    }
}
