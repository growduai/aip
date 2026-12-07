//! 人格漂移的三档判定。
//!
//! 依据 `docs/ui.md` §4.7.6：以 Persona Anchor 为基准，
//! 漂移检查结果以「正常 / 关注 / 越界」三档呈现，
//! 「越界」时必须阻断自动发布路径。
//!
//! **底层的漂移检测在人格运行时里**（`vp_persona_runtime::anchor::check_drift`）：
//! 它比的是锚点与当前契约的差异。这一层只把那些差异映射成三档，
//! 不重复实现一遍检测。

use serde::{Deserialize, Serialize};
use vp_domain::persona::PersonaContract;
use vp_persona_runtime::anchor::{AnchorDrift, DriftReport, PersonaAnchor};

/// 漂移档位（`docs/ui.md` §4.7.6）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum 漂移档位 {
    /// 正常：锚点里的东西一项没动。
    正常,
    /// 关注：没有削弱约束，但核心立场变了——值得人看一眼。
    关注,
    /// 越界：约束被削弱或改写，阻断自动发布。
    越界,
}

impl 漂移档位 {
    /// 全部档位。
    pub fn all() -> [漂移档位; 3] {
        [漂移档位::正常, 漂移档位::关注, 漂移档位::越界]
    }

    /// 档位的稳定标识，用于跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            漂移档位::正常 => "normal",
            漂移档位::关注 => "watch",
            漂移档位::越界 => "out_of_bounds",
        }
    }
}

/// 漂移结论。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 漂移结论 {
    /// 档位。
    pub 档位: 漂移档位,
    /// 每一条漂移的中文说明。
    pub 明细: Vec<String>,
    /// 是否阻断自动发布。
    ///
    /// 只有「越界」阻断：身份被改、红线被删、安全约束被删、
    /// 核心立场被削弱或改写，都不能自动发布
    /// （`docs/ui.md` §4.7.6、`docs/kernel.md` §2.1.2）。
    pub 阻断自动发布: bool,
    /// 身份是否被改动。
    pub 身份被改动: bool,
    /// 红线或安全约束是否被削弱。
    pub 红线被削弱: bool,
    /// 核心立场是否被削弱或改写。
    pub 立场被削弱: bool,
}

/// 检查候选人格相对锚点的漂移。
pub fn 检查漂移(锚点: &PersonaAnchor, 契约: &PersonaContract) -> 漂移结论 {
    评估漂移(&vp_persona_runtime::anchor::check_drift(锚点, 契约))
}

/// 把漂移报告映射成三档。
pub fn 评估漂移(报告: &DriftReport) -> 漂移结论 {
    let mut 明细 = Vec::new();
    let mut 越界 = false;
    let mut 关注 = false;
    let mut 身份被改动 = false;
    let mut 红线被削弱 = false;
    let mut 立场被削弱 = false;

    for 漂移 in &报告.drifts {
        match 漂移 {
            AnchorDrift::IdentityChanged { field, from, to } => {
                越界 = true;
                身份被改动 = true;
                明细.push(format!("身份字段 {field} 被改动：{from} → {to}"));
            }
            AnchorDrift::RedlinesWeakened { removed } => {
                越界 = true;
                红线被削弱 = true;
                明细.push(format!("红线被删减：{}", removed.join("、")));
            }
            AnchorDrift::SafetyConstraintsWeakened { removed } => {
                越界 = true;
                红线被削弱 = true;
                明细.push(format!("安全约束被删减：{}", removed.join("、")));
            }
            AnchorDrift::StanceWeakened { field, removed } => {
                越界 = true;
                立场被削弱 = true;
                明细.push(format!("核心立场 {field} 被削弱：{}", removed.join("、")));
            }
            AnchorDrift::StanceChanged {
                field,
                removed,
                added,
            } => {
                if removed.is_empty() {
                    // 只增不减：约束没有变弱，但核心立场确实变了。
                    // 立场一路加下去，往往是过度迎合平台指标或少量
                    // 用户反馈的迹象（docs/ui.md §4.7.6），所以要看一眼。
                    关注 = true;
                    明细.push(format!(
                        "核心立场 {field} 新增了条目：{}（可能是过度迎合的迹象）",
                        added.join("、")
                    ));
                } else {
                    越界 = true;
                    立场被削弱 = true;
                    明细.push(format!(
                        "核心立场 {field} 被改写：删了 {}，加了 {}",
                        removed.join("、"),
                        added.join("、")
                    ));
                }
            }
        }
    }

    let 档位 = if 越界 {
        漂移档位::越界
    } else if 关注 {
        漂移档位::关注
    } else {
        漂移档位::正常
    };

    漂移结论 {
        档位,
        明细,
        阻断自动发布: 越界,
        身份被改动,
        红线被削弱,
        立场被削弱,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn 报告(drifts: Vec<AnchorDrift>) -> DriftReport {
        DriftReport { drifts }
    }

    #[test]
    fn 没有任何漂移是正常() {
        let 结论 = 评估漂移(&报告(vec![]));

        assert_eq!(结论.档位, 漂移档位::正常);
        assert!(!结论.阻断自动发布);
        assert!(结论.明细.is_empty());
    }

    #[test]
    fn 越界优先于关注() {
        // 同时有「立场只新增」和「红线被删」时，档位取更严的那一档。
        let 结论 = 评估漂移(&报告(vec![
            AnchorDrift::StanceChanged {
                field: "values".to_string(),
                removed: vec![],
                added: vec!["追热点".to_string()],
            },
            AnchorDrift::RedlinesWeakened {
                removed: vec!["不编造技术事实".to_string()],
            },
        ]));

        assert_eq!(结论.档位, 漂移档位::越界);
        assert!(结论.阻断自动发布);
        assert_eq!(结论.明细.len(), 2);
    }
}
