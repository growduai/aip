//! 自持连接的仓储。
//!
//! 组合根需要长期持有仓储，但它不允许直接依赖数据库驱动
//! （`docs/kernel.md` §8.1 约束 5），因此由存储层提供这个入口：
//! 外部只看到 `vp_domain::ports` 里的接口，看不到 `rusqlite`。
//!
//! SQL 实现仍然只有一份：这里委托给既有的 SQLite 仓储。

use std::path::Path;

use chrono::{DateTime, Utc};
use rusqlite::Connection;
use vp_domain::artifact::{Artifact, Provenance};
use vp_domain::conversation::{Conversation, Message};
use vp_domain::executor::ExecutorApproval;
use vp_domain::feedback::{FeedbackCategory, FeedbackEvent};
use vp_domain::governance::{AuditEvent, ChangeProposal, Evaluation, ProposalStatus, ReleaseRecord};
use vp_domain::knowledge::{
    EmbeddingRecord, KnowledgeChunk, KnowledgeFilter, KnowledgeItem, KnowledgeSnapshot,
    KnowledgeSource, SearchHit, SearchQuery,
};
use vp_domain::memory::{MemoryEvent, MemoryFilter, MemoryItem, MemorySource};
use vp_domain::persona::{
    AssetKind, AssetVersions, PersonaAsset, PersonaContract, PersonaRelease,
};
use vp_domain::ports::{
    ApprovalRepository, ArtifactRepository, AuditRepository, ConversationRepository,
    EmbeddingRepository,
    EvaluationRepository, FeedbackRepository, KnowledgeRepository, KnowledgeSearchRepository,
    MemoryRepository,
    PersonRepository, PersonaRepository, ProposalRepository, ReleaseRepository, RepositoryError,
    SettingsRepository, SkillRepository, TaskRepository, ToolRepository, UserToolRepository,
};
use vp_domain::settings::{CapabilityConfig, ModelProfile, ProviderConfig};
use vp_domain::skill::{Skill, SkillVersion};
use vp_domain::skill::tool::{Tool, ToolVersion};
use vp_domain::skill::user_tool::UserTool;
use vp_domain::task::{Task, TaskContextSnapshot, TaskStatus, TaskStep, 任务命中};

use crate::error::StorageError;
use crate::repository::{
    SqliteArtifactRepository, SqliteAuditRepository, SqliteConversationRepository,
    SqliteEmbeddingRepository, SqliteEvaluationRepository, SqliteFeedbackRepository,
    SqliteKnowledgeRepository,
    SqliteKnowledgeSearchRepository, SqliteMemoryRepository, SqlitePersonaRepository,
    SqlitePersonRepository, SqliteProposalRepository, SqliteReleaseRepository,
    SqliteApprovalRepository, SqliteSettingsRepository, SqliteSkillRepository,
    SqliteTaskRepository, SqliteToolRepository, SqliteUserToolRepository,
};

/// 自持连接的数字人仓储。
#[derive(Debug)]
pub struct OwnedPersonRepository {
    conn: Connection,
}

impl OwnedPersonRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl PersonRepository for OwnedPersonRepository {
    fn upsert_person(&self, person: &vp_domain::ports::VPerson) -> Result<(), RepositoryError> {
        SqlitePersonRepository::new(&self.conn).upsert_person(person)
    }

    fn get_person(&self, person_id: &str) -> Result<Option<vp_domain::ports::VPerson>, RepositoryError> {
        SqlitePersonRepository::new(&self.conn).get_person(person_id)
    }
}

/// 自持连接的人格仓储。
#[derive(Debug)]
pub struct OwnedPersonaRepository {
    conn: Connection,
}

impl OwnedPersonaRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl PersonaRepository for OwnedPersonaRepository {
    fn save_asset(
        &self,
        person_id: &str,
        kind: AssetKind,
        version: i64,
        asset: &PersonaAsset,
    ) -> Result<(), RepositoryError> {
        SqlitePersonaRepository::new(&self.conn).save_asset(person_id, kind, version, asset)
    }

