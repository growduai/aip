//! 人格字段比较。
//!
//! 版本比较要落到字段级才有用：告诉用户「哪几个字段变了」，
//! 而不是给两份看不懂的 JSON。

use serde::Serialize;
use std::collections::BTreeMap;
use vp_domain::persona::{ContractField, PersonaContract};

/// 一个字段在两个版本之间的差异。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldChange {
    pub field: ContractField,
    /// 左版本的字段值（规范化表示）。
    pub left: String,
    /// 右版本的字段值（规范化表示）。
    pub right: String,
}

/// 取出契约中某个字段的规范化表示。
pub fn field_value(contract: &PersonaContract, field: ContractField) -> String {
    match field {
        ContractField::IdentityDisplayName => contract.identity.display_name.clone(),
        ContractField::IdentityPositioning => contract.identity.positioning.clone(),
        ContractField::IdentityBackground => {
            contract.identity.background.clone().unwrap_or_default()
        }
        ContractField::IdentityAudience => 列表(&contract.identity.audience),
        ContractField::IdentityRedlines => 列表(&contract.identity.redlines),

        ContractField::ToneLanguage => contract.tone.language.clone(),
        ContractField::ToneStyle => 列表(&contract.tone.style),
        ContractField::TonePreferences => 列表(&contract.tone.preferences),
        ContractField::ToneForbiddenPhrases => 列表(&contract.tone.forbidden_phrases),
        ContractField::ToneVocabulary => 映射(&contract.tone.vocabulary),
        ContractField::ToneOutputFormat => {
            contract.tone.output_format.clone().unwrap_or_default()
        }

        ContractField::StanceTraits => 列表(&contract.stance.traits),
        ContractField::StanceTemperament => 列表(&contract.stance.temperament),
        ContractField::StanceValues => 列表(&contract.stance.values),
        ContractField::StancePrinciples => 列表(&contract.stance.principles),
        ContractField::StanceDecisionRules => 列表(&contract.stance.decision_rules),
        ContractField::StanceAllowedBehaviors => 列表(&contract.stance.allowed_behaviors),
        ContractField::StanceForbiddenBehaviors => 列表(&contract.stance.forbidden_behaviors),
        ContractField::StanceUncertaintyPolicy => {
            contract.stance.uncertainty_policy.clone().unwrap_or_default()
        }
        ContractField::StanceSafetyConstraints => 列表(&contract.stance.safety_constraints),

        ContractField::TasteTopics => 列表(&contract.taste.topics),
        ContractField::TasteFormats => 列表(&contract.taste.formats),
        ContractField::TasteAesthetic => 列表(&contract.taste.aesthetic),
        ContractField::TastePreferredModels => 列表(&contract.taste.preferred_models),
        ContractField::TastePreferredTools => 列表(&contract.taste.preferred_tools),
        ContractField::TasteModalityPreferences => 映射(&contract.taste.modality_preferences),
    }
}

/// 比较两份契约，返回发生变化的字段。
pub fn diff(left: &PersonaContract, right: &PersonaContract) -> Vec<FieldChange> {
    PersonaContract::all_fields()
        .iter()
        .filter_map(|field| {
            let left_value = field_value(left, *field);
            let right_value = field_value(right, *field);
            if left_value == right_value {
                return None;
            }
            Some(FieldChange {
                field: *field,
                left: left_value,
                right: right_value,
            })
        })
        .collect()
}

/// 列表字段的规范化表示。
fn 列表<T: Serialize>(items: &[T]) -> String {
    serde_json::to_string(items).unwrap_or_default()
}

/// 映射字段的规范化表示。键有序，顺序不同不算变化。
fn 映射<T: Serialize>(items: &BTreeMap<String, T>) -> String {
    serde_json::to_string(items).unwrap_or_default()
}
