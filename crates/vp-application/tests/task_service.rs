//! 任务编排服务的集成测试。
//!
//! 覆盖 P3-C12：任务列表、详情、暂停、继续、取消、重试、删除，
//! 以及启动时的恢复扫描（`docs/ui.md` §4.6.4、`docs/kernel.md` §2.6.3）。

mod common;

use chrono::Utc;
use vp_application::commands::task::任务命令;
use vp_application::services::task::TaskService;
use vp_domain::ports::{PersonRepository, TaskRepository, VPerson};
use vp_domain::task::{SkillVersionRef, Task, TaskContextSnapshot, TaskStatus, ToolVersionRef};
use vp_storage::repository::{SqlitePersonRepository, SqliteTaskRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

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

        (dir, conn)
    }};
}

/// 建一个跑到指定状态的任务。
fn 任务(repo: &SqliteTaskRepository<'_>, id: &str, 目标: TaskStatus) -> Task {
    let mut task = Task::new("v-people-growdu", id, "studio").expect("任务参数应当合法");
    if 目标 == TaskStatus::Created {
        repo.save_task(&task).expect("保存应当成功");
        return task;
    }

    task.transition_to(TaskStatus::Validating).unwrap();
    task.transition_to(TaskStatus::Pending).unwrap();
    task.transition_to(TaskStatus::Running).unwrap();
    if 目标 == TaskStatus::Running {
        repo.save_task(&task).expect("保存应当成功");
        return task;
    }

    task.transition_to(目标).unwrap();
    repo.save_task(&task).expect("保存应当成功");
    task
}

#[test]
fn 任务列表能按状态筛选() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let service = TaskService::new(&repo);

    任务(&repo, "t-running", TaskStatus::Running);
    任务(&repo, "t-failed", TaskStatus::Failed);

    let 全部 = service.list("v-people-growdu", &[]).expect("列出应当成功");
    assert_eq!(全部.len(), 2);

    let 失败 = service
        .list("v-people-growdu", &[TaskStatus::Failed])
        .expect("列出应当成功");
    assert_eq!(失败.len(), 1);
    assert_eq!(失败[0].task_id, "t-failed");
}

#[test]
fn 任务详情带步骤与执行上下文() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let service = TaskService::new(&repo);

    let task = 任务(&repo, "t-1", TaskStatus::Running);

    let mut step = vp_domain::task::TaskStep::new("t-1", "step-0", 0, "检索知识")
        .expect("步骤参数应当合法");
    step.start().expect("步骤应当可以开始");
    repo.save_step(&step).expect("保存步骤应当成功");

    let 详情 = service.detail(&task.task_id).expect("读取详情应当成功");
    assert_eq!(详情.task.task_id, "t-1");
    assert_eq!(详情.steps.len(), 1, "跑过的步骤要读得回来");
    assert_eq!(详情.steps[0].name, "检索知识");
    assert!(详情.context.is_none(), "还没冻结就没有上下文");
}

#[test]
fn 任务可以暂停() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let service = TaskService::new(&repo);

    let task = 任务(&repo, "t-1", TaskStatus::Running);

    let 暂停后 = service.pause(&task.task_id).expect("暂停应当成功");
    assert_eq!(暂停后.status, TaskStatus::Paused);
    assert_eq!(
        repo.load_task(&task.task_id).expect("读取应当成功").unwrap().status,
        TaskStatus::Paused,
        "状态要落库"
    );
}

#[test]
fn 暂停的任务可以继续() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let service = TaskService::new(&repo);

    let task = 任务(&repo, "t-1", TaskStatus::Running);
    service.pause(&task.task_id).expect("暂停应当成功");

    let 继续后 = service.resume(&task.task_id).expect("继续应当成功");
    assert_eq!(继续后.status, TaskStatus::Pending);
}

#[test]
fn 任务可以取消() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let service = TaskService::new(&repo);

    let task = 任务(&repo, "t-1", TaskStatus::Running);

    let 取消后 = service.cancel(&task.task_id).expect("取消应当成功");
    assert_eq!(取消后.status, TaskStatus::Cancelled);
    assert_eq!(
        repo.load_task(&task.task_id).expect("读取应当成功").unwrap().status,
        TaskStatus::Cancelled,
        "状态要落库"
    );
}

#[test]
fn 失败的任务可以重试() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let service = TaskService::new(&repo);

    let task = 任务(&repo, "t-1", TaskStatus::Failed);

    let 重试后 = service.retry(&task.task_id).expect("重试应当成功");
    assert_eq!(重试后.status, TaskStatus::Pending);
    assert_eq!(重试后.retry_count, 1, "重试要计数");
}

