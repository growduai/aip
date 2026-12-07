//! 反馈事件。
//!
//! 依据 `docs/kernel.md` §2.4.1、§2.4.2：反馈来源与反馈分类是两回事——
//! 来源记录「从哪来」，分类决定「归谁管」。两者在界面上也不能混为一谈：
//! 来源在反馈录入处选择，分类在反馈详情中展示与纠正。
//!
//! 分类枚举与数据库 `feedback_events.category` 的检查约束逐字一致，
//! 九个值一个都不能少：八个可治理的类别，加上永不进入人格提案的
//! `session_preference`（§2.4.2）。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 反馈来源（`docs/kernel.md` §2.4.1，七类）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackSource {
    /// 用户修改数字人回答。
    AnswerEdit,
    /// 用户对回答进行评价。
    AnswerRating,
    /// 用户修改创作产物。
    ArtifactEdit,
    /// 用户主动提出人格改进意见。
    UserSuggestion,
    /// 人格评测结果。
    Evaluation,
    /// 长期使用指标。
    UsageMetric,
    /// 数字人自省记录。
    SelfReflection,
}

impl FeedbackSource {
    /// 全部来源。
    pub fn all() -> [FeedbackSource; 7] {
        [
            FeedbackSource::AnswerEdit,
            FeedbackSource::AnswerRating,
            FeedbackSource::ArtifactEdit,
            FeedbackSource::UserSuggestion,
            FeedbackSource::Evaluation,
            FeedbackSource::UsageMetric,
            FeedbackSource::SelfReflection,
        ]
    }

    /// 来源的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            FeedbackSource::AnswerEdit => "answer_edit",
            FeedbackSource::AnswerRating => "answer_rating",
            FeedbackSource::ArtifactEdit => "artifact_edit",
            FeedbackSource::UserSuggestion => "user_suggestion",
            FeedbackSource::Evaluation => "evaluation",
            FeedbackSource::UsageMetric => "usage_metric",
            FeedbackSource::SelfReflection => "self_reflection",
        }
    }

    /// 解析来源字符串。
    pub fn parse(text: &str) -> Result<Self, FeedbackSourceParseError> {
        Self::all()
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| FeedbackSourceParseError(text.to_string()))
    }
}

impl std::str::FromStr for FeedbackSource {
    type Err = FeedbackSourceParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        FeedbackSource::parse(text)
    }
}

/// 来源字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的反馈来源：{0}")]
pub struct FeedbackSourceParseError(pub String);

/// 反馈分类（`docs/kernel.md` §2.4.2）。
///
/// 九个值与数据库检查约束逐字对应：八个可治理的类别，
/// 加上 `session_preference`——后者是会话里的临时要求，
/// **永不进入人格提案**。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackCategory {
    /// 事实错误，修正知识。
    Fact,
    /// 技术机制错误，修正知识。
    Technical,
    /// 检索策略或索引问题。
    Retrieval,
    /// 语气不合适。
    Tone,
    /// 判断原则不符合预期。
    Stance,
    /// 选题或审美偏好。
    Taste,
    /// 内容结构问题。
    Structural,
    /// 权限或合规问题。
    Compliance,
    /// 当前会话的临时要求。
    SessionPreference,
}

impl FeedbackCategory {
    /// 全部分类。
    pub fn all() -> [FeedbackCategory; 9] {
        [
            FeedbackCategory::Fact,
            FeedbackCategory::Technical,
            FeedbackCategory::Retrieval,
            FeedbackCategory::Tone,
            FeedbackCategory::Stance,
            FeedbackCategory::Taste,
            FeedbackCategory::Structural,
            FeedbackCategory::Compliance,
            FeedbackCategory::SessionPreference,
        ]
    }

