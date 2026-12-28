//! Validate prerequisites without installing, enabling or executing them.
use super::capability::{self, CapabilityManifest};
use crate::error::{AipError, Result};
use semver::{Version, VersionReq};
use sqlx::SqlitePool;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn validate(m: &CapabilityManifest) -> Result<()> {
    for (id, req) in &m.dependencies {
        if id == &m.id || (!capability::valid_identifier(id) && super::catalog::find(id).is_none())
        {
            return Err(AipError::Usage(format!("无效依赖：{} → {id}", m.id)));
        }
        requirement(id, req)?;
    }
    Ok(())
}

fn requirement(id: &str, req: &str) -> Result<VersionReq> {
    VersionReq::parse(req).map_err(|_| AipError::Usage(format!("依赖 {id} 的版本要求无效：{req}")))
}

pub(super) async fn installed(
    pool: &SqlitePool,
    id: &str,
) -> Result<capability::InstalledCapability> {
    let path: Option<String> =
        sqlx::query_scalar("SELECT root_path FROM capability_installations WHERE capability_id=?")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    let path = path.ok_or_else(|| AipError::ConfigMissing(format!("依赖 {id} 未安装")))?;
    let cap = capability::load(std::path::Path::new(&path))?;
    if cap.manifest.id != id {
        return Err(AipError::Conflict(format!("能力 {id} 清单标识已变化")));
    }
    Ok(cap)
}

pub(super) async fn check(
    pool: &SqlitePool,
    root: &CapabilityManifest,
    person: Option<&str>,
) -> Result<()> {
    // Explicit stack avoids recursive futures. Each edge has its own version constraint.
    enum Visit {
        Enter(String, String),
        Leave(String),
    }
    let mut stack = vec![];
    let mut active = BTreeSet::from([root.id.clone()]);
    let mut versions = BTreeMap::<String, Version>::new();
    let children = |manifest: &CapabilityManifest| {
        manifest
            .dependencies
            .iter()
            .rev()
            .map(|(id, req)| Visit::Enter(id.clone(), req.clone()))
            .collect::<Vec<_>>()
    };
    stack.extend(children(root));
    while let Some(item) = stack.pop() {
        let (id, req) = match item {
            Visit::Leave(id) => {
                active.remove(&id);
                continue;
            }
            Visit::Enter(id, req) => (id, req),
        };
        if active.contains(&id) {
            return Err(AipError::Conflict(format!("循环依赖：{id}")));
        }
        if !versions.contains_key(&id) {
            let version = if super::catalog::find(&id).is_some() {
                env!("CARGO_PKG_VERSION").to_owned()
            } else {
                let c = installed(pool, &id).await?;
                capability::authorize_installation(pool, &c).await?;
                active.insert(id.clone());
                stack.push(Visit::Leave(id.clone()));
                stack.extend(children(&c.manifest));
                c.manifest.version
            };
            let parsed = Version::parse(&version).map_err(|_| {
                AipError::Conflict(format!("依赖 {id} 版本 {version} 不符合 SemVer"))
            })?;
            versions.insert(id.clone(), parsed);
        }
        let version = &versions[&id];
        if !requirement(&id, &req)?.matches(version) {
            return Err(AipError::Conflict(format!(
                "依赖 {id} 需要 {req}，当前为 {version}"
            )));
        }
        if let Some(pid) = person {
            if !capability::is_loaded_for_person(pool, pid, &id).await? {
                return Err(AipError::PolicyDenied(format!("请先为该人物加载依赖 {id}")));
            }
        }
    }
    Ok(())
}
