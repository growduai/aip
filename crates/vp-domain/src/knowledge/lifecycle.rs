//! 知识生命周期状态机。
//!
//! 依据 `docs/kernel.md` §2.7.3：知识条目有明确的七态生命周期。
//!
//! ```text
//! [*] --> Candidate --> Validating --> Active --> Superseded --> Archived
//!                             |          |  \--> Expired -------> Archived
//!                             |          \--------------------> Archived
//!                             \--> Rejected
//! ```
//!
//! 状态图另有一条「退回」边：L1 结构核验不通过时条目退回 `candidate`
//! 补齐元数据（见 `docs/kernel.md` §2.7.4 的 L1 行）。

use serde::{Deserialize, Serialize};

/// 知识生命周期状态，共 7 个。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KnowledgeLifecycle {
    Candidate,
    Validating,
    Active,
    Rejected,
    Superseded,
    Expired,
    Archived,
}

/// 状态字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的知识生命周期状态：{0}")]
pub struct KnowledgeLifecycleParseError(pub String);

impl KnowledgeLifecycle {
    /// 全部状态。
    pub fn all() -> [KnowledgeLifecycle; 7] {
        [
            KnowledgeLifecycle::Candidate,
            KnowledgeLifecycle::Validating,
            KnowledgeLifecycle::Active,
            KnowledgeLifecycle::Rejected,
            KnowledgeLifecycle::Superseded,
            KnowledgeLifecycle::Expired,
            KnowledgeLifecycle::Archived,
        ]
    }

    /// 状态的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            KnowledgeLifecycle::Candidate => "candidate",
            KnowledgeLifecycle::Validating => "validating",
            KnowledgeLifecycle::Active => "active",
            KnowledgeLifecycle::Rejected => "rejected",
            KnowledgeLifecycle::Superseded => "superseded",
            KnowledgeLifecycle::Expired => "expired",
            KnowledgeLifecycle::Archived => "archived",
        }
    }

    /// 解析状态字符串。
    ///
    /// 同时实现 `std::str::FromStr`，便于与标准库约定保持一致。
    pub fn parse(text: &str) -> Result<Self, KnowledgeLifecycleParseError> {
        KnowledgeLifecycle::all()
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| KnowledgeLifecycleParseError(text.to_string()))
    }

    /// 是否为终态：此后不再有任何流转。
    ///
    /// `rejected` 与 `archived` 都是终态：前者直接结束，不进入归档。
    pub fn is_terminal(&self) -> bool {
        matches!(self, KnowledgeLifecycle::Rejected | KnowledgeLifecycle::Archived)
    }

    /// 允许的后继状态。
    ///
    /// 依据 `docs/kernel.md` §2.7.3 的状态图与 §2.7.4 的 L1 退回规则。
    pub fn allowed_transitions(&self) -> &'static [KnowledgeLifecycle] {
        use KnowledgeLifecycle::*;
        match self {
            Candidate => &[Validating],
            Validating => &[Active, Rejected, Candidate],
            Active => &[Superseded, Expired, Archived],
            Superseded => &[Archived],
            Expired => &[Archived],
            Rejected => &[],
            Archived => &[],
        }
    }

    /// 是否允许流转到目标状态。
    pub fn can_transition_to(&self, next: KnowledgeLifecycle) -> bool {
        self.allowed_transitions().contains(&next)
    }
}

impl std::str::FromStr for KnowledgeLifecycle {
    type Err = KnowledgeLifecycleParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        KnowledgeLifecycle::parse(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn 状态标识互不重复() {
        let mut seen = BTreeSet::new();
        for s in KnowledgeLifecycle::all() {
            assert!(seen.insert(s.as_str()), "{} 标识重复", s.as_str());
        }
    }

    #[test]
    fn 状态标识与数据库检查约束一致() {
        // migrations/001_initial.sql 中 knowledge_items.lifecycle 的 CHECK 约束。
        let allowed = [
            "candidate",
            "validating",
            "active",
            "rejected",
            "superseded",
            "expired",
            "archived",
        ];
        for s in KnowledgeLifecycle::all() {
            assert!(allowed.contains(&s.as_str()), "{} 不在数据库枚举内", s.as_str());
        }
    }

    #[test]
    fn 每个状态都有明确的后继定义() {
        for s in KnowledgeLifecycle::all() {
            for next in s.allowed_transitions() {
                assert!(
                    KnowledgeLifecycle::all().contains(next),
                    "{s:?} 的后继 {next:?} 不是已知状态"
                );
            }
        }
    }

    #[test]
    fn 终态没有后继() {
        for s in KnowledgeLifecycle::all() {
            if s.is_terminal() {
                assert!(
                    s.allowed_transitions().is_empty(),
                    "{s:?} 是终态却仍有后继 {:?}",
                    s.allowed_transitions()
                );
            }
        }
    }

    #[test]
    fn 候选不得直接生效或驳回() {
        let candidate = KnowledgeLifecycle::Candidate;
        assert!(!candidate.can_transition_to(KnowledgeLifecycle::Active));
        assert!(!candidate.can_transition_to(KnowledgeLifecycle::Rejected));
        assert!(candidate.can_transition_to(KnowledgeLifecycle::Validating));
    }

    #[test]
    fn 核验中可退回候选补元数据() {
        assert!(KnowledgeLifecycle::Validating
            .can_transition_to(KnowledgeLifecycle::Candidate));
    }

    #[test]
    fn 状态字符串可往返解析() {
        for s in KnowledgeLifecycle::all() {
            assert_eq!(KnowledgeLifecycle::parse(s.as_str()).unwrap(), s);
        }
        assert!("不存在的状态".parse::<KnowledgeLifecycle>().is_err());
        assert!("".parse::<KnowledgeLifecycle>().is_err());
    }
}
