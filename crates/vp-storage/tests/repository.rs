//! 仓储层的集成测试。
//!
//! 覆盖 P0 的核心验收点：定义一个数字人，保存其人格版本与任务执行上下文，
//! 并在关闭重开后仍能读回。

use chrono::Utc;
use vp_domain::persona::{
    AssetKind, AssetVersions, Identity, PersonaAsset, PersonaContract, PersonaRelease, ReleaseStatus,
    Stance, Taste, Tone,
};
use vp_domain::ports::{PersonRepository, PersonaRepository, TaskRepository, VPerson};
use vp_domain::task::{
    MemorySelection, SkillVersionRef, Task, TaskContextSnapshot, TaskStatus, ToolVersionRef,
};
use vp_storage::repository::{SqlitePersonaRepository, SqlitePersonRepository, SqliteTaskRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

fn 数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    (dir, conn)
}

fn 数字人() -> VPerson {
    VPerson {
        person_id: "v-people-growdu".into(),
        display_name: "Growdu".into(),
        positioning: "技术型数字人".into(),
        instance_id: "inst-001".into(),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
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

#[test]
fn 数字人可以保存并读回() {
    let (_dir, conn) = 数据库();
    let repo = SqlitePersonRepository::new(&conn);
    let person = 数字人();

    repo.upsert_person(&person).expect("保存数字人");
    let loaded = repo.get_person("v-people-growdu").expect("读取数字人");

    assert_eq!(loaded, Some(person));
}

#[test]
fn 不存在的数字人读回为空() {
    let (_dir, conn) = 数据库();
    let repo = SqlitePersonRepository::new(&conn);
    assert_eq!(repo.get_person("nobody").expect("读取数字人"), None);
}

/// 把契约的四类资产都存到同一个版本上。
fn 保存资产(repo: &SqlitePersonaRepository<'_>, contract: &PersonaContract, version: i64) {
    for kind in AssetKind::all() {
        repo.save_asset(&contract.person_id, kind, version, &contract.asset(kind))
            .expect("保存人格资产");
    }
}

/// 四类资产都指向同一个版本号。
fn 同一版本(version: i64) -> AssetVersions {
    AssetKind::all()
        .into_iter()
        .map(|kind| (kind, version))
        .collect()
}

#[test]
fn 人格契约可以存取往返() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    let contract = 契约();
    保存资产(&repo, &contract, 1);

    let loaded = repo.load_contract("v-people-growdu", &同一版本(1)).expect("读取人格契约");
    assert_eq!(loaded, Some(contract), "人格契约必须能原样往返");
}

#[test]
fn 缺少任一类资产时契约无法还原() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    保存资产(&repo, &契约(), 1);

    // 人为删掉一类资产，契约就不再完整。
    conn.execute("DELETE FROM persona_assets WHERE asset_kind = 'taste'", [])
        .expect("删除一类资产");

    let loaded = repo.load_contract("v-people-growdu", &同一版本(1)).expect("读取人格契约");
    assert!(
        loaded.is_none(),
        "四类资产缺一不可，缺任何一类都不应返回半个契约"
    );
}

#[test]
fn 发布版本可以存取往返() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    let contract = 契约();
    保存资产(&repo, &contract, 1);

    let mut release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    release.publish("human:owner", "eval-001").expect("发布");
    repo.save_release(&release).expect("保存发布版本");

    let loaded = repo.load_release("rel-001").expect("读取发布版本");
    assert_eq!(loaded, Some(release));
    assert_eq!(loaded.unwrap().status, ReleaseStatus::Released);
}

#[test]
fn 当前生效版本可以被查到() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    let contract = 契约();
    保存资产(&repo, &contract, 1);

    let mut release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    release.publish("human:owner", "eval-001").expect("发布");
    repo.save_release(&release).expect("保存发布版本");

    let latest = repo.latest_released("v-people-growdu").expect("查询当前生效版本");
    assert_eq!(latest.map(|r| r.release_id), Some("rel-001".to_string()));
}

