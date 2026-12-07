//! 记忆分类。
//!
//! 依据 `docs/kernel.md` §2.2.2：记忆按用途与来源分六类。

use serde::{Deserialize, Serialize};

/// 记忆类型，共 6 类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryKind {
    /// 用户偏好。
    Preference,
    /// 经验。
    Experience,
    /// 项目背景。
    Project,
    /// 长期上下文。
    Context,
    /// 交互经验。
    Interaction,
    /// 自省记录。
    Reflection,
}

/// 类型字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的记忆类型：{0}")]
pub struct MemoryKindParseError(pub String);

impl MemoryKind {
    /// 全部类型。
    pub fn all() -> [MemoryKind; 6] {
        [
            MemoryKind::Preference,
            MemoryKind::Experience,
            MemoryKind::Project,
            MemoryKind::Context,
            MemoryKind::Interaction,
            MemoryKind::Reflection,
        ]
    }

    /// 类型的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            MemoryKind::Preference => "preference",
            MemoryKind::Experience => "experience",
            MemoryKind::Project => "project",
            MemoryKind::Context => "context",
            MemoryKind::Interaction => "interaction",
            MemoryKind::Reflection => "reflection",
        }
    }

    /// 解析类型字符串。
    pub fn parse(text: &str) -> Result<Self, MemoryKindParseError> {
        MemoryKind::all()
            .into_iter()
            .find(|kind| kind.as_str() == text)
            .ok_or_else(|| MemoryKindParseError(text.to_string()))
    }
}

impl std::str::FromStr for MemoryKind {
    type Err = MemoryKindParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        MemoryKind::parse(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn 类型标识互不重复() {
        let mut seen = BTreeSet::new();
        for kind in MemoryKind::all() {
            assert!(seen.insert(kind.as_str()), "{} 标识重复", kind.as_str());
        }
    }

    #[test]
    fn 类型标识与数据库检查约束一致() {
        // migrations/001_initial.sql 中 memory_items.memory_type 的 CHECK 约束。
        let allowed = [
            "preference",
            "experience",
            "project",
            "context",
            "interaction",
            "reflection",
        ];
        for kind in MemoryKind::all() {
            assert!(allowed.contains(&kind.as_str()), "{} 不在数据库枚举内", kind.as_str());
        }
    }

    #[test]
    fn 类型可往返解析() {
        for kind in MemoryKind::all() {
            assert_eq!(MemoryKind::parse(kind.as_str()).unwrap(), kind);
        }
        assert!("不存在的类型".parse::<MemoryKind>().is_err());
    }
}
