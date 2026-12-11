//! 任务仓储的集成测试。
//!
//! 覆盖 P3-C5：任务步骤的存取，以及按状态扫描任务——
//! 应用异常退出后，恢复流程靠的就是这个扫描
//! （`docs/kernel.md` §2.6.3）。

use chrono::Utc;
use vp_domain::ports::{PersonRepository, TaskRepository, VPerson};
use vp_domain::task::{
    EngineCommitRef, SkillVersionRef, StepStatus, Task, TaskContextSnapshot,
    TaskExecutionOptions, TaskStatus, TaskStep, ToolVersionRef,
};
use vp_storage::repository::{SqlitePersonRepository, SqliteTaskRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

fn 数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");

    // tasks.person_id 有外键，先把数字人建出来。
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
}

fn 任务(id: &str) -> Task {
    Task::new("v-people-growdu", id, "chat").expect("任务参数应当合法")
}

fn 步骤(task_id: &str, seq: i64, name: &str) -> TaskStep {
    TaskStep::new(task_id, format!("step-{seq}"), seq, name).expect("步骤参数应当合法")
}

#[test]
fn 任务可以存取输入与当前步骤() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    let mut task = 任务("t-1");
    task.set_input("用户问：逻辑解码怎么用");
    task.set_current_step(2).expect("步骤序号应当合法");
    task.record_error("模型超时");
    repo.save_task(&task).expect("保存应当成功");

    let 读回 = repo.load_task("t-1").expect("读取应当成功").expect("任务还在");
    assert_eq!(读回.input.as_deref(), Some("用户问：逻辑解码怎么用"));
    assert_eq!(读回.current_step, 2);
    assert_eq!(读回.error.as_deref(), Some("模型超时"));
}

#[test]
fn 任务步骤可以存取并按序号排列() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    let task = 任务("t-1");
    repo.save_task(&task).expect("保存任务应当成功");

    let mut 第二 = 步骤("t-1", 1, "调用模型");
    第二.start().expect("步骤应当可以开始");
    第二.complete("回答内容").expect("步骤应当可以完成");
    repo.save_step(&第二).expect("保存步骤应当成功");

    let 第一 = 步骤("t-1", 0, "检索知识");
    repo.save_step(&第一).expect("保存步骤应当成功");

    let 步骤列表 = repo.list_steps("t-1").expect("读取步骤应当成功");
    assert_eq!(步骤列表.len(), 2);
    assert_eq!(步骤列表[0].seq, 0);
    assert_eq!(步骤列表[0].name, "检索知识");
    assert_eq!(步骤列表[1].status, StepStatus::Completed);
    assert_eq!(步骤列表[1].output.as_deref(), Some("回答内容"));
}

#[test]
fn 重复保存同一个步骤是覆盖写入() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    let task = 任务("t-1");
    repo.save_task(&task).expect("保存任务应当成功");

    let mut step = 步骤("t-1", 0, "检索知识");
    step.start().expect("步骤应当可以开始");
    repo.save_step(&step).expect("保存步骤应当成功");

    let mut step = 步骤("t-1", 0, "检索知识");
    step.start().expect("步骤应当可以开始");
    step.complete("命中 3 条").expect("步骤应当可以完成");
    repo.save_step(&step).expect("覆盖保存应当成功");

    let 步骤列表 = repo.list_steps("t-1").expect("读取步骤应当成功");
    assert_eq!(步骤列表.len(), 1, "同一个步骤只应有一条");
    assert_eq!(步骤列表[0].status, StepStatus::Completed);
}

#[test]
fn 步骤的幂等键会被保存() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    let task = 任务("t-1");
    repo.save_task(&task).expect("保存任务应当成功");

    let mut step = 步骤("t-1", 0, "检索知识");
    step.set_idempotency_key("search:逻辑解码");
    repo.save_step(&step).expect("保存步骤应当成功");

    let 步骤列表 = repo.list_steps("t-1").expect("读取步骤应当成功");
    assert_eq!(步骤列表[0].idempotency_key.as_deref(), Some("search:逻辑解码"));
}

