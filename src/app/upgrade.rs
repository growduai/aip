//! 兼容升级只更换已登记的实现，不扩大授权，不改写历史调用回执。
use super::capability::{self, CapabilityManifest};
use crate::{
    error::{AipError, Result},
    ids,
};
use semver::{Version, VersionReq};
use serde_json::{json, Value};
use std::path::Path;

fn contract(m: &CapabilityManifest) -> Result<Value> {
    let mut v = serde_json::to_value(m)?;
    for key in ["version", "meta", "sha256"] {
        v.as_object_mut().unwrap().remove(key);
    }
    Ok(v)
}
fn version(s: &str) -> Result<Version> {
    Version::parse(s).map_err(|_| AipError::Usage(format!("版本不符合 SemVer：{s}")))
}

pub async fn run(pool: &sqlx::SqlitePool, directory: &Path, apply: bool) -> Result<Value> {
    change(pool, directory, apply, None).await
}

pub async fn rollback(pool: &sqlx::SqlitePool, id: &str, apply: bool) -> Result<Value> {
    let (path,hash,entry):(String,String,String)=sqlx::query_as("SELECT r.path,r.manifest,r.entry FROM capability_previous r JOIN capability_installations i ON i.capability_id=r.id AND i.manifest_sha256=r.target WHERE r.id=?")
        .bind(id).fetch_optional(pool).await?.ok_or_else(||AipError::Usage("没有匹配的上一版本".into()))?;
    change(pool, Path::new(&path), apply, Some((id, hash, entry))).await
}

async fn change(
    pool: &sqlx::SqlitePool,
    directory: &Path,
    apply: bool,
    previous: Option<(&str, String, String)>,
) -> Result<Value> {
    let next = capability::load(directory)?;
    let id = &next.manifest.id;
    let target = version(&next.manifest.version)?;
    let new_hash = capability::manifest_sha256(&next)?;
    let mut tx = pool.begin().await?;
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT capability_id,root_path,manifest_sha256 FROM capability_installations",
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut source = None;
    for (key, path, hash) in rows {
        let installed = capability::load(Path::new(&path))?;
        if installed.manifest.id != key || capability::manifest_sha256(&installed)? != hash {
            return Err(AipError::Conflict(format!(
                "{key} 安装已变化，请先恢复原目录"
            )));
        }
        if let Some(req) = installed.manifest.dependencies.get(id) {
            if !VersionReq::parse(req).is_ok_and(|r| r.matches(&target)) {
                return Err(AipError::Conflict(format!("{key} 依赖 {id} {req}")));
            }
        }
        if key == *id {
            source = Some((installed, hash));
        }
    }
    let (old, hash) = source.ok_or_else(|| AipError::ConfigMissing(format!("未安装 {id}")))?;
    let current = version(&old.manifest.version)?;
    if let Some((expected, manifest, entry)) = &previous {
        if *expected != id
            || manifest != &new_hash
            || entry != &capability::digest_file(&next.entry_path)?
        {
            return Err(AipError::Conflict("上一版本目录发生变化".into()));
        }
    }
    if (previous.is_none() && target <= current)
        || (previous.is_some() && target >= current)
        || target.major != current.major
        || (current.major == 0 && current.minor != target.minor)
        || (old.manifest.sha256.is_some() && next.manifest.sha256.is_none())
        || contract(&old.manifest)? != contract(&next.manifest)?
    {
        return Err(AipError::Conflict(
            "需要更高的兼容版本，权限、依赖、入口、操作与流水线契约须保持一致".into(),
        ));
    }
    let unresolved:i64=sqlx::query_scalar("SELECT count(*) FROM capability_invocations WHERE capability_id=? AND state IN ('running','needs_human')").bind(id).fetch_one(&mut *tx).await?;
    if unresolved != 0 {
        return Err(AipError::Conflict("请先处理未确认的调用回执".into()));
    }
    let count:i64=sqlx::query_scalar("SELECT count(*) FROM productions WHERE capability=? AND status IN ('active','paused') AND provider_manifest_sha256=?").bind(id).bind(&hash).fetch_one(&mut *tx).await?;
    let unknown:i64=sqlx::query_scalar("SELECT count(*) FROM productions p WHERE status IN ('active','paused') AND (capability=? OR (capability IS NULL AND EXISTS (SELECT 1 FROM production_stages s JOIN capability_invocations i ON i.task_id=s.task_id WHERE s.production_id=p.production_id AND i.capability_id=?))) AND provider_manifest_sha256 IS NOT ?").bind(id).bind(id).bind(&hash).fetch_one(&mut *tx).await?;
    if unknown != 0 {
        return Err(AipError::Conflict(
            "存在未绑定或版本不同的旧制作，先用原能力继续或完成制作".into(),
        ));
    }
    let report = json!({"capability":id,"from":old.manifest.version,"to":next.manifest.version,"from_manifest":hash,"to_manifest":new_hash,"productions":count,"applied":apply});
    if apply {
        if previous.is_none() {
            sqlx::query("INSERT OR REPLACE INTO capability_previous(id,path,manifest,entry,target) VALUES(?,?,?,?,?)")
                .bind(id).bind(old.root.display().to_string()).bind(&hash).bind(capability::digest_file(&old.entry_path)?).bind(&new_hash).execute(&mut *tx).await?;
        } else {
            sqlx::query("DELETE FROM capability_previous WHERE id=?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        let n=sqlx::query("UPDATE capability_installations SET version=?,root_path=?,manifest_sha256=?,entry_sha256=?,updated_at=? WHERE capability_id=? AND manifest_sha256=?")
            .bind(&next.manifest.version).bind(next.root.display().to_string()).bind(&new_hash).bind(capability::digest_file(&next.entry_path)?).bind(ids::now_iso()).bind(id).bind(&hash).execute(&mut *tx).await?;
        if n.rows_affected() != 1 {
            return Err(AipError::Conflict("安装已变化，请重新预检".into()));
        }
        let migrated=sqlx::query("UPDATE productions SET provider_manifest_sha256=?,updated_at=? WHERE capability=? AND status IN ('active','paused') AND provider_manifest_sha256=?")
            .bind(&new_hash).bind(ids::now_iso()).bind(id).bind(&hash).execute(&mut *tx).await?;
        if migrated.rows_affected() != count as u64 {
            return Err(AipError::Conflict("制作记录数量变化，已中止升级".into()));
        }
        crate::services::audit::record(
            &mut *tx,
            None,
            None,
            "user",
            if previous.is_some() {
                "capability.rolled_back"
            } else {
                "capability.upgraded"
            },
            report.clone(),
        )
        .await?;
        tx.commit().await?;
    } else {
        tx.rollback().await?;
    }
    Ok(report)
}
