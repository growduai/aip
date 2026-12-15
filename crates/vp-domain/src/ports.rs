//! 仓储接口。
//!
//! 领域层定义接口，存储层提供实现（端口-适配器）。
//! 这样运行时只依赖 `vp-domain` 的接口，不依赖具体存储
//! （`docs/kernel.md` §8.1 约束 3）。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::artifact::{Artifact, Provenance};
use crate::conversation::{Conversation, Message};
use crate::executor::ExecutorApproval;
use crate::expression_asset::{IdentityAsset, IdentityAssetKind};
use crate::feedback::{FeedbackCategory, FeedbackEvent};
use crate::governance::{
    AuditEvent, ChangeProposal, Evaluation, ProposalStatus, ReleaseRecord,
};
use crate::instance::{
    BackupInfo, DiagnosticBundle, DiagnosticReport, DiagnosticTask, InstanceExport,
    InstancePaths, LogEntry, SetupStatus,
};
use crate::knowledge::{
    EmbeddingRecord, KnowledgeChunk, KnowledgeFilter, KnowledgeItem, KnowledgeSnapshot,
    KnowledgeSource, SearchHit, SearchQuery,
};
use crate::memory::{MemoryEvent, MemoryFilter, MemoryItem, MemorySource};
use crate::persona::{
    AssetKind, AssetVersions, PersonaAsset, PersonaContract, PersonaRelease,
};
use crate::settings::{CapabilityConfig, ModelProfile, ProviderConfig};
use crate::skill::{Skill, SkillVersion};
use crate::skill::tool::{Tool, ToolVersion};
use crate::skill::user_tool::UserTool;
use crate::task::{Task, TaskContextSnapshot, TaskStatus, TaskStep, 任务命中};

/// 数字人主体。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VPerson {
    pub person_id: String,
    pub display_name: String,
    pub positioning: String,
    pub instance_id: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// 仓储操作失败。
#[derive(Debug, thiserror::Error)]
pub enum RepositoryError {
    #[error("存储层错误：{0}")]
    Storage(String),

    #[error("数据格式不合法：{0}")]
    InvalidData(String),

