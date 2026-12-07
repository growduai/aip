//! 人格运行上下文。
//!
//! 依据 `docs/kernel.md` §2.1.3：运行时上下文由身份、任务相关语气、相关立场、
//! 相关审美与能力偏好、示例、红线约束与输出规范组成，
//! 其中身份始终加载，红线是独立约束，不随主题加载而省略。

use vp_domain::persona::{ContractField, PersonaContract};

/// 人格运行上下文。
///
/// `contract` 是全量快照，供追溯与一致性检查使用；
/// `loaded_fields` 是本次真正加载的字段，两者分开，
/// 才分得清「没加载」与「本来就是空的」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonaRuntimeContext {
    /// 数字人标识。
    pub persona_id: String,
    /// 人格发布版本标识。
    pub persona_release_id: String,
    /// 人格契约全量快照。
    pub contract: PersonaContract,
    /// 本次实际加载的字段。
    pub loaded_fields: Vec<ContractField>,
    /// 红线约束。独立约束，不随主题加载而省略。
    pub redlines: Vec<String>,
}

impl PersonaRuntimeContext {
    /// 某字段本次是否被加载。
    pub fn loads(&self, field: ContractField) -> bool {
        self.loaded_fields.contains(&field)
    }

    /// 投影：只保留已加载字段的契约。
    ///
    /// 用于组装提示词。未加载的字段被清空——投影结果不再是一份可校验的契约，
    /// 不能拿它去发布。
    pub fn projected(&self) -> PersonaContract {
        let mut identity = self.contract.identity.clone();
        if !self.loads(ContractField::IdentityDisplayName) {
            identity.display_name.clear();
        }
        if !self.loads(ContractField::IdentityPositioning) {
            identity.positioning.clear();
        }
        if !self.loads(ContractField::IdentityBackground) {
            identity.background = None;
        }
        if !self.loads(ContractField::IdentityAudience) {
            identity.audience.clear();
        }
        if !self.loads(ContractField::IdentityRedlines) {
            identity.redlines.clear();
        }

        let mut tone = self.contract.tone.clone();
        if !self.loads(ContractField::ToneLanguage) {
            tone.language.clear();
        }
        if !self.loads(ContractField::ToneStyle) {
            tone.style.clear();
        }
        if !self.loads(ContractField::TonePreferences) {
            tone.preferences.clear();
        }
        if !self.loads(ContractField::ToneForbiddenPhrases) {
            tone.forbidden_phrases.clear();
        }
        if !self.loads(ContractField::ToneVocabulary) {
            tone.vocabulary.clear();
        }
        if !self.loads(ContractField::ToneOutputFormat) {
            tone.output_format = None;
        }

        let mut stance = self.contract.stance.clone();
        if !self.loads(ContractField::StanceTraits) {
            stance.traits.clear();
        }
        if !self.loads(ContractField::StanceTemperament) {
            stance.temperament.clear();
        }
        if !self.loads(ContractField::StanceValues) {
            stance.values.clear();
        }
        if !self.loads(ContractField::StancePrinciples) {
            stance.principles.clear();
        }
        if !self.loads(ContractField::StanceDecisionRules) {
            stance.decision_rules.clear();
        }
        if !self.loads(ContractField::StanceAllowedBehaviors) {
            stance.allowed_behaviors.clear();
        }
        if !self.loads(ContractField::StanceForbiddenBehaviors) {
            stance.forbidden_behaviors.clear();
        }
        if !self.loads(ContractField::StanceUncertaintyPolicy) {
            stance.uncertainty_policy = None;
        }
        if !self.loads(ContractField::StanceSafetyConstraints) {
            stance.safety_constraints.clear();
        }

        let mut taste = self.contract.taste.clone();
        if !self.loads(ContractField::TasteTopics) {
            taste.topics.clear();
        }
        if !self.loads(ContractField::TasteFormats) {
            taste.formats.clear();
        }
        if !self.loads(ContractField::TasteAesthetic) {
            taste.aesthetic.clear();
        }
        if !self.loads(ContractField::TastePreferredModels) {
            taste.preferred_models.clear();
        }
        if !self.loads(ContractField::TastePreferredTools) {
            taste.preferred_tools.clear();
        }
        if !self.loads(ContractField::TasteModalityPreferences) {
            taste.modality_preferences.clear();
        }

        PersonaContract {
            schema_version: self.contract.schema_version.clone(),
            person_id: self.contract.person_id.clone(),
            identity,
            tone,
            stance,
            taste,
        }
    }
}
