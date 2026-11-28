//! 身份资产与授权的行为测试。
//!
//! 声音与视觉身份资产是「这个数字人怎么说话、怎么好看」的可版本化载体，
//! 同时带着授权信息（`docs/design-alignment-v1.0.md` 缺口 G-04：
//! 所有者、授权证明、使用期限、可用模态、禁止范围）。
//!
//! 授权不是摆设：超期、超范围、未授权的模态都不许出活。

use chrono::{Duration, TimeZone, Utc};
use vp_domain::artifact::Modality;
use vp_domain::expression_asset::{
    AssetError, IdentityAssetKind, AssetLicense, AssetParams, IdentityAsset, LicenseError, VisualParams,
    VoiceParams,
};

fn 时刻(偏移秒: i64) -> chrono::DateTime<Utc> {
    Utc.timestamp_opt(1_700_000_000, 0).unwrap() + Duration::seconds(偏移秒)
}

fn 授权() -> AssetLicense {
    AssetLicense {
        owner: "growdu".to_string(),
        proof_ref: "合同/声音授权-2026.pdf".to_string(),
        valid_from: Some(时刻(-100)),
        valid_until: Some(时刻(100)),
        allowed_modalities: vec![Modality::Text, Modality::Audio, Modality::Video],
        forbidden_scopes: vec!["external".to_string()],
    }
}

fn 声音资产() -> IdentityAsset {
    IdentityAsset::new(
        "voice-001",
        IdentityAssetKind::Voice,
        AssetParams::Voice(VoiceParams {
            base_frequency: 180.0,
            speech_rate: 5.0,
            timbre: "沉稳".to_string(),
        }),
        授权(),
    )
    .expect("构造声音资产")
}

fn 视觉资产() -> IdentityAsset {
    IdentityAsset::new(
        "visual-001",
        IdentityAssetKind::Visual,
        AssetParams::Visual(VisualParams {
            primary_color: "#2F6F4F".to_string(),
            palette: vec!["#2F6F4F".to_string(), "#F2F4F3".to_string()],
            composition: "居中构图".to_string(),
        }),
        授权(),
    )
    .expect("构造视觉资产")
}

#[test]
fn 构造得出来的资产能通过校验() {
    assert!(声音资产().校验().is_ok());
    assert!(视觉资产().校验().is_ok());
}

#[test]
fn 资产标识为空时不合法() {
    let 结果 = IdentityAsset::new(
        "  ",
        IdentityAssetKind::Voice,
        AssetParams::Voice(VoiceParams {
            base_frequency: 180.0,
            speech_rate: 5.0,
            timbre: "沉稳".to_string(),
        }),
        授权(),
    );

    assert!(matches!(结果, Err(AssetError::MissingId)));
}

#[test]
fn 资产类型与参数对不上时不合法() {
    let 结果 = IdentityAsset::new(
        "voice-002",
        IdentityAssetKind::Voice,
        AssetParams::Visual(VisualParams {
            primary_color: "#000000".to_string(),
            palette: vec![],
            composition: "居中".to_string(),
        }),
        授权(),
    );

    assert!(matches!(结果, Err(AssetError::KindMismatch { .. })));
}

#[test]
fn 授权没有所有者时不合法() {
    let mut 授权 = 授权();
    授权.owner = "   ".to_string();

    let 结果 = IdentityAsset::new(
        "voice-003",
        IdentityAssetKind::Voice,
        AssetParams::Voice(VoiceParams {
            base_frequency: 180.0,
            speech_rate: 5.0,
            timbre: "沉稳".to_string(),
        }),
        授权,
    );

    assert!(matches!(结果, Err(AssetError::MissingOwner)));
}

#[test]
fn 授权过期后不许出活() {
    let 资产 = 声音资产();

    let 结果 = 资产.允许(Modality::Audio, 时刻(200), &[]);

    assert!(matches!(结果, Err(LicenseError::Expired { .. })));
}

#[test]
fn 授权还没生效时不许出活() {
    let 资产 = 声音资产();

    let 结果 = 资产.允许(Modality::Audio, 时刻(-200), &[]);

    assert!(matches!(结果, Err(LicenseError::NotYetValid { .. })));
}

#[test]
fn 模态不在授权范围里不许出活() {
    let 资产 = 声音资产();

    let 结果 = 资产.允许(Modality::Image, 时刻(0), &[]);

    assert!(matches!(结果, Err(LicenseError::ModalityNotAllowed { .. })));
}

#[test]
fn 命中禁止范围时不许出活() {
    let 资产 = 声音资产();

    let 结果 = 资产.允许(Modality::Audio, 时刻(0), &["external.social".to_string()]);

    assert!(matches!(结果, Err(LicenseError::ForbiddenScope { .. })));
}

#[test]
fn 不在禁止范围里就放行() {
    let 资产 = 声音资产();

    assert!(资产.允许(Modality::Audio, 时刻(0), &["internal.blog".to_string()]).is_ok());
}

#[test]
fn 授权检查的顺序是先过期还是先模态不影响结论只影响理由() {
    let 资产 = 声音资产();

    // 既过期又用了没授权的模态：过期先说。
    let 结果 = 资产.允许(Modality::Image, 时刻(200), &[]);

    assert!(matches!(结果, Err(LicenseError::Expired { .. })));
}

#[test]
fn 同一份参数算出的校验和一样() {
    let 资产 = 声音资产();
    let 另一个 = 声音资产();

    assert_eq!(资产.checksum, 另一个.checksum);
    assert!(!资产.checksum.is_empty());
}

#[test]
fn 资产能存成json再读回来() {
    let 原文 = 声音资产();
    let 文本 = serde_json::to_string(&原文).expect("序列化");
    let 读回: IdentityAsset = serde_json::from_str(&文本).expect("反序列化");

    assert_eq!(读回, 原文);
}

#[test]
fn 视觉资产的参数读得出来() {
    let 资产 = 视觉资产();

    let 参数 = 资产.视觉参数().expect("是视觉资产");

    assert_eq!(参数.primary_color, "#2F6F4F");
    assert_eq!(参数.palette.len(), 2);
}
