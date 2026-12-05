//! 语音模态适配器的行为测试。
//!
//! 语音这一模态有两道关：一是要有共享的内容中间层，
//! 二是声音身份资产的授权得过得了关。授权这关是硬的：
//! 声音资产是别人的东西，过期了、超范围了，就不能照样播出去。

use chrono::{Duration, TimeZone, Utc};
use vp_domain::artifact::Modality;
use vp_domain::content_ir::{ContentIr, IrSection};
use vp_domain::expression_asset::{
    AssetLicense, AssetParams, IdentityAsset, IdentityAssetKind, VoiceParams,
};
use vp_expression_runtime::adapters::VoiceAdapter;
use vp_expression_runtime::runtime::{AssetBundle, ModalityAdapter, RenderContext};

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

fn 声音资产(基频: f64, 语速: f64) -> IdentityAsset {
    IdentityAsset::new(
        "voice-001",
        IdentityAssetKind::Voice,
        AssetParams::Voice(VoiceParams {
            base_frequency: 基频,
            speech_rate: 语速,
            timbre: "沉稳".to_string(),
            ..Default::default()
        }),
        授权(),
    )
    .expect("构造声音资产")
}

fn 内容中间层() -> ContentIr {
    ContentIr::new(
        "ir-001",
        "逻辑解码怎么工作",
        "先说结论。",
        vec![IrSection::new(
            "反汇编",
            "从机器码读回指令，这一段正文不该被念出来。",
            vec!["操作码决定做什么".to_string(), "寄存器决定算在哪儿".to_string()],
        )],
        "下一篇讲执行器。",
    )
    .expect("构造内容中间层")
}

fn 上下文<'a>(资产: &'a AssetBundle, 范围: &'a [String]) -> RenderContext<'a> {
    RenderContext {
        assets: 资产,
        artifact_id: "art-001",
        scopes: 范围,
        now: 时刻(0),
    }
}

fn 渲染(稿件: &str, 资产: &AssetBundle, 范围: &[String]) -> Result<Vec<u8>, vp_expression_runtime::ExpressionError> {
    VoiceAdapter.render(稿件, Some(&内容中间层()), &上下文(资产, 范围))
}

#[test]
fn 语音模态产出真正的wav文件() {
    let 声音 = 声音资产(180.0, 5.0);
    let 资产 = AssetBundle {
        voice: Some(声音),
        visual: None,
    };

    let 字节 = 渲染("逻辑解码把字节流还原成源程序", &资产, &[]).expect("渲染应当成功");

    assert_eq!(&字节[0..4], b"RIFF", "得是标准 WAV");
    assert_eq!(&字节[8..12], b"WAVE");
    assert!(字节.len() > 44, "光有头没有声音不算数");
}

#[test]
fn 没有内容中间层时不出活() {
    let 声音 = 声音资产(180.0, 5.0);
    let 资产 = AssetBundle {
        voice: Some(声音),
        visual: None,
    };

    let 结果 = VoiceAdapter.render("稿件", None, &上下文(&资产, &[]));

    assert!(结果.is_err(), "没有共享语义就不该出活");
}

#[test]
fn 没有声音资产时不出活() {
    let 资产 = AssetBundle::default();

    let 结果 = 渲染("稿件", &资产, &[]);

    assert!(结果.is_err(), "不知道用的是谁的声音，不能出声");
}

#[test]
fn 授权过期时不出活() {
    let mut 声音 = 声音资产(180.0, 5.0);
    声音.license.valid_until = Some(时刻(-1));
    let 资产 = AssetBundle {
        voice: Some(声音),
        visual: None,
    };

    let 结果 = 渲染("稿件", &资产, &[]);

    assert!(结果.is_err(), "授权过期了还播，就是侵权");
}

#[test]
fn 命中禁止范围时不出活() {
    let 声音 = 声音资产(180.0, 5.0);
    let 资产 = AssetBundle {
        voice: Some(声音),
        visual: None,
    };

    let 结果 = 渲染("稿件", &资产, &["external.social".to_string()]);

    assert!(结果.is_err(), "禁止范围内不许出活");
}

#[test]
fn 授权之内就放行() {
    let 声音 = 声音资产(180.0, 5.0);
    let 资产 = AssetBundle {
        voice: Some(声音),
        visual: None,
    };

    assert!(渲染("稿件", &资产, &["internal.blog".to_string()]).is_ok());
}

#[test]
fn 音色不同则声音不同() {
    let 甲 = AssetBundle {
        voice: Some(声音资产(140.0, 5.0)),
        visual: None,
    };
    let 乙 = AssetBundle {
        voice: Some(声音资产(220.0, 5.0)),
        visual: None,
    };

    let 甲字节 = 渲染("逻辑解码", &甲, &[]).expect("渲染应当成功");
    let 乙字节 = 渲染("逻辑解码", &乙, &[]).expect("渲染应当成功");

    assert_ne!(甲字节, 乙字节, "音色换了，声音就得换");
}

#[test]
fn 口播稿只念要点不念整段正文() {
    let 投影 = VoiceAdapter.project(Some(&内容中间层()));

    assert!(投影.contains("操作码决定做什么"), "关键点要念");
    assert!(!投影.contains("这一段正文不该被念出来"), "正文是给眼睛看的");
}

#[test]
fn 稿件越长声音越长() {
    let 声音 = 声音资产(180.0, 5.0);
    let 资产 = AssetBundle {
        voice: Some(声音),
        visual: None,
    };

    let 短 = 渲染("逻辑解码", &资产, &[]).expect("渲染应当成功");
    let 长 = 渲染("逻辑解码把字节流还原成源程序", &资产, &[]).expect("渲染应当成功");

    assert!(长.len() > 短.len(), "念得越多，文件越大");
}
