//! 记忆冲突识别。
//!
//! 依据 `docs/kernel.md` §4.4：Memory Runtime 的职责里有一项「冲突识别」，
//! §13.3 的 P2 实现清单里也写着「合并与冲突识别」。
//!
//! 这里做的是**确定性召回**，不是语义裁决：系统不调模型、不发远程请求，
//! 只用两条可解释的规则找出「互相矛盾」的候选对，交给人裁决。
//! 判定权归人——与记忆写入的人工确认边界（`docs/kernel.md` §2.2.5）一致。

use std::collections::BTreeSet;

use vp_domain::memory::MemoryItem;

/// 冲突种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    /// 极性冲突：同一件事，一正一反。
    Polarity,
    /// 取值冲突：同一件事，取值不同。
    Value,
}

impl ConflictKind {
    /// 类型的稳定标识，用于跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Polarity => "polarity",
            Self::Value => "value",
        }
    }
}

/// 一对冲突候选。
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MemoryConflict {
    /// 左侧记忆标识。
    pub left_id: String,
    /// 右侧记忆标识。
    pub right_id: String,
    /// 冲突种类。
    pub kind: ConflictKind,
    /// 相似度：越接近 1 越像在说同一件事。
    pub similarity: f64,
    /// 说明为什么判为冲突。
    pub note: String,
}

/// 否定词表。
///
/// 中文里表达相反态度主要靠这些词；命中即认为语气相反。
const NEGATIONS: &[&str] = &[
    "不", "别", "无", "非", "未", "没", "没有", "并不", "从不", "毫无", "缺少",
];

/// 极性冲突的包含度阈值。
const POLARITY_THRESHOLD: f64 = 0.8;

/// 判断两条记忆是否构成冲突。
///
/// 只在**同一记忆类型**之间判断：不同类型的记忆讲的不是一回事，
/// 不构成冲突。
pub fn detect_pair(left: &MemoryItem, right: &MemoryItem) -> Option<MemoryConflict> {
    if left.memory_type != right.memory_type {
        return None;
    }
    if left.memory_id == right.memory_id {
        return None;
    }

    if let Some(冲突) = 检测极性冲突(left, right) {
        return Some(冲突);
    }
    检测取值冲突(left, right)
}

/// 极性冲突：去掉否定词后说的是同一件事，但否定语气不同。
fn 检测极性冲突(left: &MemoryItem, right: &MemoryItem) -> Option<MemoryConflict> {
    let 左原文 = 归一化(&left.content);
    let 右原文 = 归一化(&right.content);
    if 左原文 == 右原文 {
        return None;
    }

    let 左去否定 = 去掉否定词(&左原文);
    let 右去否定 = 去掉否定词(&右原文);
    if 左去否定 == 右去否定 && 左去否定.is_empty() {
        return None;
    }

    let 相似度 = 包含度(&左去否定, &右去否定);
    if 相似度 < POLARITY_THRESHOLD {
        return None;
    }
    if 否定词个数(&左原文) == 否定词个数(&右原文) {
        return None;
    }

    Some(MemoryConflict {
        left_id: left.memory_id.clone(),
        right_id: right.memory_id.clone(),
        kind: ConflictKind::Polarity,
        similarity: 相似度,
        note: "同一件事，两条记忆的语气相反".to_string(),
    })
}

/// 取值冲突：去掉数字后完全一样，但数字不同。
fn 检测取值冲突(left: &MemoryItem, right: &MemoryItem) -> Option<MemoryConflict> {
    let 左原文 = 归一化(&left.content);
    let 右原文 = 归一化(&right.content);
    if 左原文 == 右原文 {
        return None;
    }

    let 左数字 = 抽取数字(&左原文);
    let 右数字 = 抽取数字(&右原文);
    if 左数字.is_empty() || 右数字.is_empty() || 左数字 == 右数字 {
        return None;
    }

    let 左去数字 = 去掉数字(&左原文);
    let 右去数字 = 去掉数字(&右原文);
    if 左去数字 != 右去数字 {
        return None;
    }

    Some(MemoryConflict {
        left_id: left.memory_id.clone(),
        right_id: right.memory_id.clone(),
        kind: ConflictKind::Value,
        similarity: 包含度(&左原文, &右原文),
        note: "同一件事，两条记忆的取值不同".to_string(),
    })
}

/// 归一化：去掉空白、统一小写。
fn 归一化(文本: &str) -> String {
    文本.split_whitespace().collect::<Vec<_>>().join("").to_lowercase()
}

/// 去掉否定词，返回剩下的文本与被去掉的否定词个数。
fn 去掉否定词(文本: &str) -> String {
    let mut 结果 = String::with_capacity(文本.len());
    for 字符 in 文本.chars() {
        if !NEGATIONS.iter().any(|词| 字符.to_string() == *词) {
            结果.push(字符);
        }
    }
    结果
}

/// 数一数否定词出现多少次。
fn 否定词个数(文本: &str) -> usize {
    let mut 次数 = 0;
    for 词 in NEGATIONS {
        次数 += 文本.matches(*词).count();
    }
    次数
}

