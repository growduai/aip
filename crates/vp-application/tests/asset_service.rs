//! 身份资产保存服务的集成测试。
//!
//! 覆盖「保存就是存一版新的」：版本 +1、校验和重算、旧版本并存
//! （`docs/kernel.md` §2.11）。

use vp_application::services::asset::{AssetService, 保存声音资产入参};
use vp_domain::expression_asset::{AssetParams, IdentityAssetKind};
use vp_domain::ports::IdentityAssetRepository;
use vp_storage::repository::FileIdentityAssetRepository;

fn 仓储(dir: &std::path::Path) -> FileIdentityAssetRepository {
    FileIdentityAssetRepository::new(dir.join("assets"))
}

fn 服务<'a>(仓储: &'a FileIdentityAssetRepository) -> AssetService<'a> {
    AssetService::new(仓储, "v-people-growdu")
}

#[test]
fn 第一版保存完是版本一() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    let 资产 = 服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "male-qn-qingse".to_string(),
            pitch: Some(0.0),
            speed: Some(1.0),
            emotion: Some("平静".to_string()),
        })
        .expect("保存");

    assert_eq!(资产.asset_id, "voice-v-people-growdu");
    assert_eq!(资产.version, 1);
    assert_eq!(资产.kind, IdentityAssetKind::Voice);
}

#[test]
fn 再存一次版本加一且旧版还在() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "male-qn-qingse".to_string(),
            ..Default::default()
        })
        .expect("保存第一版");
    let 第二版 = 服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "female-shaonv".to_string(),
            ..Default::default()
        })
        .expect("保存第二版");

    assert_eq!(第二版.version, 2);

    // **两版并存**：旧版还留着，产物记着自己用的是哪一版。
    let 列表 = 仓储.list_assets(None).expect("列出");
    assert_eq!(列表.len(), 2);
    let 版本号: Vec<u32> = 列表.iter().map(|资产| 资产.version).collect();
    assert!(版本号.contains(&1));
    assert!(版本号.contains(&2));
}

#[test]
fn 参数变了校验和就变了() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    let 第一版 = 服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "male-qn-qingse".to_string(),
            ..Default::default()
        })
        .expect("保存第一版");
    let 第二版 = 服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "female-shaonv".to_string(),
            ..Default::default()
        })
        .expect("保存第二版");

    assert_ne!(第一版.checksum, 第二版.checksum);
}

#[test]
fn 同样的参数校验和不变() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    let 第一版 = 服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "male-qn-qingse".to_string(),
            pitch: Some(1.0),
            ..Default::default()
        })
        .expect("保存第一版");
    let 第二版 = 服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "male-qn-qingse".to_string(),
            pitch: Some(1.0),
            ..Default::default()
        })
        .expect("保存第二版");

    // 校验和是**参数的摘要**：参数一样，摘要就一样。
    assert_eq!(第一版.checksum, 第二版.checksum);
    assert_eq!(第二版.version, 2);
}

#[test]
fn 音调超范围存不进去() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    let 结果 = 服务(&仓储).保存声音资产(&保存声音资产入参 {
        voice_id: "male-qn-qingse".to_string(),
        pitch: Some(99.0),
        ..Default::default()
    });

    assert!(结果.is_err(), "超范围的音调不该存进去");
    // **存不进去 = 清单里没有**：不是存了再改。
    assert!(仓储.list_assets(None).expect("列出").is_empty());
}

#[test]
fn 语速超范围存不进去() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    let 结果 = 服务(&仓储).保存声音资产(&保存声音资产入参 {
        voice_id: "male-qn-qingse".to_string(),
        speed: Some(9.0),
        ..Default::default()
    });

    assert!(结果.is_err(), "超范围的语速不该存进去");
    assert!(仓储.list_assets(None).expect("列出").is_empty());
}

#[test]
fn 第一版的授权是本机自建的() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    let 资产 = 服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "male-qn-qingse".to_string(),
            ..Default::default()
        })
        .expect("保存");

    // **不编造别人的授权**：所有者是当前数字人，证明写「本机创建」。
    assert_eq!(资产.license.owner, "v-people-growdu");
    assert_eq!(资产.license.proof_ref, "本机创建");
    assert!(资产.license.allowed_modalities.contains(
        &vp_domain::artifact::Modality::Audio
    ));
}

