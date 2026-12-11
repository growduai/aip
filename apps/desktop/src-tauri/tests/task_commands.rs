//! 桌面端任务命令的集成测试。
//!
//! 命令逻辑放在 `*_of(&AppState)` 里，可被直接调用：
//! Tauri 的 `State` 没有公开构造方式。
//!
//! 覆盖 P3-C13 与 `docs/ui.md` §4.6.4：任务要能查看详情、暂停、继续、取消、
//! 重试、删除任务记录，启动时还要能扫描出未完成的任务并给出恢复决策。

mod common;

use v_people_desktop_lib::AppState;
use v_people_desktop_lib::task::{
    cancel_task_of, delete_task_of, get_task_detail_of, list_tasks_by_skill_of,
    list_tasks_by_tool_of, list_tasks_of, pause_task_of, recover_tasks_of, resume_task_of,
    retry_task_of, RecoveryAction,
};
use vp_domain::ports::{PersonRepository, TaskRepository, VPerson};
use vp_domain::task::{
    SkillVersionRef, Task, TaskContextSnapshot, TaskStatus, TaskStep, ToolVersionRef,
};

/// 造一个指定状态的任务并落库。
///
/// 状态机只允许合法的路径：测试要走到目标状态，就得按状态机一步步走。
fn 造任务(state: &AppState, 目标: TaskStatus) -> Task {
    let mut task = Task::new(
        state.instance.person_id.clone(),
        format!("t-{}", uuid::Uuid::new_v4()),
        "studio",
    )
    .expect("建任务");

    let 路径: &[TaskStatus] = match 目标 {
        TaskStatus::Validating => &[TaskStatus::Validating],
        TaskStatus::Pending => &[TaskStatus::Validating, TaskStatus::Pending],
        TaskStatus::Running => &[
            TaskStatus::Validating,
            TaskStatus::Pending,
            TaskStatus::Running,
        ],
        TaskStatus::Paused => &[
            TaskStatus::Validating,
            TaskStatus::Pending,
            TaskStatus::Running,
            TaskStatus::Paused,
        ],
        TaskStatus::Failed => &[
            TaskStatus::Validating,
            TaskStatus::Pending,
            TaskStatus::Running,
            TaskStatus::Failed,
        ],
        _ => &[],
    };
    for 状态 in 路径 {
        task.transition_to(*状态).expect("状态转移应当合法");
    }

    state
        .tasks
        .lock()
        .expect("锁住任务仓储")
        .save_task(&task)
        .expect("任务应当落库");
    task
}

/// 给任务落一份执行上下文，登记了某个技能与某个工具。
///
/// 上下文是反查的主要来源：登记了就说明「计划用它」。
fn 登记上下文(state: &AppState, task_id: &str, 技能: &str, 工具: &str) {
    let snapshot = TaskContextSnapshot {
        task_id: task_id.into(),
        persona_release_id: "rel-1".into(),
        knowledge_snapshot_id: "ks-1".into(),
        memory_selection: Vec::new(),
        skill_versions: vec![SkillVersionRef {
            skill_id: 技能.into(),
            version: "2".into(),
        }],
        prompt_template_version: "tpl-1".into(),
        provider_id: "local".into(),
        model_id: "mock-text".into(),
        model_version: None,
        model_parameters: Default::default(),
        tool_versions: vec![ToolVersionRef {
            tool_id: 工具.into(),
            version: "3".into(),
        }],
        privacy_policy_version: "privacy-1".into(),
        content_ir_id: None,
        engine_commits: Vec::new(),
        identity_bundle_digest: None,
        rewrite_reason: None,
        plan_version: 0,
        plan_digest: String::new(),
        input_digest: String::new(),
        created_at: chrono::Utc::now(),
    };
    state
        .tasks
        .lock()
        .expect("锁住任务仓储")
        .save_context(&snapshot)
        .expect("执行上下文应当落库");
}

/// 给任务落一个真的调过某个工具的步骤。
///
/// 步骤上的 `tool` 是「真的调过」这个来源：上下文说的是计划，
/// 步骤说的是事实。
fn 记一次调用(state: &AppState, task_id: &str, 工具: &str) {
    let mut step = TaskStep::new(task_id, format!("step-{工具}"), 0, "调用工具")
        .expect("建步骤");
    step.tool = Some(工具.into());
    state
        .tasks
        .lock()
        .expect("锁住任务仓储")
        .save_step(&step)
        .expect("步骤应当落库");
}

#[test]
fn 按技能能查到这个技能跑过的任务() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 跑过的 = 造任务(&state, TaskStatus::Pending);
    let 没跑过的 = 造任务(&state, TaskStatus::Pending);
    登记上下文(&state, &跑过的.task_id, "article-writer", "web.fetch");
    登记上下文(&state, &没跑过的.task_id, "other-skill", "web.fetch");

    let 命中 = list_tasks_by_skill_of(&state, "article-writer".into()).expect("按技能查应当成功");
    assert_eq!(命中.len(), 1, "只有登记过这个技能的任务才算命中");
    assert_eq!(命中[0].task.task_id, 跑过的.task_id);
    assert_eq!(命中[0].version.as_deref(), Some("2"), "命要说清用的是第几版");
    assert!(!命中[0].executed, "技能是被挑中的，没有「真的调过」这一说");
}

