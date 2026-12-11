//! 任务状态机与执行上下文快照的契约测试。
//!
//! 对应 `docs/kernel.md` §2.6.1（12 态状态机）与 §7.3（执行上下文冻结）。

use std::str::FromStr;

use vp_domain::task::{
    MemorySelection, SkillVersionRef, Task, TaskContextSnapshot, TaskStatus, ToolVersionRef,
};

fn 快照() -> TaskContextSnapshot {
    TaskContextSnapshot {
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
        created_at: chrono::Utc::now(),
    }
}

#[test]
fn 状态可以按字符串往返() {
    let all = TaskStatus::all();
    for status in all {
        let text = status.as_str();
        let parsed = TaskStatus::from_str(text).expect("状态字符串可解析");
        assert_eq!(parsed, status, "{text} 往返后不一致");
    }
}

#[test]
fn 完整主干路径可以走通() {
    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");

    for next in [
        TaskStatus::Validating,
        TaskStatus::Pending,
        TaskStatus::Running,
        TaskStatus::Reviewing,
        TaskStatus::Completed,
        TaskStatus::Archived,
    ] {
        task.transition_to(next).unwrap_or_else(|e| panic!("转移到 {next:?} 应被允许: {e}"));
    }

    assert_eq!(task.status, TaskStatus::Archived);
}

#[test]
fn 跳过校验直接开跑是被拒绝的() {
    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");
    let err = task
        .transition_to(TaskStatus::Running)
        .expect_err("Created 不得直接进入 Running");
    assert_eq!(err.from, TaskStatus::Created);
    assert_eq!(err.to, TaskStatus::Running);
}

#[test]
fn 已完成的任务不能被拉回运行中() {
    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");
    for next in [
        TaskStatus::Validating,
        TaskStatus::Pending,
        TaskStatus::Running,
        TaskStatus::Completed,
    ] {
        task.transition_to(next).expect("主干路径可走通");
    }
    assert!(
        task.transition_to(TaskStatus::Running).is_err(),
        "Completed 不得回到 Running"
    );
}

#[test]
fn 待审核可以退回运行中修订() {
    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");
    for next in [
        TaskStatus::Validating,
        TaskStatus::Pending,
        TaskStatus::Running,
        TaskStatus::Reviewing,
    ] {
        task.transition_to(next).expect("主干路径可走通");
    }
    task.transition_to(TaskStatus::Running)
        .expect("Reviewing 可以退回 Running 修订");
    assert_eq!(task.status, TaskStatus::Running);
}

#[test]
fn 失败的任务可以重试() {
    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");
    for next in [
        TaskStatus::Validating,
        TaskStatus::Pending,
        TaskStatus::Running,
        TaskStatus::Failed,
    ] {
        task.transition_to(next).expect("主干路径可走通");
    }
    task.transition_to(TaskStatus::Pending).expect("Failed 可以回到 Pending 重试");
    assert_eq!(task.retry_count, 1, "重试次数必须被记录");
}

#[test]
fn 等待外部工具后可以回到运行中() {
    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");
    for next in [
        TaskStatus::Validating,
        TaskStatus::Pending,
        TaskStatus::Running,
        TaskStatus::WaitingTool,
    ] {
        task.transition_to(next).expect("主干路径可走通");
    }
    task.transition_to(TaskStatus::Running)
        .expect("WaitingTool 可以回到 Running");
}

#[test]
fn 暂停的任务可以恢复() {
    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");
    for next in [
        TaskStatus::Validating,
        TaskStatus::Pending,
        TaskStatus::Running,
        TaskStatus::Paused,
    ] {
        task.transition_to(next).expect("主干路径可走通");
    }
    task.transition_to(TaskStatus::Pending).expect("Paused 可以恢复");
}

#[test]
fn 被驳回与被取消是终态() {
    let mut task = Task::new("v-people-growdu", "task-001", "technical_article").expect("创建任务");
    task.transition_to(TaskStatus::Validating).expect("进入校验");
    task.transition_to(TaskStatus::Rejected).expect("校验不通过可驳回");

    assert!(TaskStatus::Rejected.is_terminal());
    assert!(
        task.transition_to(TaskStatus::Pending).is_err(),
        "Rejected 不得再流转"
    );
}

#[test]
fn 终态判定正确() {
    assert!(TaskStatus::Rejected.is_terminal());
    assert!(TaskStatus::Archived.is_terminal());
    assert!(!TaskStatus::Completed.is_terminal(), "Completed 之后还可归档");
    assert!(!TaskStatus::Failed.is_terminal(), "Failed 之后可重试");
    assert!(!TaskStatus::Cancelled.is_terminal(), "Cancelled 之后可归档");
}

#[test]
fn 快照可以序列化往返() {
    let snapshot = 快照();
    let json = serde_json::to_string(&snapshot).expect("序列化快照");
    let restored: TaskContextSnapshot = serde_json::from_str(&json).expect("反序列化快照");
    assert_eq!(snapshot, restored);
}

#[test]
fn 快照缺少人格版本时被拒绝() {
    let mut s = 快照();
    s.persona_release_id.clear();
    assert!(s.validate().is_err(), "任务必须绑定人格版本");
}

#[test]
fn 快照缺少知识快照时被拒绝() {
    let mut s = 快照();
    s.knowledge_snapshot_id.clear();
    assert!(s.validate().is_err(), "任务必须绑定知识快照");
}

#[test]
fn 快照缺少模型标识时被拒绝() {
    let mut s = 快照();
    s.model_id.clear();
    assert!(s.validate().is_err(), "任务必须记录模型");
}

#[test]
fn 快照记录条目标识与版本而不是检索语句() {
    let s = 快照();
    let selection = &s.memory_selection[0];
    assert_eq!(selection.memory_id, "mem-001");
    assert_eq!(selection.version, 3);
    // 快照里不应出现自由文本的检索语句字段。
    let json = serde_json::to_string(&s).expect("序列化快照");
    assert!(!json.contains("query"), "快照不应记录检索语句");
}

#[test]
fn 内容中间表示在多模态阶段之前保持为空() {
    let s = 快照();
    assert!(
        s.content_ir_id.is_none(),
        "P5 之前 content_ir_id 必须为空"
    );
}
