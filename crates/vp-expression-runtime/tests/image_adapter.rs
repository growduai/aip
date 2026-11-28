//! 图像模态适配器的行为测试。
//!
//! 图像这一模态有两道关：一是要有共享的内容中间层，
//! 二是视觉身份资产的授权得过得了关。授权这关是硬的：
//! 视觉资产是别人的东西，过期了、超范围了，就不能照样画出去。
//!
//! 画面还得跟内容对得上：同样的输入永远得到同样的字节，
//! 不同的要点得到不同的画面——不然这张图跟讲的那件事没关系。

use chrono::{Duration, TimeZone, Utc};
use vp_domain::artifact::Modality;
use vp_domain::content_ir::{ContentIr, IrSection};
use vp_domain::expression_asset::{
    AssetLicense, AssetParams, IdentityAsset, IdentityAssetKind, VisualParams,
};
use vp_expression_runtime::adapters::ImageAdapter;
use vp_expression_runtime::runtime::{AssetBundle, ModalityAdapter, RenderContext};

fn 时刻(偏移秒: i64) -> chrono::DateTime<Utc> {
    Utc.timestamp_opt(1_700_000_000, 0).unwrap() + Duration::seconds(偏移秒)
}

fn 授权() -> AssetLicense {
    AssetLicense {
        owner: "growdu".to_string(),
        proof_ref: "合同/视觉授权-2026.pdf".to_string(),
        valid_from: Some(时刻(-100)),
        valid_until: Some(时刻(100)),
        allowed_modalities: vec![Modality::Text, Modality::Image, Modality::Video],
        forbidden_scopes: vec!["external".to_string()],
    }
}

fn 视觉资产(主色: &str, 配色: Vec<&str>) -> IdentityAsset {
    IdentityAsset::new(
        "visual-001",
        IdentityAssetKind::Visual,
        AssetParams::Visual(VisualParams {
            primary_color: 主色.to_string(),
            palette: 配色.into_iter().map(|色| 色.to_string()).collect(),
            composition: "上下结构".to_string(),
        }),
        授权(),
    )
    .expect("构造视觉资产")
}

/// 默认那套视觉资产：主色深蓝，配色三色。
fn 默认视觉资产() -> IdentityAsset {
    视觉资产(
        "#1B3A5C",
        vec!["#E2574C", "#2E86AB", "#F2C14E"],
    )
}

fn 内容中间层() -> ContentIr {
    ContentIr::new(
        "ir-001",
        "逻辑解码怎么工作",
        "先说结论。",
        vec![
            IrSection::new(
                "反汇编",
                "从机器码读回指令，这一段正文不该进画面。",
                vec!["操作码决定做什么".to_string(), "寄存器决定算在哪儿".to_string()],
            ),
            IrSection::new(
                "语法树",
                "把指令还原成结构。",
                vec!["控制流要单独还原".to_string()],
            ),
        ],
        "下一篇讲执行器。",
    )
    .expect("构造内容中间层")
}

/// 另一份内容：段落数与要点数都一样，要点文字不一样。
///
/// 用来验「画面由内容决定」：换一份内容，画面就得跟着换。
fn 另一份内容() -> ContentIr {
    ContentIr::new(
        "ir-002",
        "执行器怎么工作",
        "先说结论。",
        vec![
            IrSection::new(
                "取指",
                "按指令指针取下一条指令。",
                vec!["指令指针指向下一条".to_string(), "取指决定从哪儿读".to_string()],
            ),
            IrSection::new(
                "译码",
                "把指令拆成操作。",
                vec!["译码结果决定做什么".to_string()],
            ),
        ],
        "下一篇讲优化。",
    )
    .expect("构造另一份内容")
}

fn 上下文<'a>(资产: &'a AssetBundle, 范围: &'a [String]) -> RenderContext<'a> {
    RenderContext {
        assets: 资产,
        artifact_id: "art-001",
        scopes: 范围,
        now: 时刻(0),
    }
}

fn 渲染(
    稿件: &str,
    资产: &AssetBundle,
    范围: &[String],
) -> Result<Vec<u8>, vp_expression_runtime::ExpressionError> {
    ImageAdapter.render(稿件, Some(&内容中间层()), &上下文(资产, 范围))
}

#[test]
fn 图像模态产出真正的png文件() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(默认视觉资产()),
    };

    let 字节 = 渲染("逻辑解码把字节流还原成源程序", &资产, &[]).expect("渲染应当成功");

    assert_eq!(&字节[0..4], b"\x89PNG", "得是标准 PNG");
    assert_eq!(&字节[12..16], b"IHDR", "紧跟着文件头的是图的头信息");
    assert!(字节.len() > 64, "光有头没有画面不算数");
}