#[test]
fn 步骤的依赖会被保存() {
    // **依赖是显式的**：库里那一行得说得清「这一步依赖谁」
    // （`docs/kernel.md` §2.6.2）。
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    let task = 任务("t-1");
    repo.save_task(&task).expect("保存任务应当成功");

    let mut step = 步骤("t-1", 1, "图文编译");
    step.set_depends_on(vec!["写母稿".to_string()]);
    repo.save_step(&step).expect("保存步骤应当成功");

    let 步骤列表 = repo.list_steps("t-1").expect("读取步骤应当成功");
    assert_eq!(步骤列表[0].depends_on, vec!["写母稿".to_string()]);
}

#[test]
fn 没有步骤的任务列出空列表() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    let task = 任务("t-1");
    repo.save_task(&task).expect("保存任务应当成功");

    assert!(repo.list_steps("t-1").expect("读取步骤应当成功").is_empty());
}

#[test]
fn 按状态扫描任务用于启动恢复() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    let mut 运行中 = 任务("t-running");
    运行中.transition_to(TaskStatus::Validating).expect("状态应当可流转");
    运行中.transition_to(TaskStatus::Pending).expect("状态应当可流转");
    运行中.transition_to(TaskStatus::Running).expect("状态应当可流转");
    repo.save_task(&运行中).expect("保存任务应当成功");

    let mut 已完成 = 任务("t-done");
    已完成.transition_to(TaskStatus::Validating).expect("状态应当可流转");
    已完成.transition_to(TaskStatus::Pending).expect("状态应当可流转");
    已完成.transition_to(TaskStatus::Running).expect("状态应当可流转");
    已完成.transition_to(TaskStatus::Completed).expect("状态应当可流转");
    repo.save_task(&已完成).expect("保存任务应当成功");

    let 未结束 = repo
        .list_tasks("v-people-growdu", &[TaskStatus::Running])
        .expect("扫描任务应当成功");
    assert_eq!(未结束.len(), 1);
    assert_eq!(未结束[0].task_id, "t-running");

    let 全部 = repo
        .list_tasks("v-people-growdu", &[])
        .expect("扫描任务应当成功");
    assert_eq!(全部.len(), 2, "空状态列表表示全部任务");
}

#[test]
fn 扫描只看当前数字人的任务() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    SqlitePersonRepository::new(&conn)
        .upsert_person(&VPerson {
            person_id: "v-people-别人".into(),
            display_name: "别人".into(),
            positioning: "另一个数字人".into(),
            instance_id: "inst-001".into(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .expect("保存另一个数字人");

    let mut 别人的 = Task::new("v-people-别人", "t-other", "chat").expect("任务参数应当合法");
    别人的.transition_to(TaskStatus::Validating).expect("状态应当可流转");
    别人的.transition_to(TaskStatus::Pending).expect("状态应当可流转");
    别人的.transition_to(TaskStatus::Running).expect("状态应当可流转");
    repo.save_task(&别人的).expect("保存任务应当成功");

    let 我的 = 任务("t-mine");
    repo.save_task(&我的).expect("保存任务应当成功");

    let 全部 = repo
        .list_tasks("v-people-growdu", &[])
        .expect("扫描任务应当成功");
    assert_eq!(全部.len(), 1);
    assert_eq!(全部[0].task_id, "t-mine");
}

#[test]
fn 删除任务会带走步骤与上下文() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    let task = 任务("t-1");
    repo.save_task(&task).expect("保存任务应当成功");

    let mut step = 步骤("t-1", 0, "检索知识");
    step.start().expect("步骤应当可以开始");
    repo.save_step(&step).expect("保存步骤应当成功");

    repo.delete_task("t-1").expect("删除任务应当成功");

    assert!(repo.load_task("t-1").expect("读取应当成功").is_none());
    assert!(
        repo.list_steps("t-1").expect("读取应当成功").is_empty(),
        "步骤随任务一起删掉"
    );
}

#[test]
fn 删除任务不会带走产物与消息() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    // 产物引用任务：删除任务时只能解绑，不能把产物一起删掉——
    // 产物进了「我的作品」，是用户的东西。
    let task = 任务("t-1");
    repo.save_task(&task).expect("保存任务应当成功");

    conn.execute(
        "INSERT INTO artifacts
            (artifact_id, person_id, task_id, modality, path, created_at, updated_at)
         VALUES ('art-1', 'v-people-growdu', 't-1', 'text', '/tmp/a.md', '2026-01-01T00:00:00Z',
                 '2026-01-01T00:00:00Z')",
        [],
    )
    .expect("插入产物应当成功");

    repo.delete_task("t-1").expect("删除任务应当成功");

    let 产物任务: Option<String> = conn
        .query_row(
            "SELECT task_id FROM artifacts WHERE artifact_id = 'art-1'",
            [],
            |row| row.get(0),
        )
        .expect("产物应当还在");
    assert_eq!(产物任务, None, "产物要留着，只是解绑任务");
}

