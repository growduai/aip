//! 身份资产文件仓储的行为测试。
//!
//! 声音与视觉身份资产不进数据库：它们是文件，整份拷走就能带走，
//! 授权信息也跟着一份资产走（`docs/kernel.md` §13.6）。

use vp_domain::expression_asset::{
    AssetLicense, AssetParams, IdentityAsset, IdentityAssetKind, VisualParams, VoiceParams,
};
use vp_domain::ports::IdentityAssetRepository;
use vp_storage::repository::FileIdentityAssetRepository;

fn 授权() -> AssetLicense {
    AssetLicense {
        owner: "growdu".to_string(),
        proof_ref: "合同/声音授权-2026.pdf".to_string(),
        valid_from: None,
        valid_until: None,
        allowed_modalities: vec![
            vp_domain::artifact::Modality::Text,
            vp_domain::artifact::Modality::Audio,
            vp_domain::artifact::Modality::Video,
        ],
        forbidden_scopes: vec!["external".to_string()],
    }
}

fn 声音资产(asset_id: &str, version: u32) -> IdentityAsset {
    let mut 资产 = IdentityAsset::new(
        asset_id,
        IdentityAssetKind::Voice,
        AssetParams::Voice(VoiceParams {
            base_frequency: 180.0,
            speech_rate: 5.0,
            timbre: "沉稳".to_string(),
            ..Default::default()
        }),
        授权(),
    )
    .expect("构造声音资产");
    资产.version = version;
    资产
}

fn 视觉资产(asset_id: &str) -> IdentityAsset {
    IdentityAsset::new(
        asset_id,
        IdentityAssetKind::Visual,
        AssetParams::Visual(VisualParams {
            primary_color: "#2F6F4F".to_string(),
            palette: vec!["#2F6F4F".to_string()],
            composition: "居中构图".to_string(),
        }),
        授权(),
    )
    .expect("构造视觉资产")
}

fn 仓储(dir: &std::path::Path) -> FileIdentityAssetRepository {
    FileIdentityAssetRepository::new(dir.join("assets"))
}

#[test]
fn 没有清单时列出是空的() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    assert!(仓储.list_assets(None).expect("列出").is_empty());
}

#[test]
fn 保存后能列出来() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    仓储.save_asset(&声音资产("voice-001", 1)).expect("保存");
    let 列表 = 仓储.list_assets(None).expect("列出");

    assert_eq!(列表.len(), 1);
    assert_eq!(列表[0].asset_id, "voice-001");
    assert_eq!(列表[0].version, 1);
}

#[test]
fn 清单文件真的落盘了() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    仓储.save_asset(&声音资产("voice-001", 1)).expect("保存");

    let 路径 = 仓储.manifest_path();
    assert!(路径.exists(), "清单要真的落盘");
    assert!(路径.ends_with("expression/manifest.json"));
    let 文本 = std::fs::read_to_string(路径).expect("读回落盘清单");
    assert!(文本.contains("voice-001"));
}

#[test]
fn 按类型筛选只给该类型的() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    仓储.save_asset(&声音资产("voice-001", 1)).expect("保存");
    仓储.save_asset(&视觉资产("visual-001")).expect("保存");

    let 声音 = 仓储
        .list_assets(Some(IdentityAssetKind::Voice))
        .expect("列出声音");
    assert_eq!(声音.len(), 1);
    assert_eq!(声音[0].asset_id, "voice-001");

    let 视觉 = 仓储
        .list_assets(Some(IdentityAssetKind::Visual))
        .expect("列出视觉");
    assert_eq!(视觉.len(), 1);
    assert_eq!(视觉[0].asset_id, "visual-001");
}

#[test]
fn 读出指定版本() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    仓储.save_asset(&声音资产("voice-001", 1)).expect("保存");
    仓储.save_asset(&声音资产("voice-001", 2)).expect("保存");

    let 第一版 = 仓储.load_asset("voice-001", 1).expect("读取").expect("有第一版");
    assert_eq!(第一版.version, 1);
    let 第二版 = 仓储.load_asset("voice-001", 2).expect("读取").expect("有第二版");
    assert_eq!(第二版.version, 2);
    assert!(仓储.load_asset("voice-001", 3).expect("读取").is_none());
}

#[test]
fn 新版本与旧版本并存() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    仓储.save_asset(&声音资产("voice-001", 1)).expect("保存");
    仓储.save_asset(&声音资产("voice-001", 2)).expect("保存");

    let 列表 = 仓储.list_assets(None).expect("列出");
    assert_eq!(列表.len(), 2, "两个版本都要留着");
}

#[test]
fn 重复保存同一资产与版本是覆盖写入() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    let mut 资产 = 声音资产("voice-001", 1);
    仓储.save_asset(&资产).expect("保存");

    资产.license.owner = "换了所有者".to_string();
    仓储.save_asset(&资产).expect("覆盖保存");

    let 列表 = 仓储.list_assets(None).expect("列出");
    assert_eq!(列表.len(), 1, "同一资产同一版本只有一条");
    assert_eq!(列表[0].license.owner, "换了所有者");
}

#[test]
fn 清单坏掉时如实报错而不是当成空清单() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    let 路径 = 仓储.manifest_path();
    std::fs::create_dir_all(路径.parent().expect("有父目录")).expect("建目录");
    std::fs::write(路径, "这不是 JSON").expect("写坏清单");

    let 结果 = 仓储.list_assets(None);
    assert!(结果.is_err(), "坏掉的清单不能当成空清单悄悄吞掉");
}

#[test]
fn 最新版本号取的是最大的那个() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    // **乱序存**：先存第 2 版再存第 1 版（补写一版旧版本是常事）。
    // 按清单顺序取会取到第 1 版——那就把版本算错了。
    仓储.save_asset(&声音资产("voice-001", 2)).expect("保存");
    仓储.save_asset(&声音资产("voice-001", 1)).expect("保存");

    assert_eq!(仓储.最新版本("voice-001").expect("问版本"), Some(2));
}

#[test]
fn 没有这个资产时最新版本是空的() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    assert_eq!(仓储.最新版本("voice-001").expect("问版本"), None);
}

#[test]
fn 最新版本只认同一个资产标识() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    仓储.save_asset(&声音资产("voice-001", 5)).expect("保存");
    仓储.save_asset(&声音资产("voice-002", 1)).expect("保存");

    assert_eq!(仓储.最新版本("voice-001").expect("问版本"), Some(5));
    assert_eq!(仓储.最新版本("voice-002").expect("问版本"), Some(1));
}
