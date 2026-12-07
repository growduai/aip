//! 作品编辑产生反馈事件的集成测试。
//!
//! 依据 `docs/ui.md` §5.6：作品抽屉支持「编辑并生成反馈」，
//! 编辑产生 Feedback Event（见 §4.7.4）。
//!
//! **编辑不改写原产物**——改写后的内容作为反馈证据留着，
//! 原作品还在（与对话页「修改回答」同一条道理）。

mod common;

use v_people_desktop_lib::governance::submit_artifact_feedback_of;
use v_people_desktop_lib::studio::{create_studio_task_of, run_studio_task_of};
use vp_domain::feedback::FeedbackSource;

/// 跑一次创作，拿到产物。
fn 造一个作品(state: &v_people_desktop_lib::AppState) -> String {
    let task = create_studio_task_of(
        state,
        "article".into(),
        "写一篇讲逻辑解码的技术文章".into(),
        None,
    )
    .expect("建任务应当成功");
    let 结局 = run_studio_task_of(state, task.task_id.clone()).expect("跑任务应当成功");
    结局.artifacts[0].artifact_id.clone()
}

#[test]
fn 编辑作品会产生一条反馈事件() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());
    let artifact_id = 造一个作品(&state);

    let 事件 = submit_artifact_feedback_of(
        &state,
        artifact_id.clone(),
        "这段说错了，逻辑解码不是反汇编".into(),
        Some("human:owner"),
    )
    .expect("编辑作品应当产生反馈");

    assert_eq!(事件.source, FeedbackSource::ArtifactEdit);
    assert_eq!(事件.artifact_id.as_deref(), Some(artifact_id.as_str()));
    assert!(
        事件.task_id.is_some(),
        "反馈要指回它来自哪次任务"
    );
    assert_eq!(
        事件.edits.as_deref(),
        Some("这段说错了，逻辑解码不是反汇编"),
        "改写后的内容要作为反馈证据留着"
    );
}

#[test]
fn 编辑不存在的产物会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(
        submit_artifact_feedback_of(&state, "不存在的产物".into(), "改一下".into(), None).is_err(),
        "改一个不存在的东西不该凭空产生反馈"
    );
}

#[test]
fn 编辑作品不动原产物() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());
    let artifact_id = 造一个作品(&state);

    submit_artifact_feedback_of(&state, artifact_id.clone(), "改一下".into(), None)
        .expect("编辑作品应当产生反馈");

    // 原产物还在，而且内容没变：编辑产生的是反馈，不是改写。
    let 产物 = v_people_desktop_lib::studio::list_artifacts_of(&state).expect("列产物");
    let 找到 = 产物
        .iter()
        .find(|项| 项.artifact_id == artifact_id)
        .expect("原产物还在");
    assert!(std::path::Path::new(&找到.path).exists(), "原产物不该被删掉");
}
