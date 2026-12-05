//! 对话编排服务的集成测试。
//!
//! 覆盖 P3-C12：一次发送要走完「记用户消息 → 建任务 → 冻结上下文 →
//! 跑智能体 → 记数字人回复」这一整条链路，跑在真实 SQLite 上。
//! 应用层只经由仓储接口访问数据，不直接依赖数据库驱动
//! （`kernel.md` §8.1 约束 5）。

mod common;

use chrono::Utc;
use vp_application::services::chat::ChatService;
use vp_application::services::env::ExecutionEnv;
use vp_domain::conversation::MessageRole;
use vp_domain::ports::{PersonRepository, PersonaRepository, TaskRepository, VPerson};
use vp_knowledge_runtime::ImportRequest;
use vp_persona_runtime::runtime::PersonaRuntime;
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
        persona_repo
            .save_assets(&contract, 1)
            .expect("保存人格资产");
        let release = common::已发布版本();
        persona_repo
            .save_release(&release)
            .expect("保存人格发布版本");

        (dir, conn)
    }};
}

#[test]
fn 发一条消息会记下这一轮的两条消息() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = PersonaRuntime::new(&persona_repo);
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
    let service = ChatService::new(&env);

    let conversation = service
        .create_conversation("v-people-growdu", None)
        .expect("开一段对话");
    assert!(conversation.title.is_none());

    let 结局 = service
        .send_message(&conversation.conversation_id, "逻辑解码怎么用？")
        .expect("发送应当成功");

    assert_eq!(结局.user_message.role, MessageRole::User);
    assert_eq!(结局.user_message.content, "逻辑解码怎么用？");
    assert_eq!(结局.assistant_message.role, MessageRole::Assistant);
    assert!(!结局.assistant_message.content.is_empty());
    assert_eq!(结局.user_message.seq, 0);
    assert_eq!(结局.assistant_message.seq, 1);

    let 消息列表 = service
        .messages(&conversation.conversation_id)
        .expect("读取消息应当成功");
    assert_eq!(消息列表.len(), 2);
}

#[test]
fn 第一条消息会定下会话标题() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = PersonaRuntime::new(&persona_repo);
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
    let service = ChatService::new(&env);

    let conversation = service
        .create_conversation("v-people-growdu", None)
        .expect("开一段对话");
    service
        .send_message(&conversation.conversation_id, "逻辑解码怎么用？")
        .expect("发送应当成功");

    let 会话列表 = service
        .conversations("v-people-growdu")
        .expect("读取会话应当成功");
    assert_eq!(会话列表.len(), 1);
    assert_eq!(会话列表[0].title.as_deref(), Some("逻辑解码怎么用？"));
}

#[test]
fn 对话会建出任务并冻结执行上下文() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = PersonaRuntime::new(&persona_repo);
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
    let service = ChatService::new(&env);

    let conversation = service
        .create_conversation("v-people-growdu", None)
        .expect("开一段对话");
    let 结局 = service
        .send_message(&conversation.conversation_id, "逻辑解码怎么用？")
        .expect("发送应当成功");

    let task = task_repo
        .load_task(&结局.task.task_id)
        .expect("读取应当成功")
        .expect("任务已经落库");
    assert_eq!(task.status, vp_domain::task::TaskStatus::Completed);
    assert_eq!(task.task_type, "chat");

    let 步骤 = task_repo
        .list_steps(&结局.task.task_id)
        .expect("读取应当成功");
    assert_eq!(步骤.len(), 2, "对话要走检索与生成两步");

    let 上下文 = task_repo
        .load_context(&结局.task.task_id)
        .expect("读取应当成功")
        .expect("上下文已经落库");
    assert_eq!(上下文.persona_release_id, "rel-001");
    assert_eq!(上下文.provider_id, "local");
    assert_eq!(上下文.model_id, "mock-text");
    assert_eq!(上下文.prompt_template_version, "chat-v1");
    assert!(!上下文.knowledge_snapshot_id.is_empty());
}

#[test]
fn 引用到的知识会跟着回答一起记下() {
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

    // 知识与数字人要在同一个库里，这里直接在同一库里导入。
    let knowledge_repo = SqliteKnowledgeRepository::new(&conn);
    let search_repo = SqliteKnowledgeSearchRepository::new(&conn);
    vp_knowledge_runtime::KnowledgeRuntime::new(&knowledge_repo, &search_repo)
        .import(ImportRequest {
            person_id: "v-people-growdu".into(),
            knowledge_id: Some("k-logical-decode".into()),
            title: "逻辑解码".into(),
            knowledge_type: "技术笔记".into(),
            content: "逻辑解码把字节流还原成源程序，是数据库内核的执行入口。".into(),
            source_uri: "file:///notes/logical-decode.md".into(),
            source_locator: None,
            sensitivity: vp_domain::knowledge::Sensitivity::Normal,
            valid_from: None,
            valid_until: None,
            needs_human: None,
        })
        .expect("导入知识");

    let contract = common::契约();
    let persona_repo = SqlitePersonaRepository::new(&conn);
    persona_repo.save_assets(&contract, 1).expect("保存人格资产");
    persona_repo
        .save_release(&common::已发布版本())
        .expect("保存人格发布版本");

    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();
    let persona = PersonaRuntime::new(&persona_repo);
    let task_repo = SqliteTaskRepository::new(&conn);
    let artifact_repo = SqliteArtifactRepository::new(&conn);
    let conversation_repo = SqliteConversationRepository::new(&conn);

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
    let service = ChatService::new(&env);

    let conversation = service
        .create_conversation("v-people-growdu", None)
        .expect("开一段对话");
    let 结局 = service
        .send_message(&conversation.conversation_id, "逻辑解码")
        .expect("发送应当成功");

    assert!(
        !结局.assistant_message.citations.is_empty(),
        "回答引用到的知识要跟着记下来"
    );
    assert_eq!(
        结局.assistant_message.citations[0].knowledge_id,
        "k-logical-decode"
    );
}

