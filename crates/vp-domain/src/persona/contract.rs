//! 人格契约。
//!
//! 契约由四类资产组成：身份、语气、立场、审美与能力偏好。
//! 每类资产内部再分字段；变更等级是字段级的（见 `change_level`）。

use serde::{Deserialize, Serialize};

use super::change_level::{AssetKind, ChangeLevel, ContractField};

/// 当前支持的契约 schema 版本。
pub const SUPPORTED_SCHEMA_VERSION: &str = "1.0";

/// 四类资产各自的版本号。
///
/// 四类资产独立版本化：改动一类资产不牵动其他类别的版本号，
/// 因此版本号不能是四类共用一个（`docs/ui.md` §4.3.2、
/// `docs/kernel.md` §2.1.1）。
pub type AssetVersions = std::collections::BTreeMap<AssetKind, i64>;

/// 契约校验失败的原因。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ContractError {
    #[error("身份缺少名称")]
    EmptyDisplayName,
    #[error("身份缺少角色定位")]
    EmptyPositioning,
    #[error("数字人缺少 person_id")]
    EmptyPersonId,
    #[error("语气缺少语言设置")]
    EmptyLanguage,
    #[error("身份必须声明至少一条安全边界")]
    EmptyRedlines,
    #[error("不支持的 schema 版本：{found}，当前仅支持 {supported}")]
    UnsupportedSchemaVersion { found: String, supported: String },
}

/// 身份资产。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub display_name: String,
    pub positioning: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    #[serde(default)]
    pub audience: Vec<String>,
    /// 安全边界。禁止自动发布修改本字段。
    #[serde(default)]
    pub redlines: Vec<String>,
}

/// 语气资产。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tone {
    pub language: String,
    #[serde(default)]
    pub style: Vec<String>,
    #[serde(default)]
    pub preferences: Vec<String>,
    #[serde(default)]
    pub forbidden_phrases: Vec<String>,
    /// 术语 → 读音或释义。
    #[serde(default)]
    pub vocabulary: std::collections::BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_format: Option<String>,
}

/// 立场资产。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stance {
    #[serde(default)]
    pub traits: Vec<String>,
    #[serde(default)]
    pub temperament: Vec<String>,
    #[serde(default)]
    pub values: Vec<String>,
    #[serde(default)]
    pub principles: Vec<String>,
    #[serde(default)]
    pub decision_rules: Vec<String>,
    #[serde(default)]
    pub allowed_behaviors: Vec<String>,
    #[serde(default)]
    pub forbidden_behaviors: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uncertainty_policy: Option<String>,
    #[serde(default)]
    pub safety_constraints: Vec<String>,
}

/// 审美与能力偏好资产。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taste {
    #[serde(default)]
    pub topics: Vec<String>,
    #[serde(default)]
    pub formats: Vec<String>,
    #[serde(default)]
    pub aesthetic: Vec<String>,
    #[serde(default)]
    pub preferred_models: Vec<String>,
    #[serde(default)]
    pub preferred_tools: Vec<String>,
    #[serde(default)]
    pub modality_preferences: std::collections::BTreeMap<String, String>,
}

/// 人格契约。
///
/// 声明式资产，不直接等同于 Prompt；必须经 Persona Runtime 编译后
/// 才进入具体任务上下文（`docs/kernel.md` §2.1.1）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonaContract {
    pub schema_version: String,
    pub person_id: String,
    pub identity: Identity,
    pub tone: Tone,
    pub stance: Stance,
    pub taste: Taste,
}

/// 单类人格资产。
///
/// 四类资产各自独立版本化，发布版本按类别引用具体版本，
/// 因此必须能单独读出其中一类（`docs/kernel.md` §2.1.1）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum PersonaAsset {
    Identity(Identity),
    Tone(Tone),
    Stance(Stance),
    Taste(Taste),
}

impl PersonaAsset {
    /// 该资产的类别。
    pub fn kind(&self) -> AssetKind {
        match self {
            PersonaAsset::Identity(_) => AssetKind::Identity,
            PersonaAsset::Tone(_) => AssetKind::Tone,
            PersonaAsset::Stance(_) => AssetKind::Stance,
            PersonaAsset::Taste(_) => AssetKind::Taste,
        }
    }

    /// 资产校验和：取该资产规范化 JSON 的 SHA-256。
    ///
    /// 发布版本记录校验和；加载方据此判断资产是否在发布之后被改动过。
    /// 写入与读取两侧必须用同一个实现，否则校验和无从比较。
    pub fn checksum(&self) -> String {
        let canonical = match self {
            PersonaAsset::Identity(value) => serde_json::to_vec(value),
            PersonaAsset::Tone(value) => serde_json::to_vec(value),
            PersonaAsset::Stance(value) => serde_json::to_vec(value),
            PersonaAsset::Taste(value) => serde_json::to_vec(value),
        }
        .expect("资产可序列化");

        vp_common::内容摘要(&canonical)
    }

    /// 取出身份资产；类别不匹配时返回 `None`。
    pub fn as_identity(&self) -> Option<&Identity> {
        match self {
            PersonaAsset::Identity(value) => Some(value),
            _ => None,
        }
    }

    /// 取出语气资产；类别不匹配时返回 `None`。
    pub fn as_tone(&self) -> Option<&Tone> {
        match self {
            PersonaAsset::Tone(value) => Some(value),
            _ => None,
        }
    }

