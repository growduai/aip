//! MiniMax 供应方适配器的集成测试。
//!
//! 用本机假服务器，**不连外网**：适配器的行为要可复现，
//! 测试不能因为网络不通就红，也不能因为网络通了就飘。
//!
//! 真实端点的连通性由 `tools/` 下的现场脚本单独验，不进测试套件。

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use vp_domain::artifact::Modality;
use vp_provider::adapter::{GenerationRequest, ModelAdapter, ProviderError};
use vp_provider::minimax::{协议形状, MiniMaxProvider};

/// 起一个假服务器：收到请求后回一句固定的话。
///
/// 返回端点地址与收到请求的正文（供断言）。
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

/// 一条合法的生成请求。
fn 请求(模态: Modality) -> GenerationRequest {
    GenerationRequest {
        provider_id: "minimax".into(),
        model_id: "MiniMax-M3.1-Flash".into(),
        system_prompt: "你是技术型数字人".into(),
        user_prompt: "写一段说明".into(),
        context: vec!["【知识】SQLite 的 WAL 模式".into()],
        modality: 模态,
        parameters: Default::default(),
    }
}

#[test]
fn 生成的正文来自供应方() {
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"id":"1","type":"message","role":"assistant","model":"MiniMax-M3.1-Flash",
             "content":[{"type":"text","text":"这是真实模型的回答"}],
             "usage":{"input_tokens":12,"output_tokens":7}}"#,
    );
    let 供应方 = MiniMaxProvider::new(&地址, "sk-test", "MiniMax-M3.1-Flash").expect("建供应方");

    let 回应 = 供应方.generate(&请求(Modality::Text)).expect("生成应当成功");

    assert_eq!(回应.content, "这是真实模型的回答");
    assert_eq!(回应.model_version.as_deref(), Some("MiniMax-M3.1-Flash"));
    let 用量 = 回应.usage.expect("用量应当有");
    assert_eq!(用量.input_tokens, 12);
    assert_eq!(用量.output_tokens, 7);

    let 收到的 = 句柄.join().expect("假服务器线程结束");
    assert!(收到的.contains("x-api-key: sk-test"), "密钥要放进请求头");
    assert!(收到的.contains("anthropic-version"), "要标明协议版本");
}

#[test]
fn 请求体带上系统提示与知识上下文() {
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"content":[{"type":"text","text":"好"}],"model":"m"}"#,
    );
    let 供应方 = MiniMaxProvider::new(&地址, "sk-test", "MiniMax-M3.1-Flash").expect("建供应方");

    供应方.generate(&请求(Modality::Text)).expect("生成应当成功");

    let 收到的 = 句柄.join().expect("假服务器线程结束");
    let 体 = serde_json::from_str::<serde_json::Value>(请求正文(&收到的)).expect("请求体是 JSON");

    assert_eq!(体["system"], "你是技术型数字人", "系统提示要发过去");
    let 内容 = 体["messages"][0]["content"].as_str().expect("消息是字符串");
    assert!(内容.contains("WAL"), "知识上下文要发过去");
    assert!(内容.contains("写一段说明"), "用户输入要发过去");
    assert!(体["max_tokens"].as_u64().unwrap_or(0) > 0, "要带上长度上限");
    assert_eq!(体["model"], "MiniMax-M3.1-Flash", "要带上模型标识");
}

#[test]
fn 供应方报错时正文里有原因() {
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 401 Unauthorized",
        r#"{"error":"auth failed"}"#,
    );
    let 供应方 = MiniMaxProvider::new(&地址, "sk-secret-value", "MiniMax-M3.1-Flash")
        .expect("建供应方");

    let 错误 = 供应方
        .generate(&请求(Modality::Text))
        .expect_err("401 应当报错");

    let 文本 = 错误.to_string();
    assert!(文本.contains("auth failed"), "要把供应方的原话带出来：{文本}");
    assert!(
        !文本.contains("sk-secret-value"),
        "密钥不许出现在错误信息里：{文本}"
    );
    let _ = 句柄.join();
}

#[test]
fn 密钥不出现在调试输出里() {
    let 供应方 = MiniMaxProvider::new("http://127.0.0.1:1", "sk-secret-value", "m")
        .expect("建供应方");

    let 调试 = format!("{供应方:?}");

    assert!(!调试.contains("sk-secret-value"), "调试输出里不能有密钥：{调试}");
    assert!(调试.contains("隐藏"), "要能看出这里被遮住了");
}

#[test]
fn 非文本模态直接被挡下() {
    let 供应方 = MiniMaxProvider::new("http://127.0.0.1:1", "sk-test", "m").expect("建供应方");

    let 错误 = 供应方
        .generate(&请求(Modality::Image))
        .expect_err("图像模态应当被挡下");

    assert!(matches!(错误, ProviderError::UnsupportedModality(_)));
}

#[test]
fn 空输入在发请求前就被挡下() {
    let 供应方 = MiniMaxProvider::new("http://127.0.0.1:1", "sk-test", "m").expect("建供应方");
    let mut 请求 = 请求(Modality::Text);
    请求.user_prompt = "   ".into();

    let 错误 = 供应方.generate(&请求).expect_err("空输入应当被挡下");

    assert!(matches!(错误, ProviderError::InvalidRequest(_)));
}

// ---- OpenAI 兼容形状（MiniMax 开放平台那一面）----

