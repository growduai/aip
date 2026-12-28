//! 操作登记：宿主不内置能力清单，操作约束由能力方在 `capability.toml` 的
//! `operation_specs` 声明；本模块只做解析、合并与校验（capabilities.md §3）。
//! 兼容期内保留旧版登记，作为未声明 `operation_specs` 的历史安装的兜底。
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

/// 旧版宿主登记：仅供未声明 `operation_specs` 的历史安装兜底，新能力不应走这里。
fn legacy() -> Vec<OperationSpec> {
    vec![
        OperationSpec {
            capability: "aid".into(),
            operation: "article.adapt".into(),
            title: "图文适配".into(),
            description: "把一篇审定文档和已授权图片转成平台图文包与隔离预览，不上传。".into(),
            input_kinds: vec!["document".into(), "*image".into()],
            platforms: vec!["wechat".into()],
            external: "none".into(),
            review: true,
            account: false,
            account_prefix: None,
            account_length: None,
        },
        OperationSpec {
            capability: "aiu".into(),
            operation: "publish.check".into(),
            title: "分发前检查".into(),
            description: "核对交付物摘要、平台限额、账号引用与发布确认，只读，不产生外部影响。"
                .into(),
            input_kinds: vec!["article_bundle|video".into()],
            platforms: vec![],
            external: "none".into(),
            review: false,
            account: false,
            account_prefix: None,
            account_length: None,
        },
        OperationSpec {
            capability: "aiu".into(),
            operation: "publish.submit".into(),
            title: "提交发布".into(),
            description: "向一个平台的一个账号提交一份已审核交付物并创建草稿，不群发。".into(),
            input_kinds: vec!["article_bundle".into(), "cover".into()],
            platforms: vec!["wechat".into()],
            external: "publish".into(),
            review: true,
            account: true,
            account_prefix: Some("wx".into()),
            account_length: Some(18),
        },
        OperationSpec {
            capability: "aiu".into(),
            operation: "publish.status".into(),
            title: "查询发布状态".into(),
            description: "按发布意图 ID 查询草稿状态，不重发。".into(),
            input_kinds: vec![],
            platforms: vec!["wechat".into()],
            external: "none".into(),
            review: false,
            account: true,
            account_prefix: Some("wx".into()),
            account_length: Some(18),
        },
    ]
}

/// 同步兜底查询：仅用于未接入工作区上下文的旧路径。
pub fn find(capability: &str, operation: &str) -> Option<OperationSpec> {
    legacy()
        .into_iter()
        .find(|s| s.capability == capability && s.operation == operation)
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

/// 解析操作规格：先看已安装能力的清单声明，再退回旧版登记。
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
    Ok(find(capability, operation))
}

/// 当前工作区可用的全部操作：已安装清单声明优先，旧版登记补齐未声明项。
pub async fn available(pool: &sqlx::SqlitePool) -> Result<Vec<OperationSpec>> {
    let mut specs: Vec<OperationSpec> = Vec::new();
    for installed in super::capability::installed(pool).await? {
        let id = installed.manifest.id.clone();
        for (operation, declaration) in &installed.manifest.operation_specs {
            specs.push(from_declaration(&id, operation, declaration));
        }
    }
    for legacy in legacy() {
        if !specs
            .iter()
            .any(|s| s.capability == legacy.capability && s.operation == legacy.operation)
        {
            specs.push(legacy.clone());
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
        assert!(confirmation_error(&submit, &json!({})).is_some());
        assert!(confirmation_error(&submit, &json!({"confirmation":{"intent_id":"i"}})).is_some());
        assert!(confirmation_error(
            &submit,
            &json!({"confirmation":{"intent_id":"i","idempotency_key":"k"}})
        )
        .is_none());
        let check = find("aiu", "publish.check").unwrap();
        assert!(confirmation_error(&check, &json!({})).is_none());
        assert!(find("aid", "article.adapt").unwrap().review);
    }

    #[test]
    fn platform_check_follows_declaration() {
        let submit = find("aiu", "publish.submit").unwrap();
        assert!(platform_error(&submit, "wechat").is_none());
        assert!(platform_error(&submit, "other").is_some());
        let check = find("aiu", "publish.check").unwrap();
        assert!(platform_error(&check, "anything").is_none());
    }
}
