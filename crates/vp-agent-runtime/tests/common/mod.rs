//! 智能体运行时的测试替身。
//!
//! 这里刻意不依赖任何存储实现：智能体运行时只认 `vp_domain::ports` 里的
//! 仓储接口，换成任何实现都应当能工作。

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use vp_domain::artifact::KnowledgeClaimRef;
use vp_domain::persona::{
    AssetKind, AssetVersions, Identity, PersonaAsset, PersonaContract, PersonaRelease, Stance, Taste,
    Tone,
};
use vp_domain::ports::{PersonaRepository, RepositoryError, TaskRepository};
use vp_domain::task::{StepStatus, Task, TaskContextSnapshot, TaskStatus, TaskStep, 任务命中};

/// 内存人格仓储。
#[derive(Default)]
pub struct 假人格仓储 {
    资产: RefCell<BTreeMap<(String, AssetKind, i64), PersonaAsset>>,
    发布版本: RefCell<BTreeMap<String, PersonaRelease>>,
    生效版本: RefCell<BTreeMap<String, String>>,
}

impl 假人格仓储 {
    pub fn new() -> Self {
        Self::default()
    }

    /// 指定某个数字人的当前生效版本。
    pub fn 设生效版本(&self, person_id: &str, release_id: &str) {
        self.生效版本
            .borrow_mut()
            .insert(person_id.to_string(), release_id.to_string());
    }

    /// 把契约的四类资产都存到同一个版本上。
    pub fn 保存资产(&self, contract: &PersonaContract, version: i64) {
        for kind in AssetKind::all() {
            self.save_asset(&contract.person_id, kind, version, &contract.asset(kind))
                .expect("保存资产");
        }
    }
}

impl PersonaRepository for 假人格仓储 {
    fn save_asset(
        &self,
        person_id: &str,
        kind: AssetKind,
        version: i64,
        asset: &PersonaAsset,
    ) -> Result<(), RepositoryError> {
        self.资产
            .borrow_mut()
            .insert((person_id.to_string(), kind, version), asset.clone());
        Ok(())
    }

    fn latest_asset_version(
        &self,
        person_id: &str,
        kind: AssetKind,
    ) -> Result<Option<i64>, RepositoryError> {
        let 资产 = self.资产.borrow();
        Ok(资产
            .keys()
            .filter(|(person, k, _)| person == person_id && *k == kind)
            .map(|(_, _, version)| *version)
            .max())
    }

    fn load_contract(
        &self,
        person_id: &str,
        versions: &AssetVersions,
    ) -> Result<Option<PersonaContract>, RepositoryError> {
        let 资产 = self.资产.borrow();
        let get = |kind: AssetKind| {
            versions.get(&kind).and_then(|version| {
                资产
                    .get(&(person_id.to_string(), kind, *version))
                    .cloned()
            })
        };
        let (Some(identity), Some(tone), Some(stance), Some(taste)) = (
            get(AssetKind::Identity),
            get(AssetKind::Tone),
            get(AssetKind::Stance),
            get(AssetKind::Taste),
        ) else {
            return Ok(None);
        };

        Ok(Some(PersonaContract {
            schema_version: "1.0".to_string(),
            person_id: person_id.to_string(),
            identity: identity.as_identity().cloned().unwrap_or_default(),
            tone: tone.as_tone().cloned().unwrap_or_default(),
            stance: stance.as_stance().cloned().unwrap_or_default(),
            taste: taste.as_taste().cloned().unwrap_or_default(),
        }))
    }

    fn load_asset(
        &self,
        person_id: &str,
        kind: AssetKind,
        version: i64,
    ) -> Result<Option<PersonaAsset>, RepositoryError> {
        Ok(self
            .资产
            .borrow()
            .get(&(person_id.to_string(), kind, version))
            .cloned())
    }

    fn save_release(&self, release: &PersonaRelease) -> Result<(), RepositoryError> {
        self.发布版本
            .borrow_mut()
            .insert(release.release_id.clone(), release.clone());
        Ok(())
    }

    fn load_release(&self, release_id: &str) -> Result<Option<PersonaRelease>, RepositoryError> {
        Ok(self.发布版本.borrow().get(release_id).cloned())
    }

    fn latest_released(&self, person_id: &str) -> Result<Option<PersonaRelease>, RepositoryError> {
        let release_id = self.生效版本.borrow().get(person_id).cloned();
        match release_id {
            Some(id) => self.load_release(&id),
            None => Ok(None),
        }
    }

    fn list_releases(&self, person_id: &str) -> Result<Vec<PersonaRelease>, RepositoryError> {
        let mut items: Vec<PersonaRelease> = self
            .发布版本
            .borrow()
            .values()
            .filter(|release| release.person_id == person_id)
            .cloned()
            .collect();
        items.sort_by_key(|项| std::cmp::Reverse(项.created_at));
        Ok(items)
    }
}

