//! 桌面端创作命令的集成测试。
//!
//! 命令逻辑放在 `*_of(&AppState)` 里，可被直接调用：
//! Tauri 的 `State` 没有公开构造方式。
//!
//! 覆盖 P3-C13：创作任务要能创建、能跑完、能落出产物，
//! 产物还得带上可追溯的溯源（`docs/kernel.md` §7.4）。

mod common;

use v_people_desktop_lib::studio::{
    create_studio_task_of, export_artifact_of, express_multimodal_of, get_artifact_of,
    get_artifact_provenance_of, list_artifacts_of, list_identity_assets_of, read_artifact_content_of,
    run_studio_task_of, save_voice_asset_of,
};
use vp_domain::artifact::Modality;
use vp_domain::expression_asset::{
    AssetLicense, AssetParams, IdentityAsset, IdentityAssetKind, VisualParams, VoiceParams,
};
use vp_domain::ports::IdentityAssetRepository;
use vp_domain::task::TaskStatus;
use chrono::{Duration, Utc};

#[test]
fn 创建创作任务后任务立刻落库并出现在列表里() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into(), None)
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

    assert!(create_studio_task_of(&state, "article".into(), "   ".into(), None).is_err());
}

#[test]
fn 跑创作任务会走完多步骤并把产物落盘() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into(), None)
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

    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into(), None)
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

    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into(), None)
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

#[test]
fn 产物详情带着本体溯源与内容摘要() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into(), None)
        .expect("创建任务应当成功");
    let 结局 = run_studio_task_of(&state, task.task_id.clone()).expect("跑任务应当成功");

    let 详情 = get_artifact_of(&state, 结局.artifacts[0].artifact_id.clone()).expect("读详情应当成功");

    assert_eq!(详情.artifact.artifact_id, 结局.artifacts[0].artifact_id);
    assert!(
        详情.provenance.is_some(),
        "详情要带着溯源——产物是谁做的得看得见"
    );
    assert!(详情.content.file_exists, "产物文件应当还在磁盘上");
    assert!(详情.content.size_bytes > 0);
    assert!(详情.content.text_preview.is_some(), "文本产物要给开头一段");
}

#[test]
fn 读不存在的产物详情会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(get_artifact_of(&state, "不存在的产物".into()).is_err());
}

/// 壳里实际注册的创作命令。
const REGISTERED_COMMANDS: &[&str] = &[
    "create_studio_task",
    "run_studio_task",
    "express_multimodal",
    "list_identity_assets",
    "save_voice_asset",
    "list_artifacts",
    "get_artifact",
    "get_artifact_provenance",
    "read_artifact_content",
    "export_artifact",
];

/// 授权有效期：覆盖到很久以后，让资产在测试期间一直可用。
fn 授权() -> AssetLicense {
    AssetLicense {
        owner: "growdu".into(),
        proof_ref: "合同/身份资产授权-2026.pdf".into(),
        valid_from: Some(Utc::now() - Duration::days(1)),
        valid_until: Some(Utc::now() + Duration::days(365)),
        allowed_modalities: vec![
            Modality::Text,
            Modality::Audio,
            Modality::Image,
            Modality::Video,
        ],
        forbidden_scopes: vec!["external".into()],
    }
}

fn 装身份资产(state: &v_people_desktop_lib::AppState) {
    let 仓储 = state.identity_assets.lock().expect("身份资产仓储可用");
    仓储
        .save_asset(
            &IdentityAsset::new(
                "voice-001",
                IdentityAssetKind::Voice,
                AssetParams::Voice(VoiceParams {
                    base_frequency: 180.0,
                    speech_rate: 5.0,
                    timbre: "沉稳".into(),
                    ..Default::default()
                }),
                授权(),
            )
            .expect("构造声音资产"),
        )
        .expect("保存声音资产");
    仓储
        .save_asset(
            &IdentityAsset::new(
                "visual-001",
                IdentityAssetKind::Visual,
                AssetParams::Visual(VisualParams {
                    primary_color: "#2F6F4F".into(),
                    palette: vec!["#2F6F4F".into()],
                    composition: "居中构图".into(),
                }),
                授权(),
            )
            .expect("构造视觉资产"),
        )
        .expect("保存视觉资产");
}

#[test]
fn 一次多模态表达产出多个模态并共享同一份内容中间层() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());
    装身份资产(&state);

    let 结局 = express_multimodal_of(
        &state,
        "讲讲逻辑解码".into(),
        vec![Modality::Text, Modality::Audio, Modality::Image],
        vec![],
    )
    .expect("多模态表达应当成功");

    assert_eq!(结局.artifacts.len(), 3, "三个模态各出一个产物");
    for 产物 in &结局.artifacts {
        assert_eq!(
            产物.content_ir_id.as_deref(),
            Some(结局.content_ir_id.as_str()),
            "每个产物都要指回同一份内容中间层"
        );
        assert!(std::path::Path::new(&产物.path).exists(), "产物要真的落盘");
    }
    assert!(
        std::path::Path::new(&结局.content_ir_path).exists(),
        "内容中间层要真的落盘"
    );
}

#[test]
fn 没有身份资产时语音模态不出活() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 结果 = express_multimodal_of(
        &state,
        "讲讲逻辑解码".into(),
        vec![Modality::Audio],
        vec![],
    );

    assert!(结果.is_err(), "没有声音资产就不该出声");
}