    /// 分类的稳定标识，与数据库检查约束逐字对应。
    pub fn as_str(&self) -> &'static str {
        match self {
            FeedbackCategory::Fact => "fact",
            FeedbackCategory::Technical => "technical",
            FeedbackCategory::Retrieval => "retrieval",
            FeedbackCategory::Tone => "tone",
            FeedbackCategory::Stance => "stance",
            FeedbackCategory::Taste => "taste",
            FeedbackCategory::Structural => "structural",
            FeedbackCategory::Compliance => "compliance",
            FeedbackCategory::SessionPreference => "session_preference",
        }
    }

    /// 解析分类字符串。
    pub fn parse(text: &str) -> Result<Self, FeedbackCategoryParseError> {
        Self::all()
            .into_iter()
            .find(|c| c.as_str() == text)
            .ok_or_else(|| FeedbackCategoryParseError(text.to_string()))
    }

    /// 归属 owner（`docs/kernel.md` §2.4.2）。
    pub fn owner(&self) -> FeedbackOwner {
        match self {
            FeedbackCategory::Fact
            | FeedbackCategory::Technical
            | FeedbackCategory::Retrieval => FeedbackOwner::Knowledge,
            FeedbackCategory::Tone | FeedbackCategory::Stance | FeedbackCategory::Taste => {
                FeedbackOwner::Persona
            }
            FeedbackCategory::Structural => FeedbackOwner::SkillTemplate,
            FeedbackCategory::Compliance => FeedbackOwner::Governance,
            FeedbackCategory::SessionPreference => FeedbackOwner::Session,
        }
    }

    /// 是否可以进入人格提案。
    ///
    /// 只有语气、立场、审美三类归人格管，可以进提案；
    /// `session_preference` 是会话里的临时要求，**永不**进提案。
    pub fn enters_persona_proposal(&self) -> bool {
        matches!(
            self,
            FeedbackCategory::Tone | FeedbackCategory::Stance | FeedbackCategory::Taste
        )
    }
}

impl std::str::FromStr for FeedbackCategory {
    type Err = FeedbackCategoryParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        FeedbackCategory::parse(text)
    }
}

/// 分类字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的反馈分类：{0}")]
pub struct FeedbackCategoryParseError(pub String);

/// 反馈的归属 owner（`docs/kernel.md` §2.4.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackOwner {
    /// 知识与检索配置。
    Knowledge,
    /// 人格。
    Persona,
    /// 技能与模板。
    SkillTemplate,
    /// 治理。
    Governance,
    /// 会话。
    Session,
}

impl FeedbackOwner {
    /// 全部 owner。
    pub fn all() -> [FeedbackOwner; 5] {
        [
            FeedbackOwner::Knowledge,
            FeedbackOwner::Persona,
            FeedbackOwner::SkillTemplate,
            FeedbackOwner::Governance,
            FeedbackOwner::Session,
        ]
    }

    /// owner 的稳定标识，用于持久化。
    pub fn as_str(&self) -> &'static str {
        match self {
            FeedbackOwner::Knowledge => "knowledge",
            FeedbackOwner::Persona => "persona",
            FeedbackOwner::SkillTemplate => "skill_template",
            FeedbackOwner::Governance => "governance",
            FeedbackOwner::Session => "session",
        }
    }

    /// 解析 owner 字符串。
    pub fn parse(text: &str) -> Result<Self, FeedbackOwnerParseError> {
        Self::all()
            .into_iter()
            .find(|o| o.as_str() == text)
            .ok_or_else(|| FeedbackOwnerParseError(text.to_string()))
    }
}

impl std::str::FromStr for FeedbackOwner {
    type Err = FeedbackOwnerParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        FeedbackOwner::parse(text)
    }
}

/// owner 字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的反馈归属：{0}")]
pub struct FeedbackOwnerParseError(pub String);

/// 反馈事件参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FeedbackEventError {
    #[error("反馈事件缺少 event_id")]
    EmptyEventId,

    #[error("反馈事件缺少 person_id")]
    EmptyPersonId,

    #[error("反馈事件缺少事件类型")]
    EmptyEventType,
}

