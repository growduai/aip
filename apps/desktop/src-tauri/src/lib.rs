//! v-people 桌面端壳。
//!
//! 这里是组合根：装配具体存储、运行时与应用服务，并把它们暴露给前端。
//! `docs/kernel.md` §8.1 的依赖约束不禁止组合根同时依赖编排层与存储层——
//! 它禁止的是**编排层或运行时**依赖具体存储实现。

pub mod backup;
pub mod chat;
pub mod commands;
pub mod creation;
pub mod credentials;
pub mod diagnostics;
pub mod engine;
pub mod events;
pub mod governance;
pub mod execution;
pub mod executor;
pub mod help;
pub mod home;
pub mod knowledge;
pub mod memory;
pub mod persona;
pub mod provider;
pub mod settings;
pub mod setup;
pub mod skill;
pub mod tool;
pub mod studio;
pub mod task;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tauri::Manager;
use vp_provider::adapter::ModelAdapter;
use vp_provider::embedding::EmbeddingAdapter;
use vp_provider::rerank::RerankAdapter;
use vp_provider::MockProvider;
use vp_storage::bootstrap::{database_path, ensure_instance, InstanceInfo};
use vp_storage::instance_lock::InstanceLock;
use vp_storage::repository::{
    FileIdentityAssetRepository, OwnedArtifactRepository, OwnedApprovalRepository, OwnedAuditRepository,
    OwnedConversationRepository, OwnedEmbeddingRepository, OwnedEvaluationRepository,
    OwnedFeedbackRepository, OwnedKnowledgeRepository, OwnedKnowledgeSearchRepository,
    OwnedMaintenanceRepository, OwnedMemoryRepository,
    OwnedPersonaRepository, OwnedPersonRepository, OwnedProposalRepository, OwnedReleaseRepository,
    OwnedSettingsRepository, OwnedSetupRepository, OwnedSkillRepository, OwnedTaskRepository,
    OwnedToolRepository, OwnedUserToolRepository,
};
use vp_storage::StorageError;

pub use commands::InstanceInfoDto;

/// 首次启动创建的数字人名称。
const DEFAULT_PERSON_NAME: &str = "v-people";

