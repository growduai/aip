//! 技能注册与技能版本。
//!
//! 依据 `docs/kernel.md` §13.4 与裁定记录 §5.1：P3 交付技能注册，
//! 产物要能追溯实际使用的 Skill 版本。
//!
//! 技能与技能版本分开：技能描述「这个能力是什么」，
//! 版本描述「某次执行具体用了哪一版」。执行上下文固定的是版本，
//! 不是技能本身——技能升级不影响已经跑完的任务。

pub mod tool;
pub mod user_tool;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::task::SkillVersionRef;

/// 技能参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SkillError {
    #[error("技能缺少 skill_id")]
    EmptySkillId,

    #[error("技能缺少显示名")]
    EmptyDisplayName,

    #[error("技能缺少说明")]
    EmptyDescription,
}

/// 技能版本参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SkillVersionError {
    #[error("技能版本缺少 skill_version_id")]
    EmptySkillVersionId,

    #[error("技能版本缺少 skill_id")]
    EmptySkillId,

    #[error("技能版本缺少版本号")]
    EmptyVersion,
}

/// 一个技能。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skill {
    pub skill_id: String,
    pub display_name: String,
    pub description: String,
    /// 输入结构（JSON Schema 文本）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_schema: Option<String>,
    /// 输出结构（JSON Schema 文本）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_schema: Option<String>,
    /// 需要的权限。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permissions: Option<String>,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Skill {
    /// 注册一个技能。
    pub fn new(
        skill_id: impl Into<String>,
        display_name: impl Into<String>,
        description: impl Into<String>,
    ) -> Result<Self, SkillError> {
        let skill_id = skill_id.into();
        let display_name = display_name.into();
        let description = description.into();

        if skill_id.trim().is_empty() {
            return Err(SkillError::EmptySkillId);
        }
        if display_name.trim().is_empty() {
            return Err(SkillError::EmptyDisplayName);
        }
        if description.trim().is_empty() {
            return Err(SkillError::EmptyDescription);
        }

        let now = Utc::now();
        Ok(Self {
            skill_id,
            display_name,
            description,
            input_schema: None,
            output_schema: None,
            permissions: None,
            enabled: true,
            created_at: now,
            updated_at: now,
        })
    }

    /// 启用技能。
    pub fn enable(&mut self) {
        self.enabled = true;
        self.updated_at = Utc::now();
    }

    /// 停用技能。
    pub fn disable(&mut self) {
        self.enabled = false;
        self.updated_at = Utc::now();
    }
}

/// 技能的一个版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillVersion {
    pub skill_version_id: String,
    pub skill_id: String,
    /// 版本号，例如 `1.0.0`。
    pub version: String,
    /// 工作流定义。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
    pub enabled: bool,
    pub created_at: DateTime<Utc>,
}

impl SkillVersion {
    /// 登记一个技能版本。
    pub fn new(
        skill_version_id: impl Into<String>,
        skill_id: impl Into<String>,
        version: impl Into<String>,
    ) -> Result<Self, SkillVersionError> {
        let skill_version_id = skill_version_id.into();
        let skill_id = skill_id.into();
        let version = version.into();

        if skill_version_id.trim().is_empty() {
            return Err(SkillVersionError::EmptySkillVersionId);
        }
        if skill_id.trim().is_empty() {
            return Err(SkillVersionError::EmptySkillId);
        }
        if version.trim().is_empty() {
            return Err(SkillVersionError::EmptyVersion);
        }

        Ok(Self {
            skill_version_id,
            skill_id,
            version,
            workflow: None,
            enabled: true,
            created_at: Utc::now(),
        })
    }

    /// 转成执行上下文里用的技能版本引用。
    pub fn as_ref(&self) -> SkillVersionRef {
        SkillVersionRef {
            skill_id: self.skill_id.clone(),
            version: self.version.clone(),
        }
    }

    /// 启用这个版本。
    pub fn enable(&mut self) {
        self.enabled = true;
    }

    /// 停用这个版本。
    ///
    /// 停用之后它不再算「可用版本」，但已经引用它的执行上下文不受影响——
    /// 历史任务要能复现，就不能让旧版本凭空消失。
    pub fn disable(&mut self) {
        self.enabled = false;
    }

    /// 版本号的可比较形式：按点分数字逐段比较。
    ///
    /// 一段里可能混着数字与文字（`0-beta`），这时拆成两段：
    /// 数字段在前、文字段在后。这样 `1.0.0` 排在 `1.0.0-beta` 之后。
    pub fn version_key(&self) -> Vec<VersionSegment> {
        version_key(&self.version)
    }

    /// 是否比另一个版本新。
    pub fn is_newer_than(&self, other: &SkillVersion) -> bool {
        compare_keys(&self.version_key(), &other.version_key()) == std::cmp::Ordering::Greater
    }
}