#[test]
fn 画面尺寸固定为六百四十乘三百六十() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(默认视觉资产()),
    };

    let 字节 = 渲染("逻辑解码", &资产, &[]).expect("渲染应当成功");

    let 宽 = u32::from_be_bytes([字节[16], 字节[17], 字节[18], 字节[19]]);
    let 高 = u32::from_be_bytes([字节[20], 字节[21], 字节[22], 字节[23]]);
    assert_eq!((宽, 高), (640, 360), "画面尺寸要固定");
}

#[test]
fn 没有内容中间层时不出活() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(默认视觉资产()),
    };

    let 结果 = ImageAdapter.render("稿件", None, &上下文(&资产, &[]));

    assert!(结果.is_err(), "没有共享语义就不该出活");
}

#[test]
fn 没有视觉资产时不出活() {
    let 资产 = AssetBundle::default();

    let 结果 = 渲染("稿件", &资产, &[]);

    assert!(结果.is_err(), "不知道用的是谁的视觉风格，不能画");
}

#[test]
fn 视觉资产授权过期时不出活() {
    let mut 视觉 = 默认视觉资产();
    视觉.license.valid_until = Some(时刻(-1));
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉),
    };

    let 结果 = 渲染("稿件", &资产, &[]);

    assert!(结果.is_err(), "授权过期了还画，就是侵权");
}

#[test]
fn 命中禁止范围时不出活() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(默认视觉资产()),
    };

    let 结果 = 渲染("稿件", &资产, &["external.social".to_string()]);

    assert!(结果.is_err(), "禁止范围内不许出活");
}

#[test]
fn 授权之内就放行() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(默认视觉资产()),
    };

    assert!(渲染("稿件", &资产, &["internal.blog".to_string()]).is_ok());
}

#[test]
fn 同样的输入两次得到同样的字节() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(默认视觉资产()),
    };

    let 甲 = 渲染("逻辑解码", &资产, &[]).expect("渲染应当成功");
    let 乙 = 渲染("逻辑解码", &资产, &[]).expect("渲染应当成功");

    assert_eq!(甲, 乙, "同样的内容与同样的资产，画面必须一样");
}

#[test]
fn 主色不同则图片不同() {
    let 甲 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C", vec!["#E2574C"])),
    };
    let 乙 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#7A1B3A", vec!["#E2574C"])),
    };

    let 甲字节 = 渲染("逻辑解码", &甲, &[]).expect("渲染应当成功");
    let 乙字节 = 渲染("逻辑解码", &乙, &[]).expect("渲染应当成功");

    assert_ne!(甲字节, 乙字节, "视觉风格换了，画面就得换");
}

#[test]
fn 要点不同则画面不同() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(默认视觉资产()),
    };

    let 甲 = 渲染("逻辑解码", &资产, &[]).expect("渲染应当成功");
    let 乙 = ImageAdapter
        .render(
            "执行器怎么工作",
            Some(&另一份内容()),
            &上下文(&资产, &[]),
        )
        .expect("渲染应当成功");

    assert_ne!(甲, 乙, "讲的是另一件事，画面就得是另一张");
}

#[test]
fn 要点数量不同则画面不同() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(默认视觉资产()),
    };
    let 少一个要点 = ContentIr::new(
        "ir-003",
        "逻辑解码怎么工作",
        "先说结论。",
        vec![
            IrSection::new(
                "反汇编",
                "从机器码读回指令。",
                vec!["操作码决定做什么".to_string(), "寄存器决定算在哪儿".to_string()],
            ),
            IrSection::new("语法树", "把指令还原成结构。", vec![]),
        ],
        "下一篇讲执行器。",
    )
    .expect("构造内容中间层");

    let 甲 = 渲染("逻辑解码", &资产, &[]).expect("渲染应当成功");
    let 乙 = ImageAdapter
        .render("逻辑解码", Some(&少一个要点), &上下文(&资产, &[]))
        .expect("渲染应当成功");

    assert_ne!(甲, 乙, "要点少了，画面就得跟着少一块");
}

#[test]
fn 配色表为空也能出活() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C", vec![])),
    };

    let 字节 = 渲染("逻辑解码", &资产, &[]).expect("渲染应当成功");

    assert_eq!(&字节[0..4], b"\x89PNG", "没有配色也要画得出画面");
}

#[test]
fn 视觉简报带上标题与要点() {
    let 投影 = ImageAdapter.project(Some(&内容中间层()));

    assert!(投影.contains("逻辑解码怎么工作"), "标题要进简报");
    assert!(投影.contains("操作码决定做什么"), "要点要进简报");
    assert!(!投影.contains("这一段正文不该进画面"), "正文不进画面");
}
