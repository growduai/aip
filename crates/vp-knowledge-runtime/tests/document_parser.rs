//! 文档解析层的行为测试。
//!
//! 依据 `docs/kernel.md` §2.7.1 的处理流程：知识入库前要走
//! 「文件导入 → 文件解析 → 内容提取 → 文本清洗」。
//! 本测试盯住「解析」这一步——把字节变成可入库的正文。

use std::io::{Cursor, Write};

use vp_knowledge_runtime::parser::{
    parse_bytes, DocumentFormat, ParseError, ParsedDocument,
};

/// 构造一个只含一段英文的最小 PDF。
///
/// 手工排版 xref 与对象偏移，避免测试依赖外部样例文件。
fn 最小_pdf(文本: &str) -> Vec<u8> {
    let 内容 = format!("BT /F1 12 Tf 72 720 Td ({}) Tj ET", 文本);
    let 对象: Vec<String> = vec![
        "<</Type/Catalog/Pages 2 0 R>>".into(),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".into(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Resources<</Font<</F1 5 0 R>>>>/Contents 4 0 R>>".into(),
        format!("<</Length {}>>stream\n{}\nendstream", 内容.len(), 内容),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".into(),
    ];

    let mut 输出 = b"%PDF-1.4\n".to_vec();
    let mut 偏移 = Vec::new();
    for (序号, 体) in 对象.iter().enumerate() {
        偏移.push(输出.len());
        输出.extend_from_slice(format!("{} 0 obj\n{}\nendobj\n", 序号 + 1, 体).as_bytes());
    }

    let xref位置 = 输出.len();
    输出.extend_from_slice(format!("xref\n0 {}\n", 对象.len() + 1).as_bytes());
    输出.extend_from_slice(b"0000000000 65535 f \n");
    for 起点 in &偏移 {
        输出.extend_from_slice(format!("{:010} 00000 n \n", 起点).as_bytes());
    }
    输出.extend_from_slice(
        format!(
            "trailer\n<</Size {} /Root 1 0 R>>\nstartxref\n{}\n%%EOF\n",
            对象.len() + 1,
            xref位置
        )
        .as_bytes(),
    );
    输出
}

/// 构造一个只含若干段落的最小 DOCX。
fn 最小_docx(段落: &[&str]) -> Vec<u8> {
    let mut 缓冲 = Cursor::new(Vec::new());
    {
        let mut 压缩包 = zip::ZipWriter::new(&mut 缓冲);
        let 选项 = zip::write::SimpleFileOptions::default();
        let mut 正文 = String::from(
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"><w:body>",
        );
        for 段 in 段落 {
            正文.push_str(&format!(
                "<w:p><w:r><w:t xml:space=\"preserve\">{}</w:t></w:r></w:p>",
                段
            ));
        }
        正文.push_str("</w:body></w:document>");

        压缩包.start_file("word/document.xml", 选项).expect("写入文档");
        压缩包.write_all(正文.as_bytes()).expect("写入正文");
        压缩包.finish().expect("收尾压缩包");
    }
    缓冲.into_inner()
}

#[test]
fn 按扩展名识别文档格式() {
    assert_eq!(
        DocumentFormat::from_file_name("笔记.md"),
        Some(DocumentFormat::Markdown)
    );
    assert_eq!(
        DocumentFormat::from_file_name("笔记.markdown"),
        Some(DocumentFormat::Markdown)
    );
    assert_eq!(
        DocumentFormat::from_file_name("笔记.txt"),
        Some(DocumentFormat::Text)
    );
    assert_eq!(
        DocumentFormat::from_file_name("白皮书.pdf"),
        Some(DocumentFormat::Pdf)
    );
    assert_eq!(
        DocumentFormat::from_file_name("方案.docx"),
        Some(DocumentFormat::Docx)
    );
    assert_eq!(
        DocumentFormat::from_file_name("截图.png"),
        Some(DocumentFormat::Image)
    );
    assert_eq!(
        DocumentFormat::from_file_name("录音.mp3"),
        Some(DocumentFormat::Audio)
    );
    assert_eq!(
        DocumentFormat::from_file_name("演示.mp4"),
        Some(DocumentFormat::Video)
    );
    assert_eq!(
        DocumentFormat::from_file_name("https://example.com/a"),
        Some(DocumentFormat::Url)
    );
}

#[test]
fn 扩展名大小写不敏感() {
    assert_eq!(
        DocumentFormat::from_file_name("白皮书.PDF"),
        Some(DocumentFormat::Pdf)
    );
    assert_eq!(
        DocumentFormat::from_file_name("方案.DocX"),
        Some(DocumentFormat::Docx)
    );
}

#[test]
fn 未知扩展名识别不出格式() {
    assert_eq!(DocumentFormat::from_file_name("数据.bin"), None);
    assert_eq!(DocumentFormat::from_file_name("没有扩展名"), None);
}