#[test]
fn 任务状态与时间戳能存取() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    let mut task = 任务("t-1");
    task.transition_to(TaskStatus::Validating).expect("状态应当可流转");
    task.transition_to(TaskStatus::Pending).expect("状态应当可流转");
    task.transition_to(TaskStatus::Running).expect("状态应当可流转");
    repo.save_task(&task).expect("保存任务应当成功");

    let 读回 = repo.load_task("t-1").expect("读取应当成功").expect("任务还在");
    assert_eq!(读回.status, TaskStatus::Running);
    assert!(读回.started_at.is_some());
    assert!(读回.created_at <= Utc::now());
}

#[test]
fn 任务可以带着用户选好的执行上下文选项() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    let mut task = 任务("t-options");
    let 选项 = TaskExecutionOptions {
        persona_release_id: Some("rel-001".to_string()),
        knowledge_scope: vec!["技术".to_string()],
        memory_scope: vec![vp_domain::memory::MemoryKind::Experience],
        model_profile_id: Some("mp-1".to_string()),
    };
    task.execution_options = Some(选项.clone());
    repo.save_task(&task).expect("保存任务应当成功");

    let 读回 = repo
        .load_task("t-options")
        .expect("读取应当成功")
        .expect("任务应当还在");
    assert_eq!(
        读回.execution_options,
        Some(选项.clone()),
        "执行上下文选项要原样回来"
    );

    let 列表 = repo
        .list_tasks("v-people-growdu", &[])
        .expect("列出任务应当成功");
    let 找到 = 列表
        .iter()
        .find(|项| 项.task_id == "t-options")
        .expect("列表里要有这个任务");
    assert_eq!(找到.execution_options, Some(选项));
}

#[test]
fn 没选执行上下文的任务就是没有选项() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    let task = 任务("t-plain");
    repo.save_task(&task).expect("保存任务应当成功");

    let 读回 = repo.load_task("t-plain").unwrap().unwrap();
    assert_eq!(读回.execution_options, None);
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

// ---------------------------------------------------------------- 冻结

#[test]
fn 同一份内容再写一遍什么都不改() {
    // **幂等**（`docs/kernel.md` §7.3.1）：恢复执行时同一条任务再进来一次，
    // 同一份内容写下去不该报错，也不该把冻结的时刻改掉。
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);
    repo.save_task(&任务("t-1")).expect("保存任务应当成功");

    let 第一份 = 上下文("t-1", Vec::new(), Vec::new());
    repo.save_context(&第一份).expect("第一次写入");
    let 第一次时刻 = repo.load_context("t-1").unwrap().unwrap().created_at;

    let mut 晚一点 = 第一份.clone();
    晚一点.created_at = Utc::now() + chrono::Duration::hours(1);
    repo.save_context(&晚一点).expect("同一份内容再写一遍是幂等的");

    let 读回 = repo.load_context("t-1").unwrap().unwrap();
    assert_eq!(读回.created_at, 第一次时刻, "时刻还是第一次那一刻");
    assert!(读回.内容相同(&第一份));
}

