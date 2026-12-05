//! 技能服务的集成测试。
//!
//! 覆盖 V1.2 §13 清单第 10 项「Agent Runtime 与至少两个可用 Skill」。
//! 技能表与仓储早就在，但没人挑过技能——这一条让挑技能有章法：
//! 工作流说它服务哪些任务类型，就按任务类型挑它。

use vp_application::services::skill::{SkillService, SkillServiceError};
use vp_domain::ports::{PersonRepository, PersonaRepository, SkillRepository, TaskRepository};
use vp_domain::skill::{Skill, SkillVersion};
use vp_storage::repository::SqliteSkillRepository;
use vp_storage::sqlite::{apply_migrations, open_database};

mod common;

fn 仓储() -> (tempfile::TempDir, SqliteSkillRepository<'static>) {
    // 仓储借用连接；这里用 Box::leak 让连接活到测试结束。
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    let 泄漏 = Box::leak(Box::new(conn));
    (dir, SqliteSkillRepository::new(泄漏))
}

fn 工作流(task_types: &str) -> String {
    format!(
        r#"{{"task_types": [{task_types}], "steps": [{{"name": "写", "tool": "expression.generate", "input": "{{request}}"}}]}}"#
    )
}

/// 装一个技能：带一个工作流版本。
fn 装技能(
    repo: &SqliteSkillRepository<'_>,
    skill_id: &str,
    显示名: &str,
    task_types: &str,
    版本号: &str,
    enabled: bool,
) {
    let mut skill = Skill::new(skill_id, 显示名, "写一篇技术文章").expect("技能参数应当合法");
    if !enabled {
        skill.disable();
    }
    repo.save_skill(&skill).expect("保存技能应当成功");

    let mut version = SkillVersion::new(
        format!("{skill_id}-{版本号}"),
        skill_id,
        版本号,
    )
    .expect("版本参数应当合法");
    version.workflow = Some(工作流(task_types));
    if !enabled {
        version.disable();
    }
    repo.save_version(&version).expect("保存版本应当成功");
}

/// 装一个技能，并指定它的更新时刻。
///
/// 「最近动过的先用」这条规则要能测，就得能控制更新时刻。
fn 装技能带更新时刻(
    repo: &SqliteSkillRepository<'_>,
    skill_id: &str,
    显示名: &str,
    task_types: &str,
    版本号: &str,
    enabled: bool,
    更新时刻: chrono::DateTime<chrono::Utc>,
) {
    装技能(repo, skill_id, 显示名, task_types, 版本号, enabled);
    let Some(mut skill) = repo.load_skill(skill_id).expect("读技能应当成功") else {
        panic!("技能应当存在");
    };
    skill.updated_at = 更新时刻;
    repo.save_skill(&skill).expect("保存技能应当成功");
}

#[test]
fn 同类任务里最近动过的技能先用() {
    let (_dir, repo) = 仓储();
    let 服务 = SkillService::new(&repo);

    // 两个技能都服务 chat：一个早（内置的），一个晚（刚启用的）。
    let 早 = chrono::Utc::now() - chrono::Duration::hours(2);
    let 晚 = chrono::Utc::now();
    装技能带更新时刻(&repo, "skill-chat", "日常对话", "\"chat\"", "1.0.0", true, 早);
    装技能带更新时刻(&repo, "learned-chat", "沉淀的做法", "\"chat\"", "1.0.0", true, 晚);

    let 选中 = 服务
        .挑技能("chat")
        .expect("挑技能应当成功")
        .expect("有技能");

    assert_eq!(
        选中.skill_id, "learned-chat",
        "最近动过的先用：刚启用的技能不该被更早创建的内置技能压住"
    );
}

#[test]
fn 技能能列出来() {
    let (_dir, repo) = 仓储();
    let 服务 = SkillService::new(&repo);

    装技能(&repo, "skill-article", "文章创作", "\"article\"", "1.0.0", true);

    let 列表 = 服务.技能列表(false).expect("列技能应当成功");
    assert_eq!(列表.len(), 1);
    assert_eq!(列表[0].skill_id, "skill-article");
}

#[test]
fn 停用的技能不出现在可用列表里() {
    let (_dir, repo) = 仓储();
    let 服务 = SkillService::new(&repo);

    装技能(&repo, "skill-article", "文章创作", "\"article\"", "1.0.0", false);

    assert_eq!(服务.技能列表(true).expect("列技能应当成功").len(), 0);
    assert_eq!(服务.技能列表(false).expect("列技能应当成功").len(), 1);
}

#[test]
fn 技能能启停() {
    let (_dir, repo) = 仓储();
    let 服务 = SkillService::new(&repo);

    装技能(&repo, "skill-article", "文章创作", "\"article\"", "1.0.0", true);

    let 停用 = 服务.切换技能("skill-article", false).expect("停用应当成功");
    assert!(!停用.enabled);
    assert_eq!(服务.技能列表(true).unwrap().len(), 0);

    let 启用 = 服务.切换技能("skill-article", true).expect("启用应当成功");
    assert!(启用.enabled);
    assert_eq!(服务.技能列表(true).unwrap().len(), 1);
}

