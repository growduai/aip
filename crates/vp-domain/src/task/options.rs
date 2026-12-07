//! 任务的执行上下文选项。
//!
//! 依据 `docs/ui.md` §4.6.3：用户必须能看见并调整执行上下文，
//! 不让系统在后台隐式决定。这四项就是界面上能调的那几项：
//! 人格版本、知识范围、记忆范围、模型档案。
//!
//! 选项跟着任务走：任务建好、隔一会儿才跑，重试时也得用同一份选择。

use serde::{Deserialize, Serialize};

use crate::memory::MemoryKind;

/// 执行上下文选项不合法。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TaskOptionsError {
    /// 人格版本标识是空白。
    #[error("人格版本标识不能是空白")]
    EmptyPersonaReleaseId,

    /// 知识分类是空白。
    #[error("知识分类不能是空白")]
    EmptyKnowledgeScope,

    /// 模型档案标识是空白。
    #[error("模型档案标识不能是空白")]
    EmptyModelProfileId,
}

/// 任务的执行上下文选项。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct TaskExecutionOptions {
    /// 用哪一版人格。空表示用当前生效的版本。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona_release_id: Option<String>,
    /// 知识范围：只检索这些分类的知识条目。空表示不限制。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub knowledge_scope: Vec<String>,
    /// 记忆范围：只带这些类型的记忆。空表示不限制。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memory_scope: Vec<MemoryKind>,
    /// 用哪个模型档案。空表示用供应方的默认模型。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_profile_id: Option<String>,
}

impl TaskExecutionOptions {
    /// 这些选项是不是等于没选。
    pub fn 是空的(&self) -> bool {
        self.persona_release_id.is_none()
            && self.knowledge_scope.is_empty()
            && self.memory_scope.is_empty()
            && self.model_profile_id.is_none()
    }

    /// 校验这些选项合不合格。
    pub fn 校验(&self) -> Result<(), TaskOptionsError> {
        if let Some(版本) = &self.persona_release_id {
            if 版本.trim().is_empty() {
                return Err(TaskOptionsError::EmptyPersonaReleaseId);
            }
        }
        for 分类 in &self.knowledge_scope {
            if 分类.trim().is_empty() {
                return Err(TaskOptionsError::EmptyKnowledgeScope);
            }
        }
        if let Some(档案) = &self.model_profile_id {
            if 档案.trim().is_empty() {
                return Err(TaskOptionsError::EmptyModelProfileId);
            }
        }
        Ok(())
    }

    /// 这个知识分类在范围内吗。
    ///
    /// 没选范围就是什么都算——选了范围却把别的挡在外面，
    /// 那就成系统替用户做决定了。
    pub fn 知识范围包含(&self, 分类: &str) -> bool {
        if self.knowledge_scope.is_empty() {
            return true;
        }
        self.knowledge_scope.iter().any(|项| 项 == 分类)
    }

    /// 这个记忆类型在范围内吗。
    pub fn 记忆范围包含(&self, 类型: MemoryKind) -> bool {
        if self.memory_scope.is_empty() {
            return true;
        }
        self.memory_scope.contains(&类型)
    }
}
