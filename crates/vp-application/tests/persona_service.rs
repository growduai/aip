//! 人格编排服务的集成测试。
//!
//! 覆盖 P1 的验收点：草稿不影响当前发布版本、可发布并回滚、
//! 任务可指定人格版本且执行期间版本不变。

use chrono::Utc;
use vp_application::services::persona::{PersonaError, PersonaService};
use vp_domain::persona::{
    Identity, PersonaContract, ReleaseStatus, Stance, Taste, Tone,
};
use vp_domain::ports::{PersonRepository, PersonaRepository, TaskRepository};
use vp_domain::task::{Task, TaskContextSnapshot, TaskStatus};
use vp_storage::repository::{
    SqlitePersonRepository, SqlitePersonaRepository, SqliteTaskRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建好一个带数字人的实例数据库。
///
/// 这里刻意不写出 `rusqlite::Connection` 这个类型名：应用层不得直接
/// 依赖数据库驱动（`kernel.md` §8.1 约束 5），类型由 `open_database` 推断。
macro_rules! 数据库 {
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

        (dir, conn)
    }};
}

fn 契约() -> PersonaContract {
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

fn 快照(task_id: &str) -> TaskContextSnapshot {
    TaskContextSnapshot {
        task_id: task_id.into(),
        persona_release_id: String::new(),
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
        created_at: Utc::now(),
    }
}

#[test]
fn 草稿不影响当前发布版本() {
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    let contract = 契约();
    let draft = service
        .save_draft(&contract, "rel-001")
        .expect("保存草稿");

    assert_eq!(draft.status, ReleaseStatus::Draft);
    assert!(
        service
            .list_versions("v-people-growdu")
            .expect("列出版本")
            .iter()
            .all(|r| r.status == ReleaseStatus::Draft),
        "只有草稿时不应有生效版本"
    );
}

#[test]
fn 发布后新版本成为当前生效版本() {
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    service.save_draft(&契约(), "rel-001").expect("保存草稿");
    let released = service
        .publish("rel-001", "human:owner", "eval-001")
        .expect("发布");

    assert_eq!(released.status, ReleaseStatus::Released);
    assert!(released.published_at.is_some());

    let context = service
        .active_context("v-people-growdu", "technical_article")
        .expect("加载当前生效版本");
    assert_eq!(context.persona_release_id, "rel-001");
}

#[test]
fn 发布记录上一版本作为回滚目标() {
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    service.save_draft(&契约(), "rel-001").expect("保存第一个草稿");
    service
        .publish("rel-001", "human:owner", "eval-001")
        .expect("发布第一个版本");

    let mut 第二份 = 契约();
    第二份.taste.topics.push("分布式系统".into());
    service.save_draft(&第二份, "rel-002").expect("保存第二个草稿");
    let second = service
        .publish("rel-002", "human:owner", "eval-002")
        .expect("发布第二个版本");

    assert_eq!(
        second.previous_release_id.as_deref(),
        Some("rel-001"),
        "发布必须留有明确的回滚目标（kernel.md §7.3）"
    );
}

#[test]
fn 回滚用目标版本的资产生成新版本且历史保留() {
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    service.save_draft(&契约(), "rel-001").expect("保存第一个草稿");
    service
        .publish("rel-001", "human:owner", "eval-001")
        .expect("发布第一个版本");

    let mut 第二份 = 契约();
    第二份.taste.topics.push("分布式系统".into());
    service.save_draft(&第二份, "rel-002").expect("保存第二个草稿");
    service
        .publish("rel-002", "human:owner", "eval-002")
        .expect("发布第二个版本");

    let rolled = service
        .rollback("rel-001", "human:owner", "eval-003")
        .expect("回滚");

    assert_ne!(rolled.release_id, "rel-001", "回滚产生新版本，不抹掉历史");
    assert_eq!(rolled.status, ReleaseStatus::Released);
    assert_eq!(
        rolled.previous_release_id.as_deref(),
        Some("rel-002"),
        "回滚版本记录此前生效的版本"
    );

    // 生效的人格回到 rel-001 的内容。
    let context = service
        .active_context("v-people-growdu", "technical_article")
        .expect("加载当前生效版本");
    assert_eq!(context.persona_release_id, rolled.release_id);
    assert_eq!(
        context.contract.taste.topics,
        vec!["数据库内核".to_string()],
        "回滚后人格内容应当与目标版本一致"
    );

    // 历史版本仍在。
    let versions = service.list_versions("v-people-growdu").expect("列出版本");
    let ids: Vec<&str> = versions.iter().map(|v| v.release_id.as_str()).collect();
    assert!(ids.contains(&"rel-001"));
    assert!(ids.contains(&"rel-002"));
    assert!(ids.contains(&rolled.release_id.as_str()));
}

#[test]
fn 不能回滚到草稿() {
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    service.save_draft(&契约(), "rel-draft").expect("保存草稿");

    let error = service
        .rollback("rel-draft", "human:owner", "eval-001")
        .expect_err("不能回滚到草稿");
    assert!(
        matches!(error, PersonaError::CannotRollbackToDraft(_)),
        "实际错误：{error:?}"
    );
}

#[test]
fn 任务绑定人格版本后发布新版本不影响该任务() {
    // P1 验收：不同任务可指定人格版本，且执行期间版本不变。
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    service.save_draft(&契约(), "rel-001").expect("保存第一个草稿");
    service
        .publish("rel-001", "human:owner", "eval-001")
        .expect("发布第一个版本");

    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");
    task.transition_to(TaskStatus::Validating).expect("进入校验");
    task_repo.save_task(&task).expect("保存任务");

    let mut snapshot = 快照("task-001");
    service
        .bind_task_version(&mut snapshot, "rel-001")
        .expect("绑定人格版本");

    // 人格继续演进。
    let mut 第二份 = 契约();
    第二份.taste.topics.push("分布式系统".into());
    service.save_draft(&第二份, "rel-002").expect("保存第二个草稿");
    service
        .publish("rel-002", "human:owner", "eval-002")
        .expect("发布第二个版本");

    let loaded = task_repo.load_context("task-001").expect("读取上下文");
    assert_eq!(
        loaded.expect("上下文应当仍在").persona_release_id,
        "rel-001",
        "任务执行期间人格版本不得变化"
    );
}

#[test]
fn 任务可以绑定非当前生效的版本() {
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    service.save_draft(&契约(), "rel-001").expect("保存第一个草稿");
    service
        .publish("rel-001", "human:owner", "eval-001")
        .expect("发布第一个版本");

    let mut 第二份 = 契约();
    第二份.tone.style = vec!["更口语化".into()];
    service.save_draft(&第二份, "rel-002").expect("保存第二个草稿");
    service
        .publish("rel-002", "human:owner", "eval-002")
        .expect("发布第二个版本");

    let mut task = Task::new("v-people-growdu", "task-002", "technical_article").expect("创建任务");
    task.transition_to(TaskStatus::Validating).expect("进入校验");
    task_repo.save_task(&task).expect("保存任务");

    let mut snapshot = 快照("task-002");
    service
        .bind_task_version(&mut snapshot, "rel-001")
        .expect("绑定旧版本");

    assert_eq!(snapshot.persona_release_id, "rel-001");
}

#[test]
fn 绑定不存在的版本被拒绝() {
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    let mut snapshot = 快照("task-003");
    let error = service
        .bind_task_version(&mut snapshot, "rel-不存在")
        .expect_err("绑定不存在的版本必须被拒绝");
    assert!(
        matches!(error, PersonaError::ReleaseNotFound(_)),
        "实际错误：{error:?}"
    );
}

#[test]
fn 版本比较能列出变化的字段() {
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    service.save_draft(&契约(), "rel-001").expect("保存第一个草稿");
    service
        .publish("rel-001", "human:owner", "eval-001")
        .expect("发布第一个版本");

    let mut 第二份 = 契约();
    第二份.taste.topics.push("分布式系统".into());
    第二份.tone.style.push("更口语化".into());
    service.save_draft(&第二份, "rel-002").expect("保存第二个草稿");
    service
        .publish("rel-002", "human:owner", "eval-002")
        .expect("发布第二个版本");

    let changes = service
        .compare_versions("rel-001", "rel-002")
        .expect("比较版本");

    let fields: Vec<vp_domain::persona::ContractField> =
        changes.iter().map(|c| c.field).collect();
    assert!(fields.contains(&vp_domain::persona::ContractField::TasteTopics));
    assert!(fields.contains(&vp_domain::persona::ContractField::ToneStyle));
    assert!(
        !fields.contains(&vp_domain::persona::ContractField::IdentityDisplayName),
        "没变的字段不该出现在差异里"
    );
}

#[test]
fn 受众变了版本比较要能看出来() {
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    service.save_draft(&契约(), "rel-001").expect("保存第一个草稿");
    service
        .publish("rel-001", "human:owner", "eval-001")
        .expect("发布第一个版本");

    let mut 第二份 = 契约();
    第二份.identity.audience = vec!["数据库工程师".into(), "架构师".into()];
    service.save_draft(&第二份, "rel-002").expect("保存第二个草稿");
    service
        .publish("rel-002", "human:owner", "eval-002")
        .expect("发布第二个版本");

    let changes = service
        .compare_versions("rel-001", "rel-002")
        .expect("比较版本");

    let fields: Vec<vp_domain::persona::ContractField> =
        changes.iter().map(|c| c.field).collect();
    assert!(
        fields.contains(&vp_domain::persona::ContractField::IdentityAudience),
        "受众是身份层字段，改了就得能在版本比较里看出来"
    );
}

#[test]
fn 首个发布确立锚点后续发布沿用同一锚点() {
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    service.save_draft(&契约(), "rel-001").expect("保存第一个草稿");
    let first = service
        .publish("rel-001", "human:owner", "eval-001")
        .expect("发布第一个版本");
    let first_anchor = first.anchor_snapshot.clone().expect("首个版本确立锚点");

    let mut 第二份 = 契约();
    第二份.tone.style.push("更口语化".into());
    service.save_draft(&第二份, "rel-002").expect("保存第二个草稿");
    let second = service
        .publish("rel-002", "human:owner", "eval-002")
        .expect("发布第二个版本");

    assert_eq!(
        second.anchor_snapshot.as_deref(),
        Some(first_anchor.as_str()),
        "锚点必须沿用，不能每个版本重新确立"
    );
}

#[test]
fn 发布削弱红线后漂移检查能发现() {
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    // 契约必须至少保留一条红线（领域层校验），所以削弱表现为「少了一条」，
    // 而不是「一条不剩」。
    let mut 第一份 = 契约();
    第一份.identity.redlines.push("不泄露未公开信息".into());
    service.save_draft(&第一份, "rel-001").expect("保存第一个草稿");
    service
        .publish("rel-001", "human:owner", "eval-001")
        .expect("发布第一个版本");

    let mut 削弱 = 第一份.clone();
    削弱.identity.redlines.remove(0);
    service.save_draft(&削弱, "rel-002").expect("保存第二个草稿");
    service
        .publish("rel-002", "human:owner", "eval-002")
        .expect("发布第二个版本");

    let report = service.drift_against_anchor("rel-002").expect("检查漂移");
    assert!(
        report.has_weakened_redlines(),
        "红线被删必须被漂移检查发现：{:?}",
        report.drifts
    );
}

#[test]
fn 编排层不直接依赖具体存储实现() {
    // 架构守卫 crates/vp-application/tests/workspace_layout.rs 会检查：
    // vp-application 不得依赖 vp-storage。
    // 本测试只依赖仓储接口，证明服务确实可以跑在别的实现上。
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);

    let persona: &dyn PersonaRepository = &persona_repo;
    let tasks: &dyn TaskRepository = &task_repo;
    let service = PersonaService::new(persona, tasks);

    service.save_draft(&契约(), "rel-001").expect("保存草稿");
    assert_eq!(service.list_versions("v-people-growdu").unwrap().len(), 1);
}
