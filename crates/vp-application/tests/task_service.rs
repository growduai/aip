//! 任务编排服务的集成测试。
//!
//! 覆盖 P3-C12：任务列表、详情、暂停、继续、取消、重试、删除，
//! 以及启动时的恢复扫描（`ui.md` §4.6.4、`kernel.md` §2.6.3）。

mod common;

use chrono::Utc;
use vp_application::services::task::TaskService;
use vp_domain::ports::{PersonRepository, TaskRepository, VPerson};
use vp_domain::task::{Task, TaskStatus};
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
