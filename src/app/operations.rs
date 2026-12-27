//! 操作登记（capabilities.md §3）：AIP 按能力 ID 与操作登记输入形态、外部影响和审核要求。
//! 未登记的能力调用仍可经 `capability invoke` 手动执行，但不会出现在界面和编排模板里。
use serde::Serialize;

use crate::error::Result;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct OperationSpec {
    pub capability: &'static str,
    pub operation: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// 输入类型，按顺序对应请求 inputs；`*` 表示零到多个。
    pub input_kinds: &'static [&'static str],
    /// 可选的平台取值；为空表示不限制。
    pub platforms: &'static [&'static str],
    /// none：只读或本地转换；publish：会在外部平台产生可见结果。
    pub external: &'static str,
    /// 完成后是否需要人工审核。
    pub review: bool,
    /// 需要宿主注入平台账号凭据（经环境变量，不进请求）。
    #[serde(default)]
    pub account: bool,
}

pub const REGISTRY: &[OperationSpec] = &[
    OperationSpec {
        capability: "aid",
        operation: "article.adapt",
        title: "图文适配",
        description: "把一篇审定文档和已授权图片转成平台图文包与隔离预览，不上传。",
        input_kinds: &["document", "*image"],
        platforms: &["wechat"],
        external: "none",
        review: true,
        account: false,
    },
    OperationSpec {
        capability: "aiu",
        operation: "publish.check",
        title: "分发前检查",
        description: "核对交付物摘要、平台限额、账号引用与发布确认，只读，不产生外部影响。",
        input_kinds: &["article_bundle|video"],
        platforms: &[],
        external: "none",
        review: false,
        account: false,
    },
    OperationSpec {
        capability: "aiu",
        operation: "publish.submit",
        title: "提交发布",
        description: "向一个平台的一个账号提交一份已审核交付物并创建草稿，不群发。目前只支持公众号，需要封面图。",
        input_kinds: &["article_bundle", "cover"],
        platforms: &["wechat"],
        external: "publish",
        review: true,
        account: true,
    },
    OperationSpec {
        capability: "aiu",
        operation: "publish.status",
        title: "查询发布状态",
        description: "按发布意图 ID 查询草稿状态，不重发。目前只支持公众号。",
        input_kinds: &[],
        platforms: &["wechat"],
        external: "none",
        review: false,
        account: true,
    },
];

pub fn find(capability: &str, operation: &str) -> Option<&'static OperationSpec> {
    REGISTRY
        .iter()
        .find(|s| s.capability == capability && s.operation == operation)
}

/// 发布类操作必须附带确认摘要：发布意图 ID 与幂等键。缺任一项都不得执行。
pub fn confirmation_error(spec: &OperationSpec, options: &serde_json::Value) -> Option<String> {
    if spec.external != "publish" {
        return None;
    }
    let confirmation = options.get("confirmation");
    let intent = confirmation
        .and_then(|c| c.get("intent_id"))
        .and_then(|v| v.as_str());
    let key = confirmation
        .and_then(|c| c.get("idempotency_key"))
        .and_then(|v| v.as_str());
    match (intent, key) {
        (Some(i), Some(k)) if !i.trim().is_empty() && !k.trim().is_empty() => None,
        _ => Some(format!(
            "{} 是发布类操作，请求 options.confirmation 需包含 intent_id 与 idempotency_key",
            spec.operation
        )),
    }
}

/// 登记表与当前工作区安装状态的合并视图，供 CLI 与 Web 共用。
pub async fn overview(pool: &sqlx::SqlitePool) -> Result<Vec<serde_json::Value>> {
    let report = super::capability::report(pool).await?;
    Ok(REGISTRY
        .iter()
        .map(|spec| {
            let installed = report.iter().find(|c| c.id == spec.capability);
            serde_json::json!({
                "capability": spec.capability,
                "operation": spec.operation,
                "title": spec.title,
                "description": spec.description,
                "input_kinds": spec.input_kinds,
                "platforms": spec.platforms,
                "external": spec.external,
                "review": spec.review,
                "account": spec.account,
                "installed": installed.is_some(),
                "ready": installed.is_some_and(|c| c.enabled && c.issues.is_empty()),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn publish_requires_confirmation_and_readonly_does_not() {
        let submit = find("aiu", "publish.submit").unwrap();
        assert!(confirmation_error(submit, &json!({})).is_some());
        assert!(confirmation_error(submit, &json!({"confirmation":{"intent_id":"i"}})).is_some());
        assert!(confirmation_error(
            submit,
            &json!({"confirmation":{"intent_id":"i","idempotency_key":"k"}})
        )
        .is_none());
        let check = find("aiu", "publish.check").unwrap();
        assert!(confirmation_error(check, &json!({})).is_none());
        assert!(find("aid", "article.adapt").unwrap().review);
    }
}
