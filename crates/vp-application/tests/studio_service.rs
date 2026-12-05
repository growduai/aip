//! 创作编排服务的集成测试。
//!
//! 覆盖 P3-C12：创作任务建出来、跑完、产物落盘并带上整条溯源。
//! 应用层只经由仓储接口访问数据，不直接依赖数据库驱动
//! （`kernel.md` §8.1 约束 5）。

mod common;

use chrono::Utc;
use vp_application::services::env::ExecutionEnv;
use vp_application::services::studio::StudioService;
use vp_domain::ports::{
    KnowledgeRepository, PersonRepository, PersonaRepository, TaskRepository, VPerson,
};
use vp_provider::MockProvider;
use vp_storage::repository::{
    SqliteArtifactRepository, SqliteConversationRepository, SqliteKnowledgeRepository,
    SqliteKnowledgeSearchRepository, SqlitePersonRepository, SqlitePersonaRepository,
    SqliteTaskRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建好一个带数字人与已发布人格的实例数据库。
macro_rules! 实例 {
    () => {{
        let dir = tempfile::tempdir().expect("创建临时目录");
        let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");

        SqlitePersonRepository::new(&conn)
            .upsert_person(&VPerson {
                person_id: "v-people-growdu".into(),
                display_name: "Growdu".into(),
                positioning: "技术型数字人".into(),
                instance_id: "inst-001".into(),
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .expect("保存数字人");

        let contract = common::契约();
        let persona_repo = SqlitePersonaRepository::new(&conn);
        persona_repo.save_assets(&contract, 1).expect("保存人格资产");
        persona_repo
            .save_release(&common::已发布版本())
            .expect("保存人格发布版本");

        (dir, conn)
    }};
}

#[test]
fn 创作任务能建出来并跑完() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = vp_persona_runtime::runtime::PersonaRuntime::new(&persona_repo);
    let task_repo = SqliteTaskRepository::new(&conn);
    let artifact_repo = SqliteArtifactRepository::new(&conn);
    let conversation_repo = SqliteConversationRepository::new(&conn);
    let knowledge_repo = SqliteKnowledgeRepository::new(&conn);
    let search_repo = SqliteKnowledgeSearchRepository::new(&conn);

    let env = ExecutionEnv {
        persona: &persona,
        tasks: &task_repo,
        artifacts: &artifact_repo,
        conversations: &conversation_repo,
        knowledge: &knowledge_repo,
        knowledge_search: &search_repo,
        provider: &provider,
        text_provider: &provider,
        embeddings: Some(&embeddings),
        embedding: Some(&embedding),
        tools: None,
        user_tools: None,
        rerank: None,
        assets_dir: _dir.path().join("assets"),
        events: None,
    };
    let service = StudioService::new(&env);

    let task = service
        .create_task("v-people-growdu", "studio", "写一篇 PostgreSQL 逻辑解码的技术文章", None)
        .expect("建任务应当成功");
    assert_eq!(task.status, vp_domain::task::TaskStatus::Created);

    let 结局 = service.run(&task.task_id).expect("跑任务应当成功");
    assert_eq!(结局.task.status, vp_domain::task::TaskStatus::Completed);
    assert!(!结局.output.is_empty());
}

#[test]
fn 创作完会有产物落盘并带上溯源() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = vp_persona_runtime::runtime::PersonaRuntime::new(&persona_repo);
    let task_repo = SqliteTaskRepository::new(&conn);
    let artifact_repo = SqliteArtifactRepository::new(&conn);
    let conversation_repo = SqliteConversationRepository::new(&conn);
    let knowledge_repo = SqliteKnowledgeRepository::new(&conn);
    let search_repo = SqliteKnowledgeSearchRepository::new(&conn);

    let env = ExecutionEnv {
        persona: &persona,
        tasks: &task_repo,
        artifacts: &artifact_repo,
        conversations: &conversation_repo,
        knowledge: &knowledge_repo,
        knowledge_search: &search_repo,
        provider: &provider,
        text_provider: &provider,
        embeddings: Some(&embeddings),
        embedding: Some(&embedding),
        tools: None,
        user_tools: None,
        rerank: None,
        assets_dir: _dir.path().join("assets"),
        events: None,
    };
    let service = StudioService::new(&env);

    let task = service
        .create_task("v-people-growdu", "studio", "写一篇 PostgreSQL 逻辑解码的技术文章", None)
        .expect("建任务应当成功");
    let 结局 = service.run(&task.task_id).expect("跑任务应当成功");

    assert_eq!(结局.artifacts.len(), 1, "产物要落一个");
    let artifact = &结局.artifacts[0];
    assert_eq!(artifact.person_id, "v-people-growdu");
    assert_eq!(artifact.task_id.as_deref(), Some(task.task_id.as_str()));
    assert!(std::path::Path::new(&artifact.path).exists(), "产物要真的落盘");

    let 溯源 = service
        .provenance(&artifact.artifact_id)
        .expect("读取溯源应当成功")
        .expect("溯源要在");
    assert_eq!(溯源.persona_release_id.as_deref(), Some("rel-001"));
    assert_eq!(溯源.provider_id.as_deref(), Some("local"));
    assert_eq!(溯源.model_id.as_deref(), Some("mock-text"));
    assert_eq!(溯源.prompt_template_version.as_deref(), Some("studio-v1"));
    assert!(!溯源.knowledge_snapshot_id.as_deref().unwrap_or("").is_empty());
    assert!(溯源.traces_persona());
    assert!(溯源.traces_model());
    assert!(溯源.traces_template());
}

#[test]
fn 我的作品能列出产物() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = vp_persona_runtime::runtime::PersonaRuntime::new(&persona_repo);
    let task_repo = SqliteTaskRepository::new(&conn);
    let artifact_repo = SqliteArtifactRepository::new(&conn);
    let conversation_repo = SqliteConversationRepository::new(&conn);
    let knowledge_repo = SqliteKnowledgeRepository::new(&conn);
    let search_repo = SqliteKnowledgeSearchRepository::new(&conn);

    let env = ExecutionEnv {
        persona: &persona,
        tasks: &task_repo,
        artifacts: &artifact_repo,
        conversations: &conversation_repo,
        knowledge: &knowledge_repo,
        knowledge_search: &search_repo,
        provider: &provider,
        text_provider: &provider,
        embeddings: Some(&embeddings),
        embedding: Some(&embedding),
        tools: None,
        user_tools: None,
        rerank: None,
        assets_dir: _dir.path().join("assets"),
        events: None,
    };
    let service = StudioService::new(&env);

    let task = service
        .create_task("v-people-growdu", "studio", "写一篇文章", None)
        .expect("建任务应当成功");
    service.run(&task.task_id).expect("跑任务应当成功");

    let 产物列表 = service
        .artifacts("v-people-growdu")
        .expect("列出产物应当成功");
    assert_eq!(产物列表.len(), 1);
    assert_eq!(产物列表[0].task_id.as_deref(), Some(task.task_id.as_str()));
}

