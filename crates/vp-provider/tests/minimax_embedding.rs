//! MiniMax 嵌入适配器的集成测试。
//!
//! 用本机假服务器，不连外网。
//!
//! 重点盯两件事：
//! - 请求形状是 MiniMax 的（`texts` + `type`），不是 OpenAI 的
//! - **HTTP 200 也可能是失败**：真正的错误在 `base_resp.status_code` 里

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use vp_provider::embedding::{EmbeddingAdapter, MiniMaxEmbedding, 嵌入用途};

/// 起一个假服务器：回一段固定响应。
fn 假服务器(状态行: &'static str, 回复: &'static str) -> (String, thread::JoinHandle<String>) {
    let 监听 = TcpListener::bind("127.0.0.1:0").expect("绑定端口");
    let 地址 = format!("http://{}", 监听.local_addr().expect("读地址"));
    let 句柄 = thread::spawn(move || {
        let (mut 流, _) = 监听.accept().expect("接受连接");
        let 请求 = 读完整请求(&mut 流);
        let 响应 = format!(
            "{状态行}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{回复}",
            回复.len()
        );
        流.write_all(响应.as_bytes()).expect("写响应");
        流.flush().expect("刷响应");
        请求
    });
    (地址, 句柄)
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

#[test]
fn 向量按顺序返回() {
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"vectors":[[0.1,0.2,0.3],[0.4,0.5,0.6]],
             "base_resp":{"status_code":0,"status_msg":"success"}}"#,
    );
    let 嵌入 = MiniMaxEmbedding::new(&地址, "sk-test", "embo-01").expect("建嵌入适配器");

    let 向量 = 嵌入
        .embed(
            &["第一段".to_string(), "第二段".to_string()],
            嵌入用途::入库,
        )
        .expect("嵌入应当成功");

    assert_eq!(向量.len(), 2, "一段文本一个向量");
    assert_eq!(向量[0], vec![0.1, 0.2, 0.3]);
    assert_eq!(向量[1], vec![0.4, 0.5, 0.6]);

    let 收到的 = 句柄.join().expect("假服务器线程结束");
    let 体 = serde_json::from_str::<serde_json::Value>(请求正文(&收到的)).expect("请求体是 JSON");
    assert_eq!(体["texts"][0], "第一段", "参数叫 texts");
    assert!(体.get("input").is_none(), "不能照 OpenAI 的形状发 input");
    assert_eq!(体["type"], "db", "入库用途要写 db");
    assert_eq!(体["model"], "embo-01");
}

#[test]
fn 查询用途的type是query() {
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"vectors":[[0.1]],"base_resp":{"status_code":0,"status_msg":""}}"#,
    );
    let 嵌入 = MiniMaxEmbedding::new(&地址, "sk-test", "embo-01").expect("建嵌入适配器");

    嵌入
        .embed(&["检索词".to_string()], 嵌入用途::查询)
        .expect("嵌入应当成功");

    let 收到的 = 句柄.join().expect("假服务器线程结束");
    let 体 = serde_json::from_str::<serde_json::Value>(请求正文(&收到的)).expect("请求体是 JSON");
    assert_eq!(体["type"], "query", "查询用途要写 query");
}

#[test]
fn http200里的业务错误不能当成功() {
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"vectors":[],"base_resp":{"status_code":1004,"status_msg":"login fail"}}"#,
    );
    let 嵌入 = MiniMaxEmbedding::new(&地址, "sk-test", "embo-01").expect("建嵌入适配器");

    let 错误 = 嵌入
        .embed(&["文本".to_string()], 嵌入用途::入库)
        .expect_err("业务错误应当报错");

    let 文本 = 错误.to_string();
    assert!(文本.contains("1004"), "要把业务错误码带出来：{文本}");
    assert!(文本.contains("login fail"), "要把原因带出来：{文本}");
    let _ = 句柄.join();
}

#[test]
fn 向量是null时也要把业务错误带出来() {
    // 平台报错时 vectors 是 **null**，不是空数组。解析先失败就把
    // 「余额不足」盖成了「响应解析失败」——真出问题时看不懂。
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"vectors":null,"base_resp":{"status_code":1008,"status_msg":"insufficient balance"}}"#,
    );
    let 嵌入 = MiniMaxEmbedding::new(&地址, "sk-test", "embo-01").expect("建嵌入适配器");

    let 错误 = 嵌入
        .embed(&["文本".to_string()], 嵌入用途::入库)
        .expect_err("业务错误应当报错");

    let 文本 = 错误.to_string();
    assert!(
        !文本.contains("响应解析失败"),
        "不能把业务错误盖成解析失败：{文本}"
    );
    assert!(
        文本.contains("供应方报错"),
        "要按业务错误报出来：{文本}"
    );
    assert!(文本.contains("1008"), "要把业务错误码带出来：{文本}");
    assert!(
        文本.contains("insufficient balance"),
        "要把原因带出来：{文本}"
    );
    let _ = 句柄.join();
}

#[test]
fn 向量个数对不上要报错() {    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"vectors":[[0.1]],"base_resp":{"status_code":0,"status_msg":""}}"#,
    );
    let 嵌入 = MiniMaxEmbedding::new(&地址, "sk-test", "embo-01").expect("建嵌入适配器");

    let 错误 = 嵌入
        .embed(&["一".to_string(), "二".to_string()], 嵌入用途::入库)
        .expect_err("个数对不上应当报错");

    assert!(错误.to_string().contains("对不上"));
    let _ = 句柄.join();
}

#[test]
fn 密钥不出现在调试输出里() {
    let 嵌入 = MiniMaxEmbedding::new("http://127.0.0.1:1", "sk-secret-value", "embo-01")
        .expect("建嵌入适配器");

    let 调试 = format!("{嵌入:?}");

    assert!(!调试.contains("sk-secret-value"), "调试输出里不能有密钥：{调试}");
}

#[test]
fn 空文本列表不请求() {
    let 嵌入 = MiniMaxEmbedding::new("http://127.0.0.1:1", "sk-test", "embo-01")
        .expect("建嵌入适配器");

    let 向量 = 嵌入.embed(&[], 嵌入用途::入库).expect("空列表不该报错");

    assert!(向量.is_empty(), "空列表就没有向量");
}
