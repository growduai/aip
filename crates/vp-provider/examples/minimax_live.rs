//! 真供应方连通性检查。
//!
//! 用环境变量里的 MiniMax 凭据实打实发一次请求：
//!
//! ```text
//! MINIMAX_API_KEY=…  MINIMAX_BASE_URL=https://…/v1  cargo run -p vp-provider --example minimax_live
//! ```
//!
//! **不进测试套件**：它要网络、要凭据，进了 CI 就是 flaky 的来源。
//! 测试套件里的是本机假服务器版本（`tests/minimax.rs`）。
//!
//! 密钥只从环境变量读，不进日志、不进参数（参数会留在 shell 历史里）。

use vp_domain::artifact::Modality;
use vp_provider::adapter::{GenerationRequest, ModelAdapter};
use vp_provider::minimax::{协议形状, MiniMaxProvider, MINIMAX_DEFAULT_MODEL_ID};

fn main() {
    let 密钥 = match std::env::var("MINIMAX_API_KEY") {
        Ok(值) if !值.trim().is_empty() => 值,
        _ => {
            eprintln!("没有 MINIMAX_API_KEY，先 export 再跑。");
            std::process::exit(2);
        }
    };
    let 基址 = std::env::var("MINIMAX_BASE_URL").unwrap_or_else(|_| {
        "https://agent.minimax.cn/mavis/api/v1/llm/v1".to_string()
    });
    let 模型 = std::env::var("MINIMAX_MODEL").unwrap_or_else(|_| MINIMAX_DEFAULT_MODEL_ID.to_string());
    let 提示 = std::env::var("MINIMAX_PROMPT")
        .unwrap_or_else(|_| "用一句话说明什么是 SQLite 的 WAL 模式。".to_string());

    // 协议形状：公开平台讲 OpenAI 形状，agent 网关讲 Anthropic 形状。
    // 端点能看出来就按端点来；也可以用 MINIMAX_API_SHAPE 显式指定。
    let 形状 = match std::env::var("MINIMAX_API_SHAPE")
        .unwrap_or_default()
        .trim()
    {
        "openai" => 协议形状::OpenAi,
        "anthropic" => 协议形状::Anthropic,
        _ if 基址.contains("api.minimax") => 协议形状::OpenAi,
        _ => 协议形状::Anthropic,
    };

    let 供应方 = MiniMaxProvider::with_shape(&基址, &密钥, &模型, 形状).expect("建供应方");
    println!("供应方：{}", 供应方.provider_id());
    println!("端点：{基址}{}", 形状.路径());
    println!("模型：{模型}");
    println!("形状：{形状:?}");

    let 请求 = GenerationRequest {
        provider_id: 供应方.provider_id().to_string(),
        model_id: 模型.clone(),
        system_prompt: "你是一个简洁的技术助手。".into(),
        user_prompt: 提示,
        context: Vec::new(),
        modality: Modality::Text,
        parameters: Default::default(),
    };

    match 供应方.generate(&请求) {
        Ok(回应) => {
            println!("\n---\n{}\n---", 回应.content);
            if let Some(用量) = 回应.usage {
                println!("用量：输入 {} tok，输出 {} tok", 用量.input_tokens, 用量.output_tokens);
            }
            println!("模型标识：{}", 回应.model_version.unwrap_or_default());
        }
        Err(错误) => {
            eprintln!("调用失败：{错误}");
            std::process::exit(1);
        }
    }
}
