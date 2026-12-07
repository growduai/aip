//! 人格加载策略。
//!
//! `docs/kernel.md` §2.1.3 要求「按任务和模态选择性加载」，并明确禁止
//! 「把所有人格资产无差别拼接成一个无限增长的 Prompt」。
//! 文档规定了原则，没有规定任务类型到字段的具体映射，
//! 因此这里把映射显式化为**可覆盖的策略**，而不是散落在代码里的隐式判断。

use std::collections::BTreeMap;

use vp_domain::persona::ContractField;

/// 恒定层：任何任务都必须在场的字段。
///
/// 身份回答「我是谁」，红线与禁止性约束回答「绝不能做什么」——
/// 它们不随任务或主题变化而省略（`docs/kernel.md` §2.1.3）。
pub const ALWAYS_LOADED: &[ContractField] = &[
    ContractField::IdentityDisplayName,
    ContractField::IdentityPositioning,
    ContractField::IdentityBackground,
    ContractField::IdentityAudience,
    ContractField::IdentityRedlines,
    ContractField::ToneLanguage,
    ContractField::ToneForbiddenPhrases,
    ContractField::ToneOutputFormat,
    ContractField::StanceForbiddenBehaviors,
    ContractField::StanceSafetyConstraints,
    ContractField::StanceUncertaintyPolicy,
];

/// 表达基线：所有任务都会用到的通用字段。
pub const BASELINE: &[ContractField] = &[
    ContractField::ToneStyle,
    ContractField::TonePreferences,
    ContractField::StanceValues,
    ContractField::StancePrinciples,
    ContractField::StanceDecisionRules,
    ContractField::TasteTopics,
];

/// 人格加载策略。
#[derive(Debug, Clone)]
pub struct PersonaLoadPolicy {
    /// 恒定层与表达基线。
    pub baseline: Vec<ContractField>,
    /// 任务类型专属字段。未知任务类型只使用基线。
    pub by_task_type: BTreeMap<String, Vec<ContractField>>,
}

impl Default for PersonaLoadPolicy {
    fn default() -> Self {
        let mut by_task_type: BTreeMap<String, Vec<ContractField>> = BTreeMap::new();

        by_task_type.insert(
            "technical_article".to_string(),
            vec![
                ContractField::ToneVocabulary,
                ContractField::StanceAllowedBehaviors,
                ContractField::TasteFormats,
                ContractField::TasteAesthetic,
            ],
        );
        by_task_type.insert(
            "technical_talk".to_string(),
            vec![
                ContractField::ToneVocabulary,
                ContractField::TasteFormats,
                ContractField::TasteAesthetic,
            ],
        );
        by_task_type.insert(
            "architecture_explanation".to_string(),
            vec![
                ContractField::ToneVocabulary,
                ContractField::StanceAllowedBehaviors,
                ContractField::TasteFormats,
                ContractField::TastePreferredTools,
            ],
        );
        by_task_type.insert(
            "conversation".to_string(),
            vec![
                ContractField::ToneVocabulary,
                ContractField::StanceAllowedBehaviors,
            ],
        );
        by_task_type.insert(
            "research".to_string(),
            vec![
                ContractField::ToneVocabulary,
                ContractField::StanceAllowedBehaviors,
                ContractField::TasteFormats,
                ContractField::TastePreferredModels,
                ContractField::TastePreferredTools,
            ],
        );

        let mut baseline = ALWAYS_LOADED.to_vec();
        baseline.extend_from_slice(BASELINE);

        Self {
            baseline,
            by_task_type,
        }
    }
}

impl PersonaLoadPolicy {
    /// 某类任务实际加载哪些字段。
    ///
    /// 恒定层永远在场；任务专属字段按任务类型追加，重复的不重复加入。
    pub fn fields_for(&self, task_type: &str) -> Vec<ContractField> {
        let mut fields = self.baseline.clone();
        if let Some(extra) = self.by_task_type.get(task_type) {
            for field in extra {
                if !fields.contains(field) {
                    fields.push(*field);
                }
            }
        }
        fields
    }
}
