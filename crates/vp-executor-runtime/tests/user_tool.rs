//! 用户自定义工具通道的集成测试。
//!
//! 依据 `docs/kernel.md` §2.9.1：用户工具**也是执行通道**——它走出这个进程，
//! 一样过五道闸。
//!
//! **不连外网**：用本机假服务器。测试不能因为网络不通就红，
//! 也不能因为网络通了就飘。
//!
//! 重点验三件事：
//!
//! 1. GET 真的发了一次 HTTP，方法、地址、查询串都对；
//! 2. **写方法要有人点头**——有外部副作用的动作不能因为
//!    「还没做确认界面」就先放过去；
//! 3. **密钥从环境变量读**，错误信息里只有变量名，没有密钥值。

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use vp_domain::skill::user_tool::UserTool;
use vp_executor_runtime::user::用户工具通道;
use vp_executor_runtime::{执行通道, 通道错误};

/// 起一个假服务器：收一个请求，回一句固定的话。
///
/// 返回端点地址与收到的请求原文（供断言）。
fn 假服务器(回应: &'static str) -> (String, thread::JoinHandle<String>) {
    let 监听 = TcpListener::bind("127.0.0.1:0").expect("绑定端口");
    let 地址 = format!("http://{}/api", 监听.local_addr().expect("读地址"));
    let 句柄 = thread::spawn(move || {
        let (mut 流, _) = 监听.accept().expect("接受连接");
        let 请求 = 读完整请求(&mut 流);
        let 响应 = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{回应}",
            回应.len()
        );
        流.write_all(响应.as_bytes()).expect("写响应");
        流.flush().expect("刷响应");
        请求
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

/// 造一条通道。
fn 通道(id: &str, 方法: &str, 地址: &str, 密钥引用: Option<String>) -> 用户工具通道 {
    let 工具 = UserTool::new(
        id,
        "我的接口",
        "说明",
        方法,
        地址,
        20,
        密钥引用,
    )
    .expect("造用户工具");
    用户工具通道::new(&工具)
}

#[test]
fn 通道名就是工具标识() {
    let 通道 = 通道("my.api", "GET", "https://example.com/api", None);

    assert_eq!(通道.名称(), "my.api");
    assert_eq!(通道.权限(), &["execute"]);
}

#[test]
fn 只读方法不用人点头() {
    let 通道 = 通道("my.api", "GET", "https://example.com/api", None);

    assert!(!通道.需人工确认(), "GET 不改外面的世界");
}

#[test]
fn 写方法要有人点头() {
    for 方法 in ["POST", "PUT", "PATCH", "DELETE"] {
        let 通道 = 通道("my.api", 方法, "https://example.com/api", None);

        assert!(
            通道.需人工确认(),
            "{方法} 有外部副作用，必须有人点头"
        );
    }
}

#[test]
fn get真的发了一次http() {
    let (地址, 句柄) = 假服务器("{\"ok\":true}");

    let 通道 = 通道("my.api", "GET", &地址, None);
    let 输出 = 通道.执行("你好").expect("该调通");

    assert!(输出.contains("\"ok\":true"), "正文要回来：{输出}");

    let 请求 = 句柄.join().expect("服务器线程结束");
    assert!(请求.starts_with("GET /api"), "方法与地址要对：{请求}");
    assert!(
        请求.contains("input="),
        "输入要进查询串：{请求}"
    );
}

#[test]
fn 密钥从环境变量读() {
    let (地址, 句柄) = 假服务器("{\"ok\":true}");
    let 变量 = "VP_TEST_USER_TOOL_TOKEN";
    std::env::set_var(变量, "sk-real-token-value");

    let 通道 = 通道(
        "my.api",
        "GET",
        &地址,
        Some(format!("env:{变量}")),
    );
    通道.执行("你好").expect("该调通");

    let 请求 = 句柄.join().expect("服务器线程结束");
    assert!(
        请求.to_ascii_lowercase().contains("authorization: bearer sk-real-token-value"),
        "密钥要挂到授权头上：{请求}"
    );

    std::env::remove_var(变量);
}

#[test]
fn 环境里没有那个变量就报错不带着空凭据去调() {
    let (地址, _句柄) = 假服务器("{\"ok\":true}");
    let 变量 = "VP_TEST_USER_TOOL_MISSING";
    std::env::remove_var(变量);

    let 通道 = 通道(
        "my.api",
        "GET",
        &地址,
        Some(format!("env:{变量}")),
    );
    let 错误 = 通道.执行("你好").expect_err("没有密钥就不该调");

    assert!(错误.to_string().contains(变量), "要说清是哪个变量：{错误}");
    // **错误里不能有密钥值**：错误信息会进日志、会被界面显示出来。
    assert!(!错误.to_string().contains("sk-"), "{错误}");
}

#[test]
fn 密钥里有不能放进http头的字符要说清楚() {
    let (地址, _句柄) = 假服务器("{\"ok\":true}");
    let 变量 = "VP_TEST_USER_TOOL_CJK";
    std::env::set_var(变量, "真的密钥值");

    let 通道 = 通道(
        "my.api",
        "GET",
        &地址,
        Some(format!("env:{变量}")),
    );
    let 错误 = 通道.执行("你好").expect_err("非 ASCII 的密钥进不了 HTTP 头");

    // **要说清是什么问题**：底层库只说「授权头不是字符串」，
    // 用户看不懂，也不知道自己配的密钥出了什么事。
    assert!(
        错误.to_string().contains("可见 ASCII"),
        "要说清是字符的问题：{错误}"
    );
    // 值不进错误信息。
    assert!(!错误.to_string().contains("真的密钥值"), "{错误}");

    std::env::remove_var(变量);
}

#[test]
fn 状态码4xx要报出来() {
    // 假服务器回一句 404。
    let 监听 = TcpListener::bind("127.0.0.1:0").expect("绑定端口");
    let 地址 = format!("http://{}/api", 监听.local_addr().expect("读地址"));
    let 句柄 = thread::spawn(move || {
        let (mut 流, _) = 监听.accept().expect("接受连接");
        let _ = 读完整请求(&mut 流);
        let 响应 = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n";
        流.write_all(响应.as_bytes()).expect("写响应");
        流.flush().expect("刷响应");
    });

    let 通道 = 通道("my.api", "GET", &地址, None);
    let 错误 = 通道.执行("你好").expect_err("404 该报错");

    assert!(
        matches!(错误, 通道错误::Failed { .. }),
        "该是失败：{错误:?}"
    );
    assert!(错误.to_string().contains("404"), "要说清状态码：{错误}");
    let _ = 句柄.join();
}

#[test]
fn 写方法会把输入放进请求体() {
    let 监听 = TcpListener::bind("127.0.0.1:0").expect("绑定端口");
    let 地址 = format!("http://{}/api", 监听.local_addr().expect("读地址"));
    let 句柄 = thread::spawn(move || {
        let (mut 流, _) = 监听.accept().expect("接受连接");
        let 请求 = 读完整请求(&mut 流);
        回一句(&mut 流, "{\"ok\":true}");
        请求
    });

    let 通道 = 通道("my.api", "POST", &地址, None);
    通道.执行("{\"a\":1}").expect("该调通");

    let 请求 = 句柄.join().expect("服务器线程结束");
    assert!(请求.starts_with("POST /api"), "方法要对：{请求}");
    // **发的是原文**：不重新序列化——用户写了什么，接口就收到什么。
    assert!(
        请求正文(&请求).contains("\"a\":1"),
        "输入要原样进请求体：{请求}"
    );
}