/// 应用状态：当前实例信息与其仓储。
///
/// **不派生 `Debug`**：事件发布口是一个 trait 对象，
/// 派生出来的 `Debug` 要求它也实现 `Debug`——
/// 那只是为了让日志好看而给发布口加的约束，不该有。
pub struct AppState {
    pub instance: InstanceInfo,
    /// 本次启动应用的恢复结果。
    ///
    /// 没有恢复过就是空。恢复过就有——**包括缺失的文件**：
    /// 「恢复成功但数据不全」得让人知道（`docs/v-people-single-machine-architecture-v1.2.md`
    /// §10.2 第 6 步：加载数字人并显示恢复结果）。
    pub 恢复结果: Option<vp_domain::instance::RestoreResult>,
    /// 实例锁：保证同一个数据目录只有一个进程在用。
    ///
    /// 持锁期间这个状态是活的；状态被丢弃时锁随之释放
    /// （`docs/v-people-single-machine-architecture-v1.2.md` §5.2）。
    pub instance_lock: InstanceLock,
    /// 数字人主体仓储。
    ///
    /// SQLite 连接是 `Send` 但不是 `Sync`，而 Tauri 要求托管状态
    /// `Send + Sync`，因此用互斥锁包一层。
    pub people: Mutex<OwnedPersonRepository>,
    /// 人格仓储。
    pub persona: Mutex<OwnedPersonaRepository>,
    /// 任务仓储。
    pub tasks: Mutex<OwnedTaskRepository>,
    /// 产物与溯源仓储。
    pub artifacts: Mutex<OwnedArtifactRepository>,
    /// 会话与消息仓储。
    pub conversations: Mutex<OwnedConversationRepository>,
    /// 知识仓储。
    pub knowledge: Mutex<OwnedKnowledgeRepository>,
    /// 知识向量仓储：向量挂在切片上。
    pub embeddings: Mutex<OwnedEmbeddingRepository>,
    /// 工具仓储：工具注册表与版本。
    pub tools: Mutex<OwnedToolRepository>,
    /// 用户工具仓储：用户自己加的那些工具。
    pub user_tools: Mutex<OwnedUserToolRepository>,
    /// 知识检索仓储（全文索引）。
    pub knowledge_search: Mutex<OwnedKnowledgeSearchRepository>,
    /// 记忆仓储。
    pub memory: Mutex<OwnedMemoryRepository>,
    /// 反馈仓储。
    pub feedback: Mutex<OwnedFeedbackRepository>,
    /// 变更提案仓储。
    pub proposals: Mutex<OwnedProposalRepository>,
    /// 评测仓储。
    pub evaluations: Mutex<OwnedEvaluationRepository>,
    /// 审计事件仓储。
    pub audits: Mutex<OwnedAuditRepository>,
    /// 执行批准仓储：有人点头才能做的对外动作。
    pub approvals: Mutex<OwnedApprovalRepository>,
    /// 发布记录仓储。
    pub releases: Mutex<OwnedReleaseRepository>,
    /// 模型供应方。
    ///
    /// P3 用本地 mock 供应方：它不联网、不花钱、结果可复现，
    /// 让整条任务链路能在这台机器上跑通（`docs/kernel.md` §13.4）。
    ///
    /// 它负责图像、语音、视频这些模态——真实供应方只出文本。
    pub provider: MockProvider,
    /// 嵌入模型：把文本变成向量。
    ///
    /// 配了 MiniMax 的嵌入端点就用真的，没配就用本机确定性向量
    /// （词袋，**不是语义向量**）。
    pub embedding: Box<dyn EmbeddingAdapter>,
    ///
    /// 配了真实供应方（`provider::选文本供应方`）就用真的，
    /// 没配就还是本地 mock。分开两个供应方，产物溯源里的
    /// 「用了哪个供应方」才不是假的（`docs/kernel.md` §2.3.3）。
    ///
    /// **是 `Arc` 不是 `Box`**：创作的后台线程要自己一份
    /// （`ModelAdapter: Send + Sync`，`Arc` 也就 `Send + Sync`）。
    pub text_provider: Arc<dyn ModelAdapter>,
    /// 语义判别器：L2 语义核验由此才有得跑。
    ///
    /// **跟文本供应方同一个模型**：判别是模型活儿，
    /// 换模型时两处一起换（`docs/kernel.md` §2.7.4）。
    ///
    /// **挂上不等于启用**：还要看设置里的开关与用户这次的勾选。
    pub judge: Box<dyn vp_domain::knowledge::语义判别器>,
    /// 重排器：把召回的候选重新排一遍。
    ///
    /// **默认没有**：重排要调模型，每次检索多一次调用。
    /// 设了 `MINIMAX_RERANK=1` 或 `MINIMAX_RERANK_MODEL` 才有
    /// （`provider::选重排器`）。
    pub rerank: Option<Box<dyn RerankAdapter>>,
    /// 产物落盘目录。
    pub assets_dir: PathBuf,
    /// 导出目录：作品从这里被拷出去，原件不动。
    pub exports_dir: PathBuf,
    /// 技能仓储：技能定义与技能版本。
    pub skills: Mutex<OwnedSkillRepository>,
    /// 配置仓储：模型供应方、模型档案与能力配置。
    pub settings: Mutex<OwnedSettingsRepository>,
    /// 身份资产仓储。
    ///
    /// 声音与视觉身份资产是文件，落在实例的资产目录里
    /// （`docs/kernel.md` §2.11）。它是无状态的，但读写要走同一把锁：
    /// 清单是整份覆盖写的。
    pub identity_assets: Mutex<FileIdentityAssetRepository>,
    /// 事件发布口：把编排层的过程说给界面听。
    ///
    /// 启动时先挂一个静默的，等 Tauri 的句柄到手再换成真的
    /// （组合根在 `setup` 里装配）。
    pub events: Box<dyn vp_application::events::事件发布器>,
    /// 首次启动向导端口：实例级的事，不锁——它自己开连接。
    pub setup: OwnedSetupRepository,
    /// 备份与诊断端口：实例级的事，不锁——它自己开连接。
    pub maintenance: OwnedMaintenanceRepository,
}

