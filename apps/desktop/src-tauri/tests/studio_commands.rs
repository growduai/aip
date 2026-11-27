//! 桌面端创作命令的集成测试。
//!
//! 命令逻辑放在 `*_of(&AppState)` 里，可被直接调用：
//! Tauri 的 `State` 没有公开构造方式。
//!
//! 覆盖 P3-C13：创作任务要能创建、能跑完、能落出产物，
//! 产物还得带上可追溯的溯源（`kernel.md` §7.4）。

mod common;

use v_people_desktop_lib::studio::{
    create_studio_task_of, get_artifact_provenance_of, list_artifacts_of, run_studio_task_of,
};
use vp_domain::task::TaskStatus;

#[test]
fn 创建创作任务后任务立刻落库并出现在列表里() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into())
        .expect("创建任务应当成功");

    assert_eq!(task.task_type, "article");
    assert_eq!(task.status, TaskStatus::Created);
    assert_eq!(
        task.input.as_deref(),
        Some("写一篇讲逻辑解码的技术文章")
    );

    let 任务列表 =
        v_people_desktop_lib::task::list_tasks_of(&state, None).expect("列出任务");
    assert_eq!(任务列表.len(), 1);
    assert_eq!(任务列表[0].task_id, task.task_id);
}

#[test]
fn 空的创作要求会被拒绝() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(create_studio_task_of(&state, "article".into(), "   ".into()).is_err());
}

#[test]
fn 跑创作任务会走完多步骤并把产物落盘() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into())
        .expect("创建任务应当成功");
    let 结局 = run_studio_task_of(&state, task.task_id.clone()).expect("跑任务应当成功");

    assert_eq!(结局.task.status, TaskStatus::Completed);
    assert!(!结局.output.is_empty(), "创作要有产出");
    assert_eq!(结局.artifacts.len(), 1, "产物要登记进 Artifacts");

    let 产物 = &结局.artifacts[0];
    assert_eq!(产物.task_id.as_deref(), Some(task.task_id.as_str()));
    let 路径 = std::path::PathBuf::from(&产物.path);
    assert!(路径.exists(), "产物文件应当真的在磁盘上：{}", 产物.path);
    assert_eq!(
        路径.parent(),
        Some(state.assets_dir.as_path()),
        "产物应当直接落在实例的资产目录里，实际：{}",
        产物.path
    );
    assert!(产物.sha256.is_some(), "产物要记内容摘要");
}

#[test]
fn 产物溯源能追到模型人格知识与模板版本() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into())
        .expect("创建任务应当成功");
    let 结局 = run_studio_task_of(&state, task.task_id.clone()).expect("跑任务应当成功");

    let 溯源 = get_artifact_provenance_of(&state, 结局.artifacts[0].artifact_id.clone())
        .expect("读取溯源应当成功")
        .expect("产物要有溯源");

    assert_eq!(溯源.artifact_id, 结局.artifacts[0].artifact_id);
    assert_eq!(溯源.provider_id.as_deref(), Some("local"));
    assert_eq!(溯源.model_id.as_deref(), Some("mock-text"));
    assert_eq!(溯源.prompt_template_version.as_deref(), Some("studio-v1"));
    assert!(
        溯源.persona_release_id.is_some(),
        "溯源要追到人格版本"
    );
    assert!(
        溯源.knowledge_snapshot_id.is_some(),
        "溯源要追到知识快照"
    );
    溯源.validate().expect("溯源要足以复现这次生成");
}

#[test]
fn 我的作品列出全部产物() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(list_artifacts_of(&state).expect("列出产物").is_empty());

    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into())
        .expect("创建任务应当成功");
    run_studio_task_of(&state, task.task_id).expect("跑任务应当成功");

    let 产物列表 = list_artifacts_of(&state).expect("列出产物");
    assert_eq!(产物列表.len(), 1);
    assert_eq!(产物列表[0].modality, vp_domain::artifact::Modality::Text);
}

#[test]
fn 对不存在的任务运行会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(run_studio_task_of(&state, "不存在的任务".into()).is_err());
}

#[test]
fn 读不存在的产物溯源不会报错但也没有内容() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 溯源 = get_artifact_provenance_of(&state, "不存在的产物".into()).expect("读取应当成功");
    assert!(溯源.is_none());
}

/// 壳里实际注册的创作命令。
const REGISTERED_COMMANDS: &[&str] = &[
    "create_studio_task",
    "run_studio_task",
    "list_artifacts",
    "get_artifact_provenance",
];

fn contract_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../contract/studio.json")
}

#[test]
fn 契约文件里的命令与注册的命令一一对应() {
    let raw = std::fs::read_to_string(contract_path()).expect("读取创作契约文件失败");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("解析创作契约文件失败");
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
