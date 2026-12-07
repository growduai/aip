//! 能力供应商适配器：LLM / TTS / 图像 / 视频。不定义人格。
//!
//! 依据 `docs/kernel.md` §8.1 约束 4：**Provider Adapter 不定义人格**。
//! 人格与提示模板由调用方拼好，适配器只负责按给定参数生成内容。
//! 适配器也不参与人格发布与治理，不依赖人格运行时。
//!
//! 本层不依赖任何具体供应商的实现细节：调用方只认 `ModelAdapter` 接口。

pub mod adapter;
pub mod embedding;
pub mod minimax;
pub mod mock;
pub mod nature;
pub mod openai;
pub mod rerank;
pub mod tts;

pub use adapter::{
    GenerationRequest, GenerationResponse, ModelAdapter, ModelDescriptor, ProviderError, Usage,
};
pub use embedding::{EmbeddingAdapter, LocalEmbedding, MiniMaxEmbedding, 嵌入用途};
pub use minimax::{MiniMaxProvider, MINIMAX_DEFAULT_MODEL_ID, MINIMAX_PROVIDER_ID};
pub use openai::{OpenAiProvider, LOCAL_PROVIDER_ID};
pub use rerank::{LocalRerank, MiniMaxRerank, RerankAdapter};
pub use tts::{
    MiniMaxTts, TtsAdapter, 配音结果, 配音请求, 音色配置, 选音色供应方按, 解十六进制,
    MINIMAX_TTS_PROVIDER_ID,
};
pub use nature::{供应方性质, 是远程};
pub use mock::{
    MockProvider, MOCK_AUDIO_MODEL_ID, MOCK_IMAGE_MODEL_ID, MOCK_MODEL_ID, MOCK_MODEL_VERSION,
    MOCK_PROVIDER_ID, MOCK_VIDEO_MODEL_ID,
};
