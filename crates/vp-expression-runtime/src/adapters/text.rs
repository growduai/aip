//! 文本模态适配器。
//!
//! 文本是 P3 就有的模态（`docs/kernel.md` §13.4）。P5 起它多了一件事：
//! 把共享的内容中间层投进稿件要求里，让文本与口播、视频说的是同一份语义。

use vp_domain::artifact::Modality;
use vp_domain::content_ir::ContentIr;

use crate::runtime::{ExpressionError, ModalityAdapter, RenderContext};

/// 文本模态适配器。
#[derive(Debug, Clone, Copy)]
pub struct TextAdapter;

impl ModalityAdapter for TextAdapter {
    fn modality(&self) -> Modality {
        Modality::Text
    }

    fn extension(&self) -> &'static str {
        "md"
    }

    fn mime_type(&self) -> &'static str {
        "text/markdown"
    }

    fn project(&self, ir: Option<&ContentIr>) -> String {
        match ir {
            Some(ir) => ir.全文(),
            None => String::new(),
        }
    }

    fn render(
        &self,
        draft: &str,
        _ir: Option<&ContentIr>,
        _context: &RenderContext<'_>,
    ) -> Result<Vec<u8>, ExpressionError> {
        Ok(draft.as_bytes().to_vec())
    }
}
