//! 策略核心（detailed-design §12.1）：权限词汇 → 风险层级映射（固定，不可配置放宽）。

/// access → 风险层级；模型意图只能请求 ≤ 任务 auto_level 允许的最大风险。
pub fn risk_level(access: &str) -> &'static str {
    match access {
        "read" => "L0",
        "draft" => "L1",
        "edit-copy" => "L2",
        "overwrite" | "external-send" | "delete" => "L3",
        _ => "L0",
    }
}

/// L3 一律需要审批（§12.1：每次明确确认）。
pub fn requires_approval(risk: &str) -> bool {
    matches!(risk, "L2" | "L3")
}

/// 审批默认有效期（§12.2：10 分钟）。
pub const APPROVAL_TTL_MINUTES: i64 = 10;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_mapping_is_fixed() {
        assert_eq!(risk_level("read"), "L0");
        assert_eq!(risk_level("draft"), "L1");
        assert_eq!(risk_level("edit-copy"), "L2");
        assert_eq!(risk_level("overwrite"), "L3");
        assert_eq!(risk_level("delete"), "L3");
        assert_eq!(risk_level("external-send"), "L3");
        assert_eq!(risk_level("unknown"), "L0"); // 未知动作按只读对待，不放权
    }

    #[test]
    fn l2_l3_need_approval() {
        assert!(!requires_approval("L0"));
        assert!(!requires_approval("L1"));
        assert!(requires_approval("L2"));
        assert!(requires_approval("L3"));
    }
}