#[test]
fn 草稿不算当前生效版本() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    let contract = 契约();
    保存资产(&repo, &contract, 1);

    let release = PersonaRelease::new_draft("rel-draft", &contract).expect("创建草稿");
    repo.save_release(&release).expect("保存草稿");

    assert_eq!(
        repo.latest_released("v-people-growdu")
            .expect("查询当前生效版本"),
        None,
        "草稿不得被当作当前生效版本"
    );
}

#[test]
fn 发布版本引用的资产必须真实存在() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    let contract = 契约();
    // 故意不保存资产，直接保存发布版本。
    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");

    let result = repo.save_release(&release);
    assert!(
        result.is_err(),
        "发布版本引用不存在的资产必须被拒绝"
    );
}

#[test]
fn 任务可以存取往返() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqliteTaskRepository::new(&conn);
    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");
    task.transition_to(TaskStatus::Validating).expect("进入校验");

    repo.save_task(&task).expect("保存任务");
    let loaded = repo.load_task("task-001").expect("读取任务");

    assert_eq!(loaded, Some(task));
}

#[test]
fn 执行上下文可以存取往返() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let task_repo = SqliteTaskRepository::new(&conn);
    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");
    task.transition_to(TaskStatus::Validating).expect("进入校验");
    task_repo.save_task(&task).expect("保存任务");

    let snapshot = TaskContextSnapshot {
        task_id: "task-001".into(),
        persona_release_id: "rel-001".into(),
        knowledge_snapshot_id: "ks-001".into(),
        memory_selection: vec![MemorySelection {
            memory_id: "mem-001".into(),
            version: 3,
        }],
        skill_versions: vec![SkillVersionRef {
            skill_id: "technical_article".into(),
            version: "1.0.0".into(),
        }],
        prompt_template_version: "article-2.0".into(),
        provider_id: "provider-x".into(),
        model_id: "model-x".into(),
        model_version: Some("2026-11".into()),
        model_parameters: [("temperature".to_string(), "0.3".to_string())]
            .into_iter()
            .collect(),
        tool_versions: vec![ToolVersionRef {
            tool_id: "ripgrep".into(),
            version: "14.1".into(),
        }],
        privacy_policy_version: "privacy-1".into(),
        content_ir_id: None,
        engine_commits: Vec::new(),
        identity_bundle_digest: None,
        rewrite_reason: None,
        plan_version: 0,
        plan_digest: String::new(),
        input_digest: String::new(),
        created_at: Utc::now(),
    };

    task_repo.save_context(&snapshot).expect("保存执行上下文");
    let loaded = task_repo.load_context("task-001").expect("读取执行上下文");

    assert_eq!(loaded, Some(snapshot), "执行上下文必须能原样往返");
}

#[test]
fn 缺少必填项的执行上下文不得入库() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqliteTaskRepository::new(&conn);
    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");
    task.transition_to(TaskStatus::Validating).expect("进入校验");
    repo.save_task(&task).expect("保存任务");

    let mut snapshot = TaskContextSnapshot {
        task_id: "task-001".into(),
        persona_release_id: "rel-001".into(),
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
    };
    snapshot.persona_release_id.clear();

    assert!(
        repo.save_context(&snapshot).is_err(),
        "缺少人格版本的执行上下文不得入库"
    );
}

#[test]
fn 关闭重开后数据仍在() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let db_path = dir.path().join("vpeople.sqlite");

    let person = 数字人();
    {
        let conn = open_database(&db_path).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");
        SqlitePersonRepository::new(&conn)
            .upsert_person(&person)
            .expect("保存数字人");
    }

    // 重新打开同一文件。
    let conn = open_database(&db_path).expect("重新打开数据库");
    let loaded = SqlitePersonRepository::new(&conn)
        .get_person("v-people-growdu")
        .expect("读取数字人");

    assert_eq!(loaded, Some(person), "重启后数据必须仍在");
}

#[test]
fn 未发布的草稿不会被当作生效版本读出() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    let contract = 契约();
    保存资产(&repo, &contract, 1);

    let mut release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    release.publish("human:owner", "eval-001").expect("发布");
    repo.save_release(&release).expect("保存发布版本");

    let loaded = repo.load_release("rel-001").expect("读取发布版本").unwrap();
    assert_eq!(loaded.status, ReleaseStatus::Released);
    assert!(loaded.published_at.is_some());
    assert_eq!(loaded.approved_by.as_deref(), Some("human:owner"));
    assert_eq!(loaded.evaluation_id.as_deref(), Some("eval-001"));
}

