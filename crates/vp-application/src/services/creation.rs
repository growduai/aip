//! 创作：身份导出、骨架生成与三步编排。
//!
//! 这一层是「平台自己的创作能力」——它不 import 任何引擎仓的代码，
//! 只调它们的 CLI、读它们的文件（设计的 §5.3）。

pub mod identity_export;
pub mod skeleton_writer;

#[cfg(test)]
pub(crate) mod test_support;