#[test]
fn 知识快照会记下当时的条目() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = vp_persona_runtime::runtime::PersonaRuntime::new(&persona_repo);
    let task_repo = SqliteTaskRepository::new(&conn);
    let artifact_repo = SqliteArtifactRepository::new(&conn);
    let conversation_repo = SqliteConversationRepository::new(&conn);
    let knowledge_repo = SqliteKnowledgeRepository::new(&conn);
    let search_repo = SqliteKnowledgeSearchRepository::new(&conn);

    // 先导入一条知识：快照要记的是「这次执行能看到哪些条目」。
    vp_knowledge_runtime::KnowledgeRuntime::new(&knowledge_repo, &search_repo)
        .import(vp_knowledge_runtime::ImportRequest {
            person_id: "v-people-growdu".into(),
            knowledge_id: Some("k-logical-decode".into()),
            title: "逻辑解码".into(),
            knowledge_type: "技术笔记".into(),
            content: "逻辑解码把字节流还原成源程序。".into(),
            source_uri: "file:///notes/logical-decode.md".into(),
            source_locator: None,
            sensitivity: vp_domain::knowledge::Sensitivity::Normal,
            valid_from: None,
            valid_until: None,
            needs_human: None,
        })
        .expect("导入知识");

    let env = ExecutionEnv {
        persona: &persona,
        tasks: &task_repo,
        artifacts: &artifact_repo,
        conversations: &conversation_repo,
        knowledge: &knowledge_repo,
        knowledge_search: &search_repo,
        provider: &provider,
        text_provider: &provider,
        embeddings: Some(&embeddings),
        embedding: Some(&embedding),
        tools: None,
        user_tools: None,
        rerank: None,
        assets_dir: _dir.path().join("assets"),
        events: None,
    };
    let service = StudioService::new(&env);

    let task = service
        .create_task("v-people-growdu", "studio", "写一篇文章", None)
        .expect("建任务应当成功");
    service.run(&task.task_id).expect("跑任务应当成功");

    let 上下文 = task_repo
        .load_context(&task.task_id)
        .expect("读取应当成功")
        .expect("上下文要在");
    let 快照 = knowledge_repo
        .load_snapshot(&上下文.knowledge_snapshot_id)
        .expect("读取快照应当成功")
        .expect("快照要在");
    assert_eq!(快照.person_id, "v-people-growdu");
    assert!(
        快照.covers("k-logical-decode"),
        "快照要记下这次执行能看到的条目"
    );
}