/// 抽取文本里的数字片段。
///
/// 中文正文里的数字多是汉字（「三杯」而不是「3 杯」），
/// 所以 ASCII 数字与中文数字都算数字。
fn 抽取数字(文本: &str) -> Vec<String> {
    let mut 结果: Vec<String> = Vec::new();
    let mut 当前 = String::new();
    for 字符 in 文本.chars() {
        if 字符.is_ascii_digit() {
            当前.push(字符);
        } else if is_中文数字(字符) {
            // 汉字数字各自成段：「三百」是两个数字，不是三百。
            if !当前.is_empty() {
                结果.push(std::mem::take(&mut 当前));
            }
            结果.push(字符.to_string());
        } else if !当前.is_empty() {
            结果.push(std::mem::take(&mut 当前));
        }
    }
    if !当前.is_empty() {
        结果.push(当前);
    }
    结果
}

/// 去掉文本里的数字片段。
fn 去掉数字(文本: &str) -> String {
    let mut 结果 = String::with_capacity(文本.len());
    for 字符 in 文本.chars() {
        if 字符.is_ascii_digit() || is_中文数字(字符) {
            continue;
        }
        结果.push(字符);
    }
    结果
}

/// 是否是中文数字。
fn is_中文数字(字符: char) -> bool {
    matches!(
        字符,
        '零' | '〇'
            | '一'
            | '二'
            | '两'
            | '三'
            | '四'
            | '五'
            | '六'
            | '七'
            | '八'
            | '九'
            | '十'
            | '百'
            | '千'
            | '万'
            | '亿'
    )
}

/// 字符集合的包含度：交集占较小一方的比例。
///
/// 用包含度而不是 Jaccard：短句里「我每天喝三杯咖啡」与「我不喝咖啡」
/// 去掉否定后是包含关系，Jaccard 只有 0.25，包含度才是 1.0。
fn 包含度(左: &str, 右: &str) -> f64 {
    let 左集: BTreeSet<char> = 左.chars().collect();
    let 右集: BTreeSet<char> = 右.chars().collect();
    if 左集.is_empty() || 右集.is_empty() {
        return 0.0;
    }
    let 交集 = 左集.intersection(&右集).count();
    let 较小 = 左集.len().min(右集.len());
    交集 as f64 / 较小 as f64
}

/// 在一组记忆里找出所有冲突候选对。
///
/// 只看还在生效的记忆：已失效与已被合并的不再参与判断。
pub fn detect_conflicts(items: &[MemoryItem]) -> Vec<MemoryConflict> {
    let 有效: Vec<&MemoryItem> = items
        .iter()
        .filter(|item| {
            matches!(
                item.status,
                vp_domain::memory::MemoryStatus::Candidate | vp_domain::memory::MemoryStatus::Confirmed
            )
        })
        .collect();

    let mut 冲突 = Vec::new();
    for (序号, 左) in 有效.iter().enumerate() {
        for 右 in 有效.iter().skip(序号 + 1) {
            if let Some(命中) = detect_pair(左, 右) {
                冲突.push(命中);
            }
        }
    }

    // 相似度高的排前面，方便人先看最像矛盾的那一对。
    冲突.sort_by(|a, b| {
        b.similarity
            .partial_cmp(&a.similarity)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.left_id.cmp(&b.left_id))
    });
    冲突
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 归一化去掉空白并转小写() {
        assert_eq!(归一化("  用户 喜欢 咖啡 "), "用户喜欢咖啡");
        assert_eq!(归一化("User Likes Coffee"), "userlikescoffee");
    }

    #[test]
    fn 去掉否定词后剩下断言本身() {
        assert_eq!(去掉否定词("用户不喜欢喝咖啡"), "用户喜欢喝咖啡");
        assert_eq!(去掉否定词("用户喜欢喝咖啡"), "用户喜欢喝咖啡");
    }

    #[test]
    fn 否定词个数按出现次数算() {
        assert_eq!(否定词个数("用户不喜欢喝咖啡"), 1);
        assert_eq!(否定词个数("用户不喜欢咖啡，也不喝茶"), 2);
        assert_eq!(否定词个数("用户喜欢喝咖啡"), 0);
    }

    #[test]
    fn 数字片段汉字与阿拉伯数字都算() {
        assert_eq!(抽取数字("每天喝三杯咖啡"), vec!["三".to_string()]);
        assert_eq!(抽取数字("每天喝3杯咖啡"), vec!["3".to_string()]);
        assert_eq!(抽取数字("每天喝咖啡"), Vec::<String>::new());
    }

    #[test]
    fn 去掉数字后剩下同一句话() {
        assert_eq!(去掉数字("每天喝三杯咖啡"), "每天喝杯咖啡");
        assert_eq!(去掉数字("每天喝3杯咖啡"), "每天喝杯咖啡");
    }

    #[test]
    fn 包含度衡量交集占较小一方的比例() {
        assert_eq!(包含度("用户喜欢喝咖啡", "用户喜欢喝咖啡"), 1.0);
        assert!((包含度("我喝咖啡", "我每天喝三杯咖啡") - 1.0).abs() < 1e-9);
        assert_eq!(包含度("", "abc"), 0.0);
    }

    #[test]
    fn 冲突种类标识稳定() {
        assert_eq!(ConflictKind::Polarity.as_str(), "polarity");
        assert_eq!(ConflictKind::Value.as_str(), "value");
    }
}
