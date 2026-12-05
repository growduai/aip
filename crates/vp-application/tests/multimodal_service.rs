//! 多模态表达服务的集成测试。
//!
//! 覆盖 P5：一次表达产出多个模态，它们共享同一份内容中间层；
//! 身份资产授权不过时不许出活。
//! 应用层只经由仓储接口访问数据，不直接依赖数据库驱动
//! （`kernel.md` §8.1 约束 5）。

mod common;

use chrono::{Duration, Utc};
use vp_application::services::env::ExecutionEnv;
use vp_application::services::multimodal::{MultimodalRequest, MultimodalService};
use vp_domain::artifact::Modality;
use vp_domain::expression_asset::{
    AssetLicense, AssetParams, IdentityAsset, IdentityAssetKind, VisualParams, VoiceParams,
};
use vp_domain::ports::{IdentityAssetRepository, PersonaRepository, PersonRepository, TaskRepository};
use vp_provider::MockProvider;
use vp_storage::repository::{
    FileIdentityAssetRepository, SqliteArtifactRepository, SqliteConversationRepository,
    SqliteKnowledgeRepository, SqliteKnowledgeSearchRepository, SqlitePersonRepository,
    SqlitePersonaRepository, SqliteTaskRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建好一个带数字人与已发布人格的实例数据库。
macro_rules! 实例 {
    () => {{
        let dir = tempfile::tempdir().expect("创建临时目录");
        let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");

        SqlitePersonRepository::new(&conn)
            .upsert_person(&vp_domain::ports::VPerson {
                person_id: "v-people-growdu".into(),
                display_name: "Growdu".into(),
                positioning: "技术型数字人".into(),
                instance_id: "inst-001".into(),
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .expect("保存数字人");

        let persona_repo = SqlitePersonaRepository::new(&conn);
        persona_repo
            .save_assets(&common::契约(), 1)
            .expect("保存人格资产");
        persona_repo
            .save_release(&common::已发布版本())
            .expect("保存人格发布版本");

        (dir, conn)
    }};
}

/// 以「此刻」为基准的时刻。
///
/// 授权有效期是拿真实时间比的，所以基准必须贴着现在，
/// 不能钉在某个固定时间点上。
fn 时刻(偏移秒: i64) -> chrono::DateTime<Utc> {
    Utc::now() + Duration::seconds(偏移秒)
}

fn 授权(有效期到: Option<chrono::DateTime<Utc>>) -> AssetLicense {
    AssetLicense {
        owner: "growdu".into(),
        proof_ref: "合同/身份资产授权-2026.pdf".into(),
        valid_from: Some(时刻(-1000)),
        valid_until: 有效期到,
        allowed_modalities: vec![
            Modality::Text,
            Modality::Audio,
            Modality::Image,
            Modality::Video,
        ],
        forbidden_scopes: vec!["external".into()],
    }
}

fn 声音资产(有效期到: Option<chrono::DateTime<Utc>>) -> IdentityAsset {
    IdentityAsset::new(
        "voice-001",
        IdentityAssetKind::Voice,
        AssetParams::Voice(VoiceParams {
            base_frequency: 180.0,
            speech_rate: 5.0,
            timbre: "沉稳".into(),
            ..Default::default()
        }),
        授权(有效期到),
    )
    .expect("构造声音资产")
}

fn 视觉资产(有效期到: Option<chrono::DateTime<Utc>>) -> IdentityAsset {
    IdentityAsset::new(
        "visual-001",
        IdentityAssetKind::Visual,
        AssetParams::Visual(VisualParams {
            primary_color: "#2F6F4F".into(),
            palette: vec!["#2F6F4F".into(), "#F2F4F3".into()],
            composition: "居中构图".into(),
        }),
        授权(有效期到),
    )
    .expect("构造视觉资产")
}

/// 装好身份资产：声音与视觉各一份，授权有效期到很久以后。
fn 装身份资产(仓储: &FileIdentityAssetRepository) {
    仓储.save_asset(&声音资产(Some(时刻(100000)))).expect("保存声音资产");
    仓储
        .save_asset(&视觉资产(Some(时刻(100000))))
        .expect("保存视觉资产");
}

#[test]
fn 一次表达产出多个模态的产物() {
    let (dir, conn) = 实例!();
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
    let 资产仓储 = FileIdentityAssetRepository::new(dir.path().join("assets"));
    装身份资产(&资产仓储);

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
        assets_dir: dir.path().join("assets"),
        events: None,
    };
    let 服务 = MultimodalService::new(&env, &资产仓储);

    let 结局 = 服务
        .express(MultimodalRequest {
            person_id: "v-people-growdu".into(),
            task_id: None,
            input: "讲讲逻辑解码".into(),
            modalities: vec![Modality::Text, Modality::Audio, Modality::Image],
            scopes: vec![],
        })
        .expect("表达应当成功");

    assert_eq!(结局.artifacts.len(), 3, "三个模态各出一个产物");
    for 产物 in &结局.artifacts {
        assert!(std::path::Path::new(&产物.path).exists(), "产物要真的落盘");
    }
}

#[test]
fn 所有产物共享同一份内容中间层() {
    let (dir, conn) = 实例!();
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
    let 资产仓储 = FileIdentityAssetRepository::new(dir.path().join("assets"));
    装身份资产(&资产仓储);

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
        assets_dir: dir.path().join("assets"),
        events: None,
    };
    let 服务 = MultimodalService::new(&env, &资产仓储);

    let 结局 = 服务
        .express(MultimodalRequest {
            person_id: "v-people-growdu".into(),
            task_id: None,
            input: "讲讲逻辑解码".into(),
            modalities: vec![Modality::Text, Modality::Audio, Modality::Image],
            scopes: vec![],
        })
        .expect("表达应当成功");

    let 中间层 = 结局.ir.ir_id.clone();
    for 产物 in &结局.artifacts {
        assert_eq!(
            产物.content_ir_id.as_deref(),
            Some(中间层.as_str()),
            "每个产物都要指回同一份内容中间层"
        );
    }
}

#[test]
fn 内容中间层落盘了() {
    let (dir, conn) = 实例!();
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
    let 资产仓储 = FileIdentityAssetRepository::new(dir.path().join("assets"));
    装身份资产(&资产仓储);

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
        assets_dir: dir.path().join("assets"),
        events: None,
    };
    let 服务 = MultimodalService::new(&env, &资产仓储);

    let 结局 = 服务
        .express(MultimodalRequest {
            person_id: "v-people-growdu".into(),
            task_id: None,
            input: "讲讲逻辑解码".into(),
            modalities: vec![Modality::Text],
            scopes: vec![],
        })
        .expect("表达应当成功");

    let 路径 = dir
        .path()
        .join("assets")
        .join("content-ir")
        .join(format!("{}.json", 结局.ir.ir_id));
    assert!(路径.exists(), "内容中间层要真的落盘");
    let 文本 = std::fs::read_to_string(&路径).expect("读回落盘文件");
    assert!(文本.contains("讲讲逻辑解码"));
}

