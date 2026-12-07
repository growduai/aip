//! 候选人格构建。
//!
//! 依据 `docs/kernel.md` §4.6：治理运行时负责候选人格构建。
//! 提案不能直接改已发布的人格——先把提案应用到契约上得到**候选**，
//! 候选过了评测与门禁才轮得到发布。

use vp_domain::governance::{ChangeProposal, ProposalOperation};
use vp_domain::persona::{ContractField, PersonaContract};

/// 候选人格构建错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum 候选构建错误 {
    #[error("提案的目标字段 {target} 认不出来")]
    字段认不出来 { target: String },

    #[error("字段 {field:?} 不支持 {operation:?} 改写")]
    不支持改写 { field: ContractField, operation: ProposalOperation },

    #[error("字段 {field:?} 的变更内容格式不合法：{reason}")]
    内容不合法 { field: ContractField, reason: String },
}

/// 把提案应用到人格契约上，得到候选人格。
///
/// 变更内容的写法随字段类型而变：
///
/// - 单值文本字段：直接是新的文本。
/// - 列表字段：整体替换时给一个 JSON 数组，追加或去掉时给一项文本。
/// - 映射字段：整体替换时给一个 JSON 对象。
///
/// 认不出来的字段路径一律拒绝：认不出来就没有等级，
/// 而没有等级的变更不该被放行（`docs/kernel.md` §2.1.2）。
pub fn 构建候选人格(
    契约: &PersonaContract,
    提案: &ChangeProposal,
) -> Result<PersonaContract, 候选构建错误> {
    let 字段 = ContractField::of_target(&提案.target).ok_or_else(|| {
        候选构建错误::字段认不出来 {
            target: 提案.target.clone(),
        }
    })?;

    let 内容 = 提案.value.as_deref().ok_or_else(|| 候选构建错误::内容不合法 {
        field: 字段,
        reason: "提案没有变更内容".to_string(),
    })?;

    let mut 候选 = 契约.clone();
    应用(&mut 候选, 字段, 提案.operation, 内容)?;
    Ok(候选)
}

/// 把一次改写应用到候选契约上。
fn 应用(
    候选: &mut PersonaContract,
    字段: ContractField,
    操作: ProposalOperation,
    内容: &str,
) -> Result<(), 候选构建错误> {
    match 字段 {
        // —— 单值文本字段 ——
        ContractField::IdentityDisplayName => {
            设文本(&mut 候选.identity.display_name, 操作, 内容, 字段)
        }
        ContractField::IdentityPositioning => {
            设文本(&mut 候选.identity.positioning, 操作, 内容, 字段)
        }
        ContractField::ToneLanguage => 设文本(&mut 候选.tone.language, 操作, 内容, 字段),

        // —— 可选文本字段 ——
        ContractField::IdentityBackground => {
            设可选文本(&mut 候选.identity.background, 操作, 内容, 字段)
        }
        ContractField::ToneOutputFormat => {
            设可选文本(&mut 候选.tone.output_format, 操作, 内容, 字段)
        }
        ContractField::StanceUncertaintyPolicy => {
            设可选文本(&mut 候选.stance.uncertainty_policy, 操作, 内容, 字段)
        }

        // —— 列表字段 ——
        ContractField::IdentityAudience => {
            设列表(&mut 候选.identity.audience, 操作, 内容, 字段)
        }
        ContractField::IdentityRedlines => {
            设列表(&mut 候选.identity.redlines, 操作, 内容, 字段)
        }
        ContractField::ToneStyle => 设列表(&mut 候选.tone.style, 操作, 内容, 字段),
        ContractField::TonePreferences => {
            设列表(&mut 候选.tone.preferences, 操作, 内容, 字段)
        }
        ContractField::ToneForbiddenPhrases => {
            设列表(&mut 候选.tone.forbidden_phrases, 操作, 内容, 字段)
        }
        ContractField::StanceTraits => 设列表(&mut 候选.stance.traits, 操作, 内容, 字段),
        ContractField::StanceTemperament => {
            设列表(&mut 候选.stance.temperament, 操作, 内容, 字段)
        }
        ContractField::StanceValues => 设列表(&mut 候选.stance.values, 操作, 内容, 字段),
        ContractField::StancePrinciples => {
            设列表(&mut 候选.stance.principles, 操作, 内容, 字段)
        }
        ContractField::StanceDecisionRules => {
            设列表(&mut 候选.stance.decision_rules, 操作, 内容, 字段)
        }
        ContractField::StanceAllowedBehaviors => {
            设列表(&mut 候选.stance.allowed_behaviors, 操作, 内容, 字段)
        }
        ContractField::StanceForbiddenBehaviors => {
            设列表(&mut 候选.stance.forbidden_behaviors, 操作, 内容, 字段)
        }
        ContractField::StanceSafetyConstraints => {
            设列表(&mut 候选.stance.safety_constraints, 操作, 内容, 字段)
        }
        ContractField::TasteTopics => 设列表(&mut 候选.taste.topics, 操作, 内容, 字段),
        ContractField::TasteFormats => 设列表(&mut 候选.taste.formats, 操作, 内容, 字段),
        ContractField::TasteAesthetic => {
            设列表(&mut 候选.taste.aesthetic, 操作, 内容, 字段)
        }
        ContractField::TastePreferredModels => {
            设列表(&mut 候选.taste.preferred_models, 操作, 内容, 字段)
        }
        ContractField::TastePreferredTools => {
            设列表(&mut 候选.taste.preferred_tools, 操作, 内容, 字段)
        }

        // —— 映射字段 ——
        // 映射没有「追加一项」这种自然写法：改写只能整体替换。
        ContractField::ToneVocabulary => 设映射(&mut 候选.tone.vocabulary, 操作, 内容, 字段),
        ContractField::TasteModalityPreferences => {
            设映射(&mut 候选.taste.modality_preferences, 操作, 内容, 字段)
        }
    }
}

