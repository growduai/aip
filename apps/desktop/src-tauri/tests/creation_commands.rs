//! 桌面端创作命令的集成测试。
//!
//! 命令逻辑放在 `*_of(&AppState)` 与 `*_with(...)` 里，可被直接调用：
//! Tauri 的 `State` 没有公开构造方式。
//!
//! 覆盖三件事：空请求当场被拒；起了创作就有任务行；契约读不了时
//! 身份体检要报错，而不是假装齐了。

mod common;

use std::path::PathBuf;

use v_people_desktop_lib::creation::{
    creation_identity_doctor_with, rerun_creation_step_with, start_creation_task_with, 选音色密钥,
};
use v_people_desktop_lib::studio::save_voice_asset_of;
use v_people_desktop_lib::AppState;
use vp_application::services::channels::引擎路径;
use vp_domain::creation::identity::身份契约版本;
use vp_domain::ports::TaskRepository;
use vp_domain::settings::{ProviderConfig, ProviderKind};

/// 三个引擎仓都指到同一个不存在的目录。
///
/// **指到不存在的目录**：用例只验「任务建出来了、命令给了什么错」，
/// 不真去跑引擎（那要真的引擎仓在）。
fn 假引擎路径() -> 引擎路径 {
    引擎路径 {
        aim: PathBuf::from("/tmp/不存在的-aim"),
        aid: PathBuf::from("/tmp/不存在的-aid"),
        aiv: PathBuf::from("/tmp/不存在的-aiv"),
        // **解释器也给一个**：它跟仓一样是解析出来的结果，
        // 用例只验命令与报错，不真去跑引擎。
        解释器: "python3".to_string(),
    }
}

/// 造一个实例状态：有人格、有本地供应方。
fn 状态(root: &std::path::Path) -> AppState {
    common::状态(root)
}

#[test]
fn 空的创作请求当场被拒() {
    let 目录 = tempfile::tempdir().expect("临时目录");
    let state = 状态(目录.path());

    let 错 = start_creation_task_with(&state, "   ".to_string(), 假引擎路径(), None)
        .expect_err("空请求要被拒");
    assert!(错.contains("空"), "{err}", err = 错);
}

#[test]
fn 起了创作就有任务行() {
    let 目录 = tempfile::tempdir().expect("临时目录");
    let state = 状态(目录.path());

    let 任务标识 = start_creation_task_with(&state, "写一篇讲行锁的".to_string(), 假引擎路径(), None)
        .expect("起创作");

    let 任务 = state
        .tasks
        .lock()
        .expect("锁住任务仓储")
        .load_task(&任务标识)
        .expect("读任务")
        .expect("任务在");
    assert_eq!(任务.task_type, "creation");
    assert_eq!(任务.person_id, state.instance.person_id);
}

#[test]
fn 没有生效人格就不许起创作() {
    // **没有人格的母稿不是这个人的作品**：当场拒，别建了任务再失败。
    let 目录 = tempfile::tempdir().expect("临时目录");
    let state = common::无人格状态(目录.path());

    let 错 = start_creation_task_with(&state, "写一篇".to_string(), 假引擎路径(), None)
        .expect_err("没人格要被拒");
    assert!(错.contains("人格"), "{err}", err = 错);
}

#[test]
fn 空的任务标识不许重跑() {
    let 目录 = tempfile::tempdir().expect("临时目录");
    let state = 状态(目录.path());

    let 错 = rerun_creation_step_with(&state, "  ".to_string(), 1, 假引擎路径(), None)
        .expect_err("空任务标识要被拒");
    assert!(错.contains("任务"), "{err}", err = 错);
}