#[test]
fn 对不存在的会话发消息会报错() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = PersonaRuntime::new(&persona_repo);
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
    let service = ChatService::new(&env);

    let 结果 = service.send_message("不存在的会话", "你好");
    assert!(结果.is_err());
}

#[test]
fn 空消息会被拒绝() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    // 向量那路也挂上：对话里的检索要走混合排序。
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = PersonaRuntime::new(&persona_repo);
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
    let service = ChatService::new(&env);

    let conversation = service
        .create_conversation("v-people-growdu", None)
        .expect("开一段对话");
    let 结果 = service.send_message(&conversation.conversation_id, "   ");
    assert!(结果.is_err(), "空消息不该发出去");
}

#[test]
fn 执行上下文记得住这次用了哪些工具版本() {
    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();

    // 工具要先注册：执行上下文从注册表里查版本。
    let tool_repo = vp_storage::repository::SqliteToolRepository::new(&conn);
    vp_application::services::tool::种下内置工具(&tool_repo).expect("注册内置工具");

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = PersonaRuntime::new(&persona_repo);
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
        tools: Some(&tool_repo),
        user_tools: None,
        rerank: None,
        assets_dir: _dir.path().join("assets"),
        events: None,
    };
    let service = ChatService::new(&env);

    let conversation = service
        .create_conversation("v-people-growdu", None)
        .expect("开一段对话");
    let 结局 = service
        .send_message(&conversation.conversation_id, "逻辑解码怎么用？")
        .expect("发送应当成功");

    let 上下文 = task_repo
        .load_context(&结局.task.task_id)
        .expect("读取应当成功")
        .expect("上下文已经落库");

    assert!(
        !上下文.tool_versions.is_empty(),
        "本次用了哪个工具的哪一版，要答得上来"
    );
    let 工具名们: Vec<&str> = 上下文.tool_versions.iter().map(|版本| 版本.tool_id.as_str()).collect();
    assert!(
        工具名们.contains(&"knowledge.search"),
        "对话要走检索与生成两步：{工具名们:?}"
    );
    assert!(
        工具名们.contains(&"expression.generate"),
        "对话要走检索与生成两步：{工具名们:?}"
    );
}

#[test]
fn 指定了技能就用那个技能() {
    use vp_domain::ports::SkillRepository;
    use vp_domain::skill::{Skill, SkillVersion};

    let (_dir, conn) = 实例!();
    let provider = MockProvider::new();
    let embeddings = vp_storage::repository::SqliteEmbeddingRepository::new(&conn);
    let embedding = vp_provider::LocalEmbedding::new();
    let skill_repo = vp_storage::repository::SqliteSkillRepository::new(&conn);

    // 两个技能都服务 chat：一个内置的，一个沉淀的。
    for (技能标识, 版本) in [("skill-chat", "1.0.0"), ("learned-chat", "1.0.0")] {
        let 技能 = Skill::new(技能标识, 技能标识, "说一段").expect("技能参数应当合法");
        skill_repo.save_skill(&技能).expect("保存技能应当成功");
        let mut 版本记录 = SkillVersion::new(
            format!("{技能标识}-{版本}"),
            技能标识,
            版本,
        )
        .expect("版本参数应当合法");
        版本记录.workflow = Some(
            r#"{"task_types": ["chat"], "steps": [{"name": "写", "tool": "expression.generate", "input": "{request}"}]}"#
                .to_string(),
        );
        skill_repo
            .save_version(&版本记录)
            .expect("保存版本应当成功");
    }

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let persona = PersonaRuntime::new(&persona_repo);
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
    // 明确指定用沉淀的那个技能。
    let service = ChatService::new(&env)
        .with_skills(&skill_repo)
        .with_skill(Some("learned-chat".into()));

    let conversation = service
        .create_conversation("v-people-growdu", None)
        .expect("开一段对话");
    let 结局 = service
        .send_message(&conversation.conversation_id, "逻辑解码怎么用？")
        .expect("发送应当成功");

    let 上下文 = task_repo
        .load_context(&结局.task.task_id)
        .expect("读取应当成功")
        .expect("上下文已经落库");

    assert_eq!(
        上下文.skill_versions.len(),
        1,
        "用了技能就该记进执行上下文：{:?}",
        上下文.skill_versions
    );
    assert_eq!(
        上下文.skill_versions[0].skill_id, "learned-chat",
        "指定了哪个就用哪个"
    );
}
