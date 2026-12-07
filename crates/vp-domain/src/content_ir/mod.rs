//! Content IR：模态无关的语义中间层。
//!
//! 依据 `docs/kernel.md` §2.10：它是文章、口播、视频脚本等表达器的共同输入，
//! 用来保证多模态一致性——同一份语义，模态之间不各说各话。
//!
//! **IR 只说「说什么」，不说「怎么说」。** 语气、音色、视觉风格这些属于
//! 人格与身份资产，由适配器在渲染时投影进来；IR 里不放，
//! 否则换个声音就得重写一遍语义。
//!
//! P5 落地。P0–P4 单模态先行，`artifacts.content_ir_id` 列一直空着。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use crate::artifact::KnowledgeClaimRef;

/// 内容中间层不合法。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum IrError {
    /// 缺少标识。
    #[error("内容中间层缺少标识")]
    MissingId,

    /// 缺少标题。
    #[error("内容中间层缺少标题")]
    MissingTitle,

    /// 既没有导语也没有段落：什么都没有的内容不算内容。
    #[error("内容中间层既没有导语也没有段落")]
    Empty,

    /// 某个段落是空的。
    #[error("段落内容为空：{0}")]
    EmptySection(String),
}

/// 一段内容。
///
/// 段落是 IR 的骨架：文章拿它当章节，口播拿它当要点，
/// 视频拿它当分镜——同一份段落，三种投影。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IrSection {
    /// 小节标题。
    pub heading: String,
    /// 小节正文。
    pub body: String,
    /// 关键点：口播提纲与分镜卡片用得上。
    pub key_points: Vec<String>,
}

impl IrSection {
    /// 建一段内容。
    pub fn new(
        heading: impl Into<String>,
        body: impl Into<String>,
        key_points: Vec<String>,
    ) -> Self {
        Self {
            heading: heading.into(),
            body: body.into(),
            key_points,
        }
    }

    /// 这一段是不是空的。
    fn 空的(&self) -> bool {
        self.heading.trim().is_empty() && self.body.trim().is_empty()
    }
}

/// 内容中间层。
///
/// 它是**模态无关**的：文章、口播、视频都从它出发。
/// 产物通过 `content_ir_id` 指回它，这样「这几个产物说的是同一件事」
/// 这件事在库里查得到。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentIr {
    /// 内容中间层标识。
    pub ir_id: String,
    /// 标题。
    pub title: String,
    /// 导语：开场白，也是口播的第一句。
    pub summary: String,
    /// 段落。
    pub sections: Vec<IrSection>,
    /// 收束：文章的结尾、口播的最后一句。
    pub conclusion: String,
    /// 引用到的知识条目。
    pub claims: Vec<KnowledgeClaimRef>,
    /// 生成时固定的人格版本。
    pub persona_release_id: Option<String>,
    /// 生成时固定的知识快照。
    pub knowledge_snapshot_id: Option<String>,
    /// 生成时刻。
    pub created_at: DateTime<Utc>,
}

impl ContentIr {
    /// 建一份内容中间层。
    ///
    /// 建得出来才算合法：空标题、空段落都不放过。
    pub fn new(
        ir_id: impl Into<String>,
        title: impl Into<String>,
        summary: impl Into<String>,
        sections: Vec<IrSection>,
        conclusion: impl Into<String>,
    ) -> Result<Self, IrError> {
        let ir = Self {
            ir_id: ir_id.into(),
            title: title.into(),
            summary: summary.into(),
            sections,
            conclusion: conclusion.into(),
            claims: Vec::new(),
            persona_release_id: None,
            knowledge_snapshot_id: None,
            created_at: Utc::now(),
        };
        ir.校验()?;
        Ok(ir)
    }

    /// 校验这份内容中间层合不合格。
    pub fn 校验(&self) -> Result<(), IrError> {
        if self.ir_id.trim().is_empty() {
            return Err(IrError::MissingId);
        }
        if self.title.trim().is_empty() {
            return Err(IrError::MissingTitle);
        }
        if self.summary.trim().is_empty() && self.sections.is_empty() {
            return Err(IrError::Empty);
        }
        for 段 in &self.sections {
            if 段.空的() {
                return Err(IrError::EmptySection(段.heading.clone()));
            }
        }
        Ok(())
    }

    /// 记上引用的知识条目。
    pub fn 记引用(mut self, claims: Vec<KnowledgeClaimRef>) -> Self {
        self.claims = claims;
        self
    }

    /// 记上生成时冻结的人格版本与知识快照。
    pub fn 记上下文(
        mut self,
        persona_release_id: Option<String>,
        knowledge_snapshot_id: Option<String>,
    ) -> Self {
        self.persona_release_id = persona_release_id;
        self.knowledge_snapshot_id = knowledge_snapshot_id;
        self
    }

    /// 全文：标题、导语、段落、结论按顺序拼起来。
    ///
    /// 文章适配器直接用它落盘；口播与视频从这里再投影。
    pub fn 全文(&self) -> String {
        let mut 片段: Vec<String> = Vec::new();
        if !self.title.trim().is_empty() {
            片段.push(self.title.trim().to_string());
        }
        if !self.summary.trim().is_empty() {
            片段.push(self.summary.trim().to_string());
        }
        for 段 in &self.sections {
            if !段.heading.trim().is_empty() {
                片段.push(format!("## {}", 段.heading.trim()));
            }
            if !段.body.trim().is_empty() {
                片段.push(段.body.trim().to_string());
            }
            for 点 in &段.key_points {
                if !点.trim().is_empty() {
                    片段.push(format!("- {}", 点.trim()));
                }
            }
        }
        if !self.conclusion.trim().is_empty() {
            片段.push(self.conclusion.trim().to_string());
        }
        片段.join("\n\n")
    }

    /// 全部关键点的数量。
    pub fn 要点总数(&self) -> usize {
        self.sections.iter().map(|段| 段.key_points.len()).sum()
    }
}
