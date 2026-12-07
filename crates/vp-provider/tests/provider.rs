//! 模型适配器与本地 mock 供应方的行为测试。
//!
//! 依据 `docs/kernel.md` §8.1 约束 4：Provider Adapter 不定义人格。
//! 依据 §2.3.3：模型供应方、模型标识、模型版本与模型参数都要能记录下来。

use std::collections::BTreeMap;

use vp_domain::artifact::Modality;
use vp_provider::{
    GenerationRequest, MockProvider, ModelAdapter, ProviderError, MOCK_AUDIO_MODEL_ID,
    MOCK_IMAGE_MODEL_ID, MOCK_MODEL_ID, MOCK_PROVIDER_ID, MOCK_VIDEO_MODEL_ID,
};

fn 请求() -> GenerationRequest {
    GenerationRequest {
        provider_id: MOCK_PROVIDER_ID.to_string(),
        model_id: MOCK_MODEL_ID.to_string(),
        system_prompt: "你是 Growdu，技术型数字人。".to_string(),
        user_prompt: "逻辑解码怎么用？".to_string(),
        context: vec!["知识片段：逻辑解码把字节流还原成源程序。".to_string()],
        modality: Modality::Text,
        parameters: BTreeMap::new(),
    }
}

#[test]
fn mock供应方有自己的标识与模型() {
    let provider = MockProvider::new();
    assert_eq!(provider.provider_id(), "local");

    let 模型列表 = provider.models();
    assert_eq!(模型列表.len(), 4);
    assert_eq!(模型列表[0].model_id, MOCK_MODEL_ID);
    assert_eq!(模型列表[0].model_version.as_deref(), Some("1.0.0"));
    assert_eq!(模型列表[0].modalities, vec![Modality::Text]);

    // P5 起四种表达模态各有各的模型：产物要记清楚是哪一个模型出的。
    let 标识: Vec<&str> = 模型列表.iter().map(|m| m.model_id.as_str()).collect();
    assert!(标识.contains(&MOCK_AUDIO_MODEL_ID));
    assert!(标识.contains(&MOCK_IMAGE_MODEL_ID));
    assert!(标识.contains(&MOCK_VIDEO_MODEL_ID));
}

#[test]
fn mock支持四种表达模态() {
    let provider = MockProvider::new();
    assert!(provider.supports(Modality::Text));
    assert!(provider.supports(Modality::Audio));
    assert!(provider.supports(Modality::Image));
    assert!(provider.supports(Modality::Video));
    assert!(!provider.supports(Modality::Document));
}

#[test]
fn 非文本模态只回稿件() {
    let provider = MockProvider::new();

    let mut request = 请求();
    request.modality = Modality::Audio;
    request.model_id = MOCK_AUDIO_MODEL_ID.to_string();

    let 响应 = provider.generate(&request).expect("生成应当成功");
    assert_eq!(响应.content.trim(), request.user_prompt.trim());
    assert!(
        !响应.content.contains("你是 Growdu"),
        "人格提示不进稿件：真实供应方收的是稿件，不是人格提示"
    );
}

#[test]
fn 生成结果包含系统提示用户输入与上下文() {
    let provider = MockProvider::new();

    let 响应 = provider.generate(&请求()).expect("生成应当成功");
    assert!(响应.content.contains("你是 Growdu"), "系统提示要在里面");
    assert!(响应.content.contains("逻辑解码怎么用？"), "用户输入要在里面");
    assert!(
        响应.content.contains("逻辑解码把字节流还原成源程序"),
        "上下文要在里面"
    );

    let 系统位置 = 响应.content.find("你是 Growdu").expect("系统提示存在");
    let 输入位置 = 响应.content.find("逻辑解码怎么用？").expect("用户输入存在");
    assert!(系统位置 < 输入位置, "系统提示要在用户输入前面");
}

#[test]
fn 生成结果可复现() {
    let provider = MockProvider::new();

    let 一 = provider.generate(&请求()).expect("生成应当成功");
    let 二 = provider.generate(&请求()).expect("生成应当成功");
    assert_eq!(一, 二, "同样的请求必须得到同样的结果");
}

#[test]
fn 生成结果带模型版本与用量() {
    let provider = MockProvider::new();

    let 响应 = provider.generate(&请求()).expect("生成应当成功");
    assert_eq!(响应.model_version.as_deref(), Some("1.0.0"));
    let 用量 = 响应.usage.expect("用量要记录下来");
    assert!(用量.input_tokens > 0);
    assert!(用量.output_tokens > 0);
}

#[test]
fn 不支持的模态明确报错() {
    let provider = MockProvider::new();

    let mut request = 请求();
    // 文档模态不在四种表达模态里：mock 不接。
    request.modality = Modality::Document;

    let 结果 = provider.generate(&request);
    assert!(matches!(结果, Err(ProviderError::UnsupportedModality(_))));
}

#[test]
fn 缺供应方标识的请求被拒绝() {
    let provider = MockProvider::new();

    let mut request = 请求();
    request.provider_id = String::new();

    let 结果 = provider.generate(&request);
    assert!(matches!(结果, Err(ProviderError::InvalidRequest(_))));
}

#[test]
fn 空的用户输入被拒绝() {
    let provider = MockProvider::new();

    let mut request = 请求();
    request.user_prompt = "   ".to_string();

    let 结果 = provider.generate(&request);
    assert!(matches!(结果, Err(ProviderError::InvalidRequest(_))));
}

#[test]
fn 缺模型标识的请求被拒绝() {
    let provider = MockProvider::new();

    let mut request = 请求();
    request.model_id = String::new();

    let 结果 = provider.generate(&request);
    assert!(matches!(结果, Err(ProviderError::InvalidRequest(_))));
}

#[test]
fn 空上下文不产生多余空行() {
    let provider = MockProvider::new();

    let mut request = 请求();
    request.system_prompt = String::new();
    request.context = vec!["  ".to_string()];

    let 响应 = provider.generate(&request).expect("生成应当成功");
    assert_eq!(响应.content, "逻辑解码怎么用？");
}

#[test]
fn 模型参数不改变生成路径() {
    let provider = MockProvider::new();

    let mut request = 请求();
    request
        .parameters
        .insert("temperature".to_string(), "0.7".to_string());

    let 响应 = provider.generate(&request).expect("生成应当成功");
    assert!(响应.content.contains("逻辑解码怎么用？"));
}