#[test]
fn 按工具能查到登记过与真调过的任务() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 登记过的 = 造任务(&state, TaskStatus::Pending);
    登记上下文(&state, &登记过的.task_id, "article-writer", "web.fetch");

    let 真调过的 = 造任务(&state, TaskStatus::Pending);
    记一次调用(&state, &真调过的.task_id, "web.fetch");

    let 无关的 = 造任务(&state, TaskStatus::Pending);
    登记上下文(&state, &无关的.task_id, "article-writer", "other.tool");
    记一次调用(&state, &无关的.task_id, "other.tool");

    let 命中 = list_tasks_by_tool_of(&state, "web.fetch".into()).expect("按工具查应当成功");
    assert_eq!(命中.len(), 2, "登记过与真调过的都算命中");

    let 登记命中 = 命中
        .iter()
        .find(|h| h.task.task_id == 登记过的.task_id)
        .expect("登记过的应当命中");
    assert_eq!(登记命中.version.as_deref(), Some("3"));
    assert!(!登记命中.executed, "只是登记过，不等于真调过");

    let 调用命中 = 命中
        .iter()
        .find(|h| h.task.task_id == 真调过的.task_id)
        .expect("真调过的应当命中");
    assert!(调用命中.executed, "这一步真的调过它");
    assert_eq!(调用命中.version, None, "没登记过版本就没有版本");
}

#[test]
fn 反查只认当前数字人的任务() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = 造任务(&state, TaskStatus::Pending);
    登记上下文(&state, &task.task_id, "article-writer", "web.fetch");

    // 换个数字人的任务：反查不该把它算进来。
    // 任务表对数字人有外键，得先把那个人建出来。
    state
        .people
        .lock()
        .expect("锁住数字人仓储")
        .upsert_person(&VPerson {
            person_id: "someone-else".into(),
            display_name: "别人".into(),
            positioning: "别的数字人".into(),
            instance_id: "inst-other".into(),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        })
        .expect("建数字人应当成功");
    let 别人的 = Task::new("someone-else", "t-other", "studio").expect("建任务");
    state
        .tasks
        .lock()
        .expect("锁住任务仓储")
        .save_task(&别人的)
        .expect("落库");

    let 命中 = list_tasks_by_skill_of(&state, "article-writer".into()).expect("按技能查应当成功");
    assert_eq!(命中.len(), 1, "别人的任务不算命中");
    assert_eq!(命中[0].task.person_id, state.instance.person_id);
}

#[test]
fn 列出任务可以按状态过滤() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    造任务(&state, TaskStatus::Pending);
    造任务(&state, TaskStatus::Failed);

    let 全部 = list_tasks_of(&state, None).expect("列出任务");
    assert_eq!(全部.len(), 2);

    let 待执行 = list_tasks_of(&state, Some(vec!["pending".into()])).expect("按状态过滤");
    assert_eq!(待执行.len(), 1);
    assert_eq!(待执行[0].status, TaskStatus::Pending);

    let 失败的 = list_tasks_of(&state, Some(vec!["failed".into()])).expect("按状态过滤");
    assert_eq!(失败的.len(), 1);
    assert_eq!(失败的[0].status, TaskStatus::Failed);
}

#[test]
fn 未知的状态字符串会被拒绝() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(list_tasks_of(&state, Some(vec!["不存在的状态".into()])).is_err());
}

#[test]
fn 任务详情包含步骤与执行上下文() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = v_people_desktop_lib::studio::create_studio_task_of(
        &state,
        "article".into(),
        "写一篇讲逻辑解码的技术文章".into(),
        None,
    )
    .expect("创建任务应当成功");
    v_people_desktop_lib::studio::run_studio_task_of(&state, task.task_id.clone())
        .expect("跑任务应当成功");

    let 详情 = get_task_detail_of(&state, task.task_id.clone()).expect("读取详情应当成功");

    assert_eq!(详情.task.task_id, task.task_id);
    assert_eq!(详情.steps.len(), 2, "创作要走检索与生成两步");
    assert_eq!(
        详情.steps.iter().map(|s| s.seq).collect::<Vec<_>>(),
        vec![0, 1]
    );
    let 上下文 = 详情.context.expect("执行上下文应当已经落库");
    assert_eq!(上下文.provider_id, "local");
    assert_eq!(上下文.model_id, "mock-text");
    assert_eq!(上下文.prompt_template_version, "studio-v1");
    assert_eq!(详情.artifacts.len(), 1, "详情要带上这个任务的产物");
}

#[test]
fn 读不存在的任务详情会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(get_task_detail_of(&state, "不存在的任务".into()).is_err());
}

