//! 桌面端首页命令的集成测试。
//!
//! 依据 `ui.md` §4.1：首页是用户进入 v-people 后看到的第一个页面，
//! 展示数字人身份、运行状态、关键数据与最近活动。

mod common;

use v_people_desktop_lib::home::get_home_overview_of;
use vp_domain::artifact::{Artifact, Modality};
use vp_domain::conversation::Conversation;
use vp_domain::ports::{ArtifactRepository, ConversationRepository};

#[test]
fn 首页能读出数字人与关键数据() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let mut 会话 = Conversation::new("c-1", &state.instance.person_id).expect("会话参数应当合法");
    会话.title = Some("聊聊逻辑解码".to_string());
    state
        .conversations
        .lock()
        .expect("会话仓储可用")
        .save_conversation(&会话)
        .expect("写会话应当成功");

    let mut 产物 = Artifact::new(
        &state.instance.person_id,
        "art-1",
        Modality::Text,
        "/tmp/art-1.txt",
    )
    .expect("产物参数应当合法");
    产物.title = Some("逻辑解码".to_string());
    state
        .artifacts
        .lock()
        .expect("产物仓储可用")
        .save_artifact(&产物)
        .expect("写产物应当成功");

    let 概览 = get_home_overview_of(&state).expect("读首页概览应当成功");

    assert_eq!(概览.person_id, state.instance.person_id);
    assert_eq!(概览.display_name, "v-people");
    assert_eq!(概览.conversation_count, 1);
    assert_eq!(概览.artifact_count, 1);
    assert_eq!(概览.growth_score, None, "没评测过就没有成长评分");
}

#[test]
fn 最近活动带着类别与时间() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let mut 产物 = Artifact::new(
        &state.instance.person_id,
        "art-1",
        Modality::Text,
        "/tmp/art-1.txt",
    )
    .expect("产物参数应当合法");
    产物.title = Some("逻辑解码".to_string());
    state
        .artifacts
        .lock()
        .expect("产物仓储可用")
        .save_artifact(&产物)
        .expect("写产物应当成功");

    let 概览 = get_home_overview_of(&state).expect("读首页概览应当成功");

    assert_eq!(概览.activities.len(), 1);
    assert_eq!(概览.activities[0].kind, "artifact");
    assert_eq!(概览.activities[0].title, "逻辑解码");
    assert!(!概览.activities[0].happened_at.is_empty());
}