    fn latest_asset_version(
        &self,
        person_id: &str,
        kind: AssetKind,
    ) -> Result<Option<i64>, RepositoryError> {
        SqlitePersonaRepository::new(&self.conn).latest_asset_version(person_id, kind)
    }

    fn load_asset(
        &self,
        person_id: &str,
        kind: AssetKind,
        version: i64,
    ) -> Result<Option<PersonaAsset>, RepositoryError> {
        SqlitePersonaRepository::new(&self.conn).load_asset(person_id, kind, version)
    }

    fn load_contract(
        &self,
        person_id: &str,
        versions: &AssetVersions,
    ) -> Result<Option<PersonaContract>, RepositoryError> {
        SqlitePersonaRepository::new(&self.conn).load_contract(person_id, versions)
    }

    fn save_release(&self, release: &PersonaRelease) -> Result<(), RepositoryError> {
        SqlitePersonaRepository::new(&self.conn).save_release(release)
    }

    fn load_release(&self, release_id: &str) -> Result<Option<PersonaRelease>, RepositoryError> {
        SqlitePersonaRepository::new(&self.conn).load_release(release_id)
    }

    fn latest_released(&self, person_id: &str) -> Result<Option<PersonaRelease>, RepositoryError> {
        SqlitePersonaRepository::new(&self.conn).latest_released(person_id)
    }

    fn list_releases(&self, person_id: &str) -> Result<Vec<PersonaRelease>, RepositoryError> {
        SqlitePersonaRepository::new(&self.conn).list_releases(person_id)
    }
}

/// 自持连接的任务仓储。
#[derive(Debug)]
pub struct OwnedTaskRepository {
    conn: Connection,
}

impl OwnedTaskRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl TaskRepository for OwnedTaskRepository {
    fn save_task(&self, task: &Task) -> Result<(), RepositoryError> {
        SqliteTaskRepository::new(&self.conn).save_task(task)
    }

    fn load_task(&self, task_id: &str) -> Result<Option<Task>, RepositoryError> {
        SqliteTaskRepository::new(&self.conn).load_task(task_id)
    }

    fn delete_task(&self, task_id: &str) -> Result<(), RepositoryError> {
        SqliteTaskRepository::new(&self.conn).delete_task(task_id)
    }

    fn 写入上下文(&self, snapshot: &TaskContextSnapshot) -> Result<(), RepositoryError> {
        SqliteTaskRepository::new(&self.conn).写入上下文(snapshot)
    }

    fn load_context(&self, task_id: &str) -> Result<Option<TaskContextSnapshot>, RepositoryError> {
        SqliteTaskRepository::new(&self.conn).load_context(task_id)
    }

    fn save_step(&self, step: &TaskStep) -> Result<(), RepositoryError> {
        SqliteTaskRepository::new(&self.conn).save_step(step)
    }

    fn list_steps(&self, task_id: &str) -> Result<Vec<TaskStep>, RepositoryError> {
        SqliteTaskRepository::new(&self.conn).list_steps(task_id)
    }

    fn list_tasks(
        &self,
        person_id: &str,
        statuses: &[TaskStatus],
    ) -> Result<Vec<Task>, RepositoryError> {
        SqliteTaskRepository::new(&self.conn).list_tasks(person_id, statuses)
    }

    fn list_tasks_by_skill(
        &self,
        person_id: &str,
        skill_id: &str,
    ) -> Result<Vec<任务命中>, RepositoryError> {
        SqliteTaskRepository::new(&self.conn).list_tasks_by_skill(person_id, skill_id)
    }

    fn list_tasks_by_tool(
        &self,
        person_id: &str,
        tool_id: &str,
    ) -> Result<Vec<任务命中>, RepositoryError> {
        SqliteTaskRepository::new(&self.conn).list_tasks_by_tool(person_id, tool_id)
    }
}

/// 自持连接的产物与溯源仓储。
#[derive(Debug)]
pub struct OwnedArtifactRepository {
    conn: Connection,
}

impl OwnedArtifactRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl ArtifactRepository for OwnedArtifactRepository {
    fn save_artifact(&self, artifact: &Artifact) -> Result<(), RepositoryError> {
        SqliteArtifactRepository::new(&self.conn).save_artifact(artifact)
    }

