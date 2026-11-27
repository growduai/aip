//! 人格变更等级。
//!
//! 依据 `kernel.md` §2.1.2：人格的不同属性不能使用相同的修改策略。
//! 变更等级轴为 **L0–L4 五级**，越靠上越慢变更。
//!
//! 等级决定了三件事：要不要走提案、要不要评测、能不能自动发布。

use serde::{Deserialize, Serialize};

/// 人格变更等级（`kernel.md` §2.1.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeLevel {
    /// 身份层：人工直接编辑，禁止自动发布。
    L0,
    /// 立场层：提案 → 评测 → 人工审批，禁止自动发布。
    L1,
    /// 性格层：提案 → 评测，低风险可自动。
    L2,
    /// 表达层：提案 → 评测，低风险可自动。
    L3,
    /// 能力偏好层：直接配置，不走提案。
    L4,
}

impl ChangeLevel {
    /// 全部等级。
    pub fn all() -> [ChangeLevel; 5] {
        [
            ChangeLevel::L0,
            ChangeLevel::L1,
            ChangeLevel::L2,
            ChangeLevel::L3,
            ChangeLevel::L4,
        ]
    }

    /// 等级的稳定标识。
    pub fn as_str(&self) -> &'static str {
        match self {
            ChangeLevel::L0 => "l0",
            ChangeLevel::L1 => "l1",
            ChangeLevel::L2 => "l2",
            ChangeLevel::L3 => "l3",
            ChangeLevel::L4 => "l4",
        }
    }

    /// 等级的中文名（`ui.md` §4.3.3）。
    pub fn name(&self) -> &'static str {
        match self {
            ChangeLevel::L0 => "身份层",
            ChangeLevel::L1 => "立场层",
            ChangeLevel::L2 => "性格层",
            ChangeLevel::L3 => "表达层",
            ChangeLevel::L4 => "能力偏好层",
        }
    }

    /// 解析等级字符串。
    pub fn parse(text: &str) -> Result<Self, ChangeLevelParseError> {
        let text = text.trim().to_ascii_lowercase();
        Self::all()
            .into_iter()
            .find(|level| level.as_str() == text)
            .ok_or(ChangeLevelParseError(text))
    }

    /// 某个字段路径属于哪一级。
    ///
    /// 路径写法与 `kernel.md` §2.1.2 的表一致：`identity.display_name`、
    /// `stance.values`、`tone.style`、`taste.aesthetic`。
    /// 认不出来的路径返回 `None`：等级判不出来，就不该放行任何变更。
    pub fn of_target(target: &str) -> Option<ChangeLevel> {
        let path = target.trim().to_ascii_lowercase();

        if path.starts_with("identity.") {
            return Some(ChangeLevel::L0);
        }
        if path.starts_with("tone.") {
            return Some(ChangeLevel::L3);
        }
        if path.starts_with("taste.") {
            // 能力偏好层直接配置，不走提案。
            if path.starts_with("taste.preferred_models")
                || path.starts_with("taste.preferred_tools")
                || path.starts_with("taste.tools")
                || path.starts_with("taste.modality_preferences")
            {
                return Some(ChangeLevel::L4);
            }
            return Some(ChangeLevel::L2);
        }
        if path.starts_with("stance.") {
            if path.starts_with("stance.traits") || path.starts_with("stance.temperament") {
                return Some(ChangeLevel::L2);
            }
            return Some(ChangeLevel::L1);
        }
        None
    }

    /// 这一级要不要走提案。
    ///
    /// 能力偏好层直接配置，不走提案（`kernel.md` §2.1.2）。
    pub fn requires_proposal(&self) -> bool {
        !matches!(self, ChangeLevel::L4)
    }

    /// 这一级要不要先跑评测。
    pub fn requires_evaluation(&self) -> bool {
        self.requires_proposal()
    }

    /// 这一级要不要人工审批。
    ///
    /// 身份层与立场层必须人工批准（`kernel.md` §2.1.2）。
    pub fn requires_human_approval(&self) -> bool {
        matches!(self, ChangeLevel::L0 | ChangeLevel::L1)
    }

    /// 这一级能不能自动发布。
    ///
    /// 身份层与立场层禁止自动发布；能力偏好层不走提案；
    /// 性格层与表达层低风险时可自动。
    pub fn allows_auto_publish(&self) -> bool {
        matches!(self, ChangeLevel::L2 | ChangeLevel::L3)
    }
}

impl std::str::FromStr for ChangeLevel {
    type Err = ChangeLevelParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        ChangeLevel::parse(text)
    }
}

/// 等级字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的变更等级：{0}")]
pub struct ChangeLevelParseError(pub String);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 等级标识可以往返() {
        for level in ChangeLevel::all() {
            assert_eq!(ChangeLevel::parse(level.as_str()).unwrap(), level);
        }
        assert!(ChangeLevel::parse("l5").is_err());
    }

    #[test]
    fn 身份与立场禁止自动发布() {
        // kernel.md §2.1.2：L0 与 L1 的自动发布一律禁止。
        assert!(!ChangeLevel::L0.allows_auto_publish());
        assert!(!ChangeLevel::L1.allows_auto_publish());
        assert!(ChangeLevel::L2.allows_auto_publish());
        assert!(ChangeLevel::L3.allows_auto_publish());
    }

    #[test]
    fn 身份与立场必须人工批准() {
        assert!(ChangeLevel::L0.requires_human_approval());
        assert!(ChangeLevel::L1.requires_human_approval());
        assert!(!ChangeLevel::L2.requires_human_approval());
        assert!(!ChangeLevel::L3.requires_human_approval());
    }

    #[test]
    fn 能力偏好层不走提案() {
        assert!(!ChangeLevel::L4.requires_proposal());
        assert!(!ChangeLevel::L4.requires_evaluation());
        assert!(ChangeLevel::L1.requires_proposal());
    }

    #[test]
    fn 字段路径能定出等级() {
        assert_eq!(
            ChangeLevel::of_target("identity.display_name"),
            Some(ChangeLevel::L0)
        );
        assert_eq!(
            ChangeLevel::of_target("identity.redlines"),
            Some(ChangeLevel::L0)
        );
        assert_eq!(
            ChangeLevel::of_target("stance.values"),
            Some(ChangeLevel::L1)
        );
        assert_eq!(
            ChangeLevel::of_target("stance.safety_constraints"),
            Some(ChangeLevel::L1)
        );
        assert_eq!(
            ChangeLevel::of_target("stance.traits"),
            Some(ChangeLevel::L2)
        );
        assert_eq!(
            ChangeLevel::of_target("tone.style"),
            Some(ChangeLevel::L3)
        );
        assert_eq!(
            ChangeLevel::of_target("taste.aesthetic"),
            Some(ChangeLevel::L2)
        );
        assert_eq!(
            ChangeLevel::of_target("taste.preferred_models"),
            Some(ChangeLevel::L4)
        );
    }

    #[test]
    fn 认不出来的路径没有等级() {
        // 等级判不出来就不能放行变更。
        assert_eq!(ChangeLevel::of_target("knowledge.title"), None);
        assert_eq!(ChangeLevel::of_target(""), None);
    }

    #[test]
    fn 路径大小写与空格不影响判定() {
        assert_eq!(
            ChangeLevel::of_target("  Identity.Display_Name "),
            Some(ChangeLevel::L0)
        );
    }
}