/// 一份完整的人格契约。
pub fn 契约() -> PersonaContract {
    PersonaContract {
        schema_version: "1.0".into(),
        person_id: "v-people-growdu".into(),
        identity: Identity {
            display_name: "Growdu".into(),
            positioning: "技术型数字人".into(),
            background: Some("长期从事数据库内核研究".into()),
            audience: vec!["数据库工程师".into()],
            redlines: vec!["不编造技术事实".into()],
        },
        tone: Tone {
            language: "zh-CN".into(),
            style: vec!["准确".into()],
            preferences: vec!["先给结论，再解释机制".into()],
            forbidden_phrases: vec!["未经证实的绝对化宣传".into()],
            vocabulary: Default::default(),
            output_format: Some("markdown".into()),
        },
        stance: Stance {
            traits: vec!["严谨".into()],
            temperament: vec!["冷静".into()],
            values: vec!["先保真，再润色".into()],
            principles: vec!["区分事实、推断和观点".into()],
            decision_rules: vec!["证据不足时明确表达不确定性".into()],
            allowed_behaviors: vec!["解释技术机制".into()],
            forbidden_behaviors: vec!["代替用户作决策承诺".into()],
            uncertainty_policy: Some("明确说明不确定的部分".into()),
            safety_constraints: vec!["不输出可被直接利用的漏洞细节".into()],
        },
        taste: Taste {
            topics: vec!["数据库内核".into()],
            formats: vec!["技术文章".into()],
            aesthetic: vec!["结构清晰".into()],
            preferred_models: vec!["claude-sonnet".into()],
            preferred_tools: vec!["ripgrep".into()],
            modality_preferences: Default::default(),
        },
    }
}

/// 内存任务仓储。
#[derive(Default)]
pub struct 假任务仓储 {
    任务: RefCell<BTreeMap<String, Task>>,
    步骤: RefCell<BTreeMap<String, Vec<TaskStep>>>,
    上下文: RefCell<BTreeMap<String, TaskContextSnapshot>>,
    /// 每一次保存步骤时记下当时的标识与状态。
    ///
    /// 执行中途崩溃时能不能恢复，取决于「执行中」这一步有没有落过库——
    /// 只看最终状态是看不出来的。
    步骤保存序列: RefCell<Vec<(String, StepStatus)>>,
}

impl 假任务仓储 {
    pub fn new() -> Self {
        Self::default()
    }

    /// 读回任务。
    pub fn 任务(&self, task_id: &str) -> Option<Task> {
        self.任务.borrow().get(task_id).cloned()
    }

    /// 读回步骤。
    pub fn 步骤(&self, task_id: &str) -> Vec<TaskStep> {
        self.步骤.borrow().get(task_id).cloned().unwrap_or_default()
    }

    /// 读回执行上下文快照。
    pub fn 上下文(&self, task_id: &str) -> Option<TaskContextSnapshot> {
        self.上下文.borrow().get(task_id).cloned()
    }

    /// 每一次保存步骤时记下的标识与状态。
    pub fn 步骤保存序列(&self) -> Vec<(String, StepStatus)> {
        self.步骤保存序列.borrow().clone()
    }
}

impl TaskRepository for 假任务仓储 {
    fn save_task(&self, task: &Task) -> Result<(), RepositoryError> {
        self.任务
            .borrow_mut()
            .insert(task.task_id.clone(), task.clone());
        Ok(())
    }

    fn load_task(&self, task_id: &str) -> Result<Option<Task>, RepositoryError> {
        Ok(self.任务.borrow().get(task_id).cloned())
    }

    fn delete_task(&self, task_id: &str) -> Result<(), RepositoryError> {
        self.任务.borrow_mut().remove(task_id);
        self.步骤.borrow_mut().remove(task_id);
        self.上下文.borrow_mut().remove(task_id);
        Ok(())
    }

    fn save_context(&self, snapshot: &TaskContextSnapshot) -> Result<(), RepositoryError> {
        self.上下文
            .borrow_mut()
            .insert(snapshot.task_id.clone(), snapshot.clone());
        Ok(())
    }

    fn load_context(&self, task_id: &str) -> Result<Option<TaskContextSnapshot>, RepositoryError> {
        Ok(self.上下文.borrow().get(task_id).cloned())
    }

    fn save_step(&self, step: &TaskStep) -> Result<(), RepositoryError> {
        self.步骤保存序列
            .borrow_mut()
            .push((step.step_id.clone(), step.status));
        let mut 全部 = self.步骤.borrow_mut();
        let 列表 = 全部.entry(step.task_id.clone()).or_default();
        match 列表.iter_mut().find(|s| s.step_id == step.step_id) {
            Some(已有) => *已有 = step.clone(),
            None => 列表.push(step.clone()),
        }
        列表.sort_by_key(|s| s.seq);
        Ok(())
    }