#[test]
fn 内容不同不许悄悄改写() {
    // **悄悄改写会让快照白存**：库里记的会从「这条任务是在什么条件下
    // 启动的」变成「最后那次跑的时候环境是什么样」。
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);
    repo.save_task(&任务("t-1")).expect("保存任务应当成功");

    let 第一份 = 上下文("t-1", Vec::new(), Vec::new());
    repo.save_context(&第一份).expect("第一次写入");

    let mut 换过模型 = 第一份.clone();
    换过模型.model_id = "别的模型".into();
    let 错 = repo
        .save_context(&换过模型)
        .expect_err("内容不同不许悄悄改写");
    assert!(错.to_string().contains("已经冻结"), "{错}");

    let 读回 = repo.load_context("t-1").unwrap().unwrap();
    assert_eq!(读回.model_id, "model-x", "库里还是原来那一份");
}

#[test]
fn 显式改写要写理由并把理由存下来() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);
    repo.save_task(&任务("t-1")).expect("保存任务应当成功");

    let 第一份 = 上下文("t-1", Vec::new(), Vec::new());
    repo.save_context(&第一份).expect("第一次写入");

    let mut 换过模型 = 第一份.clone();
    换过模型.model_id = "别的模型".into();

    // 没理由的改写与悄悄改写是一回事。
    assert!(
        repo.改写上下文(&换过模型, "   ").is_err(),
        "空理由要被拒"
    );

    repo.改写上下文(&换过模型, "用户手动换了模型，重跑这一条")
        .expect("写明理由就能改");
    let 读回 = repo.load_context("t-1").unwrap().unwrap();
    assert_eq!(读回.model_id, "别的模型");
    assert_eq!(
        读回.rewrite_reason.as_deref(),
        Some("用户手动换了模型，重跑这一条"),
        "理由要跟着快照一起存，事后翻得到"
    );
}

#[test]
fn 没冻结过不许走改写口() {
    // **改写的前提是已经冻结过**：没有快照就写，等于把第一次冻结
    // 也伪装成「改写」，§7.3.1 的第一条就被绕过去了。
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);
    repo.save_task(&任务("t-1")).expect("保存任务应当成功");

    let 快照 = 上下文("t-1", Vec::new(), Vec::new());
    let 错 = repo
        .改写上下文(&快照, "先斩后奏")
        .expect_err("没冻结过不许改写");
    assert!(错.to_string().contains("还没有冻结"), "{错}");
}

#[test]
fn 引擎提交与身份包摘要能原样往返() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);
    repo.save_task(&任务("t-1")).expect("保存任务应当成功");

    let mut 快照 = 上下文("t-1", Vec::new(), Vec::new());
    快照.engine_commits = vec![
        EngineCommitRef {
            engine_id: "aid".into(),
            commit: "5944a10".into(),
        },
        EngineCommitRef {
            engine_id: "aiv".into(),
            commit: "794edba".into(),
        },
    ];
    快照.identity_bundle_digest = Some("abc123".into());
    repo.save_context(&快照).expect("第一次写入");

    assert_eq!(repo.load_context("t-1").unwrap().unwrap(), 快照);
}

#[test]
fn 计划版本与输入摘要能原样往返() {
    // **任务得说清自己跑的是哪一版计划、哪份输入**
    // （`docs/kernel.md` §2.6.2、§7.3.1）。
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);
    repo.save_task(&任务("t-1")).expect("保存任务应当成功");

    let mut 快照 = 上下文("t-1", Vec::new(), Vec::new());
    快照.plan_version = 2;
    快照.plan_digest = "plan-digest".into();
    快照.input_digest = "input-digest".into();
    repo.save_context(&快照).expect("第一次写入");

    let 读回 = repo.load_context("t-1").unwrap().unwrap();
    assert_eq!(读回.plan_version, 2);
    assert_eq!(读回.plan_digest, "plan-digest");
    assert_eq!(读回.input_digest, "input-digest");
}

