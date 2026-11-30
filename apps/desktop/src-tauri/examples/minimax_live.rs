//! 真供应方连通性检查。
//!
//! **走应用自己那条路**：读凭据文件 → 读环境变量 → 按端点选协议形状，
//! 与 `AppState::open` 里选供应方的逻辑是同一份代码（`provider::解析供应方参数`）。
//!
//! ```text
//! cargo run -p v-people-desktop --example minimax_live
//! ```
//!
//! **不进测试套件**：它要网络、要凭据，进了 CI 就是 flaky 的来源。
//! 测试套件里跑的是本机假服务器版本（`crates/vp-provider/tests/minimax.rs`）。

use v_people_desktop_lib::credentials::{读凭据, 默认路径};
use v_people_desktop_lib::provider::{选嵌入模型, 解析供应方参数, 环境取值};
use vp_domain::artifact::Modality;
use vp_provider::adapter::GenerationRequest;

fn main() {
    let 环境 = 环境取值::读当前();
    let (凭据, 警告) = match 默认路径() {
        Some(路径) => {
            println!("凭据文件：{}", 路径.display());
            读凭据(&路径)
        }
        None => (v_people_desktop_lib::credentials::凭据::default(), None),
    };
    if let Some(警告) = &警告 {
        eprintln!("提醒：{警告}");
    }

    let Some(参数) = 解析供应方参数(None, &环境, &凭据) else {
        eprintln!(
            "没找到凭据。写一个 ~/.config/v-people/credentials.toml，\
             或者 export MINIMAX_API_KEY。"
        );
        std::process::exit(2);
    };

    println!("端点：{}", 参数.端点);
    println!("模型：{}", 参数.模型);

    let 供应方 = v_people_desktop_lib::provider::建供应方(&参数, &环境);
    let 提示 = std::env::var("MINIMAX_PROMPT")
        .unwrap_or_else(|_| "用一句话说明什么是 SQLite 的 WAL 模式。".to_string());

    let 请求 = GenerationRequest {
        provider_id: 供应方.provider_id().to_string(),
        model_id: 参数.模型.clone(),
        system_prompt: "你是一个简洁的技术助手。".into(),
        user_prompt: 提示,
        context: Vec::new(),
        modality: Modality::Text,
        parameters: Default::default(),
    };

    // 嵌入也验一下：向量检索靠它。维度与模型名都从响应里读，不写死。
    let 嵌入 = 选嵌入模型(&环境, &凭据);
    match 嵌入.embed(&["逻辑解码把字节流还原成源程序".to_string()], vp_provider::embedding::嵌入用途::查询) {
        Ok(向量) => {
            let v = &向量[0];
            let 模长 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
            println!(
                "嵌入：供应方 {} 模型 {}，维度 {}，模长 {:.4}",
                嵌入.provider_id(),
                嵌入.model_id(),
                v.len(),
                模长
            );
        }
        Err(错误) => eprintln!("嵌入失败：{错误}"),
    }

    match 供应方.generate(&请求) {
        Ok(回应) => {
            println!("\n---\n{}\n---", 回应.content);
            if let Some(用量) = 回应.usage {
                println!(
                    "用量：输入 {} tok，输出 {} tok",
                    用量.input_tokens, 用量.output_tokens
                );
            }
            println!("模型标识：{}", 回应.model_version.unwrap_or_default());
        }
        Err(错误) => {
            eprintln!("调用失败：{错误}");
            std::process::exit(1);
        }
    }
}