#[test]
fn 溯源记着人格版本与知识快照() {
    let (dir, conn) = 实例!();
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
    let 资产仓储 = FileIdentityAssetRepository::new(dir.path().join("assets"));
    装身份资产(&资产仓储);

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
        assets_dir: dir.path().join("assets"),
        events: None,
    };
    let 服务 = MultimodalService::new(&env, &资产仓储);

    let 结局 = 服务
        .express(MultimodalRequest {
            person_id: "v-people-growdu".into(),
            task_id: None,
            input: "讲讲逻辑解码".into(),
            modalities: vec![Modality::Text, Modality::Audio],
            scopes: vec![],
        })
        .expect("表达应当成功");

    for 溯源 in &结局.provenance {
        assert_eq!(溯源.persona_release_id.as_deref(), Some("rel-001"));
        assert!(!溯源.knowledge_snapshot_id.as_deref().unwrap_or("").is_empty());
        assert!(溯源.traces_model());
    }
}

#[test]
fn 语音产物是真的wav() {
    let (dir, conn) = 实例!();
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
    let 资产仓储 = FileIdentityAssetRepository::new(dir.path().join("assets"));
    装身份资产(&资产仓储);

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
        assets_dir: dir.path().join("assets"),
        events: None,
    };
    let 服务 = MultimodalService::new(&env, &资产仓储);

    let 结局 = 服务
        .express(MultimodalRequest {
            person_id: "v-people-growdu".into(),
            task_id: None,
            input: "讲讲逻辑解码".into(),
            modalities: vec![Modality::Audio],
            scopes: vec![],
        })
        .expect("表达应当成功");

    let 路径 = std::path::PathBuf::from(&结局.artifacts[0].path);
    let 字节 = std::fs::read(&路径).expect("读回落盘的音频");
    assert_eq!(&字节[0..4], b"RIFF", "语音产物得是真 WAV");
    assert_eq!(结局.artifacts[0].modality, Modality::Audio);
}

#[test]
fn 图像产物是真的png() {
    let (dir, conn) = 实例!();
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
    let 资产仓储 = FileIdentityAssetRepository::new(dir.path().join("assets"));
    装身份资产(&资产仓储);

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
        assets_dir: dir.path().join("assets"),
        events: None,
    };
    let 服务 = MultimodalService::new(&env, &资产仓储);

    let 结局 = 服务
        .express(MultimodalRequest {
            person_id: "v-people-growdu".into(),
            task_id: None,
            input: "讲讲逻辑解码".into(),
            modalities: vec![Modality::Image],
            scopes: vec![],
        })
        .expect("表达应当成功");

    let 路径 = std::path::PathBuf::from(&结局.artifacts[0].path);
    let 字节 = std::fs::read(&路径).expect("读回落盘的图片");
    assert_eq!(
        &字节[0..4],
        &[0x89, 0x50, 0x4E, 0x47],
        "图像产物得是真 PNG"
    );
}

