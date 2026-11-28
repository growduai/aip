//! 视频模态适配器的行为测试。
//!
//! 视频这一模态产两个文件：分镜清单（正片）与封面帧（门面）。
//! 两道关跟别的模态一样：要有共享的内容中间层，
//! 视觉身份资产的授权也得过得了关——封面帧同样要过。
//!
//! 分镜还得跟内容对得上：段落几个就几个镜头，
//! 旁白就是这一段的关键点，时长按念完它要多久算。

use chrono::{Duration, TimeZone, Utc};
use vp_domain::artifact::Modality;
use vp_domain::content_ir::{ContentIr, IrSection};
use vp_domain::expression_asset::{
    AssetLicense, AssetParams, IdentityAsset, IdentityAssetKind, VisualParams,
};
use vp_expression_runtime::adapters::VideoAdapter;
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

fn 视觉资产(主色: &str) -> IdentityAsset {
    IdentityAsset::new(
        "visual-001",
        IdentityAssetKind::Visual,
        AssetParams::Visual(VisualParams {
            primary_color: 主色.to_string(),
            palette: vec!["#E2574C".to_string(), "#2E86AB".to_string()],
            composition: "上下结构".to_string(),
        }),
        授权(),
    )
    .expect("构造视觉资产")
}

fn 内容中间层() -> ContentIr {
    ContentIr::new(
        "ir-001",
        "逻辑解码怎么工作",
        "先说结论。",
        vec![
            IrSection::new(
                "反汇编",
                "从机器码读回指令，这一段正文不该被念出来。",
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
    VideoAdapter.render(稿件, Some(&内容中间层()), &上下文(资产, 范围))
}

#[test]
fn 视频模态产出分镜清单() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C")),
    };

    let 字节 = 渲染("逻辑解码把字节流还原成源程序", &资产, &[]).expect("渲染应当成功");

    let 清单: serde_json::Value =
        serde_json::from_slice(&字节).expect("分镜清单得是能解析的 JSON");
    assert_eq!(清单["title"], "逻辑解码怎么工作");
    assert_eq!(清单["content_ir_id"], "ir-001");
    assert_eq!(清单["script"], "逻辑解码把字节流还原成源程序");
    assert!(清单["shots"].is_array(), "得有镜头列表");
}

#[test]
fn 分镜里的镜头数等于内容中间层的段落数() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C")),
    };

    let 字节 = 渲染("稿件", &资产, &[]).expect("渲染应当成功");
    let 清单: serde_json::Value = serde_json::from_slice(&字节).expect("分镜清单得能解析");

    let 镜头 = 清单["shots"].as_array().expect("得有镜头列表");
    assert_eq!(镜头.len(), 2, "两个段落两个镜头");
    assert_eq!(镜头[0]["index"], 1);
    assert_eq!(镜头[0]["heading"], "反汇编");
    assert_eq!(镜头[1]["index"], 2);
    assert_eq!(镜头[1]["heading"], "语法树");
}

#[test]
fn 镜头旁白取自这一段的关键点() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C")),
    };

    let 字节 = 渲染("稿件", &资产, &[]).expect("渲染应当成功");
    let 清单: serde_json::Value = serde_json::from_slice(&字节).expect("分镜清单得能解析");

    let 镜头 = 清单["shots"].as_array().expect("得有镜头列表");
    assert_eq!(镜头[0]["narration"], "操作码决定做什么；寄存器决定算在哪儿");
    assert_eq!(镜头[1]["narration"], "控制流要单独还原");
}

#[test]
fn 镜头时长按旁白字数算() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C")),
    };

    let 字节 = 渲染("稿件", &资产, &[]).expect("渲染应当成功");
    let 清单: serde_json::Value = serde_json::from_slice(&字节).expect("分镜清单得能解析");

    // 第一镜旁白十八个字，每秒四个字，四点五秒；
    // 第二镜旁白八个字，两秒。
    let 镜头 = 清单["shots"].as_array().expect("得有镜头列表");
    assert_eq!(镜头[0]["duration_seconds"], 4.5);
    assert_eq!(镜头[1]["duration_seconds"], 2.0);
}

#[test]
fn 没有内容中间层时不出活() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C")),
    };

    let 结果 = VideoAdapter.render("稿件", None, &上下文(&资产, &[]));

    assert!(结果.is_err(), "没有共享语义就不该出活");
}

