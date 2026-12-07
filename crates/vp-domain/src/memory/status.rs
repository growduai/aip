//! 记忆状态机。
//!
//! 依据 `docs/ui.md` §3.4：记忆状态是 `candidate`（待确认）/ `confirmed`（已确认）/
//! `superseded`（已被合并）/ `expired`（已失效）。
//!
//! 关键约束（`docs/kernel.md` §2.2.5）：记忆的自动提取允许，自动写入必须经人工确认，
//! 所以只有 `candidate → confirmed` 这一条路能写进长期记忆，且必须带确认人。

use serde::{Deserialize, Serialize};

/// 记忆状态，共 4 个。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryStatus {
    /// 待确认：自动提取出来的候选，尚未经人工确认。
    Candidate,
    /// 已确认：经过人工确认，进入长期记忆。
    Confirmed,
    /// 已被合并：被另一条记忆取代。
    Superseded,
    /// 已失效。
    Expired,
}

/// 状态字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的记忆状态：{0}")]
pub struct MemoryStatusParseError(pub String);

impl MemoryStatus {
    /// 全部状态。
    pub fn all() -> [MemoryStatus; 4] {
        [
            MemoryStatus::Candidate,
            MemoryStatus::Confirmed,
            MemoryStatus::Superseded,
            MemoryStatus::Expired,
        ]
    }

    /// 状态的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            MemoryStatus::Candidate => "candidate",
            MemoryStatus::Confirmed => "confirmed",
            MemoryStatus::Superseded => "superseded",
            MemoryStatus::Expired => "expired",
        }
    }

    /// 解析状态字符串。
    pub fn parse(text: &str) -> Result<Self, MemoryStatusParseError> {
        MemoryStatus::all()
            .into_iter()
            .find(|status| status.as_str() == text)
            .ok_or_else(|| MemoryStatusParseError(text.to_string()))
    }

    /// 是否为终态：此后不再有任何流转。
    pub fn is_terminal(&self) -> bool {
        matches!(self, MemoryStatus::Superseded | MemoryStatus::Expired)
    }

    /// 允许的后继状态。
    pub fn allowed_transitions(&self) -> &'static [MemoryStatus] {
        use MemoryStatus::*;
        match self {
            // 候选要么被人工确认，要么被作废。
            Candidate => &[Confirmed, Expired],
            // 已确认的可以退回待确认（修订后要重新确认），也可以被合并或标记失效。
            Confirmed => &[Candidate, Superseded, Expired],
            Superseded => &[],
            Expired => &[],
        }
    }

    /// 是否允许流转到目标状态。
    pub fn can_transition_to(&self, next: MemoryStatus) -> bool {
        self.allowed_transitions().contains(&next)
    }

    /// 是否已经过人工确认。
    pub fn is_confirmed(&self) -> bool {
        matches!(self, MemoryStatus::Confirmed)
    }
}

impl std::str::FromStr for MemoryStatus {
    type Err = MemoryStatusParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        MemoryStatus::parse(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn 状态标识互不重复() {
        let mut seen = BTreeSet::new();
        for status in MemoryStatus::all() {
            assert!(seen.insert(status.as_str()), "{} 标识重复", status.as_str());
        }
    }

    #[test]
    fn 状态标识与数据库检查约束一致() {
        let allowed = ["candidate", "confirmed", "superseded", "expired"];
        for status in MemoryStatus::all() {
            assert!(
                allowed.contains(&status.as_str()),
                "{} 不在数据库枚举内",
                status.as_str()
            );
        }
    }

    #[test]
    fn 候选只能走向已确认或已失效() {
        let candidate = MemoryStatus::Candidate;
        assert!(candidate.can_transition_to(MemoryStatus::Confirmed));
        assert!(candidate.can_transition_to(MemoryStatus::Expired));
        assert!(!candidate.can_transition_to(MemoryStatus::Superseded));
    }

    #[test]
    fn 终态没有后继() {
        for status in MemoryStatus::all() {
            if status.is_terminal() {
                assert!(
                    status.allowed_transitions().is_empty(),
                    "{status:?} 是终态却仍有后继"
                );
            }
        }
    }

    #[test]
    fn 状态可往返解析() {
        for status in MemoryStatus::all() {
            assert_eq!(MemoryStatus::parse(status.as_str()).unwrap(), status);
        }
        assert!("不存在的状态".parse::<MemoryStatus>().is_err());
    }
}
