//! `aip doctor`：就绪度体检——schema 进度、库完整性、人格发布、四通道绑定、
//! 模型与媒体供应商配置、授权目录、任务与对象库概览。
//! **只报告，不修改**；退出码恒 0（问题在 checks 里逐条带 ok/detail）。

use serde::Serialize;
use sqlx::SqlitePool;
use std::collections::BTreeSet;
use std::path::Path;

use crate::error::{AipError, Result};

#[derive(Debug, Serialize)]
pub struct Check {
    pub check: String,
    pub ok: bool,
    pub detail: serde_json::Value,
}

pub async fn run(pool: &SqlitePool, ws_root: &Path, person: Option<&str>) -> Result<Vec<Check>> {
    let mut out = Vec::new();

    // 1. 迁移进度（信息项）
    let applied: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM _sqlx_migrations")
        .fetch_one(pool)
        .await?;
    out.push(Check {
        check: "schema_version".into(),
        ok: true,
        detail: serde_json::json!({"migrations_applied": applied}),
    });

    // 2. 库完整性
    let integrity: String = sqlx::query_scalar("PRAGMA quick_check")
        .fetch_one(pool)
        .await?;
    out.push(Check {
        check: "integrity".into(),
        ok: integrity == "ok",
        detail: serde_json::json!({"quick_check": integrity}),
    });

    // 3. Person 清单
    let people: Vec<(String, String)> =
        sqlx::query_as("SELECT person_id, display_name FROM people ORDER BY person_id")
            .fetch_all(pool)
            .await?;
    out.push(Check {
        check: "people".into(),
        ok: true,
        detail: serde_json::json!({"count": people.len()}),
    });

    // 4. 逐 Person：published 人格 + 四通道绑定
    let targets: Vec<(String, String)> = match person {
        Some(p) => {
            if !people.iter().any(|(id, _)| id == p) {
                return Err(AipError::PersonMissing(p.to_string()));
            }
            people.iter().filter(|(id, _)| id == p).cloned().collect()
        }
        None => people.clone(),
    };
    for (pid, _name) in &targets {
        let p = super::person::get(pool, pid).await?;
        let path = crate::core::person::projection_path(&ws_root.join("people"), pid);
        let actual = std::fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        out.push(Check {
            check:"person_projection".into(),
            ok:actual==Some(crate::core::person::projection(&p)),
            detail:serde_json::json!({"person_id":pid,"repair":format!("aip person repair {pid}")}),
        });
        let published: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM persona_revisions WHERE person_id=? AND status='published'",
        )
        .bind(pid)
        .fetch_one(pool)
        .await?;
        out.push(Check {
            check: "persona_published".into(),
            ok: published >= 1,
            detail: serde_json::json!({"person": pid, "published": published}),
        });

        let bound: Vec<(String, String)> = sqlx::query_as(
            "SELECT channel, status FROM presentations WHERE person_id=? AND revision_id='live'",
        )
        .bind(pid)
        .fetch_all(pool)
        .await?;
        let ready: BTreeSet<&str> = bound
            .iter()
            .filter(|(_, st)| st == "ready")
            .map(|(ch, _)| ch.as_str())
            .collect();
        // 对话是核心必需通道；声音/图片/视频为可选扩展（未绑定不影响就绪度）
        let dialogue_ready = ready.contains("dialogue");
        let media_ready: Vec<&str> = ["voice", "image", "video"]
            .iter()
            .copied()
            .filter(|c| ready.contains(c))
            .collect();
        let media_unbound: Vec<&str> = ["voice", "image", "video"]
            .iter()
            .copied()
            .filter(|c| !ready.contains(c))
            .collect();
        out.push(Check {
            check: "dialogue_ready".into(),
            ok: dialogue_ready,
            detail: serde_json::json!({
                "person": pid,
                "dialogue": if dialogue_ready { "ready" } else { "未绑定；chat 需要对话通道（presentation configure --channel dialogue）" },
            }),
        });
        out.push(Check {
            check: "media_channels".into(),
            ok: true,
            detail: serde_json::json!({
                "person": pid,
                "ready": media_ready,
                "unbound": media_unbound,
                "note": "声音/图片/视频为可选通道，按需绑定；生成类命令在未绑定时会报依赖缺失",
            }),
        });
    }
    if targets.is_empty() {
        out.push(Check {
            check: "persona_published".into(),
            ok: false,
            detail: serde_json::json!({"note": "工作区还没有 Person；建人后才会有人格与通道"}),
        });
        out.push(Check {
            check: "dialogue_ready".into(),
            ok: false,
            detail: serde_json::json!({"note": "同上"}),
        });
        out.push(Check {
            check: "media_channels".into(),
            ok: true,
            detail: serde_json::json!({"note": "同上；媒体通道可选，建人后按需绑定"}),
        });
    }

    // 5. 模型 profile（信息项：0 个时仅内置 mock 可用）
    let (profile_count, default_chat): (i64, i64) =
        sqlx::query_as("SELECT COUNT(*), COALESCE(SUM(default_for_chat), 0) FROM model_profiles")
            .fetch_one(pool)
            .await?;
    out.push(Check {
        check: "model_profiles".into(),
        ok: true,
        detail: serde_json::json!({
            "profiles": profile_count,
            "has_default_chat": default_chat > 0,
            "note": if profile_count == 0 { "未配置外部 profile，仅内置 mock 可用" } else { "" },
        }),
    });

    // 6. 媒体供应商（config/models.json；四通道生成的前置）
    let models_path = ws_root.join("config/models.json");
    let providers: Vec<serde_json::Value> = match std::fs::read_to_string(&models_path) {
        Ok(body) => serde_json::from_str::<crate::config::ModelsConfig>(&body)
            .map(|mc| {
                mc.media_providers
                    .iter()
                    .map(|p| {
                        serde_json::json!({
                            "id": p.id,
                            "provider": p.provider,
                            "scope": p.scope.as_deref().unwrap_or("builtin"),
                            "command": p.command.as_deref().unwrap_or(""),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    };
    out.push(Check {
        check: "media_providers".into(),
        ok: true,
        detail: serde_json::json!({
            "count": providers.len(),
            "providers": providers,
            "note": if providers.is_empty() { "媒体通道可选：未配置供应商时 speak/image/video 会报依赖缺失；只做对话与文档产出不受影响" } else { "" },
        }),
    });

    // 7. 授权目录
    let grants: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM workspace_grants")
        .fetch_one(pool)
        .await?;
    out.push(Check {
        check: "document_grants".into(),
        ok: true,
        detail: serde_json::json!({
            "grants": grants,
            "note": if grants == 0 { "尚未授权任何目录；文档协作不可用" } else { "" },
        }),
    });

    // 8. 任务概览（信息项）
    let (running, awaiting): (i64, i64) = sqlx::query_as(
        "SELECT \
         COALESCE(SUM(CASE WHEN state='Running' THEN 1 ELSE 0 END), 0), \
         COALESCE(SUM(CASE WHEN state='AwaitingApproval' THEN 1 ELSE 0 END), 0) \
         FROM tasks",
    )
    .fetch_one(pool)
    .await
    .unwrap_or((0, 0));
    out.push(Check {
        check: "tasks".into(),
        ok: true,
        detail: serde_json::json!({"running": running, "awaiting_approval": awaiting}),
    });

    // 9. 对象库目录
    let objects_dir = ws_root.join("objects");
    let object_count = std::fs::read_dir(&objects_dir)
        .map(|rd| rd.filter_map(|e| e.ok()).count())
        .unwrap_or(0);
    out.push(Check {
        check: "objects_store".into(),
        ok: objects_dir.exists(),
        detail: serde_json::json!({
            "path": objects_dir.display().to_string(),
            "entries": object_count,
        }),
    });

    Ok(out)
}