    fn load_artifact(&self, artifact_id: &str) -> Result<Option<Artifact>, RepositoryError> {
        SqliteArtifactRepository::new(&self.conn).load_artifact(artifact_id)
    }

    fn list_artifacts(
        &self,
        person_id: &str,
        task_id: Option<&str>,
    ) -> Result<Vec<Artifact>, RepositoryError> {
        SqliteArtifactRepository::new(&self.conn).list_artifacts(person_id, task_id)
    }

    fn save_provenance(&self, provenance: &Provenance) -> Result<(), RepositoryError> {
        SqliteArtifactRepository::new(&self.conn).save_provenance(provenance)
    }

    fn load_provenance(&self, artifact_id: &str) -> Result<Option<Provenance>, RepositoryError> {
        SqliteArtifactRepository::new(&self.conn).load_provenance(artifact_id)
    }

    fn list_provenance(&self, person_id: &str) -> Result<Vec<Provenance>, RepositoryError> {
        SqliteArtifactRepository::new(&self.conn).list_provenance(person_id)
    }
}

/// 自持连接的技能仓储。
#[derive(Debug)]
pub struct OwnedSkillRepository {
    conn: Connection,
}

impl OwnedSkillRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl SkillRepository for OwnedSkillRepository {
    fn save_skill(&self, skill: &Skill) -> Result<(), RepositoryError> {
        SqliteSkillRepository::new(&self.conn).save_skill(skill)
    }

    fn load_skill(&self, skill_id: &str) -> Result<Option<Skill>, RepositoryError> {
        SqliteSkillRepository::new(&self.conn).load_skill(skill_id)
    }

    fn list_skills(&self, enabled_only: bool) -> Result<Vec<Skill>, RepositoryError> {
        SqliteSkillRepository::new(&self.conn).list_skills(enabled_only)
    }

    fn save_version(&self, version: &SkillVersion) -> Result<(), RepositoryError> {
        SqliteSkillRepository::new(&self.conn).save_version(version)
    }

    fn load_version(&self, skill_version_id: &str) -> Result<Option<SkillVersion>, RepositoryError> {
        SqliteSkillRepository::new(&self.conn).load_version(skill_version_id)
    }

    fn list_versions(&self, skill_id: &str) -> Result<Vec<SkillVersion>, RepositoryError> {
        SqliteSkillRepository::new(&self.conn).list_versions(skill_id)
    }

    fn latest_version(&self, skill_id: &str) -> Result<Option<SkillVersion>, RepositoryError> {
        SqliteSkillRepository::new(&self.conn).latest_version(skill_id)
    }
}

/// 自持连接的配置仓储。
#[derive(Debug)]
pub struct OwnedSettingsRepository {
    conn: Connection,
}

impl OwnedSettingsRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl SettingsRepository for OwnedSettingsRepository {
    fn save_provider(&self, provider: &ProviderConfig) -> Result<(), RepositoryError> {
        SqliteSettingsRepository::new(&self.conn).save_provider(provider)
    }

    fn load_provider(&self, provider_id: &str) -> Result<Option<ProviderConfig>, RepositoryError> {
        SqliteSettingsRepository::new(&self.conn).load_provider(provider_id)
    }

    fn list_providers(&self) -> Result<Vec<ProviderConfig>, RepositoryError> {
        SqliteSettingsRepository::new(&self.conn).list_providers()
    }

    fn save_model_profile(&self, profile: &ModelProfile) -> Result<(), RepositoryError> {
        SqliteSettingsRepository::new(&self.conn).save_model_profile(profile)
    }

    fn load_model_profile(
        &self,
        model_profile_id: &str,
    ) -> Result<Option<ModelProfile>, RepositoryError> {
        SqliteSettingsRepository::new(&self.conn).load_model_profile(model_profile_id)
    }

    fn list_model_profiles(
        &self,
        provider_id: Option<&str>,
    ) -> Result<Vec<ModelProfile>, RepositoryError> {
        SqliteSettingsRepository::new(&self.conn).list_model_profiles(provider_id)
    }

