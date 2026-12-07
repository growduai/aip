//! 知识运行时：导入、解析、切块、索引、检索、来源追踪。
//!
//! 依据 `docs/kernel.md` §2.7：知识运行时负责导入流水线与分层核验。
//! 它**不负责**调用模型做语义核验（L2 默认关闭）、不做向量检索，
//! 也不直接依赖具体存储实现（`docs/kernel.md` §8.1 约束 3）。

pub mod checks;
pub mod chunk;
pub mod parser;
pub mod runtime;
pub mod text;

pub use checks::{deterministic_checks, structural_checks, SourceDigest, PLACEHOLDER_TYPES};
pub use chunk::{chunk_text, ChunkOptions, TextChunk, MAX_CHUNK_CHARS, TARGET_CHUNK_CHARS};
pub use parser::{parse_bytes, DocumentFormat, ParseError, ParsedDocument};
pub use runtime::{ImportOutcome, ImportRequest, KnowledgeError, KnowledgeRuntime};
pub use text::clean_text;