impl std::fmt::Debug for AppState {
    /// 只报关键路径，不报仓储内部。
    ///
    /// 状态里有事件发布口（trait 对象），派生 `Debug` 会要求它也实现
    /// `Debug`——那只是给日志好看加的约束，不该有。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("instance", &self.instance)
            .field("assets_dir", &self.assets_dir)
            .field("exports_dir", &self.exports_dir)
            .finish_non_exhaustive()
    }
}

impl AppState {
    /// 初始化实例并装配全部仓储。
    ///
    /// 组合根只有这一个入口：实例目录、数据库、迁移与首个数字人
    /// 都在这里一次备齐（`docs/kernel.md` §11）。
    pub fn open(root: &Path, display_name: &str) -> Result<Self, StorageError> {
        // 先占住实例目录。必须赶在任何写操作之前——包括待恢复的
        // 备份与迁移：两个进程同时动同一个数据目录会互相踩
        // （`docs/v-people-single-machine-architecture-v1.2.md` §5.2）。
        let instance_lock = vp_storage::instance_lock::acquire(root)?;

        // 待恢复的备份：上次点了恢复但还没重启，现在应用它。
        // 必须赶在打开数据库之前——否则连接会拿着旧文件继续跑。
        let 恢复结果 = vp_storage::backup::apply_pending_restore(root)
            .map_err(|错误| StorageError::InvalidData(错误.to_string()))?;

        // 升级前先备份：应用升级不能把用户数据搞坏
        // （`docs/v-people-single-machine-architecture-v1.2.md` §12）。
        升级前备份(root)?;

        let instance = ensure_instance(root, display_name)?;
        let db_path = database_path(root);

        // 首次启动种下内置技能：新实例开箱就有能跑的技能链路
        // （V1.2 §13 清单第 10 项「至少两个可用 Skill」）。
        let skills = OwnedSkillRepository::open(&db_path)?;
        let settings = OwnedSettingsRepository::open(&db_path)?;
        let embeddings = OwnedEmbeddingRepository::open(&db_path)?;
        // 工具注册表：工具与工具版本。
        let tools = OwnedToolRepository::open(&db_path)?;
        // 环境拍一次快照：供应方与嵌入模型看的是同一份环境。
        let 环境 = provider::环境取值::读当前();
        // 凭据文件：桌面用户配一次就长期用，不必每次 export。
        let (凭据, 凭据警告) = match credentials::默认路径() {
            Some(路径) => credentials::读凭据(&路径),
            None => (credentials::凭据::default(), None),
        };
        if let Some(警告) = &凭据警告 {
            // 权限过宽、格式不对——写进日志，设置页能看到。
            let _ = vp_storage::diagnostics::write_log(root, "warn", 警告);
        }
        skill::种下内置技能(&skills, &tools).map_err(StorageError::InvalidData)?;
        // 工具也得注册：技能的工作流引用工具，工具得在注册表里。
        vp_application::services::tool::种下内置工具(&tools).map_err(StorageError::InvalidData)?;
        // 发布通道也要在注册表里：执行器的权限闸查的就是它。
        // 它不进内置工具目录——技能的工作流引用它会被早失败拦下。
        executor::种下发布通道(&tools).map_err(StorageError::InvalidData)?;

        // 文本供应方与语义判别器用同一个模型：判别是模型活儿。
        let text_provider = Arc::from(provider::选文本供应方从(&settings, &环境, &凭据));
        let judge = Box::new(
            vp_application::services::knowledge_judge::模型语义判别器::new(Arc::clone(&text_provider)),
        );

        Ok(Self {
            instance,
            instance_lock,
            恢复结果,
            people: Mutex::new(OwnedPersonRepository::open(&db_path)?),
            persona: Mutex::new(OwnedPersonaRepository::open(&db_path)?),
            tasks: Mutex::new(OwnedTaskRepository::open(&db_path)?),
            artifacts: Mutex::new(OwnedArtifactRepository::open(&db_path)?),
            conversations: Mutex::new(OwnedConversationRepository::open(&db_path)?),
            knowledge: Mutex::new(OwnedKnowledgeRepository::open(&db_path)?),
            embeddings: Mutex::new(embeddings),
            tools: Mutex::new(tools),
            user_tools: Mutex::new(OwnedUserToolRepository::open(&db_path)?),
            knowledge_search: Mutex::new(OwnedKnowledgeSearchRepository::open(&db_path)?),
            memory: Mutex::new(OwnedMemoryRepository::open(&db_path)?),
            feedback: Mutex::new(OwnedFeedbackRepository::open(&db_path)?),
            proposals: Mutex::new(OwnedProposalRepository::open(&db_path)?),
            evaluations: Mutex::new(OwnedEvaluationRepository::open(&db_path)?),
            audits: Mutex::new(OwnedAuditRepository::open(&db_path)?),
            approvals: Mutex::new(OwnedApprovalRepository::open(&db_path)?),
            releases: Mutex::new(OwnedReleaseRepository::open(&db_path)?),
            provider: MockProvider::new(),
            text_provider,
            judge,
            embedding: provider::选嵌入模型(&环境, &凭据),
            rerank: provider::选重排器(&settings, &环境, &凭据),
            assets_dir: 产物目录(root),
            exports_dir: root.join("data").join("exports"),
            skills: Mutex::new(skills),
            settings: Mutex::new(settings),
            identity_assets: Mutex::new(FileIdentityAssetRepository::new(资产根目录(root))),
            events: Box::new(vp_application::events::静默发布器),
            setup: OwnedSetupRepository::new(root),
            maintenance: OwnedMaintenanceRepository::new(root),
        })
    }
}