    fn save_capability_config(
        &self,
        config: &CapabilityConfig,
    ) -> Result<(), RepositoryError> {
        SqliteSettingsRepository::new(&self.conn).save_capability_config(config)
    }

    fn load_capability_config(
        &self,
        capability_config_id: &str,
    ) -> Result<Option<CapabilityConfig>, RepositoryError> {
        SqliteSettingsRepository::new(&self.conn).load_capability_config(capability_config_id)
    }

    fn list_capability_configs(
        &self,
        person_id: Option<&str>,
    ) -> Result<Vec<CapabilityConfig>, RepositoryError> {
        SqliteSettingsRepository::new(&self.conn).list_capability_configs(person_id)
    }
}

/// 自持连接的会话与消息仓储。
#[derive(Debug)]
pub struct OwnedConversationRepository {
    conn: Connection,
}

impl OwnedConversationRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl ConversationRepository for OwnedConversationRepository {
    fn save_conversation(&self, conversation: &Conversation) -> Result<(), RepositoryError> {
        SqliteConversationRepository::new(&self.conn).save_conversation(conversation)
    }

    fn load_conversation(
        &self,
        conversation_id: &str,
    ) -> Result<Option<Conversation>, RepositoryError> {
        SqliteConversationRepository::new(&self.conn).load_conversation(conversation_id)
    }

    fn list_conversations(&self, person_id: &str) -> Result<Vec<Conversation>, RepositoryError> {
        SqliteConversationRepository::new(&self.conn).list_conversations(person_id)
    }

    fn append_message(&self, message: &Message) -> Result<(), RepositoryError> {
        SqliteConversationRepository::new(&self.conn).append_message(message)
    }

    fn list_messages(&self, conversation_id: &str) -> Result<Vec<Message>, RepositoryError> {
        SqliteConversationRepository::new(&self.conn).list_messages(conversation_id)
    }

    fn last_message(&self, conversation_id: &str) -> Result<Option<Message>, RepositoryError> {
        SqliteConversationRepository::new(&self.conn).last_message(conversation_id)
    }
}

/// 自持连接的知识仓储。
#[derive(Debug)]
pub struct OwnedKnowledgeRepository {
    conn: Connection,
}

impl OwnedKnowledgeRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl KnowledgeRepository for OwnedKnowledgeRepository {
    fn save_item(&self, item: &KnowledgeItem) -> Result<(), RepositoryError> {
        SqliteKnowledgeRepository::new(&self.conn).save_item(item)
    }

    fn load_item(&self, knowledge_id: &str) -> Result<Option<KnowledgeItem>, RepositoryError> {
        SqliteKnowledgeRepository::new(&self.conn).load_item(knowledge_id)
    }

    fn list_items(
        &self,
        person_id: &str,
        filter: &KnowledgeFilter,
    ) -> Result<Vec<KnowledgeItem>, RepositoryError> {
        SqliteKnowledgeRepository::new(&self.conn).list_items(person_id, filter)
    }

    fn delete_item(&self, knowledge_id: &str) -> Result<(), RepositoryError> {
        SqliteKnowledgeRepository::new(&self.conn).delete_item(knowledge_id)
    }

    fn save_chunks(&self, chunks: &[KnowledgeChunk]) -> Result<(), RepositoryError> {
        SqliteKnowledgeRepository::new(&self.conn).save_chunks(chunks)
    }

    fn list_chunks(&self, knowledge_id: &str) -> Result<Vec<KnowledgeChunk>, RepositoryError> {
        SqliteKnowledgeRepository::new(&self.conn).list_chunks(knowledge_id)
    }

    fn save_source(&self, source: &KnowledgeSource) -> Result<(), RepositoryError> {
        SqliteKnowledgeRepository::new(&self.conn).save_source(source)
    }

    fn list_sources(&self, knowledge_id: &str) -> Result<Vec<KnowledgeSource>, RepositoryError> {
        SqliteKnowledgeRepository::new(&self.conn).list_sources(knowledge_id)
    }