#[test]
fn 存第二版时授权沿用上一版的() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    let 第一版 = 服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "male-qn-qingse".to_string(),
            ..Default::default()
        })
        .expect("保存第一版");
    let 第二版 = 服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "female-shaonv".to_string(),
            ..Default::default()
        })
        .expect("保存第二版");

    // 改音色参数不等于换了一份授权。
    assert_eq!(第二版.license, 第一版.license);
}

#[test]
fn 基频与实测语速跟着上一版走() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    // 先手工造一版带基频与实测语速的：这两个是**测出来的**，
    // 不是人填的。
    let 造 = vp_domain::expression_asset::IdentityAsset::new(
        "voice-v-people-growdu",
        IdentityAssetKind::Voice,
        AssetParams::Voice(vp_domain::expression_asset::VoiceParams {
            voice_id: "male-qn-qingse".to_string(),
            base_frequency: 180.0,
            speech_rate: 5.0,
            timbre: "沉稳".to_string(),
            ..Default::default()
        }),
        vp_domain::expression_asset::AssetLicense {
            owner: "v-people-growdu".to_string(),
            proof_ref: "本机创建".to_string(),
            valid_from: None,
            valid_until: None,
            allowed_modalities: vec![vp_domain::artifact::Modality::Audio],
            forbidden_scopes: Vec::new(),
        },
    )
    .expect("构造");
    仓储.save_asset(&造).expect("保存");

    let 第二版 = 服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "female-shaonv".to_string(),
            pitch: Some(2.0),
            ..Default::default()
        })
        .expect("保存第二版");

    let 参数 = 第二版.声音参数().expect("声音参数");
    assert_eq!(参数.base_frequency, 180.0);
    assert_eq!(参数.speech_rate, 5.0);
    assert_eq!(参数.timbre, "沉稳");
    // 新填的参数进来了。
    assert_eq!(参数.voice_id, "female-shaonv");
    assert_eq!(参数.pitch, Some(2.0));
}

#[test]
fn 最新版本号问得出来() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    assert_eq!(
        服务(&仓储).最新版本("voice-v-people-growdu").expect("问版本"),
        None
    );

    服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "male-qn-qingse".to_string(),
            ..Default::default()
        })
        .expect("保存第一版");
    服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "female-shaonv".to_string(),
            ..Default::default()
        })
        .expect("保存第二版");

    assert_eq!(
        服务(&仓储).最新版本("voice-v-people-growdu").expect("问版本"),
        Some(2)
    );
}
#[test]
fn 生效资产取的是每个资产标识的最新一版() {
    // **清单里存着全部版本**：全导进契约的话哪一版生效
    // 取决于清单顺序——那是随机的。
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "male-qn-qingse".to_string(),
            ..Default::default()
        })
        .expect("保存第一版");
    服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "female-shaonv".to_string(),
            ..Default::default()
        })
        .expect("保存第二版");

    let 生效 = 服务(&仓储).生效资产().expect("问生效资产");
    assert_eq!(生效.len(), 1, "同一个资产标识只留一版：{生效:?}");
    assert_eq!(生效[0].version, 2, "留的是最高的那一版");
    assert_eq!(
        生效[0].声音参数().map(|参数| 参数.voice_id.clone()),
        Some("female-shaonv".to_string()),
        "留的那一版就是最新的参数"
    );
}

#[test]
fn 生效资产不认别的主声音() {
    // 契约里只有一份 `voice`：别的声音资产不进契约。
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    服务(&仓储)
        .保存声音资产(&保存声音资产入参 {
            voice_id: "male-qn-qingse".to_string(),
            ..Default::default()
        })
        .expect("保存");

    // 另存一份别人的声音资产（标识不是 `voice-{person_id}`）。
    let 别人 = AssetService::new(&仓储, "别人");
    别人
        .保存声音资产(&保存声音资产入参 {
            voice_id: "female-shaonv".to_string(),
            ..Default::default()
        })
        .expect("保存别人的声音");

    let 生效 = 服务(&仓储).生效资产().expect("问生效资产");
    assert_eq!(生效.len(), 1, "别人的声音不进我的契约：{生效:?}");
    assert_eq!(
        生效[0].声音参数().map(|参数| 参数.voice_id.clone()),
        Some("male-qn-qingse".to_string())
    );
}

#[test]
fn 没有资产时生效资产是空的() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let 仓储 = 仓储(dir.path());

    assert!(服务(&仓储).生效资产().expect("问生效资产").is_empty());
}