/// 一条反馈事件。
///
/// 反馈是人格进化的唯一入口：用户的修改与评价先落成反馈事件，
/// 再按分类决定归谁管（`docs/kernel.md` §2.4.3）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedbackEvent {
    pub event_id: String,
    pub person_id: String,
    /// 反馈来自哪次任务。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    /// 反馈来自哪个产物。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_id: Option<String>,
    /// 事件的具体类型（如 `answer_edited`）。
    pub event_type: String,
    /// 反馈分类：归谁管。
    pub category: FeedbackCategory,
    /// 反馈来源：从哪来。
    pub source: FeedbackSource,
    /// 归属 owner，由分类决定。
    pub owner: FeedbackOwner,
    /// 反馈发生时数字人用的是哪一版人格。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona_release_id: Option<String>,
    /// 涉及的模态。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modality: Option<String>,
    /// 原始证据：用户改了什么、说了什么。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edits: Option<String>,
    /// 改之前的草稿引用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft_ref: Option<String>,
    /// 改之后的终稿引用。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub final_ref: Option<String>,
    /// 谁提的这条反馈。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<String>,
    pub occurred_at: DateTime<Utc>,
}

impl FeedbackEvent {
    /// 记一条反馈。
    ///
    /// 归属 owner 由分类决定，不由调用方填：owner 与分类不一致，
    /// 反馈就会走错治理通路。
    pub fn new(
        event_id: impl Into<String>,
        person_id: impl Into<String>,
        event_type: impl Into<String>,
        source: FeedbackSource,
        category: FeedbackCategory,
    ) -> Result<Self, FeedbackEventError> {
        let event_id = event_id.into();
        let person_id = person_id.into();
        let event_type = event_type.into();

        if event_id.trim().is_empty() {
            return Err(FeedbackEventError::EmptyEventId);
        }
        if person_id.trim().is_empty() {
            return Err(FeedbackEventError::EmptyPersonId);
        }
        if event_type.trim().is_empty() {
            return Err(FeedbackEventError::EmptyEventType);
        }

        Ok(Self {
            event_id,
            person_id,
            task_id: None,
            artifact_id: None,
            event_type,
            category,
            source,
            owner: category.owner(),
            persona_release_id: None,
            modality: None,
            edits: None,
            draft_ref: None,
            final_ref: None,
            actor: None,
            occurred_at: Utc::now(),
        })
    }

    /// 人工纠正机器给出的分类。
    ///
    /// 机器分类只是初判，人可以改（`docs/kernel.md` §2.4.2）；
    /// 纠正之后 owner 跟着变，否则反馈会走错治理通路。
    /// 纠正动作本身要另记审计事件，不靠这里留痕。
    pub fn correct_category(&mut self, category: FeedbackCategory) {
        self.category = category;
        self.owner = category.owner();
    }