#[test]
fn 授权过期时不出活() {
    let (dir, conn) = 实例!();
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
    let 资产仓储 = FileIdentityAssetRepository::new(dir.path().join("assets"));
    // 授权昨天就过期了
    资产仓储
        .save_asset(&声音资产(Some(时刻(-1))))
        .expect("保存声音资产");
    资产仓储
        .save_asset(&视觉资产(Some(时刻(100000))))
        .expect("保存视觉资产");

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
        assets_dir: dir.path().join("assets"),
        events: None,
    };
    let 服务 = MultimodalService::new(&env, &资产仓储);

    let 结果 = 服务.express(MultimodalRequest {
        person_id: "v-people-growdu".into(),
        task_id: None,
        input: "讲讲逻辑解码".into(),
        modalities: vec![Modality::Audio],
        scopes: vec![],
    });

    assert!(结果.is_err(), "授权过期了还出声，就是侵权");
}

#[test]
fn 命中禁止范围时不出活() {
    let (dir, conn) = 实例!();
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
    let 资产仓储 = FileIdentityAssetRepository::new(dir.path().join("assets"));
    装身份资产(&资产仓储);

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
        assets_dir: dir.path().join("assets"),
        events: None,
    };
    let 服务 = MultimodalService::new(&env, &资产仓储);

    let 结果 = 服务.express(MultimodalRequest {
        person_id: "v-people-growdu".into(),
        task_id: None,
        input: "讲讲逻辑解码".into(),
        modalities: vec![Modality::Audio],
        scopes: vec!["external.social".into()],
    });

    assert!(结果.is_err(), "禁止范围内不许出活");
}

#[test]
fn 空要求不表达() {
    let (dir, conn) = 实例!();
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
    let 资产仓储 = FileIdentityAssetRepository::new(dir.path().join("assets"));
    装身份资产(&资产仓储);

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
        assets_dir: dir.path().join("assets"),
        events: None,
    };
    let 服务 = MultimodalService::new(&env, &资产仓储);

    let 结果 = 服务.express(MultimodalRequest {
        person_id: "v-people-growdu".into(),
        task_id: None,
        input: "   ".into(),
        modalities: vec![Modality::Text],
        scopes: vec![],
    });

    assert!(结果.is_err(), "空要求不该表达");
}

#[test]
fn 表达会开任务并把内容中间层记进执行上下文() {
    // 多模态表达也是一个任务：产物挂在它下面，
    // 执行上下文里记着这次用的内容中间层——
    // `content_ir_id` 不再是「预留」（`kernel.md` §7.3、§2.10）。
    let (dir, conn) = 实例!();
    let provider = MockProvider::new();
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = vp_persona_runtime::runtime::PersonaRuntime::new(&persona_repo);
    let task_repo = SqliteTaskRepository::new(&conn);
    let artifact_repo = SqliteArtifactRepository::new(&conn);
    let conversation_repo = SqliteConversationRepository::new(&conn);
    let knowledge_repo = SqliteKnowledgeRepository::new(&conn);
    let search_repo = SqliteKnowledgeSearchRepository::new(&conn);
    let 资产仓储 = FileIdentityAssetRepository::new(dir.path().join("assets"));
    装身份资产(&资产仓储);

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
        assets_dir: dir.path().join("assets"),
        events: None,
    };
    let 服务 = MultimodalService::new(&env, &资产仓储);

    let 结局 = 服务
        .express(MultimodalRequest {
            person_id: "v-people-growdu".into(),
            task_id: None,
            input: "讲讲逻辑解码".into(),
            modalities: vec![Modality::Text],
            scopes: vec![],
        })
        .expect("表达应当成功");

    let 任务列表 = task_repo
        .list_tasks("v-people-growdu", &[])
        .expect("列出任务");
    assert_eq!(任务列表.len(), 1, "表达要开一个任务");
    let 任务 = &任务列表[0];
    assert_eq!(任务.status, vp_domain::task::TaskStatus::Completed);
    assert_eq!(任务.task_type, "multimodal");

    let 快照 = task_repo
        .load_context(&任务.task_id)
        .expect("读快照")
        .expect("执行上下文快照要在");
    assert_eq!(
        快照.content_ir_id.as_deref(),
        Some(结局.ir.ir_id.as_str()),
        "快照要记着这次用的内容中间层"
    );

    for 产物 in &结局.artifacts {
        assert_eq!(
            产物.task_id.as_deref(),
            Some(任务.task_id.as_str()),
            "产物要挂在任务下面"
        );
    }
}
