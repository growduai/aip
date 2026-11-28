//! 本地 mock 供应方。
//!
//! 不联网、不花钱、结果可复现：同样的请求永远得到同样的输出。
//!
//! 它的用途是让整条任务链路能在本机跑通——P3 的验收要求
//! 「数字人能够完成一项多步骤任务」，这不能靠远程模型来证明，
//! 因为远程模型既不稳定又会把本地资料发出去。
//!
//! mock 同样遵守「不定义人格」：它只把调用方拼好的系统提示、
//! 用户输入与上下文原样组合起来，不添加任何自己的风格设定。

use vp_domain::artifact::Modality;

use crate::adapter::{
    GenerationRequest, GenerationResponse, ModelAdapter, ModelDescriptor, ProviderError, Usage,
};

/// 本地 mock 供应方的供应方标识。
pub const MOCK_PROVIDER_ID: &str = "local";

/// 本地 mock 供应方的文本模型标识。
pub const MOCK_MODEL_ID: &str = "mock-text";

/// 本地 mock 供应方的语音模型标识。
pub const MOCK_AUDIO_MODEL_ID: &str = "mock-audio";

/// 本地 mock 供应方的图像模型标识。
pub const MOCK_IMAGE_MODEL_ID: &str = "mock-image";

/// 本地 mock 供应方的视频模型标识。
pub const MOCK_VIDEO_MODEL_ID: &str = "mock-video";

/// 本地 mock 供应方的模型版本。
pub const MOCK_MODEL_VERSION: &str = "1.0.0";

/// 本地 mock 供应方。
#[derive(Debug, Clone)]
pub struct MockProvider {
    provider_id: String,
}

impl MockProvider {
    /// 建一个 mock 供应方。
    pub fn new() -> Self {
        Self {
            provider_id: MOCK_PROVIDER_ID.to_string(),
        }
    }
}

impl Default for MockProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl ModelAdapter for MockProvider {
    fn provider_id(&self) -> &str {
        &self.provider_id
    }

    fn models(&self) -> Vec<ModelDescriptor> {
        vec![
            ModelDescriptor {
                model_id: MOCK_MODEL_ID.to_string(),
                model_version: Some(MOCK_MODEL_VERSION.to_string()),
                modalities: vec![Modality::Text],
            },
            ModelDescriptor {
                model_id: MOCK_AUDIO_MODEL_ID.to_string(),
                model_version: Some(MOCK_MODEL_VERSION.to_string()),
                modalities: vec![Modality::Audio],
            },
            ModelDescriptor {
                model_id: MOCK_IMAGE_MODEL_ID.to_string(),
                model_version: Some(MOCK_MODEL_VERSION.to_string()),
                modalities: vec![Modality::Image],
            },
            ModelDescriptor {
                model_id: MOCK_VIDEO_MODEL_ID.to_string(),
                model_version: Some(MOCK_MODEL_VERSION.to_string()),
                modalities: vec![Modality::Video],
            },
        ]
    }

    fn supports(&self, modality: Modality) -> bool {
        matches!(
            modality,
            Modality::Text | Modality::Audio | Modality::Image | Modality::Video
        )
    }

    fn generate(&self, request: &GenerationRequest) -> Result<GenerationResponse, ProviderError> {
        request.validate()?;
        if !self.supports(request.modality) {
            return Err(ProviderError::UnsupportedModality(request.modality.as_str().into()));
        }

        // 内容按固定顺序拼装：同样的输入必然得到同样的输出。
        //
        // **非文本模态只回稿件。** 语音、图像、视频的供应方收的是
        // 一份稿件（要念的话、要画的画面），不是一段人格提示——
        // 真实供应方也是这样。把人格提示塞进稿件里，
        // 数字人开口就会先把自己的设定念一遍。
        let mut parts: Vec<&str> = Vec::new();
        if request.modality == Modality::Text && !request.system_prompt.trim().is_empty() {
            parts.push(request.system_prompt.trim());
        }
        parts.push(request.user_prompt.trim());
        if request.modality == Modality::Text {
            for 片段 in &request.context {
                let 片段 = 片段.trim();
                if !片段.is_empty() {
                    parts.push(片段);
                }
            }
        }
        let content = parts.join("\n");
        let output_tokens = content.chars().count() as u32;

        Ok(GenerationResponse {
            content,
            model_version: Some(MOCK_MODEL_VERSION.to_string()),
            usage: Some(Usage {
                input_tokens: 请求字符数(request),
                output_tokens,
            }),
        })
    }
}

/// 粗略估算请求的输入规模：本地 mock 没有分词器，
/// 只能按字符数报，够用来验证「用量被记录下来了」。
fn 请求字符数(request: &GenerationRequest) -> u32 {
    let mut 总数 = request.user_prompt.chars().count();
    总数 += request.system_prompt.chars().count();
    for 片段 in &request.context {
        总数 += 片段.chars().count();
    }
    总数 as u32
}