#[test]
fn 按任务类型能挑到技能() {
    let (_dir, repo) = 仓储();
    let 服务 = SkillService::new(&repo);

    装技能(&repo, "skill-article", "文章创作", "\"article\"", "1.0.0", true);
    装技能(&repo, "skill-chat", "日常对话", "\"chat\"", "1.0.0", true);

    let 选中 = 服务
        .挑技能("article")
        .expect("挑技能应当成功")
        .expect("文章创作有技能");
    assert_eq!(选中.skill_id, "skill-article");
    assert_eq!(选中.版本, "1.0.0");
    assert_eq!(选中.引用.skill_id, "skill-article");
    assert_eq!(选中.引用.version, "1.0.0");
}

#[test]
fn 挑中的技能带回它的工作流计划() {
    let (_dir, repo) = 仓储();
    let 服务 = SkillService::new(&repo);

    装技能(&repo, "skill-article", "文章创作", "\"article\"", "1.0.0", true);

    let 选中 = 服务.挑技能("article").unwrap().unwrap();
    let 计划 = 选中.计划.expect("工作流应当给出计划");
    assert_eq!(计划.steps.len(), 1);
    assert_eq!(计划.steps[0].tool, "expression.generate");
}

#[test]
fn 没有技能服务这个任务类型就是没有() {
    let (_dir, repo) = 仓储();
    let 服务 = SkillService::new(&repo);

    装技能(&repo, "skill-article", "文章创作", "\"article\"", "1.0.0", true);

    assert!(
        服务.挑技能("直播").unwrap().is_none(),
        "挑不到就老实说没有，不硬塞一个"
    );
}

#[test]
fn 停用的技能不会被挑中() {
    let (_dir, repo) = 仓储();
    let 服务 = SkillService::new(&repo);

    装技能(&repo, "skill-article", "文章创作", "\"article\"", "1.0.0", false);

    assert!(服务.挑技能("article").unwrap().is_none());
}

#[test]
fn 工作流坏了就说坏了() {
    let (_dir, repo) = 仓储();
    let 服务 = SkillService::new(&repo);

    let skill = Skill::new("skill-broken", "坏技能", "写一篇技术文章").expect("技能参数应当合法");
    repo.save_skill(&skill).expect("保存技能应当成功");

    let mut version =
        SkillVersion::new("sv-broken", "skill-broken", "1.0.0").expect("版本参数应当合法");
    version.workflow = Some("这不是 JSON".to_string());
    repo.save_version(&version).expect("保存版本应当成功");

    let 结果 = 服务.挑技能("article");
    assert!(
        matches!(结果, Err(SkillServiceError::Workflow(_))),
        "工作流坏了要报错，不能当成没技能"
    );
}

#[test]
fn 技能版本能列出来() {
    let (_dir, repo) = 仓储();
    let 服务 = SkillService::new(&repo);

    装技能(&repo, "skill-article", "文章创作", "\"article\"", "1.0.0", true);
    装技能(&repo, "skill-article", "文章创作", "\"article\"", "1.1.0", true);

    let 版本 = 服务.版本列表("skill-article").expect("列版本应当成功");
    assert_eq!(版本.len(), 2);
    assert_eq!(版本[0].version, "1.1.0", "新版本排在前面");
}

// ---------- 技能版本真的绑进任务上下文 ----------

/// 建一个带数字人与已发布人格的实例。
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
                created_at: chrono::Utc::now(),
                updated_at: chrono::Utc::now(),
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

#[test]
fn 跑任务时技能版本会绑进执行上下文() {
    use vp_application::services::env::ExecutionEnv;
    use vp_application::services::studio::StudioService;
    use vp_provider::MockProvider;
    use vp_storage::repository::{
        SqliteArtifactRepository, SqliteConversationRepository, SqliteKnowledgeRepository,
        SqliteKnowledgeSearchRepository, SqlitePersonRepository, SqlitePersonaRepository,
        SqliteTaskRepository,
    };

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
    let skill_repo = SqliteSkillRepository::new(&conn);

    装技能(
        &skill_repo,
        "skill-article",
        "文章创作",
        "\"article\"",
        "1.0.0",
        true,
    );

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
    let 服务 = StudioService::new(&env).with_skills(&skill_repo);

    let task = 服务
        .create_task("v-people-growdu", "article", "写一篇讲逻辑解码的文章", None)
        .expect("建任务应当成功");
    服务.run(&task.task_id).expect("跑任务应当成功");

    let 上下文 = task_repo
        .load_context(&task.task_id)
        .expect("读上下文应当成功")
        .expect("上下文要冻结下来");
    assert_eq!(上下文.skill_versions.len(), 1, "技能版本要绑进上下文");
    assert_eq!(上下文.skill_versions[0].skill_id, "skill-article");
    assert_eq!(上下文.skill_versions[0].version, "1.0.0");
}