#[test]
fn openai形状走chat_completions路径() {
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"model":"MiniMax-M3.1-Flash",
             "choices":[{"index":0,"message":{"role":"assistant","content":"公开平台的回答"},"finish_reason":"stop"}],
             "usage":{"prompt_tokens":11,"completion_tokens":5,"total_tokens":16}}"#,
    );
    let 供应方 = MiniMaxProvider::with_shape(
        &地址,
        "sk-test",
        "MiniMax-M3.1-Flash",
        协议形状::OpenAi,
    )
    .expect("建供应方");

    let 回应 = 供应方.generate(&请求(Modality::Text)).expect("生成应当成功");

    assert_eq!(回应.content, "公开平台的回答");
    let 用量 = 回应.usage.expect("用量应当有");
    assert_eq!(用量.input_tokens, 11, "prompt_tokens 映射成输入用量");
    assert_eq!(用量.output_tokens, 5, "completion_tokens 映射成输出用量");
    assert_eq!(回应.model_version.as_deref(), Some("MiniMax-M3.1-Flash"));

    let 收到的 = 句柄.join().expect("假服务器线程结束");
    assert!(
        收到的.contains("POST /chat/completions"),
        "OpenAI 形状要打 chat/completions：{收到的}"
    );
}

#[test]
fn openai形状的系统提示是一条system消息() {
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"choices":[{"message":{"content":"好"}}]}"#,
    );
    let 供应方 = MiniMaxProvider::with_shape(&地址, "sk-test", "m", 协议形状::OpenAi)
        .expect("建供应方");

    供应方.generate(&请求(Modality::Text)).expect("生成应当成功");

    let 收到的 = 句柄.join().expect("假服务器线程结束");
    let 体 = serde_json::from_str::<serde_json::Value>(请求正文(&收到的)).expect("请求体是 JSON");
    let 消息 = 体["messages"].as_array().expect("messages 是数组");
    assert_eq!(消息[0]["role"], "system", "系统提示是第一条 system 消息");
    assert_eq!(消息[0]["content"], "你是技术型数字人");
    assert_eq!(消息[1]["role"], "user");
    assert!(消息[1]["content"].as_str().unwrap_or("").contains("WAL"));
}

#[test]
fn openai形状里的业务错误不能当成功() {
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"choices":[],"base_resp":{"status_code":1004,"status_msg":"login fail"}}"#,
    );
    let 供应方 = MiniMaxProvider::with_shape(&地址, "sk-test", "m", 协议形状::OpenAi)
        .expect("建供应方");

    let 错误 = 供应方
        .generate(&请求(Modality::Text))
        .expect_err("业务错误应当报错");

    let 文本 = 错误.to_string();
    assert!(文本.contains("1004"), "要把业务错误码带出来：{文本}");
    let _ = 句柄.join();
}

#[test]
fn 两种形状的路径不一样() {
    assert_eq!(协议形状::Anthropic.路径(), "/messages");
    assert_eq!(协议形状::OpenAi.路径(), "/chat/completions");
}

/// 思考型模型把长度预算花光时，正文会空掉。
///
/// MiniMax-M3.1-Flash 是思考型模型：`reasoning_content` 算在 `max_tokens` 里。
/// 预算不够时它思考到一半就被截断，正文一个字都没有，`finish_reason` 是
/// `length`。这时候供应方看起来像「什么都没说」——错误信息必须说清是被
/// 截断、并且给出下一步该做什么（调大 max_tokens）。
#[test]
fn openai形状思考被截断时报得清楚() {
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"model":"MiniMax-M3.1-Flash",
             "choices":[{"index":0,"message":{"role":"assistant","reasoning_content":"想了一长串……"},
                         "finish_reason":"length"}],
             "usage":{"prompt_tokens":338,"completion_tokens":2048,
                      "completion_tokens_details":{"reasoning_tokens":2047}}}"#,
    );
    let 供应方 = MiniMaxProvider::with_shape(&地址, "sk-test", "m", 协议形状::OpenAi)
        .expect("建供应方");

    let 错误 = 供应方
        .generate(&请求(Modality::Text))
        .expect_err("正文空了应当报错");

    let 文本 = 错误.to_string();
    assert!(文本.contains("空内容"), "要说明是空内容：{文本}");
    assert!(
        文本.contains("length"),
        "要带上 finish_reason，说明是被截断而不是模型没话说：{文本}"
    );
    assert!(
        文本.contains("max_tokens"),
        "要给出下一步：调大 max_tokens：{文本}"
    );
    let _ = 句柄.join();
}

/// 默认的长度上限要给思考留出余量。
///
/// 现场实测（2026-11-30，真实 MiniMax-M3.1-Flash）：同一道稍复杂的问题，
/// 2048 会思考到一半被截断、正文为空；8192 能答完（思考约 2500 + 正文约 600）。
/// 默认值给小了，真实对话链路就用不了。
#[test]
fn 默认长度上限给思考留出余量() {
    let (地址, 句柄) = 假服务器(
        "HTTP/1.1 200 OK",
        r#"{"choices":[{"message":{"content":"好"}}]}"#,
    );
    let 供应方 = MiniMaxProvider::with_shape(&地址, "sk-test", "m", 协议形状::OpenAi)
        .expect("建供应方");

    供应方.generate(&请求(Modality::Text)).expect("生成应当成功");

    let 收到的 = 句柄.join().expect("假服务器线程结束");
    let 体 = serde_json::from_str::<serde_json::Value>(请求正文(&收到的)).expect("请求体是 JSON");
    let 上限 = 体["max_tokens"].as_u64().expect("要带上长度上限");
    assert!(
        上限 >= 8192,
        "默认上限要给思考留余量，2048 会被思考吃光：{上限}"
    );
}
