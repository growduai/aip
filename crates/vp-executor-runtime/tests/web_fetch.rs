//! 浏览网页通道的测试。
//!
//! 依据 `docs/kernel.md` §2.9.1：浏览网页是只读通道，动作 `read`，
//! 不触发人工确认闸。

use vp_executor_runtime::web::{浏览网页通道, 网页抓取配置};
use vp_executor_runtime::{执行通道, 通道错误};

/// 一段带脚本、样式与标签的 HTML。
const 样例: &str = r#"<!DOCTYPE html>
<html><head>
<style>body{color:red}</style>
<script>console.log("不该被读到");</script>
</head><body>
<div class="wrap">
<p>逻辑解码的核心是把可执行代码映射回源程序。</p>
<p>靠的是调试信息、状态映射表与数据流重建。</p>
<ul><li>第一点</li><li>第二点</li></ul>
</div></body></html>"#;

#[test]
fn 正文抽出来不含标签与脚本() {
    let 正文 = vp_executor_runtime::web::抽取正文(样例);

    assert!(正文.contains("逻辑解码的核心是把可执行代码映射回源程序"));
    assert!(正文.contains("状态映射表"));
    assert!(!正文.contains("<p>"), "标签不该留着：{正文}");
    assert!(!正文.contains("console.log"), "脚本内容不该留着：{正文}");
    assert!(!正文.contains("color:red"), "样式内容不该留着：{正文}");
}

#[test]
fn 空白被压掉但句子还连着() {
    let 正文 = vp_executor_runtime::web::抽取正文("<p>  前后   有空白  </p>");

    assert_eq!(正文, "前后 有空白");
}

#[test]
fn 通道要执行权限但不触发人工确认() {
    let 通道 = 浏览网页通道::new();

    assert_eq!(通道.名称(), "web.fetch");
    // **执行不是读**：走出这个进程去拿外面的东西是 execute。
    // 读本地的东西才是 read。
    assert_eq!(通道.权限(), &["execute"]);
    // 但它不改变外面的世界，所以不用人点头。
    assert!(!通道.需人工确认(), "读网页不改变外面的世界");
}

#[test]
fn 从一句话里取出网址() {
    // 不联网：这里只验「能不能认出网址」。
    let 地址 = vp_executor_runtime::web::归一化地址("帮我看看 https://example.com/a 这篇讲了什么")
        .expect("该认出网址");

    assert_eq!(地址, "https://example.com/a");
}

#[test]
fn 本身就是网址时原样取() {
    let 地址 = vp_executor_runtime::web::归一化地址("https://example.com/x").expect("该认出来");

    assert_eq!(地址, "https://example.com/x");
}

#[test]
fn 抓一个连不上的地址会失败而不是硬扛() {
    let 通道 = 浏览网页通道::new();

    // 连 127.0.0.1 的废弃端口：立刻被拒，不会挂住。
    let 错误 = 通道
        .执行("http://127.0.0.1:9/x")
        .expect_err("连不上就该失败");

    assert!(
        matches!(错误, 通道错误::Failed { .. } | 通道错误::Timeout { .. }),
        "只该是失败或超时：{错误:?}"
    );
}

#[test]
fn 没有网址就说没有网址() {
    let 通道 = 浏览网页通道::new();

    let 错误 = 通道.执行("随便说点什么").expect_err("没网址不能瞎抓");

    assert!(
        matches!(错误, 通道错误::Failed { .. }),
        "应该是失败：{错误:?}"
    );
    assert!(
        错误.to_string().contains("http"),
        "错误里要说清是地址不对：{错误}"
    );
}

#[test]
fn 非http地址不抓() {
    let 通道 = 浏览网页通道::new();

    let 错误 = 通道
        .执行("file:///etc/passwd")
        .expect_err("本地文件不是网页");

    assert!(
        错误.to_string().contains("不是 http"),
        "错误里要说明白：{错误}"
    );
}

#[test]
fn 时限由配置说了算() {
    let 配置 = 网页抓取配置 {
        时限: std::time::Duration::from_secs(7),
        最大正文字数: 100,
        最大重定向: 2,
    };
    let 通道 = 浏览网页通道::with_config(配置);

    assert_eq!(通道.时限(), std::time::Duration::from_secs(7));
}

#[test]
fn 通道名不能是空的() {
    struct 空通道;
    impl 执行通道 for 空通道 {
        fn 名称(&self) -> &str {
            "  "
        }
        fn 权限(&self) -> &[&str] {
            &["read"]
        }
        fn 执行(&self, _: &str) -> Result<String, 通道错误> {
            Ok(String::new())
        }
    }

    let 错误 = 空通道.校验().expect_err("空名字不行");

    assert!(matches!(错误, 通道错误::NotFound(_)));
}
