//! 文档解析：把文件字节变成可入库的正文。
//!
//! 依据 `docs/kernel.md` §2.7.1 的处理流程，「文件解析 → 内容提取」是知识入库前
//! 独立的一步。本模块只做**纯函数**：输入字节与格式，输出正文，
//! 不碰文件系统、不碰数据库，便于被导入流水线与未来的抓取链路复用。
//!
//! 支持范围与 `docs/ui.md` §4.4.3 的知识导入格式一致里**当前可落地**的部分：
//! Markdown、TXT、PDF、DOCX。图片、音视频与 URL 需要 OCR、转写与联网能力，
//! 明确报不支持，而不是导入一堆乱码。

use std::io::Read;
use std::path::Path;

/// 文档格式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentFormat {
    /// Markdown。
    Markdown,
    /// 纯文本。
    Text,
    /// PDF。
    Pdf,
    /// DOCX（Office Open XML）。
    Docx,
    /// 图片：需要 OCR，当前不支持。
    Image,
    /// 音频：需要转写，当前不支持。
    Audio,
    /// 视频：需要转写，当前不支持。
    Video,
    /// 网址：需要联网抓取，当前不支持。
    Url,
}

impl DocumentFormat {
    /// 按文件名或路径识别格式。
    ///
    /// 识别不出扩展名时返回 `None`——不猜格式。
    pub fn from_file_name(name: &str) -> Option<Self> {
        let 名称 = name.trim();
        if 名称.starts_with("http://") || 名称.starts_with("https://") {
            return Some(Self::Url);
        }

        let 扩展名 = Path::new(名称).extension()?.to_string_lossy().to_ascii_lowercase();
        match 扩展名.as_str() {
            "md" | "markdown" => Some(Self::Markdown),
            "txt" | "text" => Some(Self::Text),
            "pdf" => Some(Self::Pdf),
            "docx" => Some(Self::Docx),
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "heic" | "tif" | "tiff" => {
                Some(Self::Image)
            }
            "mp3" | "wav" | "m4a" | "aac" | "flac" | "ogg" | "aiff" => Some(Self::Audio),
            "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" => Some(Self::Video),
            _ => None,
        }
    }

    /// 当前是否支持解析。
    pub fn is_supported(&self) -> bool {
        matches!(
            self,
            Self::Markdown | Self::Text | Self::Pdf | Self::Docx
        )
    }

    /// 落盘时使用的扩展名。
    pub fn extension(&self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Text => "txt",
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Image => "bin",
            Self::Audio => "bin",
            Self::Video => "bin",
            Self::Url => "url",
        }
    }

    /// 对外的小写标识，供前后端契约使用。
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Markdown => "markdown",
            Self::Text => "text",
            Self::Pdf => "pdf",
            Self::Docx => "docx",
            Self::Image => "image",
            Self::Audio => "audio",
            Self::Video => "video",
            Self::Url => "url",
        }
    }
}

/// 解析错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// 格式当前不支持解析。
    #[error("暂不支持的文档格式：{0:?}")]
    UnsupportedFormat(DocumentFormat),

    /// 文本解码失败。
    #[error("文件解码失败：{0}")]
    Decode(String),

    /// 内容提取失败。
    #[error("内容提取失败：{0}")]
    Extract(String),

    /// 提取出来是空的。
    #[error("文档内容为空")]
    EmptyContent,

    /// 提取结果大面积是替换字符，属于乱码。
    #[error("提取结果疑似乱码，未导入")]
    Garbled,
}

/// 解析结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedDocument {
    /// 文档格式。
    pub format: DocumentFormat,
    /// 正文。
    pub text: String,
    /// 标题：能自动识别时才有。
    pub title: Option<String>,
}

/// 替换字符占比超过这个值就判为乱码。
const GARBLED_RATIO: f64 = 0.05;

/// 解析文件字节。
///
/// 纯函数：同样的字节与格式总是得到同样的结果。
pub fn parse_bytes(bytes: &[u8], format: DocumentFormat) -> Result<ParsedDocument, ParseError> {
    let (正文, 标题) = match format {
        DocumentFormat::Markdown => {
            let 文本 = 解码文本(bytes)?;
            let 标题 = markdown_标题(&文本);
            (文本, 标题)
        }
        DocumentFormat::Text => (解码文本(bytes)?, None),
        DocumentFormat::Pdf => (提取_pdf(bytes)?, None),
        DocumentFormat::Docx => {
            let (正文, 标题) = 提取_docx(bytes)?;
            (正文, 标题)
        }
        其它 => return Err(ParseError::UnsupportedFormat(其它)),
    };

    let 正文 = 正文.trim();
    if 正文.is_empty() {
        return Err(ParseError::EmptyContent);
    }
    if 乱码占比(正文) > GARBLED_RATIO {
        return Err(ParseError::Garbled);
    }

    Ok(ParsedDocument {
        format,
        text: 正文.to_string(),
        title: 标题,
    })
}

/// 按 UTF-8 解码文本，去掉 BOM。
fn 解码文本(bytes: &[u8]) -> Result<String, ParseError> {
    let 文本 = String::from_utf8(bytes.to_vec())
        .map_err(|e| ParseError::Decode(format!("不是合法的 UTF-8 文本：{e}")))?;
    Ok(文本
        .strip_prefix('\u{feff}')
        .map(|s| s.to_string())
        .unwrap_or(文本))
}