#[test]
fn 空的创作要求会被拒绝() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = vp_persona_runtime::runtime::PersonaRuntime::new(&persona_repo);
    let task_repo = SqliteTaskRepository::new(&conn);
    let artifact_repo = SqliteArtifactRepository::new(&conn);
    let conversation_repo = SqliteConversationRepository::new(&conn);
    let knowledge_repo = SqliteKnowledgeRepository::new(&conn);
    let search_repo = SqliteKnowledgeSearchRepository::new(&conn);

    let env = ExecutionEnv {
        persona: &persona,
        tasks: &task_repo,
        artifacts: &artifact_repo,
        conversations: &conversation_repo,
        knowledge: &knowledge_repo,
        knowledge_search: &search_repo,
        provider: &provider,
        text_provider: &provider,
        embeddings: Some(&embeddings),
        embedding: Some(&embedding),
        tools: None,
        user_tools: None,
        rerank: None,
        assets_dir: _dir.path().join("assets"),
        events: None,
    };
    let service = StudioService::new(&env);

    let 结果 = service.create_task("v-people-growdu", "studio", "   ", None);
    assert!(结果.is_err(), "空要求不该建任务");
}

#[test]
fn 跑不存在的任务会报错() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = vp_persona_runtime::runtime::PersonaRuntime::new(&persona_repo);
    let task_repo = SqliteTaskRepository::new(&conn);
    let artifact_repo = SqliteArtifactRepository::new(&conn);
    let conversation_repo = SqliteConversationRepository::new(&conn);
    let knowledge_repo = SqliteKnowledgeRepository::new(&conn);
    let search_repo = SqliteKnowledgeSearchRepository::new(&conn);

    let env = ExecutionEnv {
        persona: &persona,
        tasks: &task_repo,
        artifacts: &artifact_repo,
        conversations: &conversation_repo,
        knowledge: &knowledge_repo,
        knowledge_search: &search_repo,
        provider: &provider,
        text_provider: &provider,
        embeddings: Some(&embeddings),
        embedding: Some(&embedding),
        tools: None,
        user_tools: None,
        rerank: None,
        assets_dir: _dir.path().join("assets"),
        events: None,
    };
    let service = StudioService::new(&env);

    let 结果 = service.run("不存在的任务");
    assert!(结果.is_err());
}
