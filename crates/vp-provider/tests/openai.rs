//! 本地模型链路：OpenAI 兼容协议与本机推理服务的适配器。
//!
//! 用本机假服务器，**不连外网**：本机推理服务的行为要可复现，
//! 测试不能因为网络不通就红，也不能因为网络通了就飘。
//!
//! 盯住三件事：
//!
//! - **模型列表是真的发请求读出来的**（`GET {基址}/models`），
//!   不是界面上编的一串名字。
//! - **对话能走通**（`POST {基址}/chat/completions`）。
//! - **端点不通时如实报错**，不悄悄退回本地 mock——
//!   退回 mock 的话，界面上看着「跑通了」，其实根本没连上。

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

use vp_domain::artifact::Modality;
use vp_provider::adapter::{GenerationRequest, ModelAdapter};
use vp_provider::mock::MOCK_PROVIDER_ID;
use vp_provider::openai::{OpenAiProvider, LOCAL_PROVIDER_ID};

/// 一个假服务器：按路径回不同的话，并把收到的请求记下来。
struct 假服务器 {
    /// 基址（不带末尾斜杠）。
    地址: String,
    /// 收到的请求原文。
    收到的: Arc<Mutex<Vec<String>>>,
}

impl 假服务器 {
    /// 已经收到的请求。
    fn 请求列表(&self) -> Vec<String> {
        self.收到的.lock().expect("锁住请求记录").clone()
    }
}