/// 取 Markdown 的第一个一级标题。
fn markdown_标题(文本: &str) -> Option<String> {
    for 行 in 文本.lines() {
        let 行 = 行.trim();
        if let Some(剩余) = 行.strip_prefix("# ") {
            let 标题 = 剩余.trim().trim_end_matches('#').trim();
            if !标题.is_empty() {
                return Some(标题.to_string());
            }
        }
    }
    None
}

/// 提取 PDF 正文。
fn 提取_pdf(bytes: &[u8]) -> Result<String, ParseError> {
    pdf_extract::extract_text_from_mem(bytes)
        .map_err(|e| ParseError::Extract(format!("PDF 文本提取失败：{e}")))
}

/// 提取 DOCX 正文与标题。
fn 提取_docx(bytes: &[u8]) -> Result<(String, Option<String>), ParseError> {
    let mut 压缩包 = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|e| ParseError::Extract(format!("DOCX 不是有效的压缩包：{e}")))?;

    let 正文 = {
        let mut 入口 = 压缩包
            .by_name("word/document.xml")
            .map_err(|e| ParseError::Extract(format!("DOCX 缺少正文文件：{e}")))?;
        let mut 原始 = String::new();
        入口
            .read_to_string(&mut 原始)
            .map_err(|e| ParseError::Extract(format!("读取 DOCX 正文失败：{e}")))?;
        提取_docx_段落(&原始)?
    };

    let 标题 = 压缩包
        .by_name("docProps/core.xml")
        .ok()
        .and_then(|mut 入口| {
            let mut 原始 = String::new();
            入口.read_to_string(&mut 原始).ok()?;
            Some(原始)
        })
        .and_then(|原始| 提取_docx_标题(&原始));

    Ok((正文, 标题))
}

/// WordprocessingML 的命名空间。
const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// Dublin Core 的命名空间。
const DC_NS: &str = "http://purl.org/dc/elements/1.1/";

/// 判断节点是否是指定命名空间下的指定元素。
fn 是_元素(节点: &roxmltree::Node, 命名空间: &str, 本地名: &str) -> bool {
    节点.is_element()
        && 节点.tag_name().name() == 本地名
        && 节点.tag_name().namespace() == Some(命名空间)
}

/// 从 DOCX 正文 XML 里取出段落文本。
fn 提取_docx_段落(原始: &str) -> Result<String, ParseError> {
    let 文档 = roxmltree::Document::parse(原始)
        .map_err(|e| ParseError::Extract(format!("DOCX 正文 XML 无法解析：{e}")))?;

    let 段落: Vec<String> = 文档
        .descendants()
        .filter(|节点| 是_元素(节点, WORD_NS, "p"))
        .map(|节点| {
            节点
                .descendants()
                .filter(|子| 是_元素(子, WORD_NS, "t"))
                .filter_map(|子| 子.text())
                .collect::<String>()
        })
        .filter(|段落| !段落.trim().is_empty())
        .collect();

    Ok(段落.join("\n\n"))
}

/// 从 DOCX 核心属性里取标题。
fn 提取_docx_标题(原始: &str) -> Option<String> {
    let 文档 = roxmltree::Document::parse(原始).ok()?;
    let 标题 = 文档
        .descendants()
        .find(|节点| 是_元素(节点, DC_NS, "title"))
        .and_then(|节点| 节点.text())
        .map(str::trim)
        .filter(|标题| !标题.is_empty())?;
    Some(标题.to_string())
}

/// 替换字符占比。
fn 乱码占比(文本: &str) -> f64 {
    let 总数 = 文本.chars().count();
    if 总数 == 0 {
        return 0.0;
    }
    let 替换数 = 文本.chars().filter(|c| *c == '\u{fffd}').count();
    替换数 as f64 / 总数 as f64
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn markdown标题只认一级标题() {
        assert_eq!(
            markdown_标题("## 二级标题\n\n# 一级标题"),
            Some("一级标题".to_string())
        );
        assert_eq!(markdown_标题("没有标题的正文"), None);
    }

    #[test]
    fn markdown标题去掉结尾井号与空白() {
        assert_eq!(markdown_标题("# 标题 ##  "), Some("标题".to_string()));
    }

    #[test]
    fn 乱码占比按替换字符数计算() {
        assert_eq!(乱码占比("正常内容"), 0.0);
        assert!((乱码占比("��正常") - 0.5).abs() < 1e-9);
        assert_eq!(乱码占比(""), 0.0);
    }

    #[test]
    fn 解码文本去掉字节序标记() {
        let 带标记 = "\u{feff}正文".as_bytes();
        assert_eq!(解码文本(带标记).expect("解码"), "正文");
    }

    #[test]
    fn 格式扩展名用于落盘命名() {
        assert_eq!(DocumentFormat::Pdf.extension(), "pdf");
        assert_eq!(DocumentFormat::Markdown.extension(), "md");
    }

    #[test]
    fn 只有文本类格式标记为可解析() {
        assert!(DocumentFormat::Markdown.is_supported());
        assert!(DocumentFormat::Docx.is_supported());
        assert!(!DocumentFormat::Image.is_supported());
        assert!(!DocumentFormat::Url.is_supported());
    }
}
