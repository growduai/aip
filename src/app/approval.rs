//! 审批协议（detailed-design §12.2）：请求绑定目标哈希与一次性 nonce；
//! 失效条件：过期 / 目标哈希变化 / 路径变化 / 已消费。审批与消费全程审计。

use serde::Serialize;
use sqlx::SqlitePool;

use crate::core::policy;
use crate::error::{AipError, Result};
use crate::ids;

fn stable_target_path(path: &str) -> String {
    std::fs::canonicalize(path)
        .map(|resolved| resolved.display().to_string())
        .unwrap_or_else(|_| path.to_string())
}

#[derive(Debug, Clone, Serialize)]
pub struct ApprovalRequest {
    pub approval_id: String,
    pub person_id: String,
    pub action: String,
    pub target_path: String,
    pub target_hash: String,
    pub risk_level: String,
    pub summary: String,
    pub status: String,
    pub expires_at: String,
}

/// 创建 pending 审批请求。
pub async fn create(
    pool: &SqlitePool,
    person_id: &str,
    action: &str,
    target_path: &str,
    target_hash: &str,
    summary: &str,
) -> Result<ApprovalRequest> {
    let target_path = stable_target_path(target_path);
    let risk = policy::risk_level(action);
    let now = time::OffsetDateTime::now_utc();
    let expires = now + time::Duration::minutes(policy::APPROVAL_TTL_MINUTES);
    let fmt = time::format_description::well_known::Rfc3339;
    let req = ApprovalRequest {
        approval_id: ids::new_id(),
        person_id: person_id.to_string(),
        action: action.to_string(),
        target_path: target_path.clone(),
        target_hash: target_hash.to_string(),
        risk_level: risk.to_string(),
        summary: summary.to_string(),
        status: "pending".into(),
        expires_at: expires.format(&fmt).expect("rfc3339"),
    };
    sqlx::query(
        "INSERT INTO approval_requests (approval_id, person_id, task_id, run_id, action, target_path, \
         target_hash, risk_level, summary, nonce, status, created_at, expires_at) \
         VALUES (?, ?, NULL, NULL, ?, ?, ?, ?, ?, ?, 'pending', ?, ?)",
    )
    .bind(&req.approval_id)
    .bind(person_id)
    .bind(action)
    .bind(&target_path)
    .bind(target_hash)
    .bind(risk)
    .bind(summary)
    // nonce 只在批准交互中使用；入库为摘要，防止旁路读取（一次性质由批准动作保证）
    .bind(ids::sha256_hex(req.approval_id.as_bytes()))
    .bind(ids::now_iso())
    .bind(&req.expires_at)
    .execute(pool)
    .await?;
    audit(
        pool,
        &req.approval_id,
        person_id,
        "approval.requested",
        json_target(&req),
        None,
    )
    .await?;
    Ok(req)
}

/// 用户确认：pending + 未过期 → approved。
pub async fn approve(pool: &SqlitePool, approval_id: &str) -> Result<()> {
    let row = load(pool, approval_id).await?;
    if row.status != "pending" {
        return Err(AipError::PolicyDenied(format!(
            "审批状态为 {}，不可批准",
            row.status
        )));
    }
    if expired(&row.expires_at) {
        set_status(pool, approval_id, "expired").await?;
        return Err(AipError::PolicyDenied("审批请求已过期".into()));
    }
    set_status(pool, approval_id, "approved").await?;
    audit(
        pool,
        approval_id,
        &row.person_id,
        "approval.approved",
        json_target(&row),
        Some("approve"),
    )
    .await?;
    Ok(())
}

pub async fn deny(pool: &SqlitePool, approval_id: &str, reason: &str) -> Result<()> {
    let row = load(pool, approval_id).await?;
    set_status(pool, approval_id, "denied").await?;
    audit(
        pool,
        approval_id,
        &row.person_id,
        "approval.denied",
        json_target(&row),
        Some(reason),
    )
    .await?;
    Ok(())
}