    /// 取出立场资产；类别不匹配时返回 `None`。
    pub fn as_stance(&self) -> Option<&Stance> {
        match self {
            PersonaAsset::Stance(value) => Some(value),
            _ => None,
        }
    }

    /// 取出审美与能力偏好资产；类别不匹配时返回 `None`。
    pub fn as_taste(&self) -> Option<&Taste> {
        match self {
            PersonaAsset::Taste(value) => Some(value),
            _ => None,
        }
    }
}

impl Default for PersonaContract {
    fn default() -> Self {
        Self {
            schema_version: SUPPORTED_SCHEMA_VERSION.to_string(),
            person_id: String::new(),
            identity: Identity::default(),
            tone: Tone::default(),
            stance: Stance::default(),
            taste: Taste::default(),
        }
    }
}

impl PersonaContract {
    /// 校验契约是否可用。
    pub fn validate(&self) -> Result<(), ContractError> {
        if self.schema_version != SUPPORTED_SCHEMA_VERSION {
            return Err(ContractError::UnsupportedSchemaVersion {
                found: self.schema_version.clone(),
                supported: SUPPORTED_SCHEMA_VERSION.to_string(),
            });
        }
        if self.identity.display_name.trim().is_empty() {
            return Err(ContractError::EmptyDisplayName);
        }
        if self.identity.positioning.trim().is_empty() {
            return Err(ContractError::EmptyPositioning);
        }
        if self.person_id.trim().is_empty() {
            return Err(ContractError::EmptyPersonId);
        }
        if self.tone.language.trim().is_empty() {
            return Err(ContractError::EmptyLanguage);
        }
        if self.identity.redlines.iter().all(|r| r.trim().is_empty()) {
            return Err(ContractError::EmptyRedlines);
        }
        Ok(())
    }

    /// 取出某一类资产。
    ///
    /// 四类资产各自独立版本化，逐类取用是常态：发布版本按类别
    /// 引用具体版本（`docs/kernel.md` §2.1.1）。
    pub fn asset(&self, kind: AssetKind) -> PersonaAsset {
        match kind {
            AssetKind::Identity => PersonaAsset::Identity(self.identity.clone()),
            AssetKind::Tone => PersonaAsset::Tone(self.tone.clone()),
            AssetKind::Stance => PersonaAsset::Stance(self.stance.clone()),
            AssetKind::Taste => PersonaAsset::Taste(self.taste.clone()),
        }
    }

    /// 契约中的全部可治理字段。
    pub fn all_fields() -> &'static [ContractField] {
        &[
            ContractField::IdentityDisplayName,
            ContractField::IdentityPositioning,
            ContractField::IdentityBackground,
            ContractField::IdentityAudience,
            ContractField::IdentityRedlines,
            ContractField::ToneLanguage,
            ContractField::ToneStyle,
            ContractField::TonePreferences,
            ContractField::ToneForbiddenPhrases,
            ContractField::ToneVocabulary,
            ContractField::ToneOutputFormat,
            ContractField::StanceTraits,
            ContractField::StanceTemperament,
            ContractField::StanceValues,
            ContractField::StancePrinciples,
            ContractField::StanceDecisionRules,
            ContractField::StanceAllowedBehaviors,
            ContractField::StanceForbiddenBehaviors,
            ContractField::StanceUncertaintyPolicy,
            ContractField::StanceSafetyConstraints,
            ContractField::TasteTopics,
            ContractField::TasteFormats,
            ContractField::TasteAesthetic,
            ContractField::TastePreferredModels,
            ContractField::TastePreferredTools,
            ContractField::TasteModalityPreferences,
        ]
    }

    /// 受某一变更等级管辖的字段。
    pub fn fields_at_level(level: ChangeLevel) -> Vec<ContractField> {
        PersonaContract::all_fields()
            .iter()
            .copied()
            .filter(|f| f.change_level() == level)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 基础契约() -> PersonaContract {
        PersonaContract {
            person_id: "p-1".into(),
            identity: Identity {
                display_name: "Growdu".into(),
                positioning: "技术型数字人".into(),
                redlines: vec!["不编造技术事实".into()],
                ..Default::default()
            },
            tone: Tone {
                language: "zh-CN".into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn 空白字符串与空字符串同样被拒绝() {
        let mut c = 基础契约();
        c.identity.display_name = "  \t ".into();
        assert_eq!(c.validate(), Err(ContractError::EmptyDisplayName));
    }

    #[test]
    fn 只含空白的红线等同于没有红线() {
        let mut c = 基础契约();
        c.identity.redlines = vec!["   ".into()];
        assert_eq!(c.validate(), Err(ContractError::EmptyRedlines));
    }

    #[test]
    fn 版本不匹配优先于其它校验() {
        let mut c = 基础契约();
        c.schema_version = "9.9".into();
        c.identity.display_name.clear();
        assert!(matches!(
            c.validate(),
            Err(ContractError::UnsupportedSchemaVersion { .. })
        ));
    }

    #[test]
    fn 字段表没有重复项() {
        let fields = PersonaContract::all_fields();
        let mut seen = std::collections::BTreeSet::new();
        for f in fields {
            assert!(seen.insert(*f), "{f:?} 在字段表中重复出现");
        }
    }

    #[test]
    fn 每个字段都有确定的变更等级与资产归属() {
        for f in PersonaContract::all_fields() {
            // 不得落到未定义的等级或资产上。
            let _ = f.change_level();
            let _ = f.asset_kind();
        }
    }
}
