//! 图像模态适配器。
//!
//! 把视觉简报画成一张真 PNG。主色与配色来自视觉身份资产，
//! 画面里摆几块色块由内容中间层决定——同样的内容永远得到同样的画面，
//! 不同的要点得到不同的画面。
//!
//! 视觉资产是别人的东西：授权过不了就不出活。

use vp_domain::artifact::Modality;
use vp_domain::content_ir::ContentIr;
use vp_domain::expression_asset::VisualParams;

use crate::png::{位图, 编码png};
use crate::runtime::{ExpressionError, ModalityAdapter, RenderContext};

/// 画面宽度。
const 画宽: u32 = 640;

/// 画面高度。
const 画高: u32 = 360;

/// 顶部标题条的高度。
const 标题条高: u32 = 48;

/// 画面四周留白。
const 边距: u32 = 24;

/// 色块之间的空隙。
const 块间距: u32 = 16;

/// 一行最多摆几块色块。
const 每行块数: u32 = 4;

/// 块的最大高度：要点多了往下排，别把画面撑满。
const 块最大高: u32 = 120;

/// 配色表为空时的中性灰。
const 中性灰: [u8; 3] = [0x80, 0x80, 0x80];

/// 图像模态适配器。
#[derive(Debug, Clone, Copy)]
pub struct ImageAdapter;

impl ModalityAdapter for ImageAdapter {
    fn modality(&self) -> Modality {
        Modality::Image
    }

    fn extension(&self) -> &'static str {
        "png"
    }

    fn mime_type(&self) -> &'static str {
        "image/png"
    }

    fn project(&self, ir: Option<&ContentIr>) -> String {
        match ir {
            Some(ir) => 视觉简报(ir),
            None => String::new(),
        }
    }

    fn render(
        &self,
        _draft: &str,
        ir: Option<&ContentIr>,
        context: &RenderContext<'_>,
    ) -> Result<Vec<u8>, ExpressionError> {
        let ir = ir.ok_or_else(|| {
            ExpressionError::MissingIr("图像模态要有共享的内容中间层：不然画的不是这一件事".into())
        })?;

        let 视觉 = context.assets.visual.as_ref().ok_or_else(|| {
            ExpressionError::License("图像模态没有视觉身份资产，用的是谁的视觉风格？".into())
        })?;

        // 授权先查：过期、超范围、没授权这个模态，都不许出活。
        视觉
            .允许(Modality::Image, context.now, context.scopes)
            .map_err(|e| ExpressionError::License(e.to_string()))?;

        let 参数 = 视觉
            .视觉参数()
            .ok_or_else(|| ExpressionError::Identity("视觉资产里装的不是视觉参数".into()))?;

        let 图 = 画视觉简报(ir, 参数);
        编码png(&图).map_err(|e| ExpressionError::Identity(format!("图像编码失败：{e}")))
    }
}

/// 视觉简报：标题 + 每段的小节标题 + 关键点，一行一条。
///
/// 图像这一模态要的是「结构」：有几个点、每个点叫什么。
/// 正文不进画面——一张图放不下整段话。
fn 视觉简报(ir: &ContentIr) -> String {
    let mut 行: Vec<String> = Vec::new();

    if !ir.title.trim().is_empty() {
        行.push(format!("标题：{}", ir.title.trim()));
    }
    for 段 in &ir.sections {
        if !段.heading.trim().is_empty() {
            行.push(format!("小节：{}", 段.heading.trim()));
        }
        for 点 in &段.key_points {
            if !点.trim().is_empty() {
                行.push(format!("- {}", 点.trim()));
            }
        }
    }

    行.join("\n")
}

/// 画一张封面帧：主色打底，顶部一条标题条。
///
/// 视频的封面帧跟图像模态的简报同一套画法：
/// 同一套视觉身份，画出来的门面才是一家人。
pub(crate) fn 画封面帧(ir: &ContentIr, 参数: &VisualParams) -> 位图 {
    let 主色 = 解析颜色(&参数.primary_color);

    let mut 图 = 位图::new(画宽, 画高);
    图.填色(主色);
    画标题条(&mut 图, 主色, ir.title.chars().count());
    图
}

