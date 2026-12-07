//! 人格变更等级与可治理字段。
//!
//! 依据 `docs/kernel.md` §2.1.2：人格的不同属性不能使用相同的修改策略，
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
    /// 全部等级。
    pub fn all() -> [ChangeLevel; 5] {
        [
            ChangeLevel::L0Identity,
            ChangeLevel::L1Stance,
            ChangeLevel::L2Character,
            ChangeLevel::L3Expression,
            ChangeLevel::L4Capability,
        ]
    }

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

    /// 等级的中文名（`docs/ui.md` §4.3.3）。
    pub fn name(&self) -> &'static str {
        match self {
            ChangeLevel::L0Identity => "身份层",
            ChangeLevel::L1Stance => "立场层",
            ChangeLevel::L2Character => "性格层",
            ChangeLevel::L3Expression => "表达层",
            ChangeLevel::L4Capability => "能力偏好层",
        }
    }

    /// 解析等级字符串。大小写不敏感。
    pub fn parse(text: &str) -> Result<Self, ChangeLevelParseError> {
        let text = text.trim();
        Self::all()
            .into_iter()
            .find(|level| level.as_str().eq_ignore_ascii_case(text))
            .ok_or_else(|| ChangeLevelParseError(text.to_string()))
    }

    /// 某个字段路径属于哪一级。
    ///
    /// 路径写法与 `docs/kernel.md` §2.1.2 的表一致：`identity.display_name`、
    /// `stance.values`、`tone.style`、`taste.aesthetic`。
    /// 认不出来的路径返回 `None`：等级判不出来，就不该放行任何变更。
    pub fn of_target(target: &str) -> Option<ChangeLevel> {
        ContractField::of_target(target).map(|field| field.change_level())
    }

    /// 该等级是否允许在满足条件时自动发布。
    pub fn allows_auto_publish(&self) -> bool {
        matches!(self, ChangeLevel::L2Character | ChangeLevel::L3Expression)
    }

    /// 该等级的变更是否必须走提案流程。
    pub fn requires_proposal(&self) -> bool {
        !matches!(self, ChangeLevel::L4Capability)
    }

    /// 该等级是否要先跑评测。
    pub fn requires_evaluation(&self) -> bool {
        self.requires_proposal()
    }

    /// 该等级是否必须人工审批。
    ///
    /// 身份层与立场层必须人工批准（`docs/kernel.md` §2.1.2）。
    pub fn requires_human_approval(&self) -> bool {
        matches!(self, ChangeLevel::L0Identity | ChangeLevel::L1Stance)
    }
}

