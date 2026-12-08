//! 微信公众号通道的集成测试。
//!
//! **不连外网**：用本机假服务器。测试不能因为网络不通就红，
//! 也不能因为网络通了就飘。
//!
//! 重点验三个踩过的坑（都不是文档写的那样）：
//!
//! 1. 取 token 的参数是 `secret`，不是 `appsecret`
//! 2. access_token 放 query，不放 body
//! 3. `draft/add` 的 body 形状对不对

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use vp_executor_runtime::wechat::{微信配置, 微信限额, 微信公众号通道};
use vp_executor_runtime::执行通道;

/// 起一个假服务器：按顺序回两句固定的话。
///
/// 返回端点地址与收到的两条请求原文（供断言）。
fn 假服务器(
    第一句: &'static str,
    第二句: &'static str,
) -> (String, thread::JoinHandle<(String, String)>) {
    let 监听 = TcpListener::bind("127.0.0.1:0").expect("绑定端口");
    let 地址 = format!("http://{}", 监听.local_addr().expect("读地址"));
    let 句柄 = thread::spawn(move || {
        // **两条请求走同一条连接**：客户端会复用连接（keep-alive），
        // 第二次 accept 会一直等下去。
        let (mut 流, _) = 监听.accept().expect("接受连接");
        let 请求一 = 读完整请求(&mut 流);
        回一句(&mut 流, 第一句);

        let 请求二 = 读完整请求(&mut 流);
        回一句(&mut 流, 第二句);

        (请求一, 请求二)
    });
    (地址, 句柄)
}

/// 回一句响应。
fn 回一句(流: &mut TcpStream, 正文: &str) {
    let 响应 = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{正文}",
        正文.len()
    );
    流.write_all(响应.as_bytes()).expect("写响应");
    流.flush().expect("刷响应");
}

/// 读完整请求：先读到头，再按 content-length 补齐正文。
fn 读完整请求(流: &mut TcpStream) -> String {
    let mut 全部: Vec<u8> = Vec::new();
    let mut 缓冲 = [0u8; 4096];
    loop {
        let 读到的 = match 流.read(&mut 缓冲) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        全部.extend_from_slice(&缓冲[..读到的]);

        let 文本 = String::from_utf8_lossy(&全部).to_string();
        if let Some(头尾) = 文本.find("\r\n\r\n") {
            let 需要 = 文本[..头尾]
                .lines()
                .find(|行| 行.to_ascii_lowercase().starts_with("content-length:"))
                .and_then(|行| 行.split(':').nth(1))
                .and_then(|值| 值.trim().parse::<usize>().ok())
                .unwrap_or(0);
            if 文本.len() - 头尾 - 4 >= 需要 {
                break;
            }
        }
    }
    String::from_utf8_lossy(&全部).to_string()
}

/// 从原始请求里取出 JSON 请求体。
fn 请求正文(原始: &str) -> &str {
    原始
        .split_once("\r\n\r\n")
        .map(|(_, 体)| 体)
        .expect("请求里要有头与正文")
}

/// 一份够用的限额（真数字从 aid 仓的 `platforms/wechat/capability.toml` 读）。
fn 限额() -> 微信限额 {
    微信限额 {
        标题上限: 64,
        正文上限: 60000,
        摘要上限: 120,
    }
}

fn 通道(地址: &str) -> 微信公众号通道 {
    let mut 配置 = 微信配置::new("wx-app-id", "the-secret", "thumb-media-id", 限额());
    配置.api_base = 地址.to_string();
    微信公众号通道::new(配置)
}

#[test]
fn 通道是发布的_而且要人点头() {
    let 通道 = 通道("http://127.0.0.1:1");

    assert_eq!(通道.名称(), "wechat.draft");
    assert_eq!(通道.权限(), &["publish"]);
    assert!(
        通道.需人工确认(),
        "写进草稿箱就是外部副作用，得有人点头"
    );
}

