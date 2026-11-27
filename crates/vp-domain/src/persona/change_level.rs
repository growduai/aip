//! 人格变更等级与可治理字段。
//!
//! 依据 `kernel.md` §2.1.2：人格的不同属性不能使用相同的修改策略，
//! 变更等级轴为 L0–L4 五级，越靠上越慢变更。

use serde::{Deserialize, Serialize};

/// 人格变更等级。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeLevel {
    /// 身份层：名称、定位、背景、红线。仅人工直接编辑，禁止自动发布。
    L0Identity,
    /// 立场层：核心价值观、行为原则、安全约束。提案 → 评测 → 人工审批。
    L1Stance,
    /// 性格层：性格特征、情绪倾向、审美与选题偏好。提案 → 评测。
    L2Character,
    /// 表达层：语气、语言习惯、输出格式。提案 → 评测。
    L3Expression,
    /// 能力偏好层：模型、工具、模态偏好。直接配置，不走提案。
    L4Capability,
}

impl ChangeLevel {
    /// 等级的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            ChangeLevel::L0Identity => "L0",
            ChangeLevel::L1Stance => "L1",
            ChangeLevel::L2Character => "L2",
            ChangeLevel::L3Expression => "L3",
            ChangeLevel::L4Capability => "L4",
        }
    }

    /// 该等级是否允许在满足条件时自动发布。
    pub fn allows_auto_publish(&self) -> bool {
        matches!(self, ChangeLevel::L2Character | ChangeLevel::L3Expression)
    }

    /// 该等级的变更是否必须走提案流程。
    pub fn requires_proposal(&self) -> bool {
        !matches!(self, ChangeLevel::L4Capability)
    }
}

/// 人格资产类别，对应发布版本的最小单元。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    Identity,
    Tone,
    Stance,
    Taste,
}

impl AssetKind {
    /// 全部资产类别。
    pub fn all() -> [AssetKind; 4] {
        [
            AssetKind::Identity,
            AssetKind::Tone,
            AssetKind::Stance,
            AssetKind::Taste,
        ]
    }

    /// 资产的稳定标识，用于持久化。
    pub fn as_str(&self) -> &'static str {
        match self {
            AssetKind::Identity => "identity",
            AssetKind::Tone => "tone",
            AssetKind::Stance => "stance",
            AssetKind::Taste => "taste",
        }
    }
}

/// 人格契约中可独立治理的字段。
///
/// 变更等级是**字段级**的，不是资产级的：`stance` 同时包含 L1 与 L2
/// 的字段，`taste` 同时包含 L2 与 L4 的字段。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ContractField {
    // Identity — L0
    IdentityDisplayName,
    IdentityPositioning,
    IdentityBackground,
    IdentityAudience,
    IdentityRedlines,
    // Tone — L3
    ToneLanguage,
    ToneStyle,
    TonePreferences,
    ToneForbiddenPhrases,
    ToneVocabulary,
    ToneOutputFormat,
    // Stance — L1 / L2
    StanceTraits,
    StanceTemperament,
    StanceValues,
    StancePrinciples,
    StanceDecisionRules,
    StanceAllowedBehaviors,
    StanceForbiddenBehaviors,
    StanceUncertaintyPolicy,
    StanceSafetyConstraints,
    // Taste — L2 / L4
    TasteTopics,
    TasteFormats,
    TasteAesthetic,
    TastePreferredModels,
    TastePreferredTools,
    TasteModalityPreferences,
}

impl ContractField {
    /// 该字段所属的变更等级。
    pub fn change_level(&self) -> ChangeLevel {
        match self {
            ContractField::IdentityDisplayName
            | ContractField::IdentityPositioning
            | ContractField::IdentityBackground
            | ContractField::IdentityRedlines => ChangeLevel::L0Identity,

            // 受众是身份层字段：它回答「对谁说」，与名称、定位同属恒定层。
            ContractField::IdentityAudience => ChangeLevel::L0Identity,

            ContractField::StanceValues
            | ContractField::StancePrinciples
            | ContractField::StanceDecisionRules
            | ContractField::StanceAllowedBehaviors
            | ContractField::StanceForbiddenBehaviors
            | ContractField::StanceUncertaintyPolicy
            | ContractField::StanceSafetyConstraints => ChangeLevel::L1Stance,

            ContractField::StanceTraits
            | ContractField::StanceTemperament
            | ContractField::TasteTopics
            | ContractField::TasteFormats
            | ContractField::TasteAesthetic => ChangeLevel::L2Character,

            ContractField::ToneLanguage
            | ContractField::ToneStyle
            | ContractField::TonePreferences
            | ContractField::ToneForbiddenPhrases
            | ContractField::ToneVocabulary
            | ContractField::ToneOutputFormat => ChangeLevel::L3Expression,

            ContractField::TastePreferredModels
            | ContractField::TastePreferredTools
            | ContractField::TasteModalityPreferences => ChangeLevel::L4Capability,
        }
    }

    /// 该字段所属的资产类别。
    pub fn asset_kind(&self) -> AssetKind {
        match self {
            ContractField::IdentityDisplayName
            | ContractField::IdentityPositioning
            | ContractField::IdentityBackground
            | ContractField::IdentityRedlines => AssetKind::Identity,

            ContractField::IdentityAudience => AssetKind::Identity,

            ContractField::ToneLanguage
            | ContractField::ToneStyle
            | ContractField::TonePreferences
            | ContractField::ToneForbiddenPhrases
            | ContractField::ToneVocabulary
            | ContractField::ToneOutputFormat => AssetKind::Tone,

            ContractField::StanceTraits
            | ContractField::StanceTemperament
            | ContractField::StanceValues
            | ContractField::StancePrinciples
            | ContractField::StanceDecisionRules
            | ContractField::StanceAllowedBehaviors
            | ContractField::StanceForbiddenBehaviors
            | ContractField::StanceUncertaintyPolicy
            | ContractField::StanceSafetyConstraints => AssetKind::Stance,

            ContractField::TasteTopics
            | ContractField::TasteFormats
            | ContractField::TasteAesthetic
            | ContractField::TastePreferredModels
            | ContractField::TastePreferredTools
            | ContractField::TasteModalityPreferences => AssetKind::Taste,
        }
    }
}