/// 执行前校验：approved + 未过期 + action/路径/目标哈希全部匹配；
/// 任何漂移 → 置 invalidated 并拒绝（§12.2 失效条件）。
pub async fn ensure_consumable(
    pool: &SqlitePool,
    approval_id: &str,
    action: &str,
    target_path: &str,
    target_hash: &str,
) -> Result<()> {
    let row = load(pool, approval_id).await?;
    let target_path = stable_target_path(target_path);
    let fail = |why: String| {
        let r = row.clone();
        async move {
            set_status(pool, approval_id, "invalidated").await?;
            audit(
                pool,
                approval_id,
                &r.person_id,
                "approval.invalidated",
                json_target(&r),
                Some(&why),
            )
            .await?;
            Err::<(), AipError>(AipError::PolicyDenied(format!("审批失效：{why}")))
        }
    };
    if row.status != "approved" {
        return fail(format!("状态 {}（需 approved）", row.status)).await;
    }
    if expired(&row.expires_at) {
        return fail("已过期".into()).await;
    }
    if row.action != action {
        return fail(format!("动作不匹配（{} ≠ {}）", row.action, action)).await;
    }
    if row.target_path != target_path {
        return fail(format!(
            "目标路径漂移（{} ≠ {}）",
            row.target_path, target_path
        ))
        .await;
    }
    if row.target_hash != target_hash {
        return fail(format!(
            "目标内容漂移（审批基于 {}，当前 {}）",
            &row.target_hash[..12.min(row.target_hash.len())],
            &target_hash[..12.min(target_hash.len())]
        ))
        .await;
    }
    Ok(())
}

/// 消费（一次性）。
pub async fn consume(pool: &SqlitePool, approval_id: &str) -> Result<()> {
    let row = load(pool, approval_id).await?;
    set_status(pool, approval_id, "consumed").await?;
    audit(
        pool,
        approval_id,
        &row.person_id,
        "approval.consumed",
        json_target(&row),
        None,
    )
    .await?;
    Ok(())
}

async fn load(pool: &SqlitePool, approval_id: &str) -> Result<ApprovalRequest> {
    let row: Option<(String, String, String, String, String, String, String, String, String)> =
        sqlx::query_as(
            "SELECT approval_id, person_id, action, target_path, target_hash, risk_level, summary, status, expires_at \
             FROM approval_requests WHERE approval_id = ?",
        )
        .bind(approval_id)
        .fetch_optional(pool)
        .await?;
    row.map(
        |(
            approval_id,
            person_id,
            action,
            target_path,
            target_hash,
            risk_level,
            summary,
            status,
            expires_at,
        )| ApprovalRequest {
            approval_id,
            person_id,
            action,
            target_path,
            target_hash,
            risk_level,
            summary,
            status,
            expires_at,
        },
    )
    .ok_or_else(|| AipError::PolicyDenied(format!("审批请求不存在：{approval_id}")))
}

fn expired(expires_at: &str) -> bool {
    time::OffsetDateTime::parse(expires_at, &time::format_description::well_known::Rfc3339)
        .map(|t| time::OffsetDateTime::now_utc() > t)
        .unwrap_or(true)
}

async fn set_status(pool: &SqlitePool, approval_id: &str, status: &str) -> Result<()> {
    sqlx::query("UPDATE approval_requests SET status=?, decided_at=? WHERE approval_id=?")
        .bind(status)
        .bind(ids::now_iso())
        .bind(approval_id)
        .execute(pool)
        .await?;
    Ok(())
}

fn json_target(r: &ApprovalRequest) -> serde_json::Value {
    serde_json::json!({
        "approval_id": r.approval_id,
        "action": r.action,
        "target_path": r.target_path,
        "target_hash": r.target_hash,
        "risk_level": r.risk_level,
    })
}

async fn audit(
    pool: &SqlitePool,
    _approval_id: &str,
    person_id: &str,
    event_type: &str,
    subject: serde_json::Value,
    decision: Option<&str>,
) -> Result<()> {
    crate::services::audit::record(pool, None, Some(person_id), "user", event_type, {
        let mut v = subject;
        if let Some(d) = decision {
            v["decision"] = serde_json::Value::String(d.to_string());
        }
        v
    })
    .await
}

/// Claim the matching pending request once, before any network activity.
pub(super) async fn confirm_send(
    pool: &SqlitePool,
    id: &str,
    person: &str,
    path: &str,
    hash: &str,
) -> Result<()> {
    let row = load(pool, id).await?;
    if row.person_id != person
        || row.action != "external-send"
        || row.target_path != path
        || row.target_hash != hash
        || expired(&row.expires_at)
    {
        return Err(AipError::PolicyDenied(
            "发送范围已变化或授权过期，请重新预览".into(),
        ));
    }
    let result=sqlx::query("UPDATE approval_requests SET status='consumed',decided_at=? WHERE approval_id=? AND status='pending'")
        .bind(ids::now_iso()).bind(id).execute(pool).await?;
    if result.rows_affected() != 1 {
        return Err(AipError::PolicyDenied("授权已使用或不可用".into()));
    }
    audit(
        pool,
        id,
        person,
        "approval.consumed",
        json_target(&row),
        Some("confirm-send"),
    )
    .await?;
    Ok(())
}
