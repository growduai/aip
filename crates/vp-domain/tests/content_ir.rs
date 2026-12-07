//! Content IR 的行为测试。
//!
//! Content IR 是模态无关的语义中间层（`docs/kernel.md` §2.10）：
//! 文章、口播、视频脚本都从同一份 IR 出发，
//! 这样多模态之间才不会各说各话。

use vp_domain::content_ir::{ContentIr, IrError, IrSection};

fn 段落(标题: &str, 正文: &str, 要点: &[&str]) -> IrSection {
    IrSection {
        heading: 标题.to_string(),
        body: 正文.to_string(),
        key_points: 要点.iter().map(|p| p.to_string()).collect(),
    }
}

fn 样例() -> ContentIr {
    ContentIr::new(
        "ir-001",
        "逻辑解码是怎么工作的",
        "先说结论：它把字节流还原成源程序。",
        vec![
            段落("反汇编", "从机器码读回指令。", &["操作码", "寄存器"]),
            段落("重建", "把指令重新拼回源码。", &["符号表"]),
        ],
        "记住这条链路，下一篇讲执行器。",
    )
    .expect("构造内容中间层")
}

#[test]
fn 构造得出来的内容中间层能通过校验() {
    assert_eq!(样例().ir_id, "ir-001");
    assert!(样例().校验().is_ok());
}

#[test]
fn 没有标题的内容中间层不合法() {
    let 结果 = ContentIr::new("ir-002", "  ", "导语", vec![], "");

    assert_eq!(结果, Err(IrError::MissingTitle));
}

#[test]
fn 既没有导语也没有段落的内容中间层不合法() {
    let 结果 = ContentIr::new("ir-003", "标题", "   ", vec![], "");

    assert_eq!(结果, Err(IrError::Empty));
}

#[test]
fn 段落标题与正文都为空时不合法() {
    let 结果 = ContentIr::new("ir-004", "标题", "导语", vec![段落("  ", "  ", &[])], "");

    assert!(matches!(结果, Err(IrError::EmptySection(_))));
}

#[test]
fn 标识为空时不合法() {
    let 结果 = ContentIr::new("  ", "标题", "导语", vec![], "");

    assert_eq!(结果, Err(IrError::MissingId));
}

#[test]
fn 全文按标题导语段落结论的顺序拼出() {
    let 全文 = 样例().全文();

    let 标题位置 = 全文.find("逻辑解码是怎么工作的").expect("有标题");
    let 导语位置 = 全文.find("先说结论").expect("有导语");
    let 段落位置 = 全文.find("反汇编").expect("有段落");
    let 结论位置 = 全文.find("记住这条链路").expect("有结论");

    assert!(标题位置 < 导语位置);
    assert!(导语位置 < 段落位置);
    assert!(段落位置 < 结论位置);
}

#[test]
fn 全文带上每段的关键点() {
    let 全文 = 样例().全文();

    assert!(全文.contains("操作码"));
    assert!(全文.contains("符号表"));
}

#[test]
fn 要点总数统计所有段落的关键点() {
    assert_eq!(样例().要点总数(), 3);
}

#[test]
fn 内容中间层能存成json再读回来() {
    let 原文 = 样例();
    let 文本 = serde_json::to_string(&原文).expect("序列化");
    let 读回: ContentIr = serde_json::from_str(&文本).expect("反序列化");

    assert_eq!(读回, 原文);
}