#[test]
fn 暂停任务后状态变成已暂停() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = 造任务(&state, TaskStatus::Running);
    let 暂停后 = pause_task_of(&state, task.task_id.clone()).expect("暂停应当成功");

    assert_eq!(暂停后.status, TaskStatus::Paused);

    let 详情 = get_task_detail_of(&state, task.task_id).expect("读取详情应当成功");
    assert_eq!(详情.task.status, TaskStatus::Paused, "暂停要落库");
}

#[test]
fn 继续任务后回到排队状态() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = 造任务(&state, TaskStatus::Paused);
    let 继续后 = resume_task_of(&state, task.task_id.clone()).expect("继续应当成功");

    assert_eq!(继续后.status, TaskStatus::Pending);
}

#[test]
fn 取消任务后状态变成已取消() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = 造任务(&state, TaskStatus::Running);
    let 取消后 = cancel_task_of(&state, task.task_id.clone()).expect("取消应当成功");

    assert_eq!(取消后.status, TaskStatus::Cancelled);
}

#[test]
fn 重试任务后回到排队状态且重试次数加一() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = 造任务(&state, TaskStatus::Failed);
    let 重试后 = retry_task_of(&state, task.task_id.clone()).expect("重试应当成功");

    assert_eq!(重试后.status, TaskStatus::Pending);
    assert_eq!(重试后.retry_count, 1, "重试次数由状态机记账");
}

#[test]
fn 删除任务记录后任务没了但产物还在() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = v_people_desktop_lib::studio::create_studio_task_of(
        &state,
        "article".into(),
        "写一篇讲逻辑解码的技术文章".into(),
        None,
    )
    .expect("创建任务应当成功");
    v_people_desktop_lib::studio::run_studio_task_of(&state, task.task_id.clone())
        .expect("跑任务应当成功");

    delete_task_of(&state, task.task_id.clone()).expect("删除应当成功");

    assert!(
        list_tasks_of(&state, None).expect("列出任务").is_empty(),
        "任务记录应当被删掉"
    );
    let 产物 = v_people_desktop_lib::studio::list_artifacts_of(&state).expect("列出产物");
    assert_eq!(产物.len(), 1, "产物只是解绑，不该被删掉");
}

#[test]
fn 恢复扫描只报未完成的任务并给出继续决策() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 未完成 = 造任务(&state, TaskStatus::Pending);
    let 已完成 = 造任务(&state, TaskStatus::Pending);
    {
        let 仓储 = state.tasks.lock().expect("锁住任务仓储");
        let mut task = 仓储.load_task(&已完成.task_id).expect("读任务").expect("任务在");
        task.transition_to(TaskStatus::Running).expect("转移");
        task.transition_to(TaskStatus::Completed).expect("转移");
        仓储.save_task(&task).expect("落库");
    }

    let 计划 = recover_tasks_of(&state).expect("扫描应当成功");
    assert_eq!(计划.len(), 1, "已完成的任务不该出现在恢复列表里");
    assert_eq!(计划[0].task.task_id, 未完成.task_id);
    assert!(
        matches!(计划[0].action, RecoveryAction::Resume { .. }),
        "待执行的任务应当从当前步骤继续，实际：{:?}",
        计划[0].action
    );
}

#[test]
fn 没有未完成任务时恢复扫描返回空列表() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(recover_tasks_of(&state).expect("扫描应当成功").is_empty());
}

/// 壳里实际注册的任务命令。
const REGISTERED_COMMANDS: &[&str] = &[
    "list_tasks",
    "list_tasks_by_skill",
    "list_tasks_by_tool",
    "get_task_detail",
    "pause_task",
    "resume_task",
    "cancel_task",
    "retry_task",
    "delete_task",
    "recover_tasks",
    "recover_task",
];

fn contract_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../contract/task.json")
}

#[test]
fn 契约文件里的命令与注册的命令一一对应() {
    let raw = std::fs::read_to_string(contract_path()).expect("读取任务契约文件失败");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("解析任务契约文件失败");
    let commands = value["commands"].as_object().expect("契约里必须有 commands");

    for (key, name) in commands {
        let name = name.as_str().expect("命令名必须是字符串");
        assert!(
            REGISTERED_COMMANDS.contains(&name),
            "契约里的 {key} 指向未注册的命令 {name}"
        );
    }

    for name in REGISTERED_COMMANDS {
        assert!(
            commands.values().any(|value| value.as_str() == Some(*name)),
            "已注册的命令 {name} 没有写进契约文件"
        );
    }
}

#[test]
fn 契约文件里列出的状态与状态机的十二个状态一致() {
    let raw = std::fs::read_to_string(contract_path()).expect("读取任务契约文件失败");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("解析任务契约文件失败");
    let states = value["taskStatuses"].as_array().expect("契约里必须有 taskStatuses");

    let 期望: Vec<&str> = TaskStatus::all().iter().map(|s| s.as_str()).collect();
    let 实际: Vec<&str> = states
        .iter()
        .map(|s| s.as_str().expect("状态必须是字符串"))
        .collect();
    assert_eq!(实际, 期望, "契约里的状态要与 12 态状态机逐字对应");
}