/// 版本号的可比较形式：按点分数字逐段比较。
///
/// 一段里可能混着数字与文字（`0-beta`），这时拆成两段：
/// 数字段在前、文字段在后。这样 `1.0.0` 排在 `1.0.0-beta` 之后。
///
/// 技能版本与工具版本共用这一套规则——版本号就该这么比。
pub fn version_key(版本: &str) -> Vec<VersionSegment> {
    let mut 结果: Vec<VersionSegment> = Vec::new();
    for 段 in 版本.split('.') {
        let 数字长度 = 段.chars().take_while(|c| c.is_ascii_digit()).count();
        if 数字长度 > 0 {
            let 数字 = &段[..数字长度];
            结果.push(VersionSegment::Number(数字.parse().unwrap_or(0)));
            let 剩余 = &段[数字长度..];
            if !剩余.is_empty() {
                结果.push(VersionSegment::Text(剩余.to_string()));
            }
        } else if !段.is_empty() {
            结果.push(VersionSegment::Text(段.to_string()));
        }
    }
    结果
}

/// 版本号的一段。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionSegment {
    /// 数字段。
    Number(u64),
    /// 非数字段。
    Text(String),
}

pub fn compare_keys(left: &[VersionSegment], right: &[VersionSegment]) -> std::cmp::Ordering {
    for (左, 右) in left.iter().zip(right.iter()) {
        let 序 = match (左, 右) {
            (VersionSegment::Number(a), VersionSegment::Number(b)) => a.cmp(b),
            (VersionSegment::Text(a), VersionSegment::Text(b)) => a.cmp(b),
            // 数字段小于非数字段：1.0 早于 1.0-beta。
            (VersionSegment::Number(_), VersionSegment::Text(_)) => std::cmp::Ordering::Less,
            (VersionSegment::Text(_), VersionSegment::Number(_)) => std::cmp::Ordering::Greater,
        };
        if 序 != std::cmp::Ordering::Equal {
            return 序;
        }
    }

    // 前缀相同：多出来的那段决定谁更新。
    let 长 = if left.len() > right.len() {
        left
    } else {
        right
    };
    let 多出的段 = 长.get(left.len().min(right.len()));
    match 多出的段 {
        // 多出的是数字段：1.0.1 比 1.0 新。
        Some(VersionSegment::Number(_)) => left.len().cmp(&right.len()),
        // 多出的是文字段：是预发版，1.0.0 比 1.0.0-beta 新。
        Some(VersionSegment::Text(_)) => right.len().cmp(&left.len()),
        None => std::cmp::Ordering::Equal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 技能注册后默认可用() {
        let skill = Skill::new("skill-001", "技术文章", "写一篇技术文章").unwrap();
        assert!(skill.enabled);
        assert_eq!(skill.skill_id, "skill-001");
        assert_eq!(skill.input_schema, None);
    }

    #[test]
    fn 技能可以停用再启用() {
        let mut skill = Skill::new("skill-001", "技术文章", "写一篇技术文章").unwrap();
        skill.disable();
        assert!(!skill.enabled);
        skill.enable();
        assert!(skill.enabled);
    }

    #[test]
    fn 技能缺项时被拒绝() {
        assert_eq!(
            Skill::new("", "名", "说明").unwrap_err(),
            SkillError::EmptySkillId
        );
        assert_eq!(
            Skill::new("s-1", " ", "说明").unwrap_err(),
            SkillError::EmptyDisplayName
        );
        assert_eq!(
            Skill::new("s-1", "名", " ").unwrap_err(),
            SkillError::EmptyDescription
        );
    }

    #[test]
    fn 技能版本能转成上下文引用() {
        let version = SkillVersion::new("sv-001", "skill-001", "1.0.0").unwrap();
        let 引用 = version.as_ref();
        assert_eq!(引用.skill_id, "skill-001");
        assert_eq!(引用.version, "1.0.0");
    }

    #[test]
    fn 版本号可以比较大小() {
        let 一 = SkillVersion::new("sv-1", "s-1", "1.2.0").unwrap();
        let 二 = SkillVersion::new("sv-2", "s-1", "1.10.0").unwrap();
        assert!(二.is_newer_than(&一), "1.10.0 比 1.2.0 新");

        let 三 = SkillVersion::new("sv-3", "s-1", "2.0.0").unwrap();
        assert!(三.is_newer_than(&二));
        assert!(!一.is_newer_than(&一));
    }

    #[test]
    fn 版本号可以带非数字段() {
        let 正式 = SkillVersion::new("sv-1", "s-1", "1.0.0").unwrap();
        let 预发 = SkillVersion::new("sv-2", "s-1", "1.0.0-beta").unwrap();
        assert!(正式.is_newer_than(&预发), "正式版比预发版新");
    }

    #[test]
    fn 技能版本可以停用再启用() {
        let mut version = SkillVersion::new("sv-001", "skill-001", "1.0.0").unwrap();
        assert!(version.enabled);
        version.disable();
        assert!(!version.enabled);
        version.enable();
        assert!(version.enabled);
    }

    #[test]
    fn 技能版本缺项时被拒绝() {        assert_eq!(
            SkillVersion::new("", "s-1", "1.0.0").unwrap_err(),
            SkillVersionError::EmptySkillVersionId
        );
        assert_eq!(
            SkillVersion::new("sv-1", "", "1.0.0").unwrap_err(),
            SkillVersionError::EmptySkillId
        );
        assert_eq!(
            SkillVersion::new("sv-1", "s-1", " ").unwrap_err(),
            SkillVersionError::EmptyVersion
        );
    }
}