#[test]
fn 取令牌用secret而不是appsecret() {
    let (地址, 句柄) = 假服务器(
        r#"{"access_token":"tok-123","expires_in":7200}"#,
        r#"{"media_id":"draft-1"}"#,
    );

    let 通道 = 通道(&地址);
    let 结果 = 通道
        .执行(r#"{"title":"标题","content":"正文"}"#)
        .expect("该成功");

    let (令牌请求, _) = 句柄.join().expect("等服务器");
    assert!(
        令牌请求.contains("secret=the-secret"),
        "参数名要是 secret：{令牌请求}"
    );
    assert!(
        !令牌请求.contains("appsecret="),
        "用 appsecret 微信会报 41004：{令牌请求}"
    );
    assert!(
        令牌请求.contains("/cgi-bin/token"),
        "该走 token 接口：{令牌请求}"
    );
    assert!(结果.contains("draft-1"), "结果里要有草稿标识：{结果}");
}

#[test]
fn 草稿请求把token放query不放body() {
    let (地址, 句柄) = 假服务器(
        r#"{"access_token":"tok-123","expires_in":7200}"#,
        r#"{"media_id":"draft-1"}"#,
    );

    let 通道 = 通道(&地址);
    通道
        .执行(r#"{"title":"标题","content":"正文"}"#)
        .expect("该成功");

    let (_, 草稿请求) = 句柄.join().expect("等服务器");
    assert!(
        草稿请求.contains("/cgi-bin/draft/add?access_token=tok-123"),
        "access_token 要在 query 上：{草稿请求}"
    );
    let 正文 = 请求正文(&草稿请求);
    assert!(
        !正文.contains("access_token"),
        "access_token 不该进 body（老接口会报 41001）：{正文}"
    );
}

#[test]
fn 草稿body有文章与封面() {
    let (地址, 句柄) = 假服务器(
        r#"{"access_token":"tok-123","expires_in":7200}"#,
        r#"{"media_id":"draft-1"}"#,
    );

    let 通道 = 通道(&地址);
    通道
        .执行(r#"{"title":"我的标题","content":"第一段\n\n第二段"}"#)
        .expect("该成功");

    let (_, 草稿请求) = 句柄.join().expect("等服务器");
    let 正文 = 请求正文(&草稿请求);
    let 值: serde_json::Value = serde_json::from_str(正文).expect("body 该是 JSON");

    let 文章 = &值["articles"][0];
    assert_eq!(文章["title"], "我的标题");
    assert_eq!(文章["thumb_media_id"], "thumb-media-id");
    // 纯文本按段包成段落。
    assert_eq!(文章["content"], "<p>第一段</p><p>第二段</p>");
}

#[test]
fn 没有封面就说不缺什么() {
    let (地址, _句柄) = 假服务器(
        r#"{"access_token":"tok-123","expires_in":7200}"#,
        r#"{"media_id":"draft-1"}"#,
    );

    let mut 配置 = 微信配置::new("wx-app-id", "the-secret", "", 限额());
    配置.api_base = 地址;
    let 通道 = 微信公众号通道::new(配置);

    let 错误 = 通道
        .执行(r#"{"title":"标题","content":"正文"}"#)
        .expect_err("没封面微信会拒");

    assert!(
        错误.to_string().contains("封面"),
        "错误里要说清是缺封面：{错误}"
    );
}

#[test]
fn 微信报错了要带错误码() {
    let (地址, _句柄) = 假服务器(
        r#"{"errcode":40013,"errmsg":"invalid appid"}"#,
        r#"{"media_id":"draft-1"}"#,
    );

    let 通道 = 通道(&地址);
    let 错误 = 通道
        .执行(r#"{"title":"标题","content":"正文"}"#)
        .expect_err("微信报错就该失败");

    assert!(
        错误.to_string().contains("40013"),
        "错误里要带微信的错误码：{错误}"
    );
}

#[test]
fn 草稿这笔失败要报未知不报失败() {
    // **建草稿的请求可能已经到微信了**（`docs/kernel.md` §2.9.1）：
    // 这一笔报「失败」会让调用方以为没发，用户再点一次就是同一篇
    // 草稿建两遍。所以报「未知」——保守一点，逼调用方重新点头。
    let (地址, _句柄) = 假服务器(
        r#"{"access_token":"tok-123","expires_in":7200}"#,
        r#"{"errcode":40013,"errmsg":"invalid appid"}"#,
    );

    let 通道 = 通道(&地址);
    let 结果 = 通道
        .执行(r#"{"title":"标题","content":"正文"}"#)
        .expect("建草稿这笔失败算「未知」，不算执行器失败");

    let 值: serde_json::Value = serde_json::from_str(&结果).expect("结果该是 JSON");
    assert_eq!(值["status"], "unknown", "{结果}");
    assert!(
        值["message"].as_str().unwrap_or("").contains("40013"),
        "未知也要带上是哪儿不确定：{结果}"
    );
}

#[test]
fn 文章格式不对要说清要什么() {
    let 通道 = 通道("http://127.0.0.1:1");

    let 错误 = 通道.执行("这不是 JSON").expect_err("格式不对就该失败");
    assert!(
        错误.to_string().contains("JSON"),
        "错误里要说清要 JSON：{错误}"
    );

    let 错误 = 通道
        .执行(r#"{"content":"只有正文"}"#)
        .expect_err("没标题就该失败");
    assert!(错误.to_string().contains("标题"), "{错误}");

    let 错误 = 通道
        .执行(r#"{"title":"只有标题"}"#)
        .expect_err("没正文就该失败");
    assert!(错误.to_string().contains("正文"), "{错误}");
}

#[test]
fn 已经带标签的正文原样用() {
    let (地址, 句柄) = 假服务器(
        r#"{"access_token":"tok-123","expires_in":7200}"#,
        r#"{"media_id":"draft-1"}"#,
    );

    let 通道 = 通道(&地址);
    通道
        .执行(r#"{"title":"标题","content":"<p>已经是 HTML</p>"}"#)
        .expect("该成功");

    let (_, 草稿请求) = 句柄.join().expect("等服务器");
    let 正文 = 请求正文(&草稿请求);
    let 值: serde_json::Value = serde_json::from_str(正文).expect("body 该是 JSON");
    assert_eq!(值["articles"][0]["content"], "<p>已经是 HTML</p>");
}

#[test]
fn 标题超限就拦下来不碰网络() {
    // **地址是死的**：真发出去会打到外网去。
    // 报错要说的是标题超限，不是「连不上」——
    // 连不上就说明限额没在网络之前拦住。
    let 通道 = 通道("http://127.0.0.1:1");
    let 长标题 = "标".repeat(65);

    let 错误 = 通道
        .执行(&format!(
            r#"{{"title":"{长标题}","content":"正文"}}"#
        ))
        .expect_err("标题超限就该拦住");

    let 文案 = 错误.to_string();
    assert!(文案.contains("标题"), "{文案}");
    assert!(文案.contains("64"), "要说清上限是多少：{文案}");
    assert!(
        !文案.contains("连接") && !文案.contains("refused"),
        "限额要在网络之前拦住：{文案}"
    );
}

#[test]
fn 正文超限就拦下来() {
    let 通道 = 通道("http://127.0.0.1:1");
    let 长正文 = "正".repeat(60001);

    let 错误 = 通道
        .执行(&format!(
            r#"{{"title":"标题","content":"{长正文}"}}"#
        ))
        .expect_err("正文超限就该拦住");

    let 文案 = 错误.to_string();
    assert!(文案.contains("正文"), "{文案}");
    assert!(文案.contains("60000"), "要说清上限是多少：{文案}");
}

#[test]
fn 摘要按上限裁省略号算在上限里() {
    let (地址, 句柄) = 假服务器(
        r#"{"access_token":"tok-123","expires_in":7200}"#,
        r#"{"media_id":"draft-1"}"#,
    );

    let 通道 = 通道(&地址);
    let 长段 = "字".repeat(300);
    通道
        .执行(&format!(
            r#"{{"title":"标题","content":"{长段}\n\n第二段"}}"#
        ))
        .expect("该成功");

    let (_, 草稿请求) = 句柄.join().expect("等服务器");
    let 正文 = 请求正文(&草稿请求);
    let 值: serde_json::Value = serde_json::from_str(正文).expect("body 该是 JSON");
    let 摘要 = 值["articles"][0]["digest"].as_str().expect("摘要要是字符串");
    assert!(
        摘要.chars().count() <= 120,
        "摘要不能超过上限（省略号算在里面）：{}",
        摘要.chars().count()
    );
    assert!(摘要.ends_with('…'), "裁过就该有省略号：{摘要}");
}