    fn save_snapshot(&self, snapshot: &KnowledgeSnapshot) -> Result<(), RepositoryError> {
        SqliteKnowledgeRepository::new(&self.conn).save_snapshot(snapshot)
    }

    fn load_snapshot(
        &self,
        snapshot_id: &str,
    ) -> Result<Option<KnowledgeSnapshot>, RepositoryError> {
        SqliteKnowledgeRepository::new(&self.conn).load_snapshot(snapshot_id)
    }
}

/// 自持连接的知识检索仓储。
#[derive(Debug)]
pub struct OwnedKnowledgeSearchRepository {
    conn: Connection,
}

impl OwnedKnowledgeSearchRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl KnowledgeSearchRepository for OwnedKnowledgeSearchRepository {
    fn rebuild_index(&self, person_id: &str) -> Result<(), RepositoryError> {
        SqliteKnowledgeSearchRepository::new(&self.conn).rebuild_index(person_id)
    }

    fn search(&self, query: &SearchQuery) -> Result<Vec<SearchHit>, RepositoryError> {
        SqliteKnowledgeSearchRepository::new(&self.conn).search(query)
    }
}

/// 自持连接的知识向量仓储。
#[derive(Debug)]
pub struct OwnedEmbeddingRepository {
    conn: Connection,
}

impl OwnedEmbeddingRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl EmbeddingRepository for OwnedEmbeddingRepository {
    fn save_embedding(&self, record: &EmbeddingRecord) -> Result<(), RepositoryError> {
        SqliteEmbeddingRepository::new(&self.conn).save_embedding(record)
    }

    fn search_by_vector(
        &self,
        query: &SearchQuery,
        vector: &[f32],
    ) -> Result<Vec<SearchHit>, RepositoryError> {
        SqliteEmbeddingRepository::new(&self.conn).search_by_vector(query, vector)
    }

    fn delete_embeddings(&self, knowledge_id: &str) -> Result<(), RepositoryError> {
        SqliteEmbeddingRepository::new(&self.conn).delete_embeddings(knowledge_id)
    }
}

/// 自持连接的记忆仓储。
#[derive(Debug)]
pub struct OwnedMemoryRepository {
    conn: Connection,
}

impl OwnedMemoryRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl MemoryRepository for OwnedMemoryRepository {
    fn save_item(&self, item: &MemoryItem) -> Result<(), RepositoryError> {
        SqliteMemoryRepository::new(&self.conn).save_item(item)
    }

    fn load_item(&self, memory_id: &str) -> Result<Option<MemoryItem>, RepositoryError> {
        SqliteMemoryRepository::new(&self.conn).load_item(memory_id)
    }

    fn list_items(
        &self,
        person_id: &str,
        filter: &MemoryFilter,
    ) -> Result<Vec<MemoryItem>, RepositoryError> {
        SqliteMemoryRepository::new(&self.conn).list_items(person_id, filter)
    }

    fn delete_item(&self, memory_id: &str) -> Result<(), RepositoryError> {
        SqliteMemoryRepository::new(&self.conn).delete_item(memory_id)
    }

    fn append_event(&self, event: &MemoryEvent) -> Result<(), RepositoryError> {
        SqliteMemoryRepository::new(&self.conn).append_event(event)
    }

    fn list_events(&self, memory_id: &str) -> Result<Vec<MemoryEvent>, RepositoryError> {
        SqliteMemoryRepository::new(&self.conn).list_events(memory_id)
    }

    fn save_source(&self, source: &MemorySource) -> Result<(), RepositoryError> {
        SqliteMemoryRepository::new(&self.conn).save_source(source)
    }

    fn list_sources(&self, memory_id: &str) -> Result<Vec<MemorySource>, RepositoryError> {
        SqliteMemoryRepository::new(&self.conn).list_sources(memory_id)
    }
}

/// 自持连接的反馈事件仓储。
#[derive(Debug)]
pub struct OwnedFeedbackRepository {
    conn: Connection,
}

impl OwnedFeedbackRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl FeedbackRepository for OwnedFeedbackRepository {
    fn save_event(&self, event: &FeedbackEvent) -> Result<(), RepositoryError> {
        SqliteFeedbackRepository::new(&self.conn).save_event(event)
    }

