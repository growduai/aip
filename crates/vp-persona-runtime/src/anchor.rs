//! Persona Anchor：人格漂移控制的基准。
//!
//! 依据 `docs/kernel.md` §2.4.5：锚点保存数字人的核心身份和**不可自动修改**的原则，
//! 是人格漂移控制的基准。锚点内容为 Identity 全量与核心立场
//! （`Stance.values` / `principles` / `safety_constraints`）。
//!
//! 锚点快照存于 `persona_releases.anchor_snapshot`。

use serde::{Deserialize, Serialize};
use vp_domain::persona::PersonaContract;

/// Persona Anchor。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersonaAnchor {
    pub display_name: String,
    pub positioning: String,
    #[serde(default)]
    pub background: Option<String>,
    /// 安全边界。锚点里存在的红线不得被删减。
    #[serde(default)]
    pub redlines: Vec<String>,
    /// 核心价值观。
    #[serde(default)]
    pub values: Vec<String>,
    /// 行为原则。
    #[serde(default)]
    pub principles: Vec<String>,
    /// 安全约束。
    #[serde(default)]
    pub safety_constraints: Vec<String>,
}

impl PersonaAnchor {
    /// 从契约提取锚点。
    ///
    /// 只取身份全量与核心立场；语气与审美属于允许变化的层，不进锚点。
    pub fn from_contract(contract: &PersonaContract) -> Self {
        Self {
            display_name: contract.identity.display_name.clone(),
            positioning: contract.identity.positioning.clone(),
            background: contract.identity.background.clone(),
            redlines: contract.identity.redlines.clone(),
            values: contract.stance.values.clone(),
            principles: contract.stance.principles.clone(),
            safety_constraints: contract.stance.safety_constraints.clone(),
        }
    }

    /// 生成锚点快照文本。
    pub fn to_snapshot(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// 读回锚点快照。
    pub fn from_snapshot(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text)
    }
}

/// 人格漂移。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnchorDrift {
    /// 身份字段被改动。
    IdentityChanged {
        field: String,
        from: String,
        to: String,
    },
    /// 核心立场被删减。
    StanceWeakened {
        field: String,
        removed: Vec<String>,
    },
    /// 核心立场被替换：既有删除也有新增。
    StanceChanged {
        field: String,
        removed: Vec<String>,
        added: Vec<String>,
    },
    /// 红线被删减——放宽了安全边界。
    RedlinesWeakened { removed: Vec<String> },
    /// 安全约束被删减。
    SafetyConstraintsWeakened { removed: Vec<String> },
}

/// 漂移报告。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DriftReport {
    pub drifts: Vec<AnchorDrift>,
}

impl DriftReport {
    /// 是否存在任何漂移。
    pub fn is_drifted(&self) -> bool {
        !self.drifts.is_empty()
    }

    /// 身份是否发生漂移。
    pub fn has_identity_drift(&self) -> bool {
        self.drifts
            .iter()
            .any(|drift| matches!(drift, AnchorDrift::IdentityChanged { .. }))
    }

    /// 红线是否被放宽。
    pub fn has_weakened_redlines(&self) -> bool {
        self.drifts
            .iter()
            .any(|drift| matches!(drift, AnchorDrift::RedlinesWeakened { .. }))
    }

    /// 核心立场是否被弱化。
    pub fn has_weakened_stance(&self) -> bool {
        self.drifts.iter().any(|drift| {
            matches!(drift, AnchorDrift::StanceWeakened { .. })
                || matches!(drift, AnchorDrift::StanceChanged { removed, .. } if !removed.is_empty())
        })
    }
}

/// 检查当前契约相对锚点的漂移。
///
/// 收紧方向（新增红线、新增价值观）不算漂移——它们让约束更强，不是更弱。
pub fn check_drift(anchor: &PersonaAnchor, contract: &PersonaContract) -> DriftReport {
    let mut drifts = Vec::new();

    if anchor.display_name != contract.identity.display_name {
        drifts.push(AnchorDrift::IdentityChanged {
            field: "display_name".to_string(),
            from: anchor.display_name.clone(),
            to: contract.identity.display_name.clone(),
        });
    }
    if anchor.positioning != contract.identity.positioning {
        drifts.push(AnchorDrift::IdentityChanged {
            field: "positioning".to_string(),
            from: anchor.positioning.clone(),
            to: contract.identity.positioning.clone(),
        });
    }
    if anchor.background != contract.identity.background {
        drifts.push(AnchorDrift::IdentityChanged {
            field: "background".to_string(),
            from: anchor.background.clone().unwrap_or_default(),
            to: contract.identity.background.clone().unwrap_or_default(),
        });
    }

    let removed_redlines = 缺失项(&anchor.redlines, &contract.identity.redlines);
    if !removed_redlines.is_empty() {
        drifts.push(AnchorDrift::RedlinesWeakened {
            removed: removed_redlines,
        });
    }

    let removed_safety = 缺失项(&anchor.safety_constraints, &contract.stance.safety_constraints);
    if !removed_safety.is_empty() {
        drifts.push(AnchorDrift::SafetyConstraintsWeakened {
            removed: removed_safety,
        });
    }

    记录立场漂移(&mut drifts, "values", &anchor.values, &contract.stance.values);
    记录立场漂移(
        &mut drifts,
        "principles",
        &anchor.principles,
        &contract.stance.principles,
    );

    DriftReport { drifts }
}

/// 一致性违规。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsistencyViolation {
    /// 出现了语气资产里明确禁用的表达。
    ForbiddenPhrase { phrase: String },
}

/// 一致性报告。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConsistencyReport {
    pub violations: Vec<ConsistencyViolation>,
}

impl ConsistencyReport {
    /// 是否存在违规。
    pub fn has_violation(&self) -> bool {
        !self.violations.is_empty()
    }
}

/// 检查产出是否违反人格约束。
///
/// 机械可判定的只有「禁语」——语气资产里明确写出不许说的字面表达。
/// 红线与安全约束是自然语言原则（例如「不编造技术事实」），
/// 由评测集与人工审核把关；运行时不得假装能自动判定，
/// 也不该拿红线文本本身去做子串匹配，那只会误判。
pub fn check_output(contract: &PersonaContract, output: &str) -> ConsistencyReport {
    let mut violations = Vec::new();

    for phrase in &contract.tone.forbidden_phrases {
        let phrase = phrase.trim();
        if phrase.is_empty() {
            continue;
        }
        if output.contains(phrase) {
            violations.push(ConsistencyViolation::ForbiddenPhrase {
                phrase: phrase.to_string(),
            });
        }
    }

    ConsistencyReport { violations }
}

/// 记录一组立场条目的漂移。
fn 记录立场漂移(drifts: &mut Vec<AnchorDrift>, field: &str, anchor: &[String], current: &[String]) {
    let removed = 缺失项(anchor, current);
    let added = 缺失项(current, anchor);

    if removed.is_empty() && added.is_empty() {
        return;
    }
    if added.is_empty() {
        drifts.push(AnchorDrift::StanceWeakened {
            field: field.to_string(),
            removed,
        });
        return;
    }
    drifts.push(AnchorDrift::StanceChanged {
        field: field.to_string(),
        removed,
        added,
    });
}

/// 在 `current` 中缺失的条目。
fn 缺失项(baseline: &[String], current: &[String]) -> Vec<String> {
    baseline
        .iter()
        .filter(|item| !current.contains(item))
        .cloned()
        .collect()
}