#[test]
fn 身份资产能被列出来() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(list_identity_assets_of(&state).expect("列出身份资产").is_empty());

    装身份资产(&state);

    let 列表 = list_identity_assets_of(&state).expect("列出身份资产");
    assert_eq!(列表.len(), 2);
    assert!(列表.iter().any(|资产| 资产.asset_id == "voice-001"));
    assert!(列表.iter().any(|资产| 资产.asset_id == "visual-001"));
}

#[test]
fn 保存声音资产存的是新一版() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 第一版 = save_voice_asset_of(
        &state,
        "male-qn-qingse".into(),
        Some(0.0),
        Some(1.0),
        Some("平静".into()),
    )
    .expect("保存声音资产");
    assert_eq!(第一版.version, 1);
    assert_eq!(第一版.asset_id, format!("voice-{}", state.instance.person_id));

    let 第二版 = save_voice_asset_of(
        &state,
        "female-shaonv".into(),
        Some(2.0),
        Some(1.2),
        None,
    )
    .expect("保存声音资产");

    assert_eq!(第二版.version, 2, "再存一次是第 2 版");
    assert_ne!(第一版.checksum, 第二版.checksum, "参数变了校验和就变");

    // **两版并存**：旧版还留着。
    let 列表 = list_identity_assets_of(&state).expect("列出身份资产");
    assert_eq!(列表.len(), 2);
}

#[test]
fn 音调超范围保存会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 结果 = save_voice_asset_of(&state, "male-qn-qingse".into(), Some(99.0), None, None);

    assert!(结果.is_err(), "超范围的音调不该存进去");
    assert!(
        list_identity_assets_of(&state)
            .expect("列出身份资产")
            .is_empty(),
        "存不进去 = 清单里没有"
    );
}

#[test]
fn 读文本产物能拿到正文() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into(), None)
        .expect("创建任务应当成功");
    let 结局 = run_studio_task_of(&state, task.task_id.clone()).expect("跑任务应当成功");

    let 内容 = read_artifact_content_of(&state, 结局.artifacts[0].artifact_id.clone())
        .expect("读取产物内容应当成功");

    assert_eq!(内容.mime_type, "text/markdown");
    assert!(
        内容.data_base64.is_none(),
        "文本产物不给二进制，那是图片音频那些的活"
    );
    let 正文 = 内容.text.expect("文本产物要有正文");
    assert!(正文.contains("逻辑解码"), "正文要真的是产物内容：{正文}");
}

#[test]
fn 读图像产物给的是base64() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());
    装身份资产(&state);

    let 结局 = express_multimodal_of(
        &state,
        "讲讲逻辑解码".into(),
        vec![Modality::Image],
        vec![],
    )
    .expect("多模态表达应当成功");

    let 内容 = read_artifact_content_of(&state, 结局.artifacts[0].artifact_id.clone())
        .expect("读取产物内容应当成功");

    assert_eq!(内容.mime_type, "image/png");
    assert!(内容.text.is_none(), "图像产物没有正文可读");
    let 编码 = 内容.data_base64.expect("图像产物要给二进制");
    assert!(
        编码.starts_with("iVBORw0KGgo"),
        "PNG 的 base64 头要对，实际：{}",
        &编码[..编码.len().min(20)]
    );
}

#[test]
fn 读视频产物给的是分镜清单正文() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());
    装身份资产(&state);

    let 结局 = express_multimodal_of(&state, "讲讲逻辑解码".into(), vec![Modality::Video], vec![])
        .expect("多模态表达应当成功");

    let 内容 = read_artifact_content_of(&state, 结局.artifacts[0].artifact_id.clone())
        .expect("读取产物内容应当成功");

    assert_eq!(内容.mime_type, "application/json");
    assert!(
        内容.data_base64.is_none(),
        "分镜清单是 JSON，给正文而不是二进制"
    );
    let 正文 = 内容.text.expect("分镜清单要有正文");
    assert!(正文.contains("shots"), "正文要真的是分镜清单：{正文}");
}

#[test]
fn 读不存在的产物会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    // 先造一个真产物：查错标识时要报错，而不是把别的产物端出来。
    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into(), None)
        .expect("创建任务应当成功");
    run_studio_task_of(&state, task.task_id).expect("跑任务应当成功");

    assert!(read_artifact_content_of(&state, "不存在的产物".into()).is_err());
}

#[test]
fn 导出产物会复制一份出来且不动原件() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let task = create_studio_task_of(&state, "article".into(), "写一篇讲逻辑解码的技术文章".into(), None)
        .expect("创建任务应当成功");
    let 结局 = run_studio_task_of(&state, task.task_id.clone()).expect("跑任务应当成功");
    let 产物 = &结局.artifacts[0];

    let 导出路径 = export_artifact_of(&state, 产物.artifact_id.clone()).expect("导出应当成功");

    let 导出 = std::path::PathBuf::from(&导出路径);
    assert!(导出.exists(), "导出件要真的在磁盘上：{导出路径}");
    assert!(
        导出.starts_with(&state.exports_dir),
        "导出件要落在导出目录里，实际：{导出路径}"
    );
    assert_eq!(
        std::fs::read(&导出).expect("读导出件"),
        std::fs::read(&产物.path).expect("读原件"),
        "导出件和原件内容要一致"
    );
    assert!(
        std::path::Path::new(&产物.path).exists(),
        "原件不能被导出动作动到"
    );
}

#[test]
fn 导出不存在的产物会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(export_artifact_of(&state, "不存在的产物".into()).is_err());
}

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
