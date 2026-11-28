//! 视频模态适配器。
//!
//! 视频这一模态产两个文件：分镜清单（正片）与封面帧（门面）。
//! 分镜来自共享的内容中间层——一段一个镜头，旁白就是这一段的关键点。
//!
//! 视觉资产是别人的东西：授权过不了就不出活，封面帧也一样。

use vp_domain::artifact::Modality;
use vp_domain::content_ir::{ContentIr, IrSection};

use crate::runtime::{附加产物, ExpressionError, ModalityAdapter, RenderContext};

/// 旁白速度：每秒念几个字。
///
/// 与语音资产的口播速度对齐：画面上标的时长要跟听得出来的时长对得上。
const 每秒字数: f64 = 4.0;

/// 视频模态适配器。
#[derive(Debug, Clone, Copy)]
pub struct VideoAdapter;

impl ModalityAdapter for VideoAdapter {
    fn modality(&self) -> Modality {
        Modality::Video
    }

    fn extension(&self) -> &'static str {
        "json"
    }

    fn mime_type(&self) -> &'static str {
        "application/json"
    }

    fn project(&self, ir: Option<&ContentIr>) -> String {
        match ir {
            Some(ir) => 分镜脚本(ir),
            None => String::new(),
        }
    }

    fn render(
        &self,
        draft: &str,
        ir: Option<&ContentIr>,
        context: &RenderContext<'_>,
    ) -> Result<Vec<u8>, ExpressionError> {
        let ir = ir.ok_or_else(|| {
            ExpressionError::MissingIr(
                "视频模态要有共享的内容中间层：不然镜头跟别的模态说的不是一件事".into(),
            )
        })?;

        let 视觉 = context.assets.visual.as_ref().ok_or_else(|| {
            ExpressionError::License("视频模态没有视觉身份资产，用的是谁的视觉风格？".into())
        })?;

        // 授权先查：过期、超范围、没授权这个模态，都不许出活。
        视觉
            .允许(Modality::Video, context.now, context.scopes)
            .map_err(|e| ExpressionError::License(e.to_string()))?;

        let 清单 = serde_json::json!({
            "title": ir.title,
            "content_ir_id": ir.ir_id,
            "script": draft,
            "shots": 镜头们(ir),
        });

        serde_json::to_string_pretty(&清单)
            .map(|文本| 文本.into_bytes())
            .map_err(|e| ExpressionError::Identity(format!("分镜清单序列化失败：{e}")))
    }

    fn 附加文件(
        &self,
        _draft: &str,
        ir: Option<&ContentIr>,
        context: &RenderContext<'_>,
    ) -> Result<Vec<附加产物>, ExpressionError> {
        let ir = ir.ok_or_else(|| {
            ExpressionError::MissingIr("封面帧也要有共享的内容中间层：封面写的是标题".into())
        })?;

        let 视觉 = context.assets.visual.as_ref().ok_or_else(|| {
            ExpressionError::License("视频模态没有视觉身份资产，用的是谁的视觉风格？".into())
        })?;

        // 封面帧也是用这套视觉风格画出来的，同样得过授权这关。
        视觉
            .允许(Modality::Video, context.now, context.scopes)
            .map_err(|e| ExpressionError::License(e.to_string()))?;

        let 参数 = 视觉
            .视觉参数()
            .ok_or_else(|| ExpressionError::Identity("视觉资产里装的不是视觉参数".into()))?;

        let 封面 = super::image::画封面帧(ir, 参数);
        let 字节 = crate::png::编码png(&封面)
            .map_err(|e| ExpressionError::Identity(format!("封面帧编码失败：{e}")))?;

        Ok(vec![附加产物 {
            文件名: "cover.png".to_string(),
            内容: 字节,
        }])
    }
}

/// 分镜脚本：每个段落一个镜头。
///
/// 一行一个镜头：「序号. 小节标题 —— 要点1；要点2」。
/// 供应方照着念就行。
///
/// 一个段落都没有时（知识一条没命中），导语就是全部素材：
/// 投影要是空的，供应方连请求都发不出去，视频这一模态就废了。
fn 分镜脚本(ir: &ContentIr) -> String {
    let mut 行: Vec<String> = Vec::new();

    for (序号, 段) in ir.sections.iter().enumerate() {
        行.push(format!("{}. {} —— {}", 序号 + 1, 段.heading.trim(), 旁白(段)));
    }

    if 行.is_empty() {
        if !ir.summary.trim().is_empty() {
            行.push(ir.summary.trim().to_string());
        } else if !ir.title.trim().is_empty() {
            行.push(ir.title.trim().to_string());
        }
    }

    行.join("\n")
}

/// 镜头表：内容中间层的每个段落一个镜头。
///
/// 没有段落时出一个兜底镜头：标题当小节，导语当旁白。
fn 镜头们(ir: &ContentIr) -> Vec<serde_json::Value> {
    let 镜头 = ir
        .sections
        .iter()
        .enumerate()
        .map(|(序号, 段)| {
            let 旁白 = 旁白(段);
            serde_json::json!({
                "index": 序号 + 1,
                "heading": 段.heading.trim(),
                "narration": 旁白,
                "duration_seconds": 时长(&旁白),
            })
        })
        .collect::<Vec<_>>();

    if !镜头.is_empty() {
        return 镜头;
    }

    let 旁白 = if ir.summary.trim().is_empty() {
        ir.title.trim().to_string()
    } else {
        ir.summary.trim().to_string()
    };
    vec![serde_json::json!({
        "index": 1,
        "heading": ir.title.trim(),
        "narration": 旁白,
        "duration_seconds": 时长(&旁白),
    })]
}

/// 这一镜念什么：有关键点就念关键点，没有就念正文首句。
///
/// 关键点是嘴上该说的话；正文首句是退路——
/// 段落总得有点内容，不然这一镜是空的。
fn 旁白(段: &IrSection) -> String {
    let 要点: Vec<&str> = 段
        .key_points
        .iter()
        .map(|点| 点.trim())
        .filter(|点| !点.is_empty())
        .collect();

    if !要点.is_empty() {
        return 要点.join("；");
    }
    首句(&段.body)
}

/// 正文首句：按句号类断句，取第一句。
fn 首句(正文: &str) -> String {
    let 净 = 正文.trim();
    for (位置, 字) in 净.char_indices() {
        if "。！？\n".contains(字) {
            return 净[..位置].trim().to_string();
        }
    }
    净.to_string()
}

/// 旁白时长：按每秒四个字算，保留一位小数。
fn 时长(旁白: &str) -> f64 {
    let 秒 = 旁白.chars().count() as f64 / 每秒字数;
    (秒 * 10.0).round() / 10.0
}