#[test]
fn 没有视觉资产时不出活() {
    let 资产 = AssetBundle::default();

    let 结果 = 渲染("稿件", &资产, &[]);

    assert!(结果.is_err(), "不知道用的是谁的视觉风格，不能出活");
}

#[test]
fn 授权过期时不出活() {
    let mut 视觉 = 视觉资产("#1B3A5C");
    视觉.license.valid_until = Some(时刻(-1));
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉),
    };

    let 结果 = 渲染("稿件", &资产, &[]);

    assert!(结果.is_err(), "授权过期了还出活，就是侵权");
}

#[test]
fn 命中禁止范围时不出活() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C")),
    };

    let 结果 = 渲染("稿件", &资产, &["external.social".to_string()]);

    assert!(结果.is_err(), "禁止范围内不许出活");
}

#[test]
fn 授权之内就放行() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C")),
    };

    assert!(渲染("稿件", &资产, &["internal.blog".to_string()]).is_ok());
}

#[test]
fn 附带一张封面帧png() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C")),
    };

    let 附加 = VideoAdapter
        .附加文件("稿件", Some(&内容中间层()), &上下文(&资产, &[]))
        .expect("视频要带一张封面帧");

    assert_eq!(附加.len(), 1, "带一张封面帧就够");
    assert_eq!(附加[0].文件名, "cover.png", "文件名要跟产物标识对得上");
    assert_eq!(&附加[0].内容[0..8], b"\x89PNG\r\n\x1a\n", "封面帧得是真 PNG");
    assert!(附加[0].内容.len() > 64, "光有头没有画面不算数");
}

#[test]
fn 封面帧也要过授权检查() {
    let mut 视觉 = 视觉资产("#1B3A5C");
    视觉.license.valid_until = Some(时刻(-1));
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉),
    };

    let 结果 = VideoAdapter.附加文件("稿件", Some(&内容中间层()), &上下文(&资产, &[]));

    assert!(结果.is_err(), "封面帧也是用别人的视觉风格画出来的，同样得过授权这关");
}

#[test]
fn 同样的输入两次得到同样的字节() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C")),
    };

    let 甲 = 渲染("逻辑解码", &资产, &[]).expect("渲染应当成功");
    let 乙 = 渲染("逻辑解码", &资产, &[]).expect("渲染应当成功");

    assert_eq!(甲, 乙, "同样的内容与同样的资产，分镜必须一样");
}

#[test]
fn 分镜脚本投影出镜头行() {
    let 投影 = VideoAdapter.project(Some(&内容中间层()));

    assert!(
        投影.contains("1. 反汇编 —— 操作码决定做什么；寄存器决定算在哪儿"),
        "一行一个镜头：{投影}"
    );
    assert!(投影.contains("2. 语法树 —— 控制流要单独还原"));
    assert!(!投影.contains("这一段正文不该被念出来"), "正文不进旁白");
}

/// 知识一条都没命中时的内容中间层：只有标题与导语。
fn 空内容中间层() -> ContentIr {
    ContentIr::new(
        "ir-002",
        "只有标题",
        "只有导语",
        vec![],
        String::new(),
    )
    .expect("构造空内容中间层")
}

#[test]
fn 内容中间层没有段落时投影也不能是空的() {
    let 投影 = VideoAdapter.project(Some(&空内容中间层()));

    assert!(
        !投影.trim().is_empty(),
        "知识没命中时也得有话可说，不然供应方连请求都发不出去"
    );
    assert!(投影.contains("只有导语"), "导语就是这时候的全部素材：{投影}");
}

#[test]
fn 没有段落时也要出一个镜头() {
    let 资产 = AssetBundle {
        voice: None,
        visual: Some(视觉资产("#1B3A5C")),
    };

    let 字节 = VideoAdapter
        .render("稿件", Some(&空内容中间层()), &上下文(&资产, &[]))
        .expect("渲染应当成功");
    let 清单: serde_json::Value = serde_json::from_slice(&字节).expect("分镜清单得能解析");

    let 镜头 = 清单["shots"].as_array().expect("得有镜头列表");
    assert_eq!(镜头.len(), 1, "没段落也要有镜头");
    assert_eq!(镜头[0]["heading"], "只有标题");
    assert_eq!(镜头[0]["narration"], "只有导语");
}