/// 升级前备份。
///
/// 有待应用的迁移才备份：没升级就不必白占一份磁盘。
fn 升级前备份(root: &Path) -> Result<(), StorageError> {
    let 数据库 = vp_storage::bootstrap::database_path(root);
    if !数据库.exists() {
        // 首次启动还没有库，没什么可备份的。
        return Ok(());
    }

    let conn = vp_storage::sqlite::open_database(&数据库)?;
    let 当前 = vp_storage::sqlite::current_schema_version(&conn)?;
    let 最新 = vp_storage::sqlite::migrations()
        .last()
        .map(|迁移| 迁移.version)
        .unwrap_or(0);
    if 当前 >= 最新 {
        return Ok(());
    }

    vp_storage::backup::create_backup(root, &conn)
        .map_err(|错误| StorageError::InvalidData(错误.to_string()))?;
    vp_storage::diagnostics::write_log(
        root,
        "info",
        &format!("升级前自动备份：schema {当前} → {最新}"),
    )?;
    Ok(())
}

/// 产物落盘目录。
///
/// 目录结构由实例初始化创建（`vp_storage::bootstrap`），这里只取路径。
fn 产物目录(root: &Path) -> PathBuf {
    资产根目录(root).join("artifacts")
}

/// 资产根目录：产物、内容中间层与身份资产都在这儿。
fn 资产根目录(root: &Path) -> PathBuf {
    root.join("data").join("assets")
}