/// 起一个假服务器。
///
/// `路由`是「路径 →（状态行, 正文）」：路径按请求行里的那一段对。
/// 没有配到的路径回 404——这样「打错路径」会显出来，
/// 而不是拿到一段别的回答。
fn 起假服务器(路由: &[(&'static str, &'static str)]) -> 假服务器 {
    let 监听 = TcpListener::bind("127.0.0.1:0").expect("绑定端口");
    let 地址 = format!("http://{}", 监听.local_addr().expect("读地址"));
    let 收到的 = Arc::new(Mutex::new(Vec::new()));
    let 记录 = Arc::clone(&收到的);
    let 路由: Vec<(&'static str, &'static str)> = 路由.to_vec();

    thread::spawn(move || {
        for 连接 in 监听.incoming() {
            let mut 流 = match 连接 {
                Ok(流) => 流,
                Err(_) => break,
            };
            let 请求 = 读完整请求(&mut 流);
            let 路径 = 请求
                .lines()
                .next()
                .and_then(|行| 行.split_whitespace().nth(1))
                .unwrap_or("")
                .to_string();
            // 先记下来再回话：客户端拿到回应时，记录已经在里面了。
            eprintln!("[调试] 请求：\n{请求}\n[调试] 结束");
            记录.lock().expect("锁住请求记录").push(请求);

            // 路由是「路径 → 正文」；没配到的路径回 404——
            // 这样「打错路径」会显出来，而不是拿到一段别的回答。
            let (状态行, 正文) = match 路由.iter().find(|(配的路径, _)| **配的路径 == 路径) {
                Some((_, 正文)) => ("HTTP/1.1 200 OK", *正文),
                None => ("HTTP/1.1 404 Not Found", r#"{"error":"没有这个路径"}"#),
            };
            let 响应 = format!(
                "{状态行}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{正文}",
                正文.len()
            );
            let _ = 流.write_all(响应.as_bytes());
            let _ = 流.flush();
        }
    });

    假服务器 { 地址, 收到的 }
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

/// 一条合法的生成请求。
fn 请求(模态: Modality) -> GenerationRequest {
    GenerationRequest {
        provider_id: LOCAL_PROVIDER_ID.into(),
        model_id: "qwen2.5:7b".into(),
        system_prompt: "你是技术型数字人".into(),
        user_prompt: "写一段说明".into(),
        context: vec!["【知识】SQLite 的 WAL 模式".into()],
        modality: 模态,
        parameters: Default::default(),
    }
}

#[test]
fn 模型列表是真的发请求读出来的() {
    let 服务器 = 起假服务器(&[(
        "/models",
        r#"{"object":"list","data":[{"id":"qwen2.5:7b"},{"id":"llama3:8b"}]}"#,
    )]);
    let 供应方 = OpenAiProvider::new(&服务器.地址, "qwen2.5:7b").expect("建本地供应方");

    let 列表 = 供应方.模型列表().expect("模型列表应当读得出来");

    assert_eq!(列表, vec!["qwen2.5:7b".to_string(), "llama3:8b".to_string()]);
    let 请求列表 = 服务器.请求列表();
    assert!(
        请求列表.iter().any(|行| 行.contains("GET /models")),
        "模型列表要走 models 这个入口：{请求列表:?}"
    );
}

#[test]
fn 对话能走通() {
    let 服务器 = 起假服务器(&[(
        "/chat/completions",
        r#"{"model":"qwen2.5:7b","choices":[{"index":0,"message":{"role":"assistant","content":"本机模型的回答"},"finish_reason":"stop"}],"usage":{"prompt_tokens":9,"completion_tokens":4}}"#,
    )]);
    let 供应方 = OpenAiProvider::new(&服务器.地址, "qwen2.5:7b").expect("建本地供应方");

    let 回应 = 供应方.generate(&请求(Modality::Text)).expect("生成应当成功");

    assert_eq!(回应.content, "本机模型的回答");
    assert_eq!(回应.model_version.as_deref(), Some("qwen2.5:7b"));
    let 用量 = 回应.usage.expect("用量应当有");
    assert_eq!(用量.input_tokens, 9);
    assert_eq!(用量.output_tokens, 4);
    let 请求列表 = 服务器.请求列表();
    assert!(
        请求列表.iter().any(|行| 行.contains("POST /chat/completions")),
        "对话要走 chat/completions：{请求列表:?}"
    );
}

#[test]
fn 本地供应方不要密钥() {
    let 服务器 = 起假服务器(&[("/chat/completions", r#"{"choices":[{"message":{"content":"好"}}]}"#)]);
    let 供应方 = OpenAiProvider::new(&服务器.地址, "qwen2.5:7b").expect("建本地供应方");

    供应方.generate(&请求(Modality::Text)).expect("生成应当成功");

    let 请求列表 = 服务器.请求列表();
    let 请求原文 = 请求列表.join("\n");
    assert!(
        !请求原文.to_ascii_lowercase().contains("authorization"),
        "本机推理服务默认没有密钥，不该凭空造一个凭据出去：{请求原文}"
    );
}

#[test]
fn 端点不通时如实报错不退回mock() {
    // 127.0.0.1:1 上没有服务：连不上就该说连不上。
    let 供应方 = OpenAiProvider::new("http://127.0.0.1:1", "qwen2.5:7b").expect("建本地供应方");

    let 错误 = 供应方
        .模型列表()
        .expect_err("连不上就该报错");

    let 文本 = 错误.to_string();
    assert!(
        文本.contains("127.0.0.1:1"),
        "错误信息里要说得清是哪个地址连不上：{文本}"
    );
    assert!(
        !文本.contains("mock"),
        "不能悄悄退回本地 mock：{文本}"
    );
}

#[test]
fn 生成时端点不通也要报错() {
    let 供应方 = OpenAiProvider::new("http://127.0.0.1:1", "qwen2.5:7b").expect("建本地供应方");

    let 错误 = 供应方
        .generate(&请求(Modality::Text))
        .expect_err("连不上就该报错");

    assert!(
        错误.to_string().contains("127.0.0.1:1"),
        "错误信息里要说得清是哪个地址连不上：{错误}"
    );
}

#[test]
fn 本地供应方标识不与mock撞() {
    assert_eq!(LOCAL_PROVIDER_ID, "local-openai");
    assert_ne!(
        LOCAL_PROVIDER_ID, MOCK_PROVIDER_ID,
        "本地供应方与本地 mock 是两回事，标识不能一样"
    );
}

#[test]
fn 非文本模态直接被挡下() {
    let 供应方 = OpenAiProvider::new("http://127.0.0.1:1", "m").expect("建本地供应方");

    let 错误 = 供应方
        .generate(&请求(Modality::Image))
        .expect_err("图像模态应当被挡下");

    assert!(错误.to_string().contains("不支持"), "要说清是不支持：{错误}");
}

#[test]
fn 空输入在发请求前就被挡下() {
    let 供应方 = OpenAiProvider::new("http://127.0.0.1:1", "m").expect("建本地供应方");
    let mut 请求 = 请求(Modality::Text);
    请求.user_prompt = "   ".into();

    let 错误 = 供应方.generate(&请求).expect_err("空输入应当被挡下");

    assert!(错误.to_string().contains("用户输入"), "要说清是输入空了：{错误}");
}
