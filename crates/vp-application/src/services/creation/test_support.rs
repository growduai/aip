//! 测试辅助：假模型与 JSON 夹具。
//!
//! **Task 10 与 Task 11 共用这一份**。
//! 这个模块只在测试里编译（`#[cfg(test)] pub(crate) mod test_support;`），
//! 但同一个 crate 的单元测试构建里**全 crate 可见**——三条通道的测试都能用。

use vp_domain::artifact::Modality;
use vp_provider::adapter::{
    GenerationRequest, GenerationResponse, ModelAdapter, ModelDescriptor, ProviderError,
};

/// 一个只吐固定文本的假模型。
#[derive(Debug)]
pub(crate) struct 假模型(pub String);

impl ModelAdapter for 假模型 {
    fn provider_id(&self) -> &str {
        "fake"
    }
    fn models(&self) -> Vec<ModelDescriptor> {
        Vec::new()
    }
    fn supports(&self, _modality: Modality) -> bool {
        true
    }
    fn generate(&self, _request: &GenerationRequest) -> Result<GenerationResponse, ProviderError> {
        Ok(GenerationResponse {
            content: self.0.clone(),
            model_version: None,
            usage: None,
        })
    }
}

/// 一个**调不通**的假模型：每次 `generate` 都失败。
///
/// 用来钉「模型这一趟没成」那条路——
/// 模型调不通与模型给的东西不对，**处置完全不同**，报错不许混成一句。
#[derive(Debug)]
pub(crate) struct 调不通的模型;

impl ModelAdapter for 调不通的模型 {
    fn provider_id(&self) -> &str {
        "fake"
    }
    fn models(&self) -> Vec<ModelDescriptor> {
        Vec::new()
    }
    fn supports(&self, _modality: Modality) -> bool {
        true
    }
    fn generate(&self, _request: &GenerationRequest) -> Result<GenerationResponse, ProviderError> {
        Err(ProviderError::Failed("假模型故意调不通".into()))
    }
}

/// 一份字段齐全的骨架 JSON（**模型给的那一份**）。
///
/// 形状与 Task 3 的夹具 `骨架文本` 逐字一致：字段名、`role` 的枚举值、
/// `visual.kind` 的枚举值、`subtitles` 的数组形状都对得上。
///
/// `source` 与 `episode` **故意给错**：这两个字段以平台算出来的为准，
/// 模型给什么值都不算数（`骨架::定路径`）。
pub(crate) fn 骨架json() -> String {
    r#"{
      "source": "模型自己猜的母稿.md",
      "episode": "模型自己猜的期",
      "title": "一篇文章",
      "segments": [
        {"id": "s01", "role": "hook",
         "narration": ["今天讲一个内核里的事。"],
         "subtitles": ["今天讲一个内核里的事"],
         "visual": {"kind": "scene", "renderer": "pyv.generic.gen_scene", "params": {}}}
      ]
    }"#
    .to_string()
}

/// 写母稿通道的模型输出。
///
/// 形状照写母稿通道定的那份：`分类` / `标题` / `描述` / `正文`。
pub(crate) fn 草稿json() -> String {
    r#"{"分类":"技术","标题":"行锁是怎么回事","描述":"讲清行锁","正文":"行锁是……"}"#.to_string()
}

/// 同一份骨架，但字幕那一行是 **15 个全角字**（宽 15.0）。
///
/// 宽度口径照 Task 3 的 `显示宽度`：**全角算 1、半角算 0.5**
/// （与 aiv 的 `pyv/timeline.py` 的 `char_width` 同一个口径）。
/// 「夹具不追求内容完整只追求格式对」正好 15 个全角字，宽 15.0 > 14。
pub(crate) fn 宽骨架json() -> String {
    r#"{
      "source": "模型自己猜的母稿.md",
      "episode": "模型自己猜的期",
      "title": "一篇文章",
      "segments": [
        {"id": "s01", "role": "hook",
         "narration": ["夹具不追求内容完整只追求格式对。"],
         "subtitles": ["夹具不追求内容完整只追求格式对"],
         "visual": {"kind": "scene", "renderer": "pyv.generic.gen_scene", "params": {}}}
      ]
    }"#
    .to_string()
}