    /// 这条反馈能不能进入人格提案。
    pub fn enters_persona_proposal(&self) -> bool {
        self.category.enters_persona_proposal()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 分类标识与数据库检查约束逐字对应() {
        // `feedback_events.category` 的 CHECK 约束里就是这九个值。
        let 约束 = [
            "fact",
            "technical",
            "retrieval",
            "tone",
            "stance",
            "taste",
            "structural",
            "compliance",
            "session_preference",
        ];
        let 实际: Vec<&str> = FeedbackCategory::all().iter().map(|c| c.as_str()).collect();
        assert_eq!(实际, 约束);
    }

    #[test]
    fn 来源标识互不重复且可以往返() {
        // 这七个标识是跨文档契约：前端按同一套名字解析。
        let 期望 = [
            "answer_edit",
            "answer_rating",
            "artifact_edit",
            "user_suggestion",
            "evaluation",
            "usage_metric",
            "self_reflection",
        ];
        let 实际: Vec<&str> = FeedbackSource::all().iter().map(|s| s.as_str()).collect();
        assert_eq!(实际, 期望);

        let mut seen = std::collections::BTreeSet::new();
        for source in FeedbackSource::all() {
            assert!(seen.insert(source.as_str()), "来源标识重复");
            assert_eq!(FeedbackSource::parse(source.as_str()).unwrap(), source);
        }
        assert!(FeedbackSource::parse("不存在的来源").is_err());
    }

    #[test]
    fn 分类可以按字符串往返() {
        for category in FeedbackCategory::all() {
            assert_eq!(FeedbackCategory::parse(category.as_str()).unwrap(), category);
        }
        assert!(FeedbackCategory::parse("robot").is_err());
    }

    #[test]
    fn 只有语气立场审美三类进入人格提案() {
        let 可进: Vec<&str> = FeedbackCategory::all()
            .iter()
            .filter(|c| c.enters_persona_proposal())
            .map(|c| c.as_str())
            .collect();
        assert_eq!(可进, vec!["tone", "stance", "taste"]);
    }

    #[test]
    fn 会话临时要求永不进入人格提案() {
        // docs/kernel.md §2.4.2：session_preference 永不进入人格提案。
        assert!(!FeedbackCategory::SessionPreference.enters_persona_proposal());
        assert_eq!(
            FeedbackCategory::SessionPreference.owner(),
            FeedbackOwner::Session
        );
    }

    #[test]
    fn owner跟着分类走() {
        assert_eq!(FeedbackCategory::Fact.owner(), FeedbackOwner::Knowledge);
        assert_eq!(FeedbackCategory::Technical.owner(), FeedbackOwner::Knowledge);
        assert_eq!(FeedbackCategory::Retrieval.owner(), FeedbackOwner::Knowledge);
        assert_eq!(FeedbackCategory::Tone.owner(), FeedbackOwner::Persona);
        assert_eq!(FeedbackCategory::Structural.owner(), FeedbackOwner::SkillTemplate);
        assert_eq!(FeedbackCategory::Compliance.owner(), FeedbackOwner::Governance);
    }

    #[test]
    fn owner可以按字符串往返() {
        for owner in FeedbackOwner::all() {
            assert_eq!(FeedbackOwner::parse(owner.as_str()).unwrap(), owner);
        }
        assert!(FeedbackOwner::parse("不存在的归属").is_err());
    }

    #[test]
    fn 反馈事件的归属由分类决定() {
        let event = FeedbackEvent::new(
            "f-1",
            "p-1",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            FeedbackCategory::Tone,
        )
        .unwrap();

        assert_eq!(event.owner, FeedbackOwner::Persona);
        assert!(event.enters_persona_proposal());
    }

    #[test]
    fn 人工纠正分类后归属跟着变() {
        let mut event = FeedbackEvent::new(
            "f-1",
            "p-1",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            FeedbackCategory::Tone,
        )
        .unwrap();

        event.correct_category(FeedbackCategory::Fact);

        assert_eq!(event.category, FeedbackCategory::Fact);
        assert_eq!(event.owner, FeedbackOwner::Knowledge);
        assert!(!event.enters_persona_proposal());
    }

    #[test]
    fn 反馈事件缺项时被拒绝() {
        assert_eq!(
            FeedbackEvent::new(
                "",
                "p-1",
                "answer_edited",
                FeedbackSource::AnswerEdit,
                FeedbackCategory::Tone
            )
            .unwrap_err(),
            FeedbackEventError::EmptyEventId
        );
        assert_eq!(
            FeedbackEvent::new(
                "f-1",
                " ",
                "answer_edited",
                FeedbackSource::AnswerEdit,
                FeedbackCategory::Tone
            )
            .unwrap_err(),
            FeedbackEventError::EmptyPersonId
        );
        assert_eq!(
            FeedbackEvent::new(
                "f-1",
                "p-1",
                "  ",
                FeedbackSource::AnswerEdit,
                FeedbackCategory::Tone
            )
            .unwrap_err(),
            FeedbackEventError::EmptyEventType
        );
    }
}
