//! `aip capabilities` 与 `aip doctor`（vai aip.md §四 第一批只读能力面）：
//! 目录 = 命令表的视图（守卫在 src/cli/catalog.rs），doctor 只报告不修改。

use aip::app;
use aip::cli::catalog;
use std::path::Path;

fn ws_dir() -> std::path::PathBuf {
    let d = tempfile::tempdir().expect("tempdir");
    d.keep()
}

async fn fresh_workspace(ws: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws, false).await.unwrap();
    app::open_workspace(ws).await.unwrap()
}

// ---------- 能力目录 ----------

#[test]
fn catalog_shape() {
    let v = catalog::catalog_json();
    assert_eq!(v["schema_version"], 1);
    let caps = v["capabilities"].as_array().expect("capabilities 数组");
    assert!(!caps.is_empty());
    let ids: Vec<&str> = caps.iter().map(|c| c["id"].as_str().unwrap()).collect();
    // 全部顶层命令组都在目录里（含目录与体检自身）
    for required in [
        "workspace",
        "person",
        "model",
        "document",
        "task",
        "persona",
        "presentation",
        "media",
        "chat",
        "capabilities",
        "doctor",
    ] {
        assert!(ids.contains(&required), "能力目录缺 {required}");
    }
    // 契约四格齐全且非空
    for c in caps {
        for field in ["inputs", "outputs", "idempotency", "approval"] {
            let s = c[field].as_str().unwrap_or_default();
            assert!(!s.is_empty(), "{}.{} 为空", c["id"], field);
        }
        // commands 是命令树的真实路径（叶子命令的 commands 就是它自己）
        assert!(
            c["commands"]
                .as_array()
                .map(|a| !a.is_empty())
                .unwrap_or(false),
            "{}.commands 为空",
            c["id"]
        );
    }
}

// ---------- doctor ----------

#[tokio::test]
async fn doctor_fresh_workspace_reports_honestly() {
    let ws = ws_dir();
    let pool = fresh_workspace(&ws).await;
    let checks = app::doctor::run(&pool, &ws, None).await.unwrap();

    // schema 与完整性必绿
    let sv = checks.iter().find(|c| c.check == "schema_version").unwrap();
    assert!(sv.ok);
    let integrity = checks.iter().find(|c| c.check == "integrity").unwrap();
    assert!(integrity.ok);

    // 空工作区：无人格可发布、无通道绑定——如实红，不粉饰
    let persona = checks
        .iter()
        .find(|c| c.check == "persona_published")
        .unwrap();
    assert!(!persona.ok);
    let channels = checks.iter().find(|c| c.check == "channels_ready").unwrap();
    assert!(!channels.ok);

    // 无媒体供应商配置：四通道生成的前置缺失——如实红
    let media = checks
        .iter()
        .find(|c| c.check == "media_providers")
        .unwrap();
    assert!(!media.ok);
}

#[tokio::test]
async fn doctor_per_person_reports_persona_and_channels() {
    let ws = ws_dir();
    let pool = fresh_workspace(&ws).await;
    app::person::create(&pool, &ws.join("people"), "Alice", "")
        .await
        .unwrap();
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let checks = app::doctor::run(&pool, &ws, Some(&pid)).await.unwrap();
    let persona = checks
        .iter()
        .find(|c| c.check == "persona_published")
        .unwrap();
    assert_eq!(persona.detail["person"], pid);
    assert!(!persona.ok, "建人未发人格：doctor 应如实报告");
    let channels = checks.iter().find(|c| c.check == "channels_ready").unwrap();
    let missing = channels.detail["missing"].as_array().unwrap();
    assert_eq!(missing.len(), 4, "四通道都未绑定");
}

#[tokio::test]
async fn doctor_person_missing_is_person_missing_error() {
    let ws = ws_dir();
    let pool = fresh_workspace(&ws).await;
    let err = app::doctor::run(&pool, &ws, Some("ghost"))
        .await
        .unwrap_err();
    assert!(matches!(err, aip::error::AipError::PersonMissing(_)));
}