    #[error("人格契约不合法：{0}")]
    Contract(#[from] crate::persona::ContractError),

    #[error("找不到记录：{entity} {id}")]
    NotFound { entity: &'static str, id: String },

    /// 产物已经在了，内容还不一样。
    ///
    /// **产物不可静默覆盖**（`docs/kernel.md` §7.5）：同一个标识登记两次，
    /// 第二次的内容与第一次不同——那不是同一件东西，是两件，
    /// 两件得有各自的标识。内容一样才当同一件事（幂等重放）。
    #[error("产物已存在且内容不同：{0}")]
    产物冲突(String),
}

/// 数字人主体仓储。
pub trait PersonRepository {
    /// 新增或更新数字人。
    fn upsert_person(&self, person: &VPerson) -> Result<(), RepositoryError>;

    /// 按标识读取数字人。
    fn get_person(&self, person_id: &str) -> Result<Option<VPerson>, RepositoryError>;
}

/// 人格仓储。
pub trait PersonaRepository {
    /// 保存某一类资产的指定版本。
    ///
    /// 四类资产各自独立版本化：保存一类资产不影响其他类别的版本号。
    /// 同一个 `(类别, 版本)` 重复写入是覆盖——发布版本引用的就是
    /// 这一对，资产内容不能被事后改掉。
    fn save_asset(
        &self,
        person_id: &str,
        kind: AssetKind,
        version: i64,
        asset: &PersonaAsset,
    ) -> Result<(), RepositoryError>;

    /// 某一类资产当前的最高版本号。
    ///
    /// 仓储只负责如实报出现在最高的是第几版——它不替调用方决定
    /// 下一版是多少（与 `IdentityAssetRepository::最新版本` 同一套做法）。
    fn latest_asset_version(
        &self,
        person_id: &str,
        kind: AssetKind,
    ) -> Result<Option<i64>, RepositoryError>;

    /// 按类别与版本读取单类资产。
    ///
    /// 四类资产各自独立版本化，发布版本按类别引用具体版本，
    /// 因此解析发布版本时必须能单独读出其中一类。
    fn load_asset(
        &self,
        person_id: &str,
        kind: AssetKind,
        version: i64,
    ) -> Result<Option<PersonaAsset>, RepositoryError>;

    /// 按逐类版本还原完整人格契约。
    ///
    /// 四类资产的版本号各自独立，还原时必须逐类给出版本——
    /// 给一个全局版本号会拼出一份从来没存在过的契约。
    /// 缺任何一类都算还原不出来。
    fn load_contract(
        &self,
        person_id: &str,
        versions: &AssetVersions,
    ) -> Result<Option<PersonaContract>, RepositoryError>;

    /// 保存发布版本及其引用的资产条目。
    fn save_release(&self, release: &PersonaRelease) -> Result<(), RepositoryError>;

    /// 按标识读取发布版本。
    fn load_release(&self, release_id: &str) -> Result<Option<PersonaRelease>, RepositoryError>;

    /// 读取某个数字人当前生效的发布版本。
    fn latest_released(&self, person_id: &str) -> Result<Option<PersonaRelease>, RepositoryError>;

    /// 列出某个数字人的全部发布版本，按生效时间倒序。
    ///
    /// 草稿没有生效时间，按创建时间参与排序。
    fn list_releases(&self, person_id: &str) -> Result<Vec<PersonaRelease>, RepositoryError>;
}

/// 任务仓储。
pub trait TaskRepository {
    /// 保存任务主记录。
    fn save_task(&self, task: &Task) -> Result<(), RepositoryError>;

    /// 读取任务主记录。
    fn load_task(&self, task_id: &str) -> Result<Option<Task>, RepositoryError>;

    /// 删除任务记录。
    ///
    /// 任务的步骤与执行上下文随之删除；产物与消息只是「关联到」这个任务，
    /// 它们本身要留着——产物进了「我的作品」，消息留在会话里，
    /// 删任务不该把它们一起带走。
    fn delete_task(&self, task_id: &str) -> Result<(), RepositoryError>;

    /// 保存任务的执行上下文快照。
    ///
    /// **只写一次**（`docs/kernel.md` §7.3.1）：库里没有才写；已有且内容相同
    /// 什么都不改（幂等）；已有且内容不同就拒绝——悄悄改写会让快照
    /// 从「这条任务是在什么条件下启动的」变成「最后那次跑的时候环境是什么样」。
    /// 确需改写得走 [`TaskRepository::改写上下文`] 并写明理由。
    fn save_context(&self, snapshot: &TaskContextSnapshot) -> Result<(), RepositoryError> {
        snapshot
            .validate()
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?;
        match self.load_context(&snapshot.task_id)? {
            None => self.写入上下文(snapshot),
            Some(旧) if 旧.内容相同(snapshot) => Ok(()),
            Some(_) => Err(RepositoryError::InvalidData(format!(
                "任务 {} 的执行上下文已经冻结，内容不同不许悄悄改写；\
                 确需改写得走显式改写并写明理由",
                snapshot.task_id
            ))),
        }
    }

    /// 底层写入：库里没有就插入，已有就整份覆盖。
    ///
    /// **别拿它绕过冻结**：规矩在 [`TaskRepository::save_context`] 里，
    /// 改写走 [`TaskRepository::改写上下文`]——只有那条路会留下理由。
    fn 写入上下文(&self, snapshot: &TaskContextSnapshot) -> Result<(), RepositoryError>;

    /// 显式改写执行上下文，并留下理由。
    ///
    /// 理由跟着快照一起存（`rewrite_reason`），事后翻得到
    /// 「这份快照为什么被改过」。空理由直接拒绝——没有理由的改写
    /// 与悄悄改写是一回事。
    ///
    /// **库里没有快照就拒绝**：改写的前提是「已经冻结过」；没有就写，
    /// 等于绕过 §7.3.1 的第一条，把第一次冻结也变成「改写」。
    fn 改写上下文(&self, snapshot: &TaskContextSnapshot, 理由: &str) -> Result<(), RepositoryError> {
        let 理由 = 理由.trim();
        if 理由.is_empty() {
            return Err(RepositoryError::InvalidData(
                "改写执行上下文要写明理由".to_string(),
            ));
        }
        if self.load_context(&snapshot.task_id)?.is_none() {
            return Err(RepositoryError::InvalidData(format!(
                "任务 {} 还没有冻结的执行上下文，先冻结再改写",
                snapshot.task_id
            )));
        }
        let mut 新 = snapshot.clone();
        新.rewrite_reason = Some(理由.to_string());
        新.validate()
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?;
        self.写入上下文(&新)
    }

    /// 读取任务的执行上下文快照。
    fn load_context(&self, task_id: &str) -> Result<Option<TaskContextSnapshot>, RepositoryError>;

    /// 保存任务步骤。
    ///
    /// **按 `step_id` 覆盖**：同一个标识的行重写是改这一行，
    /// 不是新的一次执行——新的一次执行是**新的一行**（`docs/kernel.md` §2.6.2）。
    fn save_step(&self, step: &TaskStep) -> Result<(), RepositoryError>;

    /// 读取某个任务的全部步骤，按步骤序号排列。
    ///
    /// **重跑过的任务会有好几行同名的步骤**：既有没失效的当前行，
    /// 也有标成已失效的历史行。取哪一行是调用方的事
    /// （见 [`TaskStep::是当前事实`]）。
    fn list_steps(&self, task_id: &str) -> Result<Vec<TaskStep>, RepositoryError>;

    /// 按状态列出某个数字人的任务。
    ///
    /// 状态列表为空表示列出全部任务。启动时扫描未完成任务、
    /// 界面上按状态筛选任务列表，都走这里。
    fn list_tasks(
        &self,
        person_id: &str,
        statuses: &[TaskStatus],
    ) -> Result<Vec<Task>, RepositoryError>;

    /// 按技能反查：这个技能出现在哪些任务的执行上下文里。
    ///
    /// **口径**：技能是被「挑中」的，所以只有执行上下文一个来源——
    /// 上下文里登记了它，就算这个技能跑过这个任务。
    ///
    /// 查的是事实，不是推测：查不到就是没登记过，界面上照实说。
    fn list_tasks_by_skill(
        &self,
        person_id: &str,
        skill_id: &str,
    ) -> Result<Vec<任务命中>, RepositoryError>;

    /// 按工具反查：这个工具出现在哪些任务里。
    ///
    /// **口径**：两个来源都算——
    ///
    /// - 执行上下文里登记了它（计划用它）
    /// - 任务的某一步真的调过它（真的调了它）
    ///
    /// 命中的 `任务命中` 会说清是哪一种：登记过但没真调过的，
    /// `executed` 是假的；两者都有，两个字段都填。
    fn list_tasks_by_tool(
        &self,
        person_id: &str,
        tool_id: &str,
    ) -> Result<Vec<任务命中>, RepositoryError>;
}

/// 产物与溯源仓储。
///
/// 产物和它的溯源是一一对应的：溯源没有产物就没有意义，
/// 因此两者放在同一个接口里，由存储层保证「存溯源前产物已经在」，
/// 避免留下一条追不到出处的溯源记录（`docs/kernel.md` §7.4）。
pub trait ArtifactRepository {
    /// 保存产物。
    ///
    /// **不许静默覆盖**（`docs/kernel.md` §7.5）：同一个 `artifact_id` 已经在了、
    /// 内容还不一样 → 报 [`RepositoryError::产物冲突`]；
    /// 内容一样 → 幂等放行（同一件事登记两次不算错）。
    /// 重跑要产生**新的标识**与新的文件位置。
    fn save_artifact(&self, artifact: &Artifact) -> Result<(), RepositoryError>;

    /// 读取产物。
    fn load_artifact(&self, artifact_id: &str) -> Result<Option<Artifact>, RepositoryError>;

    /// 列出某个数字人的产物，按创建时间倒序。
    ///
    /// `task_id` 为 `Some` 时只列出该任务的产物。
    fn list_artifacts(
        &self,
        person_id: &str,
        task_id: Option<&str>,
    ) -> Result<Vec<Artifact>, RepositoryError>;

    /// 保存产物溯源。同一个 `artifact_id` 重复保存是覆盖写入。
    fn save_provenance(&self, provenance: &Provenance) -> Result<(), RepositoryError>;

    /// 读取产物溯源。
    fn load_provenance(&self, artifact_id: &str) -> Result<Option<Provenance>, RepositoryError>;

    /// 列出某个数字人全部产物的溯源，按溯源创建时间倒序。
    fn list_provenance(&self, person_id: &str) -> Result<Vec<Provenance>, RepositoryError>;
}

/// 身份资产仓储。
///
/// 声音与视觉身份资产是**文件**，不是数据库行：它们要能整份拷走、
/// 整份校验，授权信息也跟着一份资产走
/// （`docs/kernel.md` §13.6、`docs/design-alignment-v1.0.md` 缺口 G-04）。
///
/// 资产可版本化：同一份身份可以有多个版本，用哪一版由执行上下文决定。
pub trait IdentityAssetRepository {
    /// 列出身份资产。给类型就只列该类型的。
    ///
    /// 列出的是**全部版本**：哪个版本在用，由调用方按上下文挑。
    fn list_assets(
        &self,
        kind: Option<IdentityAssetKind>,
    ) -> Result<Vec<IdentityAsset>, RepositoryError>;

    /// 读出某个身份资产的某一版。
    fn load_asset(
        &self,
        asset_id: &str,
        version: u32,
    ) -> Result<Option<IdentityAsset>, RepositoryError>;

    /// 保存一个身份资产。
    ///
    /// 同一个资产标识与版本的重复保存是覆盖写入；
    /// 同一资产的新版本与旧版本并存。
    fn save_asset(&self, asset: &IdentityAsset) -> Result<(), RepositoryError>;

    /// 这个资产标识的**最新版本号**。
    ///
    /// 没有这个资产就是 `None`。
    ///
    /// **新版本号由调用方算**（拿这个值加一）：版本号是资产的一部分，
    /// 仓储只负责如实报现在最高的是第几版——它不替调用方决定下一版是多少。
    fn 最新版本(&self, asset_id: &str) -> Result<Option<u32>, RepositoryError>;
}

/// 技能仓储。
///
/// 技能描述「这个能力是什么」，技能版本描述「某次执行具体用了哪一版」。
/// 执行上下文固定的是版本，因此版本要能单独取出来，
/// 且「最新的可用版本」要能一眼看出来（`docs/kernel.md` §13.4）。
pub trait SkillRepository {
    /// 保存技能。同一个 `skill_id` 重复保存是覆盖写入。
    fn save_skill(&self, skill: &Skill) -> Result<(), RepositoryError>;

    /// 读取技能。
    fn load_skill(&self, skill_id: &str) -> Result<Option<Skill>, RepositoryError>;

    /// 列出技能。`enabled_only` 为真时只列出启用的技能。
    fn list_skills(&self, enabled_only: bool) -> Result<Vec<Skill>, RepositoryError>;

    /// 保存技能版本。同一个 `skill_version_id` 重复保存是覆盖写入。
    fn save_version(&self, version: &SkillVersion) -> Result<(), RepositoryError>;

    /// 读取技能版本。
    fn load_version(&self, skill_version_id: &str) -> Result<Option<SkillVersion>, RepositoryError>;

    /// 列出某个技能的全部版本，按版本号从新到旧排列。
    fn list_versions(&self, skill_id: &str) -> Result<Vec<SkillVersion>, RepositoryError>;

    /// 读取某个技能最新的可用版本。停用的版本不算可用。
    fn latest_version(&self, skill_id: &str) -> Result<Option<SkillVersion>, RepositoryError>;
}

/// 工具仓储：注册表与版本。
///
/// 工具表描述「这个工具是什么、要什么权限、能不能用」，
/// 版本表描述「某次执行用的是哪一版」。与技能同一套路。
pub trait ToolRepository {
    /// 保存工具。同一个 `tool_id` 重复保存是覆盖写入。
    fn save_tool(&self, tool: &Tool) -> Result<(), RepositoryError>;

    /// 读取工具。
    fn load_tool(&self, tool_id: &str) -> Result<Option<Tool>, RepositoryError>;

    /// 列出工具。`enabled_only` 为真时只列出能用的。
    fn list_tools(&self, enabled_only: bool) -> Result<Vec<Tool>, RepositoryError>;

    /// 保存工具版本。同一个 `tool_version_id` 重复保存是覆盖写入。
    fn save_version(&self, version: &ToolVersion) -> Result<(), RepositoryError>;

    /// 读取工具版本。
    fn load_version(&self, tool_version_id: &str) -> Result<Option<ToolVersion>, RepositoryError>;

    /// 列出某个工具的全部版本，按版本号从新到旧排列。
    fn list_versions(&self, tool_id: &str) -> Result<Vec<ToolVersion>, RepositoryError>;

    /// 读取某个工具最新的可用版本。
    fn latest_version(&self, tool_id: &str) -> Result<Option<ToolVersion>, RepositoryError>;

    /// 删掉一个工具。工具不在时不算错。
    ///
    /// **版本会跟着一起删**：工具没了，它的那几版也就没有意义了
    /// （`tool_versions` 外键级联）。
    fn delete_tool(&self, tool_id: &str) -> Result<(), RepositoryError>;
}

/// 用户自定义工具仓储。
///
/// **与 [`ToolRepository`] 分开**：用户工具多出方法、地址、时限与密钥引用
/// 这些字段，内置工具没有——塞进一张表就得让内置工具带上一堆空列。
/// 但**用户工具也要在 [`ToolRepository`] 里留一行**：
/// 权限闸与配额闸查的是注册表，没有那一行就等于没有权限、没有配额。
pub trait UserToolRepository {
    /// 保存用户工具。同一个 `tool_id` 重复保存是覆盖写入。
    fn save_user_tool(&self, tool: &UserTool) -> Result<(), RepositoryError>;

    /// 读取用户工具。
    fn load_user_tool(&self, tool_id: &str) -> Result<Option<UserTool>, RepositoryError>;

    /// 列出全部用户工具。
    fn list_user_tools(&self) -> Result<Vec<UserTool>, RepositoryError>;

    /// 删掉一个用户工具。工具不在时不算错。
    fn delete_user_tool(&self, tool_id: &str) -> Result<(), RepositoryError>;
}

/// 配置仓储：模型供应方、模型档案与能力配置。
///
/// 这三样都是「用户配出来的东西」，共用同一个实例的数据库，
/// 读写放一个接口里，设置页一次读齐。
///
/// 密钥不落库：供应方配置只存系统钥匙串的引用（`api_key_ref`）。
pub trait SettingsRepository {
    /// 保存模型供应方配置。同一个 `provider_id` 重复保存是覆盖写入。
    fn save_provider(&self, provider: &ProviderConfig) -> Result<(), RepositoryError>;

    /// 读取模型供应方配置。
    fn load_provider(&self, provider_id: &str) -> Result<Option<ProviderConfig>, RepositoryError>;

    /// 列出全部模型供应方配置。
    fn list_providers(&self) -> Result<Vec<ProviderConfig>, RepositoryError>;

    /// 保存模型档案。同一个 `model_profile_id` 重复保存是覆盖写入。
    fn save_model_profile(&self, profile: &ModelProfile) -> Result<(), RepositoryError>;

    /// 读取模型档案。
    fn load_model_profile(
        &self,
        model_profile_id: &str,
    ) -> Result<Option<ModelProfile>, RepositoryError>;

    /// 列出模型档案。`provider_id` 为 `Some` 时只列出该供应方的档案。
    fn list_model_profiles(
        &self,
        provider_id: Option<&str>,
    ) -> Result<Vec<ModelProfile>, RepositoryError>;

    /// 保存能力配置。同一个 `capability_config_id` 重复保存是覆盖写入。
    fn save_capability_config(
        &self,
        config: &CapabilityConfig,
    ) -> Result<(), RepositoryError>;

    /// 读取能力配置。
    fn load_capability_config(
        &self,
        capability_config_id: &str,
    ) -> Result<Option<CapabilityConfig>, RepositoryError>;

    /// 列出能力配置。`person_id` 为 `Some` 时只列出该数字人的配置。
    fn list_capability_configs(
        &self,
        person_id: Option<&str>,
    ) -> Result<Vec<CapabilityConfig>, RepositoryError>;
}

/// 会话与消息仓储。
///
/// 消息是追加式的：一条消息落库后内容不再变，
/// 需要改的是会话标题和最后一条消息这些会话级信息。
pub trait ConversationRepository {
    /// 保存会话。同一个 `conversation_id` 重复保存是覆盖写入。
    fn save_conversation(&self, conversation: &Conversation) -> Result<(), RepositoryError>;

    /// 读取会话。
    fn load_conversation(&self, conversation_id: &str) -> Result<Option<Conversation>, RepositoryError>;

    /// 列出某个数字人的会话，按更新时间倒序。
    fn list_conversations(&self, person_id: &str) -> Result<Vec<Conversation>, RepositoryError>;

    /// 追加一条消息。同一个 `message_id` 重复保存是覆盖写入。
    fn append_message(&self, message: &Message) -> Result<(), RepositoryError>;

    /// 读取某个会话的全部消息，按会话内顺序号排列。
    fn list_messages(&self, conversation_id: &str) -> Result<Vec<Message>, RepositoryError>;

    /// 读取某个会话的最后一条消息。
    ///
    /// 多轮对话续写上下文时只取最近这一条，不必把整段历史拉出来。
    fn last_message(&self, conversation_id: &str) -> Result<Option<Message>, RepositoryError>;
}

/// 知识仓储。
pub trait KnowledgeRepository {
    /// 保存知识条目。同一个 `knowledge_id` 重复保存是覆盖写入。
    fn save_item(&self, item: &KnowledgeItem) -> Result<(), RepositoryError>;

    /// 读取知识条目。
    fn load_item(&self, knowledge_id: &str) -> Result<Option<KnowledgeItem>, RepositoryError>;

    /// 列出某个数字人的知识条目，按更新时间倒序。
    fn list_items(
        &self,
        person_id: &str,
        filter: &KnowledgeFilter,
    ) -> Result<Vec<KnowledgeItem>, RepositoryError>;

    /// 删除知识条目，切片与来源随之删除。
    fn delete_item(&self, knowledge_id: &str) -> Result<(), RepositoryError>;

    /// 保存知识切片。
    fn save_chunks(&self, chunks: &[KnowledgeChunk]) -> Result<(), RepositoryError>;

    /// 读取某个条目的全部切片，按切片序号排列。
    fn list_chunks(&self, knowledge_id: &str) -> Result<Vec<KnowledgeChunk>, RepositoryError>;

    /// 保存知识来源。
    fn save_source(&self, source: &KnowledgeSource) -> Result<(), RepositoryError>;

    /// 读取某个条目的全部来源。
    fn list_sources(&self, knowledge_id: &str) -> Result<Vec<KnowledgeSource>, RepositoryError>;

    /// 保存知识快照。同一个 `snapshot_id` 重复保存是覆盖写入。
    fn save_snapshot(&self, snapshot: &KnowledgeSnapshot) -> Result<(), RepositoryError>;

    /// 读取知识快照。
    fn load_snapshot(&self, snapshot_id: &str) -> Result<Option<KnowledgeSnapshot>, RepositoryError>;
}

/// 记忆仓储。
pub trait MemoryRepository {
    /// 保存记忆条目。同一个 `memory_id` 重复保存是覆盖写入。
    fn save_item(&self, item: &MemoryItem) -> Result<(), RepositoryError>;

    /// 读取记忆条目。
    fn load_item(&self, memory_id: &str) -> Result<Option<MemoryItem>, RepositoryError>;

    /// 列出某个数字人的记忆条目，按更新时间倒序。
    fn list_items(
        &self,
        person_id: &str,
        filter: &MemoryFilter,
    ) -> Result<Vec<MemoryItem>, RepositoryError>;

    /// 删除记忆条目，事件与来源随之删除。
    fn delete_item(&self, memory_id: &str) -> Result<(), RepositoryError>;

    /// 追加一条记忆事件。
    fn append_event(&self, event: &MemoryEvent) -> Result<(), RepositoryError>;

    /// 读取某个记忆条目的全部事件，按发生时间排列。
    fn list_events(&self, memory_id: &str) -> Result<Vec<MemoryEvent>, RepositoryError>;

    /// 保存记忆来源。
    fn save_source(&self, source: &MemorySource) -> Result<(), RepositoryError>;

    /// 读取某个记忆条目的全部来源。
    fn list_sources(&self, memory_id: &str) -> Result<Vec<MemorySource>, RepositoryError>;
}

/// 知识检索端口。
///
/// 检索与存储分开：条目数据在知识仓储里，索引与查询在检索仓储里。
/// 索引可以随时重建，不影响条目本身。
pub trait KnowledgeSearchRepository {
    /// 为某个数字人重建全文索引。
    fn rebuild_index(&self, person_id: &str) -> Result<(), RepositoryError>;

    /// 检索知识切片，返回带来源追踪的命中。
    fn search(&self, query: &SearchQuery) -> Result<Vec<SearchHit>, RepositoryError>;
}

/// 知识向量端口。
///
/// 向量属于切片：检索时拿查询向量与这些向量比余弦相似度，
/// 找出「说法不同、意思相近」的片段（`docs/kernel.md` §2.7.3）。
pub trait EmbeddingRepository {
    /// 保存一条切片的向量。同一个 `chunk_id` 重复保存是覆盖写入。
    fn save_embedding(&self, record: &EmbeddingRecord) -> Result<(), RepositoryError>;

    /// 用向量检索切片，返回带来源追踪的命中，按相似度倒序。
    ///
    /// 只有维度与查询向量一致的向量参与比较：换了嵌入模型维度就变了，
    /// 混在一起比出来的数没有意义。
    ///
    /// **过滤条件与关键词那路一致**（生命周期、核验状态、知识分类）：
    /// 用户选了「只检索技术笔记」，向量那路也得照办——
    /// 两路过滤口径不一样，混出来的结果就没法看了。
    fn search_by_vector(
        &self,
        query: &SearchQuery,
        vector: &[f32],
    ) -> Result<Vec<SearchHit>, RepositoryError>;

    /// 删掉某个条目的全部向量。
    fn delete_embeddings(&self, knowledge_id: &str) -> Result<(), RepositoryError>;
}

/// 反馈事件端口。
///
/// 反馈是人格进化的入口：先落成事件，再按分类决定归谁管
/// （`docs/kernel.md` §2.4.2）。
pub trait FeedbackRepository {
    /// 保存一条反馈事件。同一个 `event_id` 重复保存是覆盖写入。
    fn save_event(&self, event: &FeedbackEvent) -> Result<(), RepositoryError>;

    /// 读取一条反馈事件。
    fn load_event(&self, event_id: &str) -> Result<Option<FeedbackEvent>, RepositoryError>;

    /// 列出某个数字人的反馈事件，按发生时间倒序。
    ///
    /// 分类列表为空表示全部。
    fn list_events(
        &self,
        person_id: &str,
        categories: &[FeedbackCategory],
    ) -> Result<Vec<FeedbackEvent>, RepositoryError>;
}

/// 变更提案端口。
pub trait ProposalRepository {
    /// 保存一条提案。同一个 `proposal_id` 重复保存是覆盖写入。
    fn save_proposal(&self, proposal: &ChangeProposal) -> Result<(), RepositoryError>;

    /// 读取一条提案。
    fn load_proposal(&self, proposal_id: &str) -> Result<Option<ChangeProposal>, RepositoryError>;

    /// 列出某个数字人的提案，按创建时间倒序。
    ///
    /// 状态列表为空表示全部。
    fn list_proposals(
        &self,
        person_id: &str,
        statuses: &[ProposalStatus],
    ) -> Result<Vec<ChangeProposal>, RepositoryError>;
}

/// 评测记录端口。
pub trait EvaluationRepository {
    /// 保存一次评测。同一个 `evaluation_id` 重复保存是覆盖写入。
    fn save_evaluation(&self, evaluation: &Evaluation) -> Result<(), RepositoryError>;

    /// 读取一次评测。
    fn load_evaluation(&self, evaluation_id: &str) -> Result<Option<Evaluation>, RepositoryError>;

    /// 列出某个数字人的评测记录，按评测时间倒序。
    fn list_evaluations(&self, person_id: &str) -> Result<Vec<Evaluation>, RepositoryError>;
}

/// 审计事件端口。
pub trait AuditRepository {
    /// 追加一条审计事件。
    fn append_event(&self, event: &AuditEvent) -> Result<(), RepositoryError>;

    /// 列出某个数字人的审计事件，按发生时间排列。
    fn list_events(&self, person_id: &str) -> Result<Vec<AuditEvent>, RepositoryError>;

    /// 数一数某个数字人在某段时间里对某个目标做过多少件事。
    ///
    /// **配额从这里数**（`docs/kernel.md` §2.9.1）：配额管的是「调了多少次」，
    /// 不是「成功了几次」——成功失败都算，所以这里数的是**全部事件**，
    /// 不看明细里写的是成是败。
    ///
    /// * `since`：只数这段时间**之后**发生的（含这一刻）。
    fn count_events(
        &self,
        person_id: &str,
        action: &str,
        target: &str,
        since: DateTime<Utc>,
    ) -> Result<u64, RepositoryError>;
}

/// 执行批准的仓储端口。
///
/// 批准是**一次性**的：用掉就不能再用——「批准发这一篇」不等于
/// 「批准以后都发」（`docs/kernel.md` §2.9.1）。
pub trait ApprovalRepository {
    /// 记一条批准。
    fn save_approval(&self, approval: &ExecutorApproval) -> Result<(), RepositoryError>;

    /// 找一条还没用掉的批准。
    ///
    /// 找不到就是没人点头——执行器要拦住它。
    fn find_unconsumed_approval(
        &self,
        person_id: &str,
        channel_id: &str,
        subject_id: &str,
    ) -> Result<Option<ExecutorApproval>, RepositoryError>;

    /// 列一个主题的全部批准记录（用掉的与没用的都算）。
    ///
    /// **留痕要能翻回去看**（kernel §2.9.1「批准要留痕」）：
    /// 只会记不会查的账，等于没让人核对过。
    /// 按批准时间倒序；`上限` 是界面一次拿多少。
    fn list_subject_approvals(
        &self,
        person_id: &str,
        channel_id: &str,
        subject_id: &str,
        上限: usize,
    ) -> Result<Vec<ExecutorApproval>, RepositoryError>;

    /// 标记批准已用掉。
    fn consume_approval(&self, approval_id: &str, at: DateTime<Utc>)
        -> Result<(), RepositoryError>;
}

/// 发布记录端口。
///
/// 发布记录是「发了哪一版、凭什么发的、回到哪一版」的留痕
/// （`docs/kernel.md` §2.4.4）。
pub trait ReleaseRepository {
    /// 保存一条发布记录。同一个 `release_id` 重复保存是覆盖写入。
    fn save_release(&self, record: &ReleaseRecord) -> Result<(), RepositoryError>;

    /// 读取一条发布记录。
    fn load_release(&self, release_id: &str) -> Result<Option<ReleaseRecord>, RepositoryError>;

    /// 列出某个数字人的发布记录，按发布时间倒序。
    fn list_releases(&self, person_id: &str) -> Result<Vec<ReleaseRecord>, RepositoryError>;
}

/// 首次启动向导端口。
///
/// 向导是**实例级**的事：该不该引导、标记完成、改显示名。
/// 它不是某个聚合的属性，因此单独一个端口，不塞进别的仓储里
/// （`docs/kernel.md` §8.1 约束 3）。
pub trait SetupRepository {
    /// 读向导状态。纯读：不写库。
    fn setup_status(&self) -> Result<SetupStatus, RepositoryError>;

    /// 标记向导已完成。之后这个实例不再弹向导。
    fn complete_setup(&self) -> Result<(), RepositoryError>;

    /// 改数字人显示名。
    ///
    /// 两处都要改：`app_meta` 是启动时的真值来源，人数表是界面上
    /// 实时读的地方——只改一处，下次启动就会被覆盖回去。
    fn rename_person(&self, display_name: &str) -> Result<(), RepositoryError>;
}

/// 备份与诊断端口。
///
/// 备份、恢复与诊断说的是**整个实例**的状况，不是某一个聚合的状态。
/// 诊断是只读的：它给人看现状，不给人改数据。
pub trait MaintenanceRepository {
    /// 建一份备份。
    fn create_backup(&self) -> Result<BackupInfo, RepositoryError>;

    /// 列出全部备份，按创建时间倒序。
    fn list_backups(&self) -> Result<Vec<BackupInfo>, RepositoryError>;

    /// 把某个备份摊到待恢复区，等下次启动应用。
    ///
    /// 恢复**不在运行中直接覆盖数据库**：应用开着数据库的时候
    /// 把它换掉，连接会拿着旧文件继续跑。
    fn stage_restore(&self, backup_id: &str) -> Result<(), RepositoryError>;

    /// 导出实例：建一份完整备份，把包拷进导出目录。
    ///
    /// 迁移到另一台机器的载体就是这个包——导出是给用户一个
    /// 拿得走的文件，不是另一种备份。
    fn export_instance(&self) -> Result<InstanceExport, RepositoryError>;

    /// 导入一个实例包：校验外来包，摊进待恢复区。
    ///
    /// **外来包不可信**：条目名、校验和、schema 兼容都要核过才摊。
    /// 与恢复一样，重启后才生效。
    fn import_instance(&self, package_path: &str) -> Result<BackupInfo, RepositoryError>;

    /// 导出诊断包：把内容写成一个 zip，落进导出目录。
    ///
    /// **包由用户显式生成**（产品化设计 §9.2）：排除密钥、源资料与
    /// 完整生成内容——这些在装配时就不该进来，写包的只管落盘。
    /// 返回包的路径，界面上要把「去哪拿」说给人听。
    fn export_diagnostic_bundle(
        &self,
        bundle: &DiagnosticBundle,
    ) -> Result<String, RepositoryError>;

    /// 最近的任务摘要：诊断包里给支持看的那份账。
    ///
    /// 只带标识、类型、状态与截断后的错误——完整错误可能带着
    /// 中间产物的话，那不属于诊断包该带的东西。
    fn recent_task_summaries(&self, limit: usize) -> Result<Vec<DiagnosticTask>, RepositoryError>;

    /// 清空日志。
    ///
    /// 日志有轮转（超限就删最旧的），但「现在全清掉」是用户
    /// 显式要的动作——界面上得有这个入口，先确认再删。
    fn clear_logs(&self) -> Result<(), RepositoryError>;

    /// 出一份诊断报告。
    fn diagnose(&self, app_version: &str, provider_id: &str)
        -> Result<DiagnosticReport, RepositoryError>;

    /// 写一条日志。
    fn write_log(&self, level: &str, message: &str) -> Result<(), RepositoryError>;

    /// 列出最近的日志。
    fn read_logs(&self, limit: usize) -> Result<Vec<LogEntry>, RepositoryError>;

    /// 列出实例的目录清单。
    ///
    /// 数据库文件的位置由存储层说了算——目录布局是存储层的事，
    /// 上层不该自己拼一遍路径。
    fn instance_paths(&self) -> Result<InstancePaths, RepositoryError>;
}