impl std::str::FromStr for ChangeLevel {
    type Err = ChangeLevelParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

/// 等级字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的变更等级：{0}")]
pub struct ChangeLevelParseError(pub String);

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
    /// 按字段路径找到对应的可治理字段。
    ///
    /// 路径写法与 `docs/kernel.md` §2.1.2 的表一致：`identity.display_name`、
    /// `stance.values`、`tone.style`、`taste.aesthetic`。
    /// 认不出来的路径返回 `None`：等级判不出来，就不该放行任何变更。
    ///
    /// 这张表是「字段 ↔ 等级」的唯一说法：变更等级由字段推出来，
    /// 而不是再维护第二套路径规则。
    pub fn of_target(target: &str) -> Option<ContractField> {
        let path = target.trim().to_ascii_lowercase();
        let field = match path.as_str() {
            "identity.display_name" => ContractField::IdentityDisplayName,
            "identity.positioning" => ContractField::IdentityPositioning,
            "identity.background" => ContractField::IdentityBackground,
            "identity.audience" => ContractField::IdentityAudience,
            "identity.redlines" => ContractField::IdentityRedlines,

            "tone.language" => ContractField::ToneLanguage,
            "tone.style" => ContractField::ToneStyle,
            "tone.preferences" => ContractField::TonePreferences,
            "tone.forbidden_phrases" => ContractField::ToneForbiddenPhrases,
            "tone.vocabulary" => ContractField::ToneVocabulary,
            "tone.output_format" => ContractField::ToneOutputFormat,

            "stance.traits" => ContractField::StanceTraits,
            "stance.temperament" => ContractField::StanceTemperament,
            "stance.values" => ContractField::StanceValues,
            "stance.principles" => ContractField::StancePrinciples,
            "stance.decision_rules" => ContractField::StanceDecisionRules,
            "stance.allowed_behaviors" => ContractField::StanceAllowedBehaviors,
            "stance.forbidden_behaviors" => ContractField::StanceForbiddenBehaviors,
            "stance.uncertainty_policy" => ContractField::StanceUncertaintyPolicy,
            "stance.safety_constraints" => ContractField::StanceSafetyConstraints,

            "taste.topics" => ContractField::TasteTopics,
            "taste.formats" => ContractField::TasteFormats,
            "taste.aesthetic" => ContractField::TasteAesthetic,
            "taste.preferred_models" => ContractField::TastePreferredModels,
            "taste.preferred_tools" => ContractField::TastePreferredTools,
            "taste.modality_preferences" => ContractField::TasteModalityPreferences,

            // 旧写法：能力偏好层的工具清单也写作 taste.tools。
            "taste.tools" => ContractField::TastePreferredTools,

            _ => return None,
        };
        Some(field)
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 等级标识与前端契约一致() {
        // 前端的 ChangeLevel 类型写的就是这五个字面量。
        let 期望 = ["L0", "L1", "L2", "L3", "L4"];
        let 实际: Vec<&str> = ChangeLevel::all().iter().map(|l| l.as_str()).collect();
        assert_eq!(实际, 期望);
    }

    #[test]
    fn 等级标识可以往返() {
        for level in ChangeLevel::all() {
            assert_eq!(ChangeLevel::parse(level.as_str()).unwrap(), level);
        }
        assert!(ChangeLevel::parse("L5").is_err());
        assert!(ChangeLevel::parse("").is_err());
    }

    #[test]
    fn 等级中文名与界面一致() {
        // docs/ui.md §4.3.3 的措辞。
        assert_eq!(ChangeLevel::L0Identity.name(), "身份层");
        assert_eq!(ChangeLevel::L1Stance.name(), "立场层");
        assert_eq!(ChangeLevel::L2Character.name(), "性格层");
        assert_eq!(ChangeLevel::L3Expression.name(), "表达层");
        assert_eq!(ChangeLevel::L4Capability.name(), "能力偏好层");
    }

    #[test]
    fn 身份与立场禁止自动发布() {
        // docs/kernel.md §2.1.2：L0 与 L1 的自动发布一律禁止。
        assert!(!ChangeLevel::L0Identity.allows_auto_publish());
        assert!(!ChangeLevel::L1Stance.allows_auto_publish());
        assert!(ChangeLevel::L2Character.allows_auto_publish());
        assert!(ChangeLevel::L3Expression.allows_auto_publish());
    }

    #[test]
    fn 身份与立场必须人工批准() {
        assert!(ChangeLevel::L0Identity.requires_human_approval());
        assert!(ChangeLevel::L1Stance.requires_human_approval());
        assert!(!ChangeLevel::L2Character.requires_human_approval());
        assert!(!ChangeLevel::L3Expression.requires_human_approval());
    }

    #[test]
    fn 能力偏好层不走提案() {
        assert!(!ChangeLevel::L4Capability.requires_proposal());
        assert!(!ChangeLevel::L4Capability.requires_evaluation());
        assert!(ChangeLevel::L1Stance.requires_proposal());
    }

    #[test]
    fn 字段路径能定出等级() {
        assert_eq!(
            ChangeLevel::of_target("identity.display_name"),
            Some(ChangeLevel::L0Identity)
        );
        assert_eq!(
            ChangeLevel::of_target("identity.audience"),
            Some(ChangeLevel::L0Identity)
        );
        assert_eq!(
            ChangeLevel::of_target("identity.redlines"),
            Some(ChangeLevel::L0Identity)
        );
        assert_eq!(
            ChangeLevel::of_target("stance.values"),
            Some(ChangeLevel::L1Stance)
        );
        assert_eq!(
            ChangeLevel::of_target("stance.safety_constraints"),
            Some(ChangeLevel::L1Stance)
        );
        assert_eq!(
            ChangeLevel::of_target("stance.traits"),
            Some(ChangeLevel::L2Character)
        );
        assert_eq!(
            ChangeLevel::of_target("tone.style"),
            Some(ChangeLevel::L3Expression)
        );
        assert_eq!(
            ChangeLevel::of_target("taste.aesthetic"),
            Some(ChangeLevel::L2Character)
        );
        assert_eq!(
            ChangeLevel::of_target("taste.preferred_models"),
            Some(ChangeLevel::L4Capability)
        );
    }

    #[test]
    fn 认不出来的路径没有等级() {
        // 等级判不出来就不能放行变更。
        assert_eq!(ChangeLevel::of_target("knowledge.title"), None);
        assert_eq!(ChangeLevel::of_target(""), None);
        assert_eq!(ChangeLevel::of_target("tone.不存在"), None);
    }

    #[test]
    fn 路径大小写与空格不影响判定() {
        assert_eq!(
            ChangeLevel::of_target("  Identity.Display_Name "),
            Some(ChangeLevel::L0Identity)
        );
    }
}
