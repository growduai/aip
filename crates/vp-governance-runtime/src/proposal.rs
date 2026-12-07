//! 变更提案构建。
//!
//! 依据 `docs/kernel.md` §2.4.3 人格演化流程：反馈不能直接改已发布的人格，
//! 只能先变成一条提案，走完评测与审批才轮得到发布。
//!
//! 这里产出的是领域里的那一个 `ChangeProposal`——治理运行时不另造一套。

use vp_domain::feedback::{FeedbackCategory, FeedbackEvent, FeedbackOwner};
use vp_domain::governance::{ChangeProposal, ProposalError, ProposalOperation};

/// 提案构建错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum 提案构建错误 {
    #[error("反馈 {event_id} 归 {} 管，不进入人格提案", .owner.as_str())]
    反馈不归人格管 { event_id: String, owner: FeedbackOwner },

    #[error("提案缺少变更内容")]
    缺少变更内容,

    #[error(transparent)]
    提案不合法(#[from] ProposalError),
}

/// 按分类推荐要改的字段。
///
/// 只有归人格管的三类才有推荐：
/// 语气 → 表达层，立场 → 立场层，审美 → 审美层。
pub fn 推荐目标(category: FeedbackCategory) -> Option<&'static str> {
    match category {
        FeedbackCategory::Tone => Some("tone.preferences"),
        FeedbackCategory::Stance => Some("stance.values"),
        FeedbackCategory::Taste => Some("taste.aesthetic"),
        _ => None,
    }
}

/// 从一条反馈构建变更提案。
///
/// 只有归人格管的反馈能走这条路：事实类归知识、结构类归技能模板、
/// 合规类归治理、会话临时要求永不进提案（`docs/kernel.md` §2.4.2）。
pub fn 从反馈构建提案(
    反馈: &FeedbackEvent,
    proposal_id: impl Into<String>,
    target: impl Into<String>,
    operation: ProposalOperation,
    value: impl Into<String>,
    rationale: impl Into<String>,
) -> Result<ChangeProposal, 提案构建错误> {
    if !反馈.enters_persona_proposal() {
        return Err(提案构建错误::反馈不归人格管 {
            event_id: 反馈.event_id.clone(),
            owner: 反馈.owner,
        });
    }

    let mut 提案 = ChangeProposal::new(proposal_id, 反馈.person_id.clone(), target, operation)?;
    提案.set_value(value);
    // 证据指向那条反馈：提案要能说清「凭什么这么改」。
    提案.set_evidence(反馈.event_id.clone());
    提案.set_rationale(rationale);
    Ok(提案)
}

/// 从一条反馈直接生成提案：字段按反馈的分类推荐，变更内容取反馈原文。
///
/// **按反馈上已有的分类走，不重新判定。** 分类可能被人工纠正过
/// （`docs/ui.md` §4.7.4），再判一次会把人的纠正抹掉。
pub fn 从反馈生成提案(
    反馈: &FeedbackEvent,
    proposal_id: impl Into<String>,
    rationale: impl Into<String>,
) -> Result<ChangeProposal, 提案构建错误> {
    let 内容 = 反馈.edits.clone().ok_or(提案构建错误::缺少变更内容)?;
    let 目标 = 推荐目标(反馈.category).ok_or(提案构建错误::反馈不归人格管 {
        event_id: 反馈.event_id.clone(),
        owner: 反馈.owner,
    })?;

    从反馈构建提案(
        反馈,
        proposal_id,
        目标,
        ProposalOperation::Append,
        内容,
        rationale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use vp_domain::feedback::FeedbackSource;

    fn 反馈(category: FeedbackCategory, edits: Option<&str>) -> FeedbackEvent {
        let mut event = FeedbackEvent::new(
            "f-1",
            "v-people-growdu",
            "answer_edited",
            FeedbackSource::AnswerEdit,
            category,
        )
        .expect("创建反馈");
        event.edits = edits.map(|s| s.to_string());
        event
    }

    #[test]
    fn 只有归人格管的三类才有推荐字段() {
        assert_eq!(推荐目标(FeedbackCategory::Tone), Some("tone.preferences"));
        assert_eq!(推荐目标(FeedbackCategory::Stance), Some("stance.values"));
        assert_eq!(推荐目标(FeedbackCategory::Taste), Some("taste.aesthetic"));
        assert_eq!(推荐目标(FeedbackCategory::Fact), None);
        assert_eq!(推荐目标(FeedbackCategory::SessionPreference), None);
    }

    #[test]
    fn 不归人格管的反馈构建不出提案() {
        let 事实 = 反馈(FeedbackCategory::Fact, Some("说错了"));

        assert_eq!(
            从反馈构建提案(
                &事实,
                "p-1",
                "tone.preferences",
                ProposalOperation::Append,
                "x",
                "理由"
            )
            .unwrap_err(),
            提案构建错误::反馈不归人格管 {
                event_id: "f-1".to_string(),
                owner: FeedbackOwner::Knowledge,
            }
        );
    }

    #[test]
    fn 人工纠正过的分类按纠正后的走() {
        // 文本像在抱怨语气，但人已经把它纠正成事实类了：
        // 提案就该按事实类处理——事实类不进人格提案。
        let mut 事件 = 反馈(FeedbackCategory::Tone, Some("开头太啰嗦"));
        事件.correct_category(FeedbackCategory::Fact);

        let 结果 = 从反馈生成提案(&事件, "p-2", "理由");

        assert!(结果.is_err(), "纠正成事实类后不该再变成人格提案");
    }
}