    fn list_steps(&self, task_id: &str) -> Result<Vec<TaskStep>, RepositoryError> {
        Ok(self.步骤.borrow().get(task_id).cloned().unwrap_or_default())
    }

    fn list_tasks(
        &self,
        person_id: &str,
        statuses: &[TaskStatus],
    ) -> Result<Vec<Task>, RepositoryError> {
        Ok(self
            .任务
            .borrow()
            .values()
            .filter(|t| t.person_id == person_id)
            .filter(|t| statuses.is_empty() || statuses.contains(&t.status))
            .cloned()
            .collect())
    }

    fn list_tasks_by_skill(
        &self,
        person_id: &str,
        skill_id: &str,
    ) -> Result<Vec<任务命中>, RepositoryError> {
        let 上下文 = self.上下文.borrow();
        Ok(self
            .任务
            .borrow()
            .values()
            .filter(|t| t.person_id == person_id)
            .filter_map(|t| {
                let 快照 = 上下文.get(&t.task_id)?;
                let 命中 = 快照
                    .skill_versions
                    .iter()
                    .find(|项| 项.skill_id == skill_id)?;
                Some(任务命中 {
                    task: t.clone(),
                    version: Some(命中.version.clone()),
                    executed: false,
                })
            })
            .collect())
    }

    fn list_tasks_by_tool(
        &self,
        person_id: &str,
        tool_id: &str,
    ) -> Result<Vec<任务命中>, RepositoryError> {
        let 上下文 = self.上下文.borrow();
        let 步骤 = self.步骤.borrow();
        Ok(self
            .任务
            .borrow()
            .values()
            .filter(|t| t.person_id == person_id)
            .filter_map(|t| {
                let 登记版本 = 上下文
                    .get(&t.task_id)
                    .and_then(|快照| 快照.tool_versions.iter().find(|项| 项.tool_id == tool_id))
                    .map(|项| 项.version.clone());
                let executed = 步骤
                    .get(&t.task_id)
                    .map(|列表| 列表.iter().any(|步| 步.tool.as_deref() == Some(tool_id)))
                    .unwrap_or(false);
                if 登记版本.is_none() && !executed {
                    return None;
                }
                Some(任务命中 {
                    task: t.clone(),
                    version: 登记版本,
                    executed,
                })
            })
            .collect())
    }
}

/// 回显工具：把输入原样返回，可选带上知识引用。
pub struct 回显工具 {
    名字: String,
    引用: Vec<KnowledgeClaimRef>,
    幂等: bool,
}

impl 回显工具 {
    /// 一个不带幂等键的回显工具。
    pub fn new(名字: &str) -> Self {
        Self {
            名字: 名字.to_string(),
            引用: Vec::new(),
            幂等: false,
        }
    }

    /// 带知识引用的回显工具。
    pub fn with_claims(名字: &str, 引用: Vec<KnowledgeClaimRef>) -> Self {
        Self {
            名字: 名字.to_string(),
            引用,
            幂等: false,
        }
    }

    /// 带幂等键的回显工具。
    pub fn idempotent(名字: &str) -> Self {
        Self {
            名字: 名字.to_string(),
            引用: Vec::new(),
            幂等: true,
        }
    }
}

impl vp_agent_runtime::Tool<'_> for 回显工具 {
    fn name(&self) -> &str {
        &self.名字
    }

    fn idempotency_key(&self, input: &str) -> Option<String> {
        if self.幂等 {
            Some(format!("{}:{input}", self.名字))
        } else {
            None
        }
    }

    fn invoke(
        &self,
        input: &str,
        _context: &vp_agent_runtime::ToolContext<'_>,
    ) -> Result<vp_agent_runtime::ToolOutput, vp_agent_runtime::ToolError> {
        Ok(vp_agent_runtime::ToolOutput {
            output: format!("[{}] {}", self.名字, input),
            claim_refs: self.引用.clone(),
        })
    }
}

/// 会失败的工具。
pub struct 失败工具 {
    名字: String,
}

impl 失败工具 {
    pub fn new(名字: &str) -> Self {
        Self {
            名字: 名字.to_string(),
        }
    }
}

impl vp_agent_runtime::Tool<'_> for 失败工具 {
    fn name(&self) -> &str {
        &self.名字
    }

    fn invoke(
        &self,
        _input: &str,
        _context: &vp_agent_runtime::ToolContext<'_>,
    ) -> Result<vp_agent_runtime::ToolOutput, vp_agent_runtime::ToolError> {
        Err(vp_agent_runtime::ToolError::Failed {
            name: self.名字.clone(),
            reason: "供应方超时".into(),
        })
    }
}
