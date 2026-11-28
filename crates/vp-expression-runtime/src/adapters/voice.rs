//! 语音模态适配器。
//!
//! 把口播稿合成成 WAV。音色与语速来自声音身份资产，
//! 授权过不了就不出活——声音资产是别人的东西，
//! 过期了、超范围了，不能照样播出去。

use vp_domain::artifact::Modality;
use vp_domain::content_ir::ContentIr;

use crate::runtime::{ExpressionError, ModalityAdapter, RenderContext};
use crate::wav::{合成语音, 语音参数};

/// 语音模态适配器。
#[derive(Debug, Clone, Copy)]
pub struct VoiceAdapter;

impl ModalityAdapter for VoiceAdapter {
    fn modality(&self) -> Modality {
        Modality::Audio
    }

    fn extension(&self) -> &'static str {
        "wav"
    }

    fn mime_type(&self) -> &'static str {
        "audio/wav"
    }

    fn project(&self, ir: Option<&ContentIr>) -> String {
        match ir {
            Some(ir) => 口播稿(ir),
            None => String::new(),
        }
    }

    fn render(
        &self,
        draft: &str,
        ir: Option<&ContentIr>,
        context: &RenderContext<'_>,
    ) -> Result<Vec<u8>, ExpressionError> {
        if ir.is_none() {
            return Err(ExpressionError::MissingIr(
                "语音模态要有共享的内容中间层：不然念的与写的不是一回事".into(),
            ));
        }

        let 声音 = context.assets.voice.as_ref().ok_or_else(|| {
            ExpressionError::License("语音模态没有声音身份资产，用的是谁的声音？".into())
        })?;

        // 授权先查：过期、超范围、没授权这个模态，都不许出活。
        声音
            .允许(Modality::Audio, context.now, context.scopes)
            .map_err(|e| ExpressionError::License(e.to_string()))?;

        let 参数 = 声音
            .声音参数()
            .ok_or_else(|| ExpressionError::Identity("声音资产里装的不是声音参数".into()))?;

        Ok(合成语音(
            draft,
            &语音参数 {
                基频: 参数.base_frequency,
                语速: 参数.speech_rate,
            },
        ))
    }
}

/// 口播稿：念标题、导语、每段的关键点和结论，不念整段正文。
///
/// 正文是给眼睛看的，念出来会又长又涩；关键点才是嘴上该说的话。
fn 口播稿(ir: &ContentIr) -> String {
    let mut 句: Vec<String> = Vec::new();

    if !ir.title.trim().is_empty() {
        句.push(ir.title.trim().to_string());
    }
    if !ir.summary.trim().is_empty() {
        句.push(ir.summary.trim().to_string());
    }
    for 段 in &ir.sections {
        for 点 in &段.key_points {
            if !点.trim().is_empty() {
                句.push(点.trim().to_string());
            }
        }
    }
    if !ir.conclusion.trim().is_empty() {
        句.push(ir.conclusion.trim().to_string());
    }

    句.join("。")
}
