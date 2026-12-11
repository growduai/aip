//! 执行上下文快照。
//!
//! 依据 `docs/kernel.md` §7.3：任务启动时必须固定人格版本、知识快照、实际使用的
//! 记忆条目、模型与工具版本，使长时间任务的结果可解释。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::status::Task;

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

/// 任务启动时在盘上的一个引擎仓与它的提交号。
///
/// **记的是「启动那一刻」**：每一步实际跑的是哪一版由产物溯源记
/// （`docs/kernel.md` §7.3.1）——两样都要有，缺一样就有一半问题答不上来。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineCommitRef {
    /// 引擎仓的名字（aim / aid / aiv）。
    pub engine_id: String,
    /// 启动时读到的提交号。
    pub commit: String,
}

/// 一次反查的命中：这个技能或这个工具出现在哪些任务里。
///
/// **两个来源要分清**：
///
/// - **登记**：执行上下文里记着它。技能只有这一条——它是被「挑中」的；
///   工具是「计划用它」。
/// - **真的调过**：任务的某一步真的调了它。只有工具有这一条。
///
/// 混成一句「用过」会把「计划过」说成「做过」——界面上的话得跟库里的事实对上。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 任务命中 {
    /// 命中的任务。
    pub task: Task,
    /// 执行上下文里登记的那一版版本号。
    ///
    /// 只有上下文登记过才有值；只被某一步调过的那次，版本没登记。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// 是不是某一步真的调过它。
    #[serde(default)]
    pub executed: bool,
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
    #[error("引擎提交缺少仓名或提交号")]
    EmptyEngineCommit,
    #[error("身份包摘要是空的")]
    EmptyIdentityBundleDigest,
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
    /// 内容中间表示标识。P5 之前保持为空（`docs/kernel.md` §2.10）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_ir_id: Option<String>,
    /// 任务启动时在盘上的引擎仓与提交号（`docs/kernel.md` §7.3.1）。
    ///
    /// **读不出提交号的仓不记**：少一项比编一个假提交号强。
    #[serde(default)]
    pub engine_commits: Vec<EngineCommitRef>,
    /// 任务启动那一刻身份包（`model.json`）的内容摘要；文件不在就留空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity_bundle_digest: Option<String>,
    /// 显式改写过这份快照才有的理由（`docs/kernel.md` §7.3.1）。
    ///
    /// 没改写过就没有——它记的是这份快照的来历，不是它的内容。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rewrite_reason: Option<String>,
    /// 这次跑的是第几版计划（`docs/kernel.md` §2.6.2）。
    ///
    /// **计划有版本**：步骤与依赖改了就是新一版计划，
    /// 任务得说清自己跑的是哪一版，否则「这些步骤从哪来」答不上来。
    /// 老数据没有这一列，按 0 算（没有计划版本）。
    #[serde(default)]
    pub plan_version: i64,
    /// 计划内容的摘要（`docs/kernel.md` §2.6.2）。
    ///
    /// **摘要认的是内容**：同一版计划算出来的摘要一样；
    /// 步骤或依赖改了，摘要就变——变了的计划不是同一版。
    /// 老数据没有这一列，留空。
    #[serde(default)]
    pub plan_digest: String,
    /// 这次启动时那份输入的摘要（`docs/kernel.md` §7.3.1）。
    ///
    /// **记的是输入本身**：同样的输入重跑得到同样的摘要，
    /// 输入换了摘要就变。老数据没有这一列，留空。
    #[serde(default)]
    pub input_digest: String,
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
        if self
            .engine_commits
            .iter()
            .any(|项| 项.engine_id.trim().is_empty() || 项.commit.trim().is_empty())
        {
            return Err(TaskContextError::EmptyEngineCommit);
        }
        if self
            .identity_bundle_digest
            .as_deref()
            .is_some_and(|摘要| 摘要.trim().is_empty())
        {
            return Err(TaskContextError::EmptyIdentityBundleDigest);
        }
        Ok(())
    }

    /// 两份快照的**冻结内容**是不是同一份。
    ///
    /// **不比 `created_at` 与 `rewrite_reason`**：前者是「第一次写下的那一刻」，
    /// 后者是「为什么被改写过」——它们记的是这份快照的来历，不是它的内容。
    /// 同一份内容再写一遍是幂等的（`docs/kernel.md` §7.3.1）。
    pub fn 内容相同(&self, other: &Self) -> bool {
        self.task_id == other.task_id
            && self.persona_release_id == other.persona_release_id
            && self.knowledge_snapshot_id == other.knowledge_snapshot_id
            && self.memory_selection == other.memory_selection
            && self.skill_versions == other.skill_versions
            && self.prompt_template_version == other.prompt_template_version
            && self.provider_id == other.provider_id
            && self.model_id == other.model_id
            && self.model_version == other.model_version
            && self.model_parameters == other.model_parameters
            && self.tool_versions == other.tool_versions
            && self.privacy_policy_version == other.privacy_policy_version
            && self.content_ir_id == other.content_ir_id
            && self.engine_commits == other.engine_commits
            && self.identity_bundle_digest == other.identity_bundle_digest
            && self.plan_version == other.plan_version
            && self.plan_digest == other.plan_digest
            && self.input_digest == other.input_digest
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
            engine_commits: Vec::new(),
            identity_bundle_digest: None,
            rewrite_reason: None,
            plan_version: 1,
            plan_digest: "plan-abc".into(),
            input_digest: "input-abc".into(),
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

    #[test]
    fn 引擎提交缺仓名或提交号会被拒绝() {
        // **读不出提交号的仓不许记**：记一半等于记了个说不清的东西。
        let mut s = 合法快照();
        s.engine_commits.push(EngineCommitRef {
            engine_id: "aid".into(),
            commit: "  ".into(),
        });
        assert_eq!(s.validate(), Err(TaskContextError::EmptyEngineCommit));
    }

    #[test]
    fn 身份包摘要不许是空字符串() {
        // 空字符串会被当成「有一个叫空的版本」——要么有摘要，要么没有。
        let mut s = 合法快照();
        s.identity_bundle_digest = Some("  ".into());
        assert_eq!(s.validate(), Err(TaskContextError::EmptyIdentityBundleDigest));
        s.identity_bundle_digest = None;
        assert!(s.validate().is_ok());
    }

    #[test]
    fn 内容相同不比时刻与改写理由() {
        // **来历不算内容**：同一份内容换个时刻再写一遍是幂等的，
        // 不该被判成「要改写」。
        let s = 合法快照();
        let mut 晚一点 = s.clone();
        晚一点.created_at = Utc::now() + chrono::Duration::hours(1);
        晚一点.rewrite_reason = Some("重跑时补记".into());
        assert!(s.内容相同(&晚一点));

        晚一点.model_id = "别的模型".into();
        assert!(!s.内容相同(&晚一点), "内容变了就不是同一份");
    }

    #[test]
    fn 引擎提交与身份包摘要都算内容() {
        let s = 合法快照();
        let mut 换过引擎 = s.clone();
        换过引擎.engine_commits.push(EngineCommitRef {
            engine_id: "aiv".into(),
            commit: "794edba".into(),
        });
        assert!(!s.内容相同(&换过引擎));

        let mut 换过身份 = s.clone();
        换过身份.identity_bundle_digest = Some("abc123".into());
        assert!(!s.内容相同(&换过身份));
    }

    #[test]
    fn 计划版本与输入摘要都算内容() {
        // **计划换了就不是同一份**：任务跑的是哪一版计划与输入，
        // 是这份快照的内容，不是它的来历。
        let s = 合法快照();
        let mut 换过计划 = s.clone();
        换过计划.plan_version = 2;
        assert!(!s.内容相同(&换过计划));

        let mut 换过输入 = s.clone();
        换过输入.input_digest = "别的输入".into();
        assert!(!s.内容相同(&换过输入));
    }
}