#[test]
fn 按技能能查到跑过它的任务() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    repo.save_task(&任务("t-1")).expect("保存任务应当成功");
    repo.save_task(&任务("t-2")).expect("保存任务应当成功");
    repo.save_context(&上下文(
        "t-1",
        vec![SkillVersionRef {
            skill_id: "learned-chat".into(),
            version: "1.2.0".into(),
        }],
        Vec::new(),
    ))
    .expect("保存上下文应当成功");
    repo.save_context(&上下文(
        "t-2",
        vec![SkillVersionRef {
            skill_id: "other-skill".into(),
            version: "1.0.0".into(),
        }],
        Vec::new(),
    ))
    .expect("保存上下文应当成功");

    let 命中 = repo
        .list_tasks_by_skill("v-people-growdu", "learned-chat")
        .expect("按技能反查应当成功");

    assert_eq!(命中.len(), 1, "只有登记过这个技能的任务才算");
    assert_eq!(命中[0].task.task_id, "t-1");
    assert_eq!(命中[0].version.as_deref(), Some("1.2.0"), "版本要跟着出来");
    assert!(!命中[0].executed, "技能是被挑中的，没有「真调过」这一说");
}

#[test]
fn 按工具能查到登记过与真调过的任务() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    repo.save_task(&任务("t-plan")).expect("保存任务应当成功");
    repo.save_task(&任务("t-run")).expect("保存任务应当成功");
    repo.save_task(&任务("t-none")).expect("保存任务应当成功");

    // 计划用它：执行上下文里登记了这个工具。
    repo.save_context(&上下文(
        "t-plan",
        Vec::new(),
        vec![ToolVersionRef {
            tool_id: "web.fetch".into(),
            version: "1.0.0".into(),
        }],
    ))
    .expect("保存上下文应当成功");

    // 真的调了它：某一步的 tool 列记着它，上下文里没登记。
    let mut 步 = 步骤("t-run", 0, "抓网页");
    步.tool = Some("web.fetch".into());
    repo.save_step(&步).expect("保存步骤应当成功");

    let 命中 = repo
        .list_tasks_by_tool("v-people-growdu", "web.fetch")
        .expect("按工具反查应当成功");

    assert_eq!(命中.len(), 2, "登记过与真调过都算");
    let 登记 = 命中
        .iter()
        .find(|项| 项.task.task_id == "t-plan")
        .expect("计划过它");
    assert_eq!(登记.version.as_deref(), Some("1.0.0"));
    assert!(!登记.executed, "只是计划，没有真调过");
    let 真调 = 命中
        .iter()
        .find(|项| 项.task.task_id == "t-run")
        .expect("真调过它");
    assert_eq!(真调.version, None, "步骤没记版本，就不编一个");
    assert!(真调.executed, "这一步真的调过它");
}

#[test]
fn 没登记也没调过的查不到() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    repo.save_task(&任务("t-1")).expect("保存任务应当成功");
    repo.save_context(&上下文("t-1", Vec::new(), Vec::new()))
        .expect("保存上下文应当成功");

    assert!(
        repo.list_tasks_by_skill("v-people-growdu", "learned-chat")
            .expect("按技能反查应当成功")
            .is_empty(),
        "没登记过的技能查不到任务"
    );
    assert!(
        repo.list_tasks_by_tool("v-people-growdu", "web.fetch")
            .expect("按工具反查应当成功")
            .is_empty(),
        "没登记也没调过的工具查不到任务"
    );
}

#[test]
fn 反查只看当前数字人的任务() {
    let (_dir, conn) = 数据库();
    let repo = SqliteTaskRepository::new(&conn);

    // 另一个数字人。
    SqlitePersonRepository::new(&conn)
        .upsert_person(&VPerson {
            person_id: "v-people-other".into(),
            display_name: "别人".into(),
            positioning: "别的数字人".into(),
            instance_id: "inst-002".into(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .expect("保存数字人应当成功");

    let mut 别人的任务 = Task::new("v-people-other", "t-other", "chat").expect("创建任务");
    别人的任务.set_input("别人的活儿");
    repo.save_task(&别人的任务).expect("保存任务应当成功");
    repo.save_context(&上下文(
        "t-other",
        vec![SkillVersionRef {
            skill_id: "learned-chat".into(),
            version: "1.0.0".into(),
        }],
        Vec::new(),
    ))
    .expect("保存上下文应当成功");

    let 命中 = repo
        .list_tasks_by_skill("v-people-growdu", "learned-chat")
        .expect("按技能反查应当成功");
    assert!(命中.is_empty(), "别人的任务不算这个数字人的记录");
}