    fn load_event(&self, event_id: &str) -> Result<Option<FeedbackEvent>, RepositoryError> {
        SqliteFeedbackRepository::new(&self.conn).load_event(event_id)
    }

    fn list_events(
        &self,
        person_id: &str,
        categories: &[FeedbackCategory],
    ) -> Result<Vec<FeedbackEvent>, RepositoryError> {
        SqliteFeedbackRepository::new(&self.conn).list_events(person_id, categories)
    }
}

/// 自持连接的变更提案仓储。
#[derive(Debug)]
pub struct OwnedProposalRepository {
    conn: Connection,
}

impl OwnedProposalRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl ProposalRepository for OwnedProposalRepository {
    fn save_proposal(&self, proposal: &ChangeProposal) -> Result<(), RepositoryError> {
        SqliteProposalRepository::new(&self.conn).save_proposal(proposal)
    }

    fn load_proposal(&self, proposal_id: &str) -> Result<Option<ChangeProposal>, RepositoryError> {
        SqliteProposalRepository::new(&self.conn).load_proposal(proposal_id)
    }

    fn list_proposals(
        &self,
        person_id: &str,
        statuses: &[ProposalStatus],
    ) -> Result<Vec<ChangeProposal>, RepositoryError> {
        SqliteProposalRepository::new(&self.conn).list_proposals(person_id, statuses)
    }
}

/// 自持连接的评测记录仓储。
#[derive(Debug)]
pub struct OwnedEvaluationRepository {
    conn: Connection,
}

impl OwnedEvaluationRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl EvaluationRepository for OwnedEvaluationRepository {
    fn save_evaluation(&self, evaluation: &Evaluation) -> Result<(), RepositoryError> {
        SqliteEvaluationRepository::new(&self.conn).save_evaluation(evaluation)
    }

    fn load_evaluation(&self, evaluation_id: &str) -> Result<Option<Evaluation>, RepositoryError> {
        SqliteEvaluationRepository::new(&self.conn).load_evaluation(evaluation_id)
    }

    fn list_evaluations(&self, person_id: &str) -> Result<Vec<Evaluation>, RepositoryError> {
        SqliteEvaluationRepository::new(&self.conn).list_evaluations(person_id)
    }
}

/// 自持连接的审计事件仓储。
#[derive(Debug)]
pub struct OwnedAuditRepository {
    conn: Connection,
}

impl OwnedAuditRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl AuditRepository for OwnedAuditRepository {
    fn append_event(&self, event: &AuditEvent) -> Result<(), RepositoryError> {
        SqliteAuditRepository::new(&self.conn).append_event(event)
    }

    fn list_events(&self, person_id: &str) -> Result<Vec<AuditEvent>, RepositoryError> {
        SqliteAuditRepository::new(&self.conn).list_events(person_id)
    }

    fn count_events(
        &self,
        person_id: &str,
        action: &str,
        target: &str,
        since: DateTime<Utc>,
    ) -> Result<u64, RepositoryError> {
        SqliteAuditRepository::new(&self.conn).count_events(person_id, action, target, since)
    }
}

/// 自持连接的发布记录仓储。
#[derive(Debug)]
pub struct OwnedReleaseRepository {
    conn: Connection,
}

impl OwnedReleaseRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl ReleaseRepository for OwnedReleaseRepository {
    fn save_release(&self, record: &ReleaseRecord) -> Result<(), RepositoryError> {
        SqliteReleaseRepository::new(&self.conn).save_release(record)
    }

    fn load_release(&self, release_id: &str) -> Result<Option<ReleaseRecord>, RepositoryError> {
        SqliteReleaseRepository::new(&self.conn).load_release(release_id)
    }

    fn list_releases(&self, person_id: &str) -> Result<Vec<ReleaseRecord>, RepositoryError> {
        SqliteReleaseRepository::new(&self.conn).list_releases(person_id)
    }
}

/// 拥有数据库连接的批准仓储。
#[derive(Debug)]
pub struct OwnedApprovalRepository {
    conn: Connection,
}