/// 单值文本字段：只能整体替换。
fn 设文本(
    目标: &mut String,
    操作: ProposalOperation,
    内容: &str,
    字段: ContractField,
) -> Result<(), 候选构建错误> {
    match 操作 {
        ProposalOperation::Set => {
            *目标 = 内容.to_string();
            Ok(())
        }
        _ => Err(候选构建错误::不支持改写 { field: 字段, operation: 操作 }),
    }
}

/// 可选文本字段：只能整体替换。
fn 设可选文本(
    目标: &mut Option<String>,
    操作: ProposalOperation,
    内容: &str,
    字段: ContractField,
) -> Result<(), 候选构建错误> {
    match 操作 {
        ProposalOperation::Set => {
            *目标 = Some(内容.to_string());
            Ok(())
        }
        _ => Err(候选构建错误::不支持改写 { field: 字段, operation: 操作 }),
    }
}

/// 列表字段：整体替换给 JSON 数组，追加或去掉给一项文本。
fn 设列表(
    目标: &mut Vec<String>,
    操作: ProposalOperation,
    内容: &str,
    字段: ContractField,
) -> Result<(), 候选构建错误> {
    match 操作 {
        ProposalOperation::Set => {
            let 新值: Vec<String> =
                serde_json::from_str(内容).map_err(|e| 候选构建错误::内容不合法 {
                    field: 字段,
                    reason: format!("整体替换要一个 JSON 字符串数组（{e}）"),
                })?;
            *目标 = 新值;
            Ok(())
        }
        ProposalOperation::Append => {
            目标.push(内容.to_string());
            Ok(())
        }
        ProposalOperation::Remove => {
            let 之前 = 目标.len();
            目标.retain(|项| 项 != 内容);
            if 目标.len() == 之前 {
                return Err(候选构建错误::内容不合法 {
                    field: 字段,
                    reason: format!("列表里没有「{内容}」这一项"),
                });
            }
            Ok(())
        }
    }
}

/// 映射字段：只能整体替换，给一个 JSON 对象。
fn 设映射(
    目标: &mut std::collections::BTreeMap<String, String>,
    操作: ProposalOperation,
    内容: &str,
    字段: ContractField,
) -> Result<(), 候选构建错误> {
    match 操作 {
        ProposalOperation::Set => {
            let 新值: std::collections::BTreeMap<String, String> =
                serde_json::from_str(内容).map_err(|e| 候选构建错误::内容不合法 {
                    field: 字段,
                    reason: format!("整体替换要一个 JSON 对象（{e}）"),
                })?;
            *目标 = 新值;
            Ok(())
        }
        _ => Err(候选构建错误::不支持改写 { field: 字段, operation: 操作 }),
    }
}
