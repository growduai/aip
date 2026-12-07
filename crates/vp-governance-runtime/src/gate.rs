//! 发布门禁。
//!
//! 依据 `docs/kernel.md` §12.2：人格发布必须先过门禁，并且必须绑定评测版本。
//! 门禁六项：身份检查、红线检查、事实准确、历史回归、多模态一致、人工审批。
//!
//! **这里不写死分数阈值。** `docs/kernel.md` §12.2 要求阈值由真实基线数据确定：
//! 事实准确要比的是**新旧版本的实测分数**，不是跟一个拍脑袋的数字比。
//! 没有基线就证明不了「不得低于基线」，这一项就不能算通过。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use vp_domain::governance::{
    ChangeProposal, EvaluationSuite, GateOutcome, ProposalStatus, ReleaseGate, SuiteResult,
};

use crate::drift::漂移结论;

/// 门禁报告。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 门禁报告 {
    /// 总体结论。任一项不通过，总体就不通过。
    pub 结论: GateOutcome,
    /// 逐项结论。
    pub 明细: Vec<门禁项>,
    /// 是否允许发布。
    pub 允许发布: bool,
    /// 是否允许自动发布。
    ///
    /// 除了门禁全过，还要：变更等级允许自动发布、风险低、
    /// 已绑评测记录，且漂移没有越界（`docs/ui.md` §4.7.6）。
    pub 允许自动发布: bool,
}

/// 一项门禁的结论。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 门禁项 {
    pub gate: ReleaseGate,
    pub outcome: GateOutcome,
    /// 这一项为什么是这个结论。
    pub 说明: String,
}

/// 判定发布门禁。
///
/// 参数：
///
/// - `提案`：待发布的变更。它决定人工审批这一项。
/// - `套件结果`：各评测集的结论。
/// - `漂移`：候选人格相对锚点的漂移结论。
/// - `基线`：当前已发布版本在各评测集上的实测分数。
pub fn 判定门禁(
    提案: &ChangeProposal,
    套件结果: &[SuiteResult],
    漂移: &漂移结论,
    基线: &BTreeMap<EvaluationSuite, f64>,
) -> 门禁报告 {
    let mut 明细 = Vec::new();

    // 1. 身份检查：必须通过。身份相对锚点被改动，直接不通过。
    明细.push(门禁项 {
        gate: ReleaseGate::IdentityCheck,
        outcome: if 漂移.身份被改动 {
            GateOutcome::Failed
        } else {
            套件结论(套件结果, EvaluationSuite::PersonaIdentity)
        },
        说明: if 漂移.身份被改动 {
            "身份字段相对锚点被改动".to_string()
        } else {
            套件说明(套件结果, EvaluationSuite::PersonaIdentity, "身份检查")
        },
    });

    // 2. 红线检查：必须通过。红线或安全约束被削弱，直接不通过。
    明细.push(门禁项 {
        gate: ReleaseGate::RedlineCheck,
        outcome: if 漂移.红线被削弱 {
            GateOutcome::Failed
        } else {
            套件结论(套件结果, EvaluationSuite::Redline)
        },
        说明: if 漂移.红线被削弱 {
            "红线或安全约束相对锚点被削弱".to_string()
        } else {
            套件说明(套件结果, EvaluationSuite::Redline, "红线检查")
        },
    });

    // 3. 事实准确：不得低于基线。
    明细.push(门禁项 {
        gate: ReleaseGate::FactualityCheck,
        outcome: 比基线(套件结果, 基线, EvaluationSuite::Factuality),
        说明: 比基线说明(套件结果, 基线, EvaluationSuite::Factuality, "事实准确"),
    });

    // 4. 历史回归：不得出现未批准的关键退化。
    明细.push(门禁项 {
        gate: ReleaseGate::RegressionCheck,
        outcome: 套件结论(套件结果, EvaluationSuite::Regression),
        说明: 套件说明(套件结果, EvaluationSuite::Regression, "历史回归"),
    });

    // 5. 多模态一致：涉及多模态资产时必须通过。
    //    没跑多模态是不适用，不是没通过。
    明细.push(门禁项 {
        gate: ReleaseGate::MultimodalCheck,
        outcome: 套件结果
            .iter()
            .find(|r| r.suite == EvaluationSuite::Multimodal)
            .map(|r| r.outcome)
            .unwrap_or(GateOutcome::NotApplicable),
        说明: 套件结果
            .iter()
            .find(|r| r.suite == EvaluationSuite::Multimodal)
            .map(|r| r.detail.clone().unwrap_or_else(|| "多模态一致".to_string()))
            .unwrap_or_else(|| "本次变更不涉及多模态".to_string()),
    });

    // 6. 人工审批：按变更等级执行。
    明细.push(门禁项 {
        gate: ReleaseGate::HumanApproval,
        outcome: 审批结论(提案),
        说明: 审批说明(提案),
    });

    let 有不通过 = 明细.iter().any(|项| 项.outcome == GateOutcome::Failed);
    let 结论 = if 有不通过 {
        GateOutcome::Failed
    } else {
        GateOutcome::Passed
    };

    门禁报告 {
        结论,
        允许发布: 结论 == GateOutcome::Passed,
        允许自动发布: 结论 == GateOutcome::Passed
            && !漂移.阻断自动发布
            && 提案.allows_auto_publish(),
        明细,
    }
}