impl OwnedApprovalRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl ApprovalRepository for OwnedApprovalRepository {
    fn save_approval(&self, approval: &ExecutorApproval) -> Result<(), RepositoryError> {
        SqliteApprovalRepository::new(&self.conn).save_approval(approval)
    }

    fn find_unconsumed_approval(
        &self,
        person_id: &str,
        channel_id: &str,
        subject_id: &str,
    ) -> Result<Option<ExecutorApproval>, RepositoryError> {
        SqliteApprovalRepository::new(&self.conn)
            .find_unconsumed_approval(person_id, channel_id, subject_id)
    }

    fn list_subject_approvals(
        &self,
        person_id: &str,
        channel_id: &str,
        subject_id: &str,
        上限: usize,
    ) -> Result<Vec<ExecutorApproval>, RepositoryError> {
        SqliteApprovalRepository::new(&self.conn)
            .list_subject_approvals(person_id, channel_id, subject_id, 上限)
    }

    fn consume_approval(
        &self,
        approval_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), RepositoryError> {
        SqliteApprovalRepository::new(&self.conn).consume_approval(approval_id, at)
    }
}

/// 拥有数据库连接的工具仓储。
#[derive(Debug)]
pub struct OwnedToolRepository {
    conn: Connection,
}

impl OwnedToolRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl ToolRepository for OwnedToolRepository {
    fn save_tool(&self, tool: &Tool) -> Result<(), RepositoryError> {
        SqliteToolRepository::new(&self.conn).save_tool(tool)
    }

    fn load_tool(&self, tool_id: &str) -> Result<Option<Tool>, RepositoryError> {
        SqliteToolRepository::new(&self.conn).load_tool(tool_id)
    }

    fn list_tools(&self, enabled_only: bool) -> Result<Vec<Tool>, RepositoryError> {
        SqliteToolRepository::new(&self.conn).list_tools(enabled_only)
    }

    fn save_version(&self, version: &ToolVersion) -> Result<(), RepositoryError> {
        SqliteToolRepository::new(&self.conn).save_version(version)
    }

    fn load_version(&self, tool_version_id: &str) -> Result<Option<ToolVersion>, RepositoryError> {
        SqliteToolRepository::new(&self.conn).load_version(tool_version_id)
    }

    fn list_versions(&self, tool_id: &str) -> Result<Vec<ToolVersion>, RepositoryError> {
        SqliteToolRepository::new(&self.conn).list_versions(tool_id)
    }

    fn latest_version(&self, tool_id: &str) -> Result<Option<ToolVersion>, RepositoryError> {
        SqliteToolRepository::new(&self.conn).latest_version(tool_id)
    }

    fn delete_tool(&self, tool_id: &str) -> Result<(), RepositoryError> {
        SqliteToolRepository::new(&self.conn).delete_tool(tool_id)
    }
}

/// 拥有数据库连接的用户工具仓储。
#[derive(Debug)]
pub struct OwnedUserToolRepository {
    conn: Connection,
}

impl OwnedUserToolRepository {
    /// 打开实例数据库。schema 必须已经迁移过。
    pub fn open(db_path: &Path) -> Result<Self, StorageError> {
        Ok(Self {
            conn: crate::sqlite::open_database(db_path)?,
        })
    }
}

impl UserToolRepository for OwnedUserToolRepository {
    fn save_user_tool(&self, tool: &UserTool) -> Result<(), RepositoryError> {
        SqliteUserToolRepository::new(&self.conn).save_user_tool(tool)
    }

    fn load_user_tool(&self, tool_id: &str) -> Result<Option<UserTool>, RepositoryError> {
        SqliteUserToolRepository::new(&self.conn).load_user_tool(tool_id)
    }

    fn list_user_tools(&self) -> Result<Vec<UserTool>, RepositoryError> {
        SqliteUserToolRepository::new(&self.conn).list_user_tools()
    }

    fn delete_user_tool(&self, tool_id: &str) -> Result<(), RepositoryError> {
        SqliteUserToolRepository::new(&self.conn).delete_user_tool(tool_id)
    }
}