#[test]
fn 体检前先把身份契约导出来() {
    // **体检的是当前身份该有的样子**，不是上一次跑创作时留下的旧文件。
    // 平台以前压根不写 `model.json`，这一栏永远是坏的。
    let 目录 = tempfile::tempdir().expect("临时目录");
    let state = 状态(目录.path());
    save_voice_asset_of(
        &state,
        "male-qn-qingse".to_string(),
        None,
        None,
        None,
    )
    .expect("存声音资产");

    // **aim 仓给一份形状规则就够导出**：契约写第几版是 **aim 的事实**
    // （读 `<aim>/rules/model-schema.json`），平台不自己写死一个——
    // 所以「仓不在」导不出来，这里只缺 doctor.py。
    let aim = tempfile::tempdir().expect("临时目录");
    std::fs::create_dir_all(aim.path().join("rules")).expect("建 rules 目录");
    std::fs::write(
        aim.path().join("rules/model-schema.json"),
        format!(r#"{{"version": {}}}"#, 身份契约版本),
    )
    .expect("写形状规则");

    // doctor.py 不在，体检跑不起来——但**契约已经导出去了**。
    let 错 = creation_identity_doctor_with(
        &state,
        aim.path().to_path_buf(),
        "python3".to_string(),
    )
        .expect_err("没有 doctor.py 就该报错");
    assert!(!错.is_empty(), "错误得说清是什么错");
    assert!(
        state.instance.root.join("data/works/model.json").is_file(),
        "体检前要导出身份契约"
    );
}

#[test]
fn 没配音色时体检要说出缺哪一项() {
    // **不许假装齐了**，也不许只丢一句「契约读不了」——
    // 得说清缺的是音色标识，还要指到能改的地方。
    let 目录 = tempfile::tempdir().expect("临时目录");
    let state = 状态(目录.path());

    let 错 = creation_identity_doctor_with(
        &state,
        PathBuf::from("/tmp/不存在的-aim"),
        "python3".to_string(),
    )
        .expect_err("没配音色就该报错");
    assert!(错.contains("voice.voice_id"), "{err}", err = 错);
    assert!(错.contains("声音"), "要指到能改的地方：{err}", err = 错);
}

#[test]
fn 设置页配的音色密钥引用要认() {
    // **桌面用户配的是「引用」不是密钥本身**：设置页里填的
    // `env:VAR` 得能解出密钥来——不然用户明明配了，
    // 界面却说「未配置音色」（`AGENTS.md` §9.1）。
    let mut 环境 = v_people_desktop_lib::provider::环境取值::default();
    环境.设("VP_测试音色密钥", "sk-测试");
    let 供应方 = vec![ProviderConfig {
        provider_id: "minimax-tts".into(),
        display_name: "语音合成".into(),
        kind: ProviderKind::Tts,
        endpoint: None,
        api_key_ref: Some("env:VP_测试音色密钥".into()),
        enabled: true,
        config: Default::default(),
        created_at: "2026-12-05T00:00:00Z".parse().expect("时刻"),
        updated_at: "2026-12-05T00:00:00Z".parse().expect("时刻"),
    }];

    let 密钥 = 选音色密钥(&供应方, &环境).expect("引用得能解出密钥");

    assert_eq!(密钥, "sk-测试");
}

#[test]
fn 停用的音色供应方不算配了() {
    // **停用了就是没配**：解出来的密钥不该拿来做配音——
    // 用户停用它就是要停掉。
    let mut 环境 = v_people_desktop_lib::provider::环境取值::default();
    环境.设("VP_测试音色密钥", "sk-测试");
    let 供应方 = vec![ProviderConfig {
        provider_id: "minimax-tts".into(),
        display_name: "语音合成".into(),
        kind: ProviderKind::Tts,
        endpoint: None,
        api_key_ref: Some("env:VP_测试音色密钥".into()),
        enabled: false,
        config: Default::default(),
        created_at: "2026-12-05T00:00:00Z".parse().expect("时刻"),
        updated_at: "2026-12-05T00:00:00Z".parse().expect("时刻"),
    }];

    assert!(选音色密钥(&供应方, &环境).is_none(), "停用了就不该算数");
}

#[test]
fn 不是音色的供应方不算音色() {
    // **只有 TTS 种类有音色这回事**：LLM 的密钥不能拿来配音。
    let mut 环境 = v_people_desktop_lib::provider::环境取值::default();
    环境.设("VP_测试音色密钥", "sk-测试");
    let 供应方 = vec![ProviderConfig {
        provider_id: "minimax".into(),
        display_name: "文本".into(),
        kind: ProviderKind::Llm,
        endpoint: None,
        api_key_ref: Some("env:VP_测试音色密钥".into()),
        enabled: true,
        config: Default::default(),
        created_at: "2026-12-05T00:00:00Z".parse().expect("时刻"),
        updated_at: "2026-12-05T00:00:00Z".parse().expect("时刻"),
    }];

    assert!(选音色密钥(&供应方, &环境).is_none(), "LLM 不是音色");
}