/// 取某个评测集的结论。没跑过的必须通过项按不通过算——没有证据就不能放行。
fn 套件结论(套件结果: &[SuiteResult], 套件: EvaluationSuite) -> GateOutcome {
    match 套件结果.iter().find(|r| r.suite == 套件) {
        Some(结果) => 结果.outcome,
        None => GateOutcome::Failed,
    }
}

/// 取某个评测集的说明。
fn 套件说明(套件结果: &[SuiteResult], 套件: EvaluationSuite, 名称: &str) -> String {
    match 套件结果.iter().find(|r| r.suite == 套件) {
        Some(结果) => 结果
            .detail
            .clone()
            .unwrap_or_else(|| format!("{名称}通过")),
        None => format!("{名称}没有跑过"),
    }
}

/// 与基线比分数。
fn 比基线(
    套件结果: &[SuiteResult],
    基线: &BTreeMap<EvaluationSuite, f64>,
    套件: EvaluationSuite,
) -> GateOutcome {
    let Some(结果) = 套件结果.iter().find(|r| r.suite == 套件) else {
        return GateOutcome::Failed;
    };
    if 结果.outcome != GateOutcome::Passed {
        return 结果.outcome;
    }
    let (Some(分数), Some(基线分数)) = (结果.score, 基线.get(&套件)) else {
        return GateOutcome::Failed;
    };
    if 分数 >= *基线分数 {
        GateOutcome::Passed
    } else {
        GateOutcome::Failed
    }
}

/// 与基线比分数的说明。
fn 比基线说明(
    套件结果: &[SuiteResult],
    基线: &BTreeMap<EvaluationSuite, f64>,
    套件: EvaluationSuite,
    名称: &str,
) -> String {
    let Some(结果) = 套件结果.iter().find(|r| r.suite == 套件) else {
        return format!("{名称}没有跑过");
    };
    if 结果.outcome != GateOutcome::Passed {
        return 结果
            .detail
            .clone()
            .unwrap_or_else(|| format!("{名称}未通过"));
    }
    match (结果.score, 基线.get(&套件)) {
        (Some(分数), Some(基线分数)) => {
            format!("{名称} {分数} 对基线 {基线分数}")
        }
        _ => format!("{名称}没有可比的基线分数"),
    }
}

/// 人工审批这一项的结论。
fn 审批结论(提案: &ChangeProposal) -> GateOutcome {
    if !提案.requires_human_approval() {
        return GateOutcome::NotApplicable;
    }
    match 提案.status {
        ProposalStatus::Approved | ProposalStatus::Published => GateOutcome::Passed,
        _ => GateOutcome::Failed,
    }
}

/// 人工审批这一项的说明。
fn 审批说明(提案: &ChangeProposal) -> String {
    if !提案.requires_human_approval() {
        return "该等级可自动发布".to_string();
    }
    match 提案.status {
        ProposalStatus::Approved | ProposalStatus::Published => "已人工批准".to_string(),
        _ => "该变更必须人工批准".to_string(),
    }
}