/// 把内容中间层画成一张 640×360 的图。
///
/// 画面把内容的骨架画出来：几个要点、每个多长。
/// 文字本身画不进去——这里的 PNG 编码器只认色块。
fn 画视觉简报(ir: &ContentIr, 参数: &VisualParams) -> 位图 {
    let 主色 = 解析颜色(&参数.primary_color);
    let 配色: Vec<[u8; 3]> = 参数.palette.iter().map(|色| 解析颜色(色)).collect();

    let mut 图 = 位图::new(画宽, 画高);
    图.填色(主色);
    画标题条(&mut 图, 主色, ir.title.chars().count());

    // 要点几个就摆几块色块：画面里色块的数量就是内容的要点数。
    let 要点们: Vec<&str> = ir
        .sections
        .iter()
        .flat_map(|段| 段.key_points.iter().map(|点| 点.trim()))
        .filter(|点| !点.is_empty())
        .collect();
    if 要点们.is_empty() {
        return 图;
    }

    let 数量 = 要点们.len() as u32;
    let 列数 = 数量.min(每行块数);
    let 行数 = 数量.div_ceil(列数);
    let 块宽 = (画宽 - 边距 * 2 - 块间距 * (列数 - 1)) / 列数;
    let 块高 = ((画高 - 标题条高 - 边距 * 2 - 块间距 * (行数 - 1)) / 行数).min(块最大高);

    for (序号, 要点) in 要点们.iter().enumerate() {
        let 行 = 序号 as u32 / 列数;
        let 列 = 序号 as u32 % 列数;
        let x = 边距 + 列 * (块宽 + 块间距);
        let y = 标题条高 + 边距 + 行 * (块高 + 块间距);
        let 色 = 色块色(&配色, 序号);

        图.画矩形(x, y, 块宽, 块高, 色);
        画要点条(&mut 图, x, y, 块宽, 块高, 色, 要点.chars().count());
    }

    图
}

/// 顶部画一条标题条，条里那道杠的长度按标题字数来。
fn 画标题条(图: &mut 位图, 主色: [u8; 3], 标题字数: usize) {
    图.画矩形(0, 0, 画宽, 标题条高, 提亮(主色, 1));

    let 可用 = 画宽 - 边距 * 2;
    let 宽 = ((标题字数 as u32).saturating_mul(8)).min(可用).max(1);
    图.画矩形(边距, 标题条高 / 2 - 4, 宽, 8, 主色);
}

/// 块里再画一条小横杠，长度按要点字数来。
///
/// 这条杠是画面跟内容挂钩的地方：字越多杠越长。
/// 没有它，两个字数一样、内容不同的要点会画出同一张图。
fn 画要点条(
    图: &mut 位图,
    x: u32,
    y: u32,
    块宽: u32,
    块高: u32,
    色: [u8; 3],
    字数: usize,
) {
    let 可用 = 块宽.saturating_sub(8);
    if 可用 == 0 || 块高 == 0 {
        return;
    }

    let 条高 = 6.min(块高);
    let 宽 = ((字数 as u32).saturating_mul(6)).min(可用).max(1);
    图.画矩形(x + 4, y + (块高 - 条高) / 2, 宽, 条高, 提亮(色, 2));
}

/// 色块颜色按配色表循环取；配色表是空的就退化成中性灰。
///
/// 循环取色而不是按序号取：配色表通常比要点少，按序号取会越界。
fn 色块色(配色: &[[u8; 3]], 序号: usize) -> [u8; 3] {
    if 配色.is_empty() {
        return 中性灰;
    }
    配色[序号 % 配色.len()]
}

/// 把颜色往白色提亮：份数是四分之一份。
///
/// 份数封顶四份，再多就溢出了。
fn 提亮(色: [u8; 3], 份数: u32) -> [u8; 3] {
    let 份 = 份数.min(4);
    let mut 出 = [0u8; 3];
    for (位, 分量) in 色.iter().enumerate() {
        let 分量 = *分量;
        出[位] = 分量 + ((255u8 - 分量) as u32 * 份 / 4) as u8;
    }
    出
}

/// 解析 `#RRGGBB` 颜色。
///
/// 解析不了就退到中性灰：颜色写错不该让整个产物出不来，
/// 但也不能默默用错颜色——退到中性灰至少是看得见的。
fn 解析颜色(文本: &str) -> [u8; 3] {
    let 净 = 文本.trim().trim_start_matches('#');
    if 净.len() != 6 || !净.bytes().all(|字节| 字节.is_ascii_hexdigit()) {
        return 中性灰;
    }

    let 字节 = 净.as_bytes();
    let mut 色 = [0u8; 3];
    for (位, 起点) in [0usize, 2, 4].into_iter().enumerate() {
        let 高 = (字节[起点] as char).to_digit(16).unwrap_or(0) as u8;
        let 低 = (字节[起点 + 1] as char).to_digit(16).unwrap_or(0) as u8;
        色[位] = 高 * 16 + 低;
    }
    色
}
