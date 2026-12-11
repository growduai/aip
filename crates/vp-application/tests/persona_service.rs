//! 人格编排服务的集成测试。
//!
//! 覆盖 P1 的验收点：草稿不影响当前发布版本、可发布并回滚、
//! 任务可指定人格版本且执行期间版本不变。

use chrono::Utc;
use vp_application::commands::persona::人格命令;
use vp_application::services::persona::{PersonaError, PersonaService};
use vp_domain::persona::{
    AssetKind, ContractError, Identity, PersonaContract, ReleaseStatus, Stance, Taste, Tone,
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
/// 依赖数据库驱动（`docs/kernel.md` §8.1 约束 5），类型由 `open_database` 推断。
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
        engine_commits: Vec::new(),
        identity_bundle_digest: None,
        rewrite_reason: None,
        plan_version: 0,
        plan_digest: String::new(),
        input_digest: String::new(),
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
        "发布必须留有明确的回滚目标（docs/kernel.md §7.3）"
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

/// 某个发布版本引用的资产版本号。
fn 版本号(release: &vp_domain::persona::PersonaRelease, kind: AssetKind) -> i64 {
    release
        .items
        .iter()
        .find(|item| item.asset_kind == kind)
        .expect("四类资产齐全")
        .asset_version
}

#[test]
fn 改一类资产只升那一类的版本号() {
    // 四类资产独立版本化：改动语气不牵动身份的版本号
    // （`docs/ui.md` §4.3.2「每类资产独立保存与独立版本化」）。
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    service.save_draft(&契约(), "rel-001").expect("保存第一个草稿");
    service
        .publish("rel-001", "human:owner", "eval-001")
        .expect("发布第一个版本");

    let mut 第二份 = 契约();
    第二份.tone.style.push("更口语化".into());
    let draft = service.save_draft(&第二份, "rel-002").expect("保存第二个草稿");

    assert_eq!(版本号(&draft, AssetKind::Tone), 2, "语气改了要升版");
    assert_eq!(
        版本号(&draft, AssetKind::Identity),
        1,
        "身份没改，版本号不能跟着动"
    );
    assert_eq!(版本号(&draft, AssetKind::Stance), 1);
    assert_eq!(版本号(&draft, AssetKind::Taste), 1);
}

#[test]
fn 内容没变就不升版本号() {
    // 又点了一次保存，内容没变就不该凭空多出一版——
    // 版本号是给人看的，多出来的版本号是噪声。
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    let first = service.save_draft(&契约(), "rel-001").expect("保存草稿");
    let second = service.save_draft(&契约(), "rel-001").expect("再保存一次");

    for kind in AssetKind::all() {
        assert_eq!(
            版本号(&first, kind),
            版本号(&second, kind),
            "{kind:?} 的内容没变，版本号就不该变"
        );
    }
}

#[test]
fn 独立升版后已发布版本仍能解析() {
    // 发布版本引用的资产不能被后来的改动顶掉：
    // 语气升到第 2 版之后，第 1 版发布时引用的语气仍然得是原来那份。
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    service.save_draft(&契约(), "rel-001").expect("保存第一个草稿");
    service
        .publish("rel-001", "human:owner", "eval-001")
        .expect("发布第一个版本");

    let mut 第二份 = 契约();
    第二份.tone.style.push("更口语化".into());
    service.save_draft(&第二份, "rel-002").expect("保存第二个草稿");

    let 旧的 = service.contract_of_release("rel-001").expect("解析已发布版本");
    assert_eq!(
        旧的.tone.style,
        vec!["准确".to_string()],
        "已发布版本引用的语气不能被后来的改动顶掉"
    );
}

#[test]
fn 契约不合法时不产生任何资产() {
    // 契约级校验在应用层：不合法就一份资产都不写下去。
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    let mut contract = 契约();
    contract.identity.display_name.clear();

    let error = service
        .save_draft(&contract, "rel-001")
        .expect_err("不合法的契约必须被拒绝");
    assert!(
        matches!(error, PersonaError::Contract(ContractError::EmptyDisplayName)),
        "实际错误：{error:?}"
    );

    for kind in AssetKind::all() {
        assert_eq!(
            persona_repo
                .latest_asset_version("v-people-growdu", kind)
                .expect("查最高版本"),
            None,
            "{kind:?} 不该留下任何资产"
        );
    }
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

#[test]
fn 详情给界面的字段名跟前端一致() {
    // 前端 `apps/desktop/src/services/persona.ts` 按这些字段名解析——
    // 两边各写一套，界面上的版本号就全是空的（`docs/ui.md` §9.1「不说假话」）。
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let 命令 = 人格命令::new(&persona_repo, &task_repo, "v-people-growdu");

    命令
        .保存草稿(契约())
        .expect("保存草稿");

    let 详情 = 命令.读取当前人格().expect("读取人格");
    let json = serde_json::to_value(&详情).expect("序列化人格详情");

    // 逐类版本号：键是资产类别，值是版本号。
    let 版本号 = json
        .get("asset_versions")
        .expect("详情带着逐类版本号");
    assert!(版本号.is_object(), "asset_versions 必须是对象：{版本号}");
    for kind in ["identity", "tone", "stance", "taste"] {
        assert!(
            版本号.get(kind).is_some(),
            "asset_versions 少了 {kind}：{版本号}"
        );
    }

    // 生效版本与正在编辑的那一版是两个字段：拿草稿顶替生效版本就是骗人。
    assert!(
        json.get("active_release_id").is_some(),
        "详情带着生效版本字段：{json}"
    );
    assert!(
        json.get("release_id").is_some(),
        "详情带着正在编辑的那一版字段：{json}"
    );
}

#[test]
fn 发布版本给界面的条目字段名跟前端一致() {
    // 前端的版本记录要列出「身份 v1、语气 v2……」，
    // 靠的是 `items` 里每一项的 `asset_kind` 与 `asset_version`。
    let (_dir, conn) = 数据库!();

    let persona_repo = SqlitePersonaRepository::new(&conn);
    let task_repo = SqliteTaskRepository::new(&conn);
    let service = PersonaService::new(&persona_repo, &task_repo);

    let mut 第二份 = 契约();
    第二份.tone.style.push("更口语化".into());
    let draft = service.save_draft(&第二份, "rel-001").expect("保存草稿");

    let json = serde_json::to_value(&draft).expect("序列化发布版本");
    let 条目 = json.get("items").expect("发布版本带着条目");
    let 条目 = 条目.as_array().expect("条目是数组");

    assert_eq!(条目.len(), 4, "四类资产各一条：{条目:?}");
    for 项 in 条目 {
        let kind = 项.get("asset_kind").expect("条目带着类别");
        assert!(kind.is_string(), "asset_kind 是字符串：{kind}");
        assert!(
            项.get("asset_version").and_then(|v| v.as_i64()).is_some(),
            "条目带着版本号：{项}"
        );
    }
}