#[test]
fn 解析markdown取正文与一级标题() {
    let 原文 = "# Rust 所有权\n\n所有权是 Rust 的核心概念。\n\n第二段说明内存管理。\n";
    let 解析: ParsedDocument =
        parse_bytes(原文.as_bytes(), DocumentFormat::Markdown).expect("解析 Markdown");

    assert_eq!(解析.format, DocumentFormat::Markdown);
    assert_eq!(解析.title.as_deref(), Some("Rust 所有权"));
    assert!(解析.text.contains("所有权是 Rust 的核心概念。"));
    assert!(解析.text.contains("第二段说明内存管理。"));
}

#[test]
fn 解析纯文本不猜标题() {
    let 解析 = parse_bytes("纯文本内容".as_bytes(), DocumentFormat::Text).expect("解析文本");

    assert_eq!(解析.format, DocumentFormat::Text);
    assert_eq!(解析.title, None);
    assert_eq!(解析.text, "纯文本内容");
}

#[test]
fn 纯文本不是合法utf8时报错() {
    let 错误 = parse_bytes(&[0xff, 0xfe, 0x00], DocumentFormat::Text)
        .expect_err("非法 UTF-8 必须失败");

    assert!(matches!(错误, ParseError::Decode(_)), "实际错误：{错误:?}");
}

#[test]
fn 解析pdf提取正文() {
    let 字节 = 最小_pdf("Hello Knowledge");
    let 解析 = parse_bytes(&字节, DocumentFormat::Pdf).expect("解析 PDF");

    assert_eq!(解析.format, DocumentFormat::Pdf);
    assert!(
        解析.text.contains("Hello Knowledge"),
        "实际文本：{}",
        解析.text
    );
}

#[test]
fn 解析docx提取正文并保留段落() {
    let 字节 = 最小_docx(&["第一段讲导入。", "第二段讲检索。"]);
    let 解析 = parse_bytes(&字节, DocumentFormat::Docx).expect("解析 DOCX");

    assert_eq!(解析.format, DocumentFormat::Docx);
    assert!(
        解析.text.contains("第一段讲导入。"),
        "实际文本：{}",
        解析.text
    );
    assert!(
        解析.text.contains("第二段讲检索。"),
        "实际文本：{}",
        解析.text
    );
}

#[test]
fn docx缺少正文文件时报错() {
    let mut 缓冲 = Cursor::new(Vec::new());
    {
        let mut 压缩包 = zip::ZipWriter::new(&mut 缓冲);
        let 选项 = zip::write::SimpleFileOptions::default();
        压缩包
            .start_file("word/styles.xml", 选项)
            .expect("写入样式");
        压缩包.write_all(b"<x/>").expect("写入内容");
        压缩包.finish().expect("收尾");
    }
    let 字节 = 缓冲.into_inner();

    let 错误 = parse_bytes(&字节, DocumentFormat::Docx).expect_err("缺正文必须失败");
    assert!(matches!(错误, ParseError::Extract(_)), "实际错误：{错误:?}");
}

#[test]
fn 图片格式明确报不支持() {
    let 错误 = parse_bytes(&[0x89, 0x50], DocumentFormat::Image).expect_err("图片必须失败");

    assert_eq!(
        错误,
        ParseError::UnsupportedFormat(DocumentFormat::Image)
    );
}

#[test]
fn 音频视频与网址明确报不支持() {
    for 格式 in [DocumentFormat::Audio, DocumentFormat::Video, DocumentFormat::Url] {
        let 错误 = parse_bytes(b"x", 格式).expect_err("必须失败");
        assert_eq!(错误, ParseError::UnsupportedFormat(格式));
    }
}

#[test]
fn 解析结果为空时报错() {
    let 错误 = parse_bytes(b"   \n\t  ", DocumentFormat::Text).expect_err("空内容必须失败");

    assert!(matches!(错误, ParseError::EmptyContent), "实际错误：{错误:?}");
}

#[test]
fn 提取结果大量替换字符时判为乱码() {
    // 中文 PDF 常见情形：字体没有 ToUnicode 映射，抽出的是替换字符。
    let 乱码 = "�".repeat(40);
    let 错误 = parse_bytes(乱码.as_bytes(), DocumentFormat::Text).expect_err("乱码必须失败");

    assert!(matches!(错误, ParseError::Garbled), "实际错误：{错误:?}");
}

#[test]
fn 正常内容不会误判为乱码() {
    let 正常 = "这是正常的中文内容，不含任何替换字符。";
    let 解析 = parse_bytes(正常.as_bytes(), DocumentFormat::Text).expect("正常内容必须成功");

    assert_eq!(解析.text, 正常);
}
