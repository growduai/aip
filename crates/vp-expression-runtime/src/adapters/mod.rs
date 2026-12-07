//! 模态适配器。
//!
//! 每个模态一个实现：把共享的内容中间层投影成这一模态的稿件，
//! 再把稿件渲染成这一模态的真文件。
//!
//! P3 只有文本；P5 起补上语音、图像与视频（`docs/kernel.md` §13.6）。

pub mod image;
pub mod text;
pub mod video;
pub mod voice;

pub use image::ImageAdapter;
pub use text::TextAdapter;
pub use video::VideoAdapter;
pub use voice::VoiceAdapter;