#[test]
fn 删除任务记录不会带走产物() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let service = TaskService::new(&repo);

    let task = 任务(&repo, "t-1", TaskStatus::Completed);

    conn.execute(
        "INSERT INTO artifacts
            (artifact_id, person_id, task_id, modality, path, created_at, updated_at)
         VALUES ('art-1', 'v-people-growdu', 't-1', 'text', '/tmp/a.md', '2026-01-01T00:00:00Z',
                 '2026-01-01T00:00:00Z')",
        [],
    )
    .expect("插入产物应当成功");

    service.delete(&task.task_id).expect("删除应当成功");

    assert!(repo.load_task(&task.task_id).expect("读取应当成功").is_none());
    let 还在: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM artifacts WHERE artifact_id = 'art-1'",
            [],
            |row| row.get(0),
        )
        .expect("查询产物应当成功");
    assert_eq!(还在, 1, "产物要留着");
}

#[test]
fn 不存在的任务会报错() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let service = TaskService::new(&repo);

    assert!(service.detail("不存在").is_err());
    assert!(service.pause("不存在").is_err());
    assert!(service.delete("不存在").is_err());
}

#[test]
fn 恢复扫描只找未完成的任务() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let service = TaskService::new(&repo);

    任务(&repo, "t-running", TaskStatus::Running);
    任务(&repo, "t-done", TaskStatus::Completed);

    let 扫描 = service.recover("v-people-growdu").expect("扫描应当成功");
    assert_eq!(扫描.len(), 1);
    assert_eq!(扫描[0].task.task_id, "t-running");
}

// ---------------------------------------------------------------- 反查

/// 造一份执行上下文快照：登记了哪些技能与工具版本由调用方给。
fn 上下文(
    task_id: &str,
    技能版本: Vec<SkillVersionRef>,
    工具版本: Vec<ToolVersionRef>,
) -> TaskContextSnapshot {
    TaskContextSnapshot {
        task_id: task_id.into(),
        persona_release_id: "rel-001".into(),
        knowledge_snapshot_id: "ks-001".into(),
        memory_selection: Vec::new(),
        skill_versions: 技能版本,
        prompt_template_version: "article-2.0".into(),
        provider_id: "provider-x".into(),
        model_id: "model-x".into(),
        model_version: None,
        model_parameters: Default::default(),
        tool_versions: 工具版本,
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
fn 按技能能查到跑过它的任务() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let service = TaskService::new(&repo);

    任务(&repo, "t-1", TaskStatus::Running);
    repo.save_context(&上下文(
        "t-1",
        vec![SkillVersionRef {
            skill_id: "learned-chat".into(),
            version: "1.2.0".into(),
        }],
        Vec::new(),
    ))
    .expect("保存上下文应当成功");

    let 命中 = service
        .按技能查("v-people-growdu", "learned-chat")
        .expect("按技能反查应当成功");
    assert_eq!(命中.len(), 1);
    assert_eq!(命中[0].task.task_id, "t-1");
    assert_eq!(命中[0].version.as_deref(), Some("1.2.0"));
}

#[test]
fn 按工具能查到登记过与真调过的任务() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let service = TaskService::new(&repo);

    任务(&repo, "t-plan", TaskStatus::Running);
    任务(&repo, "t-run", TaskStatus::Running);

    repo.save_context(&上下文(
        "t-plan",
        Vec::new(),
        vec![ToolVersionRef {
            tool_id: "web.fetch".into(),
            version: "1.0.0".into(),
        }],
    ))
    .expect("保存上下文应当成功");

    let mut 步 = vp_domain::task::TaskStep::new("t-run", "step-0", 0, "抓网页")
        .expect("步骤参数应当合法");
    步.tool = Some("web.fetch".into());
    repo.save_step(&步).expect("保存步骤应当成功");

    let 命中 = service
        .按工具查("v-people-growdu", "web.fetch")
        .expect("按工具反查应当成功");
    assert_eq!(命中.len(), 2, "登记过与真调过都算");
    assert!(命中.iter().any(|项| 项.task.task_id == "t-plan" && !项.executed));
    assert!(命中.iter().any(|项| 项.task.task_id == "t-run" && 项.executed));
}

#[test]
fn 命令层按技能查任务给出命中与版本() {
    let (_dir, conn) = 实例!();
    let repo = SqliteTaskRepository::new(&conn);
    let 命令 = 任务命令::new(&repo, "v-people-growdu");

    任务(&repo, "t-1", TaskStatus::Running);
    repo.save_context(&上下文(
        "t-1",
        vec![SkillVersionRef {
            skill_id: "learned-chat".into(),
            version: "2.0.0".into(),
        }],
        Vec::new(),
    ))
    .expect("保存上下文应当成功");

    let 命中 = 命令
        .按技能查任务("learned-chat".into())
        .expect("按技能反查应当成功");
    assert_eq!(命中.len(), 1);
    assert_eq!(命中[0].version.as_deref(), Some("2.0.0"));

    let 空 = 命令
        .按技能查任务("别的技能".into())
        .expect("按技能反查应当成功");
    assert!(空.is_empty(), "没登记过的技能就是空列表，不编一条");
}