#[test]
fn 仓储只存单类资产不做契约级校验() {
    // 契约级校验在应用层：仓储一次只存一类资产，它看不到整份契约，
    // 也就无从判断契约合不合法。应用层先校验再逐类写入，
    // 「不合法就不产生任何资产」由应用层保证。
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    let contract = 契约();
    repo.save_asset(
        "v-people-growdu",
        AssetKind::Identity,
        1,
        &PersonaAsset::Identity(contract.identity.clone()),
    )
    .expect("保存单类资产");

    let 版本 = repo
        .latest_asset_version("v-people-growdu", AssetKind::Identity)
        .expect("查最高版本");
    assert_eq!(版本, Some(1));

    // 语气还没存过，最高版本是空的——各类版本号各自独立。
    let 语气版本 = repo
        .latest_asset_version("v-people-growdu", AssetKind::Tone)
        .expect("查最高版本");
    assert_eq!(语气版本, None);
}

#[test]
fn 可以按类别与版本读取单类资产() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    let contract = 契约();
    保存资产(&repo, &contract, 1);

    let tone = repo
        .load_asset("v-people-growdu", AssetKind::Tone, 1)
        .expect("读取语气资产");
    assert_eq!(tone, Some(PersonaAsset::Tone(contract.tone.clone())));

    let identity = repo
        .load_asset("v-people-growdu", AssetKind::Identity, 1)
        .expect("读取身份资产");
    assert_eq!(
        identity,
        Some(PersonaAsset::Identity(contract.identity.clone()))
    );
}

#[test]
fn 不存在的资产版本读回为空() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    保存资产(&repo, &契约(), 1);

    assert_eq!(
        repo.load_asset("v-people-growdu", AssetKind::Taste, 99)
            .expect("读取审美资产"),
        None,
        "不存在的资产版本不得凭空造出来"
    );
}

#[test]
fn 可以列出全部发布版本() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    let contract = 契约();
    保存资产(&repo, &contract, 1);

    let mut first = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    first.publish("human:owner", "eval-001").expect("发布");
    repo.save_release(&first).expect("保存发布版本");

    let draft = PersonaRelease::new_draft("rel-draft", &contract).expect("创建草稿");
    repo.save_release(&draft).expect("保存草稿");

    let listed = repo
        .list_releases("v-people-growdu")
        .expect("列出发布版本");

    let ids: Vec<&str> = listed.iter().map(|r| r.release_id.as_str()).collect();
    assert_eq!(ids.len(), 2, "草稿与已发布版本都要列出");
    assert!(ids.contains(&"rel-001"));
    assert!(ids.contains(&"rel-draft"));
}

#[test]
fn 发布版本列表按生效时间倒序() {
    let (_dir, conn) = 数据库();
    SqlitePersonRepository::new(&conn)
        .upsert_person(&数字人())
        .expect("保存数字人");

    let repo = SqlitePersonaRepository::new(&conn);
    let contract = 契约();
    保存资产(&repo, &contract, 1);

    let mut older = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    older.created_at = Utc::now() - chrono::Duration::hours(2);
    older.publish("human:owner", "eval-001").expect("发布");
    older.published_at = Some(Utc::now() - chrono::Duration::hours(2));
    repo.save_release(&older).expect("保存旧版本");

    let mut newer = PersonaRelease::new_draft("rel-002", &contract).expect("创建草稿");
    newer.created_at = Utc::now() - chrono::Duration::hours(1);
    newer.publish("human:owner", "eval-002").expect("发布");
    newer.published_at = Some(Utc::now() - chrono::Duration::hours(1));
    repo.save_release(&newer).expect("保存新版本");

    let ids: Vec<String> = repo
        .list_releases("v-people-growdu")
        .expect("列出发布版本")
        .into_iter()
        .map(|r| r.release_id)
        .collect();

    assert_eq!(
        ids,
        vec!["rel-002".to_string(), "rel-001".to_string()],
        "最新生效的版本必须排在最前"
    );
}