/// 启动桌面端。
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::get_instance_info,
            persona::get_persona,
            persona::list_persona_versions,
            persona::save_persona_draft,
            persona::publish_persona,
            persona::rollback_persona,
            persona::compare_persona_versions,
            governance::record_governance_feedback,
            governance::submit_answer_feedback,
            governance::submit_artifact_feedback,
            governance::list_governance_feedbacks,
            governance::correct_feedback_category,
            governance::generate_proposal_from_feedback,
            governance::create_governance_proposal,
            governance::list_governance_proposals,
            governance::submit_proposal_evaluation,
            governance::approve_governance_proposal,
            governance::publish_governance_proposal,
            governance::propose_skill_from_task,
            governance::publish_skill_proposal,
            tool::list_tools,
            tool::toggle_tool,
            tool::list_tool_versions,
            tool::set_tool_quota,
            tool::tool_quota_usage,
            tool::register_user_tool,
            tool::list_user_tools,
            tool::get_user_tool,
            tool::delete_user_tool,
            executor::approve_executor_action,
            executor::list_executor_approvals,
            executor::publish_to_wechat,
            governance::list_governance_evaluations,
            governance::list_governance_releases,
            governance::rollback_governance_release,
            governance::check_persona_drift,
            governance::list_governance_audit_events,
            governance::governance_overview,
            knowledge::list_knowledge,
            knowledge::import_knowledge,
            knowledge::import_knowledge_file,
            knowledge::search_knowledge,
            knowledge::delete_knowledge,
            knowledge::review_knowledge,
            knowledge::reindex_knowledge,
            memory::list_memories,
            memory::propose_memory,
            memory::confirm_memory,
            memory::reject_memory,
            memory::revise_memory,
            memory::expire_memory,
            memory::delete_memory,
            memory::merge_memory,
            memory::detect_memory_conflicts,
            memory::resolve_memory_conflict,
            memory::list_memory_events,
            memory::list_memory_sources,
            memory::extract_memory_candidates,
            chat::list_conversations,
            chat::create_conversation,
            chat::list_messages,
            chat::send_message,
            studio::create_studio_task,
            studio::run_studio_task,
            studio::express_multimodal,
            studio::list_identity_assets,
            studio::save_voice_asset,
            studio::list_artifacts,
            studio::get_artifact,
            studio::get_artifact_provenance,
            studio::read_artifact_content,
            studio::export_artifact,
            task::list_tasks,
            task::list_tasks_by_skill,
            task::list_tasks_by_tool,
            task::get_task_detail,
            task::pause_task,
            task::resume_task,
            task::cancel_task,
            task::retry_task,
            task::delete_task,
            task::recover_tasks,
            task::recover_task,
            home::get_home_overview,
            backup::create_backup,
            backup::list_backups,
            backup::restore_backup,
            backup::get_restore_result,
            backup::export_instance,
            backup::import_instance,
            diagnostics::get_diagnostics,
            diagnostics::list_logs,
            diagnostics::export_diagnostics,
            diagnostics::clear_logs,
            engine::engine_get_config,
            engine::engine_save_config,
            engine::engine_get_status,
            engine::engine_check,
            settings::list_provider_configs,
            settings::get_provider_config,
            settings::save_provider_config,
            settings::list_model_profiles,
            settings::save_model_profile,
            settings::list_capability_configs,
            settings::get_capability_config,
            settings::set_capability_switch,
            settings::list_instance_paths,
            settings::local_model_get_endpoint,
            settings::local_model_save_endpoint,
            settings::local_model_list,
            settings::local_model_status,
            settings::local_model_select,
            setup::get_setup_status,
            setup::complete_setup,
            setup::rename_person,
            skill::list_skills,
            skill::save_skill,
            skill::save_skill_version,
            skill::toggle_skill,
            skill::list_skill_versions,
            help::read_user_guide,
            creation::start_creation_task,
            creation::rerun_creation_step,
            creation::creation_identity_doctor,
        ])
        .setup(|app| {
            // 一个应用实例对应一个独立的数据目录（docs/kernel.md §11）。
            let root = app.path().app_data_dir()?;
            let mut state = AppState::open(&root, DEFAULT_PERSON_NAME)
                .map_err(|错误| format!("v-people 启动失败：{错误}"))?;
            // 上次没跑完的创作任务收尾成失败：应用被关掉时后台线程就没了，
            // 任务不能永远停在「执行中」（`docs/kernel.md` §2.6.3）。
            // 收尾在句柄到手之后——它要往事件里报一句。
            {
                let 任务仓储 = state
                    .tasks
                    .lock()
                    .map_err(|错误| format!("v-people 启动失败：{错误}"))?;
                match vp_application::services::creation::收尾没跑完的创作任务(
                    &*任务仓储,
                    &state.instance.person_id,
                ) {
                    Ok(0) => {}
                    Ok(收尾数) => {
                        let _ = vp_storage::diagnostics::write_log(
                            &root,
                            "warn",
                            &format!("收尾了 {收尾数} 个没跑完的创作任务"),
                        );
                    }
                    Err(错误) => {
                        let _ = vp_storage::diagnostics::write_log(
                            &root,
                            "warn",
                            &format!("收尾没跑完的创作任务失败：{错误}"),
                        );
                    }
                }
            }
            // 句柄到手了，事件才发得出去：之前挂的是静默的。
            state.events = Box::new(events::Tauri事件发布器::new(app.handle().clone()));
            app.manage(state);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("启动 v-people 桌面端失败");
}
