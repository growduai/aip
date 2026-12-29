//! 操作登记：宿主不内置能力清单，操作约束由能力方在 `capability.toml` 的
//! `operation_specs` 声明；本模块只做解析、合并与校验（capabilities.md §3）。
//! 清单没声明的操作就是没登记——宿主不替能力方猜，也不再保留旧版内置登记。
use serde::{Deserialize, Serialize};

use crate::error::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OperationSpec {
    pub capability: String,
    pub operation: String,
    pub title: String,
    pub description: String,
    /// 输入类型，按顺序对应请求 inputs；`*` 表示零到多个。
    pub input_kinds: Vec<String>,
    /// 可选的平台取值；为空表示不限制。
    pub platforms: Vec<String>,
    /// none：只读或本地转换；publish：会在外部平台产生可见结果。
    pub external: String,
    /// 完成后是否需要人工审核。
    pub review: bool,
    /// 需要宿主注入平台账号凭据（经环境变量，不进请求）。
    #[serde(default)]
    pub account: bool,
    /// 账号 ID 格式：前缀与长度，由能力方声明。
    #[serde(default)]
    pub account_prefix: Option<String>,
    #[serde(default)]
    pub account_length: Option<usize>,
}

/// 从能力清单的声明构造操作规格。
fn from_declaration(
    capability: &str,
    operation: &str,
    declaration: &crate::app::capability::OperationDeclaration,
) -> OperationSpec {
    OperationSpec {
        capability: capability.to_string(),
        operation: operation.to_string(),
        title: declaration
            .title
            .clone()
            .unwrap_or_else(|| operation.to_string()),
        description: declaration.description.clone().unwrap_or_default(),
        input_kinds: declaration.input_kinds.clone(),
        platforms: declaration.platforms.clone(),
        external: if declaration.external.is_empty() {
            "none".to_string()
        } else {
            declaration.external.clone()
        },
        review: declaration.review,
        account: declaration.account,
        account_prefix: declaration.account_prefix.clone(),
        account_length: declaration.account_length,
    }
}

/// 解析操作规格：只看已安装能力的清单声明。清单没声明就是没登记。
pub async fn spec(
    pool: &sqlx::SqlitePool,
    capability: &str,
    operation: &str,
) -> Result<Option<OperationSpec>> {
    for installed in super::capability::installed(pool).await? {
        if installed.manifest.id != capability {
            continue;
        }
        if let Some(declaration) = installed.manifest.operation_specs.get(operation) {
            return Ok(Some(from_declaration(capability, operation, declaration)));
        }
    }
    Ok(None)
}

/// 当前工作区可用的全部操作：来自已安装能力的清单声明。
pub async fn available(pool: &sqlx::SqlitePool) -> Result<Vec<OperationSpec>> {
    let mut specs: Vec<OperationSpec> = Vec::new();
    for installed in super::capability::installed(pool).await? {
        let id = installed.manifest.id.clone();
        for (operation, declaration) in &installed.manifest.operation_specs {
            specs.push(from_declaration(&id, operation, declaration));
        }
    }
    Ok(specs)
}

/// 工作区已知平台集合，来自能力声明，宿主不内置平台名。
pub async fn platforms(pool: &sqlx::SqlitePool) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for spec in available(pool).await? {
        for platform in spec.platforms {
            if !out.contains(&platform) {
                out.push(platform);
            }
        }
    }
    Ok(out)
}

/// 某平台的账号凭据格式规则，由能力声明给出。
pub async fn account_rule(
    pool: &sqlx::SqlitePool,
    platform: &str,
) -> Result<Option<(Option<String>, Option<usize>)>> {
    for spec in available(pool).await? {
        if spec.account && spec.platforms.iter().any(|p| p == platform) {
            return Ok(Some((spec.account_prefix.clone(), spec.account_length)));
        }
    }
    Ok(None)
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

/// 操作是否支持该平台。声明未限制平台时一律允许。
pub fn platform_error(spec: &OperationSpec, platform: &str) -> Option<String> {
    if spec.platforms.is_empty() || platform.is_empty() {
        return None;
    }
    if spec.platforms.iter().any(|p| p == platform) {
        return None;
    }
    Some(format!(
        "{} 不支持平台 {platform}，支持：{}",
        spec.operation,
        spec.platforms.join(", ")
    ))
}

/// 登记表与当前工作区安装状态的合并视图，供 CLI 与 Web 共用。
pub async fn overview(pool: &sqlx::SqlitePool) -> Result<Vec<serde_json::Value>> {
    let report = super::capability::report(pool).await?;
    let usable = super::capability::usable(pool, None).await?;
    Ok(available(pool)
        .await?
        .into_iter()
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
                "ready": usable.iter().any(|cap|cap.manifest.id==spec.capability),
            })
        })
        .collect())
}

/// 人工审核的契约是工具、审核、交付三步，调用方只能加强审核。
pub fn task_steps(
    spec: &OperationSpec,
    request: &serde_json::Value,
    require_review: bool,
) -> Vec<super::task::StepSpec> {
    use super::task::StepSpec;
    let mut steps = vec![StepSpec {
        kind: "tool".into(),
        name: Some(spec.capability.clone()),
        content: Some(request.to_string()),
    }];
    if spec.review || require_review {
        steps.push(StepSpec {
            kind: "review".into(),
            name: None,
            content: None,
        });
    }
    steps.push(StepSpec {
        kind: "deliver".into(),
        name: None,
        content: None,
    });
    steps
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// 造一条声明：清单说什么，规格就是什么。
    fn declared(
        capability: &str,
        operation: &str,
        external: &str,
        review: bool,
        platforms: &[&str],
    ) -> OperationSpec {
        OperationSpec {
            capability: capability.to_string(),
            operation: operation.to_string(),
            title: operation.to_string(),
            description: String::new(),
            input_kinds: vec![],
            platforms: platforms.iter().map(|p| p.to_string()).collect(),
            external: external.to_string(),
            review,
            account: false,
            account_prefix: None,
            account_length: None,
        }
    }

    #[test]
    fn publish_requires_confirmation_and_readonly_does_not() {
        let submit = declared("cap", "publish.submit", "publish", true, &["wechat"]);
        assert!(confirmation_error(&submit, &json!({})).is_some());
        assert!(confirmation_error(&submit, &json!({"confirmation":{"intent_id":"i"}})).is_some());
        assert!(confirmation_error(
            &submit,
            &json!({"confirmation":{"intent_id":"i","idempotency_key":"k"}})
        )
        .is_none());
        let check = declared("cap", "publish.check", "none", false, &[]);
        assert!(confirmation_error(&check, &json!({})).is_none());
        assert!(declared("cap", "article.adapt", "none", true, &[]).review);
    }

    #[test]
    fn platform_check_follows_declaration() {
        let submit = declared("cap", "publish.submit", "publish", true, &["wechat"]);
        assert!(platform_error(&submit, "wechat").is_none());
        assert!(platform_error(&submit, "other").is_some());
        let check = declared("cap", "publish.check", "none", false, &[]);
        assert!(platform_error(&check, "anything").is_none());
    }
}
