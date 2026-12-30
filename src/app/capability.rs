//! Protocol v1 capability discovery and one-shot JSON process invocation.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::error::{AipError, Result};

pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CapabilityManifest {
    pub id: String,
    pub version: String,
    pub protocol: u32,
    #[serde(default)]
    pub dependencies: std::collections::BTreeMap<String, String>,
    pub entry: String,
    #[serde(default)]
    pub target_platform: Option<String>,
    /// Opt-in local text operations that chat can propose for user review.
    #[serde(default)]
    pub chat_operations: BTreeMap<String, String>,
    pub operations: Vec<String>,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub sha256: Option<String>,
    /// 可选的自述信息，供能力管理界面展示；不影响安装与调用。
    #[serde(default)]
    pub meta: Option<CapabilityMeta>,
    /// 逐项操作声明：宿主据此校验外部影响、审核与凭据要求，无需在代码里登记能力。
    #[serde(default)]
    pub operation_specs: BTreeMap<String, OperationDeclaration>,
    /// 可选流水线声明：把多阶段业务顺序交给能力方描述。
    #[serde(default)]
    pub pipelines: BTreeMap<String, PipelineDeclaration>,
}

/// 能力方对单个操作的声明。宿主只按声明校验，不内置平台或业务知识。
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct OperationDeclaration {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// 输入类型，按顺序对应请求 inputs；`*` 表示零到多个。
    #[serde(default)]
    pub input_kinds: Vec<String>,
    /// 支持的平台；为空表示不限制。
    #[serde(default)]
    pub platforms: Vec<String>,
    /// none：只读或本地转换；publish：会在外部平台产生可见结果。
    #[serde(default)]
    pub external: String,
    /// 完成后是否需要人工审核。
    #[serde(default)]
    pub review: bool,
    /// 需要宿主注入平台账号凭据。
    #[serde(default)]
    pub account: bool,
    /// 需要人工审核时，唯一可审核产物的类型。缺省表示唯一产物均可审。
    #[serde(default)]
    pub review_artifact: Option<String>,
    /// 账号凭据格式：前缀与长度。宿主不内置平台规则。
    #[serde(default)]
    pub account_prefix: Option<String>,
    #[serde(default)]
    pub account_length: Option<usize>,
}

/// 流水线声明：阶段顺序、每阶段的操作与人工门。
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct PipelineDeclaration {
    #[serde(default)]
    pub stages: Vec<PipelineStage>,
}

/// 阶段声明。宿主按此推进制作记录，不在代码里写死阶段顺序与业务名。
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PipelineStage {
    pub id: String,
    pub operation: String,
    /// 该阶段结束后是否需要人工审核。
    #[serde(default)]
    pub review: bool,
    /// 该阶段需要的上游材料：`artifact`（上游已接受的审核产物）、`recording`（与该产物同稿的录音）、`identity`（人物素材）。
    #[serde(default)]
    pub context: Vec<String>,
    /// 该阶段是否要人物素材文件（渲染成片时需要）。
    #[serde(default)]
    pub assets: bool,
    /// 上游材料取自哪个阶段；缺省表示上一个阶段。
    #[serde(default)]
    pub from: Option<String>,
    /// 该阶段交付的产物类型；缺省表示该阶段只有一个产物。
    #[serde(default)]
    pub artifact: Option<String>,
}

/// 清单 `[meta]`：能力方对自己的一句介绍与逐项说明。
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct CapabilityMeta {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    /// Markdown 详细说明。
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    /// 提供方自述：市场按它把「系列能力」与「自己做的能力」分开。
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub operations: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub permissions: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InstalledCapability {
    pub root: PathBuf,
    pub manifest_path: PathBuf,
    pub entry_path: PathBuf,
    pub manifest: CapabilityManifest,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Artifact {
    pub kind: String,
    pub path: String,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CapabilityResponse {
    pub protocol: u32,
    pub request_id: String,
    pub ok: bool,
    #[serde(default)]
    pub artifacts: Vec<Artifact>,
    #[serde(default)]
    pub error: Option<CapabilityFailure>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CapabilityFailure {
    pub code: String,
    pub message: String,
    #[serde(default)]
    pub retryable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CapabilityStatus {
    pub id: String,
    pub version: String,
    pub root: String,
    pub enabled: bool,
    pub permissions: Vec<String>,
    pub granted: Vec<String>,
}

fn invalid(message: impl Into<String>) -> AipError {
    AipError::Usage(format!("能力协议错误：{}", message.into()))
}

pub(super) fn safe_relative(path: &str) -> bool {
    let p = Path::new(path);
    !p.as_os_str().is_empty()
        && !p.is_absolute()
        && p.components()
            .all(|part| matches!(part, Component::Normal(_)))
}

/// 只读清单：只解析，不校验入口文件在不在。
///
/// 市场上「还没装」的能力也要显示它的自述——那份自述在它自己的清单里，
/// 不在宿主的代码里，所以这里读清单而不装载能力。
pub fn read_manifest(path: &Path) -> Result<CapabilityManifest> {
    let body = std::fs::read_to_string(path)?;
    let manifest: CapabilityManifest =
        toml::from_str(&body).map_err(|e| invalid(format!("{}：{e}", path.display())))?;
    if !valid_identifier(&manifest.id) {
        return Err(invalid("id 无效"));
    }
    Ok(manifest)
}

/// 宿主旁边带着的能力清单目录：发行包里的 `extensions/`，或环境变量指的地方。
///
/// 宿主不内置任何能力清单——连「市场上有哪些能力」都是从这些清单读出来的。
fn manifest_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(path) = std::env::var_os("AIP_EXTENSIONS_DIR") {
        if !path.is_empty() {
            dirs.push(PathBuf::from(path));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(bin) = exe.parent() {
            if let Some(root) = bin.parent() {
                dirs.push(root.join("extensions"));
            }
            dirs.push(bin.join("extensions"));
        }
    }
    dirs
}

/// 可以安装但还没装的能力：来自宿主旁边（或环境变量指着的）清单目录。
pub fn available() -> Vec<(PathBuf, CapabilityManifest)> {
    let mut out: Vec<(PathBuf, CapabilityManifest)> = Vec::new();
    for dir in manifest_dirs() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let root = entry.path();
            let manifest_path = root.join("capability.toml");
            if !manifest_path.is_file() {
                continue;
            }
            if let Ok(manifest) = read_manifest(&manifest_path) {
                if !out.iter().any(|(_, m)| m.id == manifest.id) {
                    out.push((root, manifest));
                }
            }
        }
    }
    out
}

pub fn load(directory: &Path) -> Result<InstalledCapability> {
    let root = directory
        .canonicalize()
        .map_err(|e| invalid(format!("能力目录不可读：{e}")))?;
    let manifest_path = root.join("capability.toml");
    if !manifest_path.canonicalize()?.starts_with(&root) {
        return Err(invalid("capability.toml 越出能力目录"));
    }
    let body = std::fs::read_to_string(&manifest_path)?;
    let manifest: CapabilityManifest =
        toml::from_str(&body).map_err(|e| invalid(format!("{}：{e}", manifest_path.display())))?;
    if !valid_identifier(&manifest.id) || manifest.version.trim().is_empty() {
        return Err(invalid("id 或 version 无效"));
    }
    super::capability_deps::validate(&manifest)?;
    if manifest.protocol != PROTOCOL_VERSION {
        return Err(invalid(format!(
            "PROTOCOL_UNSUPPORTED：{}（支持 {}）",
            manifest.protocol, PROTOCOL_VERSION
        )));
    }
    if let Some(platform) = &manifest.target_platform {
        let current = format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH);
        if platform != &current {
            return Err(invalid(format!(
                "能力不支持当前平台：{platform}（当前 {current}）"
            )));
        }
    }
    if manifest.operations.is_empty()
        || manifest.operations.iter().any(|op| !valid_operation(op))
        || manifest.permissions.iter().any(|p| !valid_operation(p))
    {
        return Err(invalid("operations 或 permissions 含无效值"));
    }
    for (op, declaration) in &manifest.operation_specs {
        if !valid_operation(op) {
            return Err(invalid(format!("operation_specs 含无效操作名：{op}")));
        }
        if !manifest.operations.contains(op) {
            return Err(invalid(format!(
                "operation_specs 的 {op} 未在 operations 中声明"
            )));
        }
        if !declaration.external.is_empty()
            && declaration.external != "none"
            && declaration.external != "publish"
        {
            return Err(invalid(format!(
                "operation_specs 的 {op} 的 external 只能是 none 或 publish"
            )));
        }
        for platform in &declaration.platforms {
            if !valid_identifier(platform) {
                return Err(invalid(format!(
                    "operation_specs 的 {op} 含无效平台名：{platform}"
                )));
            }
        }
    }
    for (name, pipeline) in &manifest.pipelines {
        if !valid_identifier(name) {
            return Err(invalid(format!("流水线名称无效：{name}")));
        }
        if pipeline.stages.is_empty() {
            return Err(invalid(format!("流水线 {name} 没有阶段")));
        }
        let mut seen: Vec<&str> = Vec::new();
        for (index, stage) in pipeline.stages.iter().enumerate() {
            if !valid_identifier(&stage.id) {
                return Err(invalid(format!("流水线 {name} 含无效阶段名：{}", stage.id)));
            }
            if seen.contains(&stage.id.as_str()) {
                return Err(invalid(format!("流水线 {name} 的阶段名重复：{}", stage.id)));
            }
            seen.push(&stage.id);
            if !manifest.operations.contains(&stage.operation) {
                return Err(invalid(format!(
                    "流水线 {name} 的阶段 {} 引用了未声明的操作 {}",
                    stage.id, stage.operation
                )));
            }
            for item in &stage.context {
                if !super::pipeline::CONTEXT_ITEMS.contains(&item.as_str()) {
                    return Err(invalid(format!(
                        "流水线 {name} 的阶段 {} 声明了宿主不提供的上下文项 {item}",
                        stage.id
                    )));
                }
            }
            if let Some(from) = &stage.from {
                // 上游只能是更早的阶段：阶段顺序由能力方声明，宿主不重排。
                let earlier = pipeline.stages[..index].iter().any(|s| &s.id == from);
                if !earlier {
                    return Err(invalid(format!(
                        "流水线 {name} 的阶段 {} 引用了不在前面的阶段 {from}",
                        stage.id
                    )));
                }
            }
            if let Some(kind) = &stage.artifact {
                if !valid_identifier(kind) {
                    return Err(invalid(format!(
                        "流水线 {name} 的阶段 {} 声明了无效产物类型 {kind}",
                        stage.id
                    )));
                }
            }
        }
    }
    for (op, description) in &manifest.chat_operations {
        if !manifest.operations.contains(op)
            || description.trim().is_empty()
            || description.len() > 1024
            || manifest.operation_specs.contains_key(op)
        {
            return Err(invalid(
                "chat_operations 需声明通用操作及其说明，专用流程不能通过对话提案调用",
            ));
        }
    }
    if !safe_relative(&manifest.entry) {
        return Err(invalid("entry 必须是能力目录内的相对路径"));
    }
    let entry_path = root.join(&manifest.entry).canonicalize()?;
    if !entry_path.starts_with(&root) || !entry_path.is_file() {
        return Err(invalid("entry 不存在或越出能力目录"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if std::fs::metadata(&entry_path)?.permissions().mode() & 0o111 == 0 {
            return Err(invalid("entry 没有可执行权限"));
        }
    }
    if let Some(expected) = &manifest.sha256 {
        if !is_sha256(expected) {
            return Err(invalid("manifest sha256 格式错误"));
        }
        let actual = digest_file(&entry_path)?;
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(invalid("entry 摘要不匹配"));
        }
    }
    Ok(InstalledCapability {
        root,
        manifest_path,
        entry_path,
        manifest,
    })
}

pub fn discover(directories: &[PathBuf]) -> Result<Vec<InstalledCapability>> {
    let mut by_id = BTreeMap::<String, InstalledCapability>::new();
    for directory in directories {
        if !directory.exists() {
            continue;
        }
        let candidates = if directory.join("capability.toml").is_file() {
            vec![directory.clone()]
        } else {
            std::fs::read_dir(directory)?
                .filter_map(std::result::Result::ok)
                .filter_map(|entry| {
                    let is_real_directory =
                        entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
                    let path = entry.path();
                    (is_real_directory && path.join("capability.toml").is_file()).then_some(path)
                })
                .collect()
        };
        for candidate in candidates {
            let capability = load(&candidate)?;
            let id = capability.manifest.id.clone();
            if by_id.insert(id.clone(), capability).is_some() {
                return Err(invalid(format!("能力 id 冲突：{id}；请显式解决版本选择")));
            }
        }
    }
    Ok(by_id.into_values().collect())
}

pub async fn install(pool: &sqlx::SqlitePool, capability: &InstalledCapability) -> Result<()> {
    if super::catalog::find(&capability.manifest.id).is_some() {
        return Err(AipError::Conflict("外部能力不能覆盖内置能力".into()));
    }
    let manifest_hash = digest_file(&capability.manifest_path)?;
    let existing: Option<(String, String, String)> = sqlx::query_as(
        "SELECT version, root_path, manifest_sha256 FROM capability_installations WHERE capability_id=?",
    )
    .bind(&capability.manifest.id)
    .fetch_optional(pool)
    .await?;
    if let Some((version, root, hash)) = existing {
        if version != capability.manifest.version
            || root != capability.root.display().to_string()
            || hash != manifest_hash
        {
            return Err(AipError::Conflict(format!(
                "能力 {} 已安装不同版本或清单；先显式移除旧安装",
                capability.manifest.id
            )));
        }
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    let now = crate::ids::now_iso();
    sqlx::query(
        "INSERT INTO capability_installations (capability_id, version, root_path, manifest_sha256, entry_sha256, enabled, installed_at, updated_at) VALUES (?, ?, ?, ?, ?, 0, ?, ?)",
    )
    .bind(&capability.manifest.id)
    .bind(&capability.manifest.version)
    .bind(capability.root.display().to_string())
    .bind(manifest_hash)
    .bind(digest_file(&capability.entry_path)?)
    .bind(&now)
    .bind(&now)
    .execute(&mut *tx)
    .await?;
    bind_new_capability(&mut tx, &capability.manifest.id).await?;
    crate::services::audit::record(
        &mut *tx,
        None,
        None,
        "user",
        "capability.installed",
        serde_json::json!({"capability": capability.manifest.id, "version": capability.manifest.version}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// 按能力 ID 读取已安装能力的清单。
pub async fn installed_by_id(
    conn: &mut sqlx::SqliteConnection,
    id: &str,
) -> Result<Option<InstalledCapability>> {
    let root: Option<(String,)> =
        sqlx::query_as("SELECT root_path FROM capability_installations WHERE capability_id=?")
            .bind(id)
            .fetch_optional(conn)
            .await?;
    Ok(match root {
        Some((root,)) => load(Path::new(&root)).ok(),
        None => None,
    })
}

/// 已安装能力的清单，按安装记录读取，不依赖硬编码目录。
pub async fn installed(pool: &sqlx::SqlitePool) -> Result<Vec<InstalledCapability>> {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT capability_id, root_path FROM capability_installations")
            .fetch_all(pool)
            .await?;
    let mut out = Vec::new();
    for (_, root) in rows {
        if let Ok(capability) = load(Path::new(&root)) {
            out.push(capability);
        }
    }
    Ok(out)
}

/// 自动路由和流水线发现共用。单个扩展失效不应影响其他扩展。
pub async fn usable(
    pool: &sqlx::SqlitePool,
    person: Option<&str>,
) -> Result<Vec<InstalledCapability>> {
    let mut out = Vec::new();
    for cap in installed(pool).await? {
        let check = async {
            authorize_installation(pool, &cap).await?;
            if let Some(pid) = person {
                if !is_loaded_for_person(pool, pid, &cap.manifest.id).await? {
                    return Ok(false);
                }
            }
            super::capability_deps::check(pool, &cap.manifest, person).await?;
            Ok(true)
        }
        .await;
        match check {
            Ok(true) => out.push(cap),
            Err(e @ AipError::Db(_)) => return Err(e),
            _ => continue,
        }
    }
    out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    Ok(out)
}

async fn unique_provider(
    pool: &sqlx::SqlitePool,
    person: Option<&str>,
    operation: &str,
) -> Result<Option<InstalledCapability>> {
    let mut candidates = usable(pool, person)
        .await?
        .into_iter()
        .filter(|c| c.manifest.operation_specs.contains_key(operation))
        .collect::<Vec<_>>();
    if candidates.len() > 1 {
        let names = candidates
            .iter()
            .map(|c| c.manifest.id.as_str())
            .collect::<Vec<_>>()
            .join("、");
        return Err(AipError::Conflict(format!(
            "{operation} 有多个可用提供者（{names}），请只加载其中一个"
        )));
    }
    Ok(candidates.pop())
}

pub async fn provider_for(
    pool: &sqlx::SqlitePool,
    operation: &str,
) -> Result<Option<InstalledCapability>> {
    unique_provider(pool, None, operation).await
}

pub async fn ensure_provider(pool: &sqlx::SqlitePool, operation: &str) -> Result<(String, String)> {
    require_provider(pool, None, operation).await
}

pub async fn require_provider(
    pool: &sqlx::SqlitePool,
    person: Option<&str>,
    operation: &str,
) -> Result<(String, String)> {
    unique_provider(pool, person, operation)
        .await?
        .map(|c| (c.manifest.id, c.manifest.version))
        .ok_or_else(|| {
            AipError::ConfigMissing(format!(
                "没有可用的 {operation} 提供者，请检查清单、授权、启用与人物加载状态"
            ))
        })
}

pub async fn set_enabled(pool: &sqlx::SqlitePool, id: &str, enabled: bool) -> Result<()> {
    let result = sqlx::query(
        "UPDATE capability_installations SET enabled=?, updated_at=? WHERE capability_id=?",
    )
    .bind(enabled)
    .bind(crate::ids::now_iso())
    .bind(id)
    .execute(pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AipError::ConfigMissing(format!("能力未安装：{id}")));
    }
    crate::services::audit::record(
        pool,
        None,
        None,
        "user",
        if enabled {
            "capability.enabled"
        } else {
            "capability.disabled"
        },
        serde_json::json!({"capability": id}),
    )
    .await?;
    Ok(())
}

pub async fn uninstall(pool: &sqlx::SqlitePool, id: &str) -> Result<()> {
    let result = sqlx::query("DELETE FROM capability_installations WHERE capability_id=?")
        .bind(id)
        .execute(pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AipError::ConfigMissing(format!("能力未安装：{id}")));
    }
    sqlx::query("DELETE FROM person_capabilities WHERE capability_id=?")
        .bind(id)
        .execute(pool)
        .await?;
    crate::services::audit::record(
        pool,
        None,
        None,
        "user",
        "capability.uninstalled",
        serde_json::json!({"capability": id}),
    )
    .await?;
    Ok(())
}

pub async fn grant(
    pool: &sqlx::SqlitePool,
    capability: &InstalledCapability,
    permission: &str,
    actor: &str,
) -> Result<()> {
    if !capability
        .manifest
        .permissions
        .iter()
        .any(|p| p == permission)
    {
        return Err(AipError::PolicyDenied(format!(
            "能力 {} 未声明权限 {permission}",
            capability.manifest.id
        )));
    }
    let now = crate::ids::now_iso();
    let result = sqlx::query(
        "INSERT OR IGNORE INTO capability_grants (capability_id, permission, granted_by, granted_at) SELECT capability_id, ?, ?, ? FROM capability_installations WHERE capability_id=? AND version=? AND root_path=? AND manifest_sha256=?",
    )
    .bind(permission)
    .bind(actor)
    .bind(&now)
    .bind(&capability.manifest.id)
    .bind(&capability.manifest.version)
    .bind(capability.root.display().to_string())
    .bind(digest_file(&capability.manifest_path)?)
    .execute(pool)
    .await?;
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM capability_grants WHERE capability_id=? AND permission=?",
    )
    .bind(&capability.manifest.id)
    .bind(permission)
    .fetch_one(pool)
    .await?;
    if count == 0 {
        return Err(AipError::ConfigMissing(format!(
            "能力尚未安装：{}",
            capability.manifest.id
        )));
    }
    if result.rows_affected() > 0 {
        crate::services::audit::record(
            pool,
            None,
            None,
            actor,
            "capability.permission_granted",
            serde_json::json!({"capability": capability.manifest.id, "permission": permission}),
        )
        .await?;
    }
    Ok(())
}

pub async fn grant_installed(
    pool: &sqlx::SqlitePool,
    id: &str,
    permission: &str,
    actor: &str,
) -> Result<()> {
    let root: Option<(String,)> =
        sqlx::query_as("SELECT root_path FROM capability_installations WHERE capability_id=?")
            .bind(id)
            .fetch_optional(pool)
            .await?;
    let Some((root,)) = root else {
        return Err(AipError::ConfigMissing(format!("能力未安装：{id}")));
    };
    let capability = load(Path::new(&root))?;
    grant(pool, &capability, permission, actor).await
}

pub async fn revoke(pool: &sqlx::SqlitePool, id: &str, permission: &str) -> Result<()> {
    sqlx::query("DELETE FROM capability_grants WHERE capability_id=? AND permission=?")
        .bind(id)
        .bind(permission)
        .execute(pool)
        .await?;
    crate::services::audit::record(
        pool,
        None,
        None,
        "user",
        "capability.permission_revoked",
        serde_json::json!({"capability": id, "permission": permission}),
    )
    .await?;
    Ok(())
}

pub async fn list(pool: &sqlx::SqlitePool) -> Result<Vec<CapabilityStatus>> {
    let rows: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT capability_id, version, root_path, enabled FROM capability_installations ORDER BY capability_id",
    )
    .fetch_all(pool)
    .await?;
    let mut result = Vec::new();
    for (id, version, root, enabled) in rows {
        let installed = load(Path::new(&root))?;
        let granted: Vec<(String,)> = sqlx::query_as(
            "SELECT permission FROM capability_grants WHERE capability_id=? ORDER BY permission",
        )
        .bind(&id)
        .fetch_all(pool)
        .await?;
        result.push(CapabilityStatus {
            id,
            version,
            root,
            enabled: enabled != 0,
            permissions: installed.manifest.permissions,
            granted: granted.into_iter().map(|(p,)| p).collect(),
        });
    }
    Ok(result)
}

/// 能力管理界面的只读报告：单个能力异常不中断整体，缺失项写进 issues。
#[derive(Debug, Serialize)]
pub struct CapabilityReport {
    pub id: String,
    pub version: String,
    pub root: String,
    pub enabled: bool,
    pub operations: Vec<String>,
    pub entry: Option<String>,
    pub permissions: Vec<String>,
    pub granted: Vec<String>,
    /// 非空时表示当前不能调用，例如目录被移动、清单被修改或平台不匹配。
    pub issues: Vec<String>,
    /// 清单 `[meta]` 里的显示名，没有则为空。
    pub name: Option<String>,
    /// 清单自述，没有则为空字符串。
    pub summary: String,
    /// 清单的 Markdown 详细说明，没有则为空字符串。
    pub description: String,
    pub homepage: Option<String>,
    /// 清单自述的提供方，没有则为空。
    pub provider: Option<String>,
    /// 能力根目录 README.md 的前 64 KiB，没有则为空。
    pub readme: Option<String>,
    /// 操作与权限的说明：优先清单 `[meta]`，其次 AIP 对通用操作 / 权限的说明。
    pub operation_docs: std::collections::BTreeMap<String, String>,
    pub permission_docs: std::collections::BTreeMap<String, String>,
    /// 已加载该能力的人物（display_name）。
    pub loaded_by: Vec<String>,
}

const MAX_README: usize = 64 * 1024;

pub async fn report(pool: &sqlx::SqlitePool) -> Result<Vec<CapabilityReport>> {
    let rows: Vec<(String, String, String, i64, String)> = sqlx::query_as(
        "SELECT capability_id, version, root_path, enabled, manifest_sha256 FROM capability_installations ORDER BY capability_id",
    )
    .fetch_all(pool)
    .await?;
    let mut result = Vec::new();
    for (id, version, root, enabled, expected) in rows {
        let granted: Vec<(String,)> = sqlx::query_as(
            "SELECT permission FROM capability_grants WHERE capability_id=? ORDER BY permission",
        )
        .bind(&id)
        .fetch_all(pool)
        .await?;
        let granted: Vec<String> = granted.into_iter().map(|(p,)| p).collect();
        let mut item = CapabilityReport {
            id,
            version,
            root,
            enabled: enabled != 0,
            operations: vec![],
            entry: None,
            permissions: vec![],
            granted: granted.clone(),
            issues: vec![],
            name: None,
            summary: String::new(),
            description: String::new(),
            homepage: None,
            provider: None,
            readme: None,
            operation_docs: std::collections::BTreeMap::new(),
            permission_docs: std::collections::BTreeMap::new(),
            loaded_by: vec![],
        };
        let names: Vec<(String,)> = sqlx::query_as(
            "SELECT p.display_name FROM person_capabilities pc JOIN people p ON p.person_id=pc.person_id WHERE pc.capability_id=? AND pc.enabled=1 AND p.lifecycle_state='active' AND p.paused=0 ORDER BY p.display_name",
        )
        .bind(&item.id)
        .fetch_all(pool)
        .await?;
        item.loaded_by = names.into_iter().map(|(n,)| n).collect();
        match load(Path::new(&item.root)) {
            Ok(c) => {
                item.operations = c.manifest.operations.clone();
                item.entry = Some(c.manifest.entry.clone());
                item.permissions = c.manifest.permissions.clone();
                if let Some(meta) = &c.manifest.meta {
                    item.name = meta.name.clone().filter(|s| !s.trim().is_empty());
                    item.summary = meta.summary.clone().unwrap_or_default();
                    item.description = meta.description.clone().unwrap_or_default();
                    item.homepage = meta.homepage.clone().filter(|s| !s.trim().is_empty());
                    item.provider = meta.provider.clone().filter(|s| !s.trim().is_empty());
                    for op in &item.operations {
                        if let Some(d) = meta.operations.get(op).filter(|d| !d.trim().is_empty()) {
                            item.operation_docs.insert(op.clone(), d.clone());
                        }
                    }
                    for p in &item.permissions {
                        if let Some(d) = meta.permissions.get(p).filter(|d| !d.trim().is_empty()) {
                            item.permission_docs.insert(p.clone(), d.clone());
                        }
                    }
                }
                for op in &item.operations {
                    // 操作说明来自清单：先 `[meta.operations]`，再 `[operation_specs]` 的描述。
                    // 宿主不内置按操作 ID 的说明表——新能力不必改宿主。
                    if item.operation_docs.contains_key(op) {
                        continue;
                    }
                    if let Some(declaration) = c.manifest.operation_specs.get(op) {
                        if let Some(text) = declaration
                            .description
                            .as_ref()
                            .filter(|s| !s.trim().is_empty())
                        {
                            item.operation_docs.insert(op.clone(), text.clone());
                        }
                    }
                }
                for p in &item.permissions {
                    if let Some(d) = super::catalog::permission_hint(p) {
                        item.permission_docs
                            .entry(p.clone())
                            .or_insert_with(|| d.to_string());
                    }
                }
                if let Ok(body) = std::fs::read_to_string(c.root.join("README.md")) {
                    let mut text: String = body.chars().take(32_000).collect();
                    if text.chars().count() == 32_000 {
                        text.push('…');
                    }
                    item.readme = Some(text);
                }
                let _ = MAX_README;
                if c.manifest.version != item.version {
                    item.issues
                        .push("清单版本与安装记录不一致，请卸载后重新安装".into());
                }
                match digest_file(&c.manifest_path) {
                    Ok(actual) if !actual.eq_ignore_ascii_case(&expected) => item
                        .issues
                        .push("capability.toml 已修改，请卸载后重新安装".into()),
                    Ok(_) => {}
                    Err(_) => item.issues.push("无法读取清单摘要".into()),
                }
                if granted.iter().any(|g| !item.permissions.contains(g)) {
                    item.issues
                        .push("已授权限超出当前清单，请撤销后重新授权".into());
                }
            }
            Err(e) => {
                let text = e.to_string();
                let text = text
                    .trim_start_matches("用法错误：")
                    .trim_start_matches("能力协议错误：");
                item.issues.push(format!("能力目录不可用：{text}"));
            }
        }
        result.push(item);
    }
    Ok(result)
}
/// 人物视角的能力状态：工作区层面的安装、启用、授权和缺失项，加上该人物是否加载。
#[derive(Debug, Serialize)]
pub struct PersonCapability {
    pub id: String,
    pub version: String,
    pub operations: Vec<String>,
    pub permissions: Vec<String>,
    pub granted: Vec<String>,
    pub enabled: bool,
    pub issues: Vec<String>,
    pub loaded: bool,
    pub title: Option<String>,
    pub description: Option<String>,
    pub core: bool,
    pub external: bool,
    /// 可用于该人物：已加载、已启用、无缺失项。
    pub ready: bool,
    /// 详细说明（Markdown）：内置能力来自目录，外部能力来自清单 `[meta]`。
    pub details: String,
}

/// 新能力安装后为所有已有人物建立「未加载」的绑定行，由用户显式加载。
async fn bind_new_capability(pool: &mut sqlx::SqliteConnection, capability_id: &str) -> Result<()> {
    let now = crate::ids::now_iso();
    sqlx::query(
        "INSERT OR IGNORE INTO person_capabilities (person_id, capability_id, enabled, updated_at)          SELECT person_id, ?, 0, ? FROM people",
    )
    .bind(capability_id)
    .bind(&now)
    .execute(pool)
    .await?;
    Ok(())
}

/// 新人物：内置能力默认全部加载（保持开箱即用），外部已安装能力默认不加载，由用户选择。
pub async fn bind_new_person(pool: &mut sqlx::SqliteConnection, person_id: &str) -> Result<()> {
    let now = crate::ids::now_iso();
    for b in super::catalog::BUILTINS {
        sqlx::query(
            "INSERT OR IGNORE INTO person_capabilities (person_id, capability_id, enabled, updated_at) VALUES (?, ?, 1, ?)",
        )
        .bind(person_id)
        .bind(b.id)
        .bind(&now)
        .execute(&mut *pool)
        .await?;
    }
    sqlx::query(
        "INSERT OR IGNORE INTO person_capabilities (person_id, capability_id, enabled, updated_at)          SELECT ?, capability_id, 0, ? FROM capability_installations",
    )
    .bind(person_id)
    .bind(&now)
    .execute(&mut *pool)
    .await?;
    Ok(())
}

pub async fn set_person(
    pool: &sqlx::SqlitePool,
    person_id: &str,
    capability_id: &str,
    enabled: bool,
) -> Result<()> {
    if super::catalog::find(capability_id).is_some_and(|b| b.core) && !enabled {
        return Err(AipError::PolicyDenied(format!(
            "{capability_id} 是数字人的基本能力，不能卸下"
        )));
    }
    let installed: Option<(i64,)> =
        sqlx::query_as("SELECT enabled FROM capability_installations WHERE capability_id=?")
            .bind(capability_id)
            .fetch_optional(pool)
            .await?;
    if installed.is_none() && super::catalog::find(capability_id).is_none() {
        return Err(AipError::ConfigMissing(format!(
            "能力未安装：{capability_id}"
        )));
    }
    if enabled && installed.is_some() {
        let cap = super::capability_deps::installed(pool, capability_id).await?;
        super::capability_deps::check(pool, &cap.manifest, Some(person_id)).await?;
    }
    let global = installed.map(|(g,)| g).unwrap_or(1);
    if enabled && global == 0 {
        return Err(AipError::PolicyDenied(format!(
            "能力 {capability_id} 在工作区未启用，先在能力管理里启用"
        )));
    }
    let result = sqlx::query(
        "UPDATE person_capabilities SET enabled=?, updated_at=? WHERE person_id=? AND capability_id=?",
    )
    .bind(enabled)
    .bind(crate::ids::now_iso())
    .bind(person_id)
    .bind(capability_id)
    .execute(pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AipError::Usage(format!(
            "能力 {capability_id} 没有登记到该人物，请刷新后重试"
        )));
    }
    Ok(())
}

/// 任务执行前的门：能力必须已加载给该人物。
pub async fn is_loaded_for_person(
    pool: &sqlx::SqlitePool,
    person_id: &str,
    capability_id: &str,
) -> Result<bool> {
    Ok(sqlx::query_scalar::<_, i64>(
        "SELECT enabled FROM person_capabilities WHERE person_id=? AND capability_id=?",
    )
    .bind(person_id)
    .bind(capability_id)
    .fetch_optional(pool)
    .await?
        == Some(1))
}

pub async fn ensure_person_loaded(
    pool: &sqlx::SqlitePool,
    person_id: &str,
    capability_id: &str,
) -> Result<()> {
    super::person::ensure_active(pool, person_id).await?;
    match is_loaded_for_person(pool, person_id, capability_id).await? {
        true => {
            if super::catalog::find(capability_id).is_none() {
                let cap = super::capability_deps::installed(pool, capability_id).await?;
                super::capability_deps::check(pool, &cap.manifest, Some(person_id)).await?;
            }
            Ok(())
        }
        _ => {
            let title = super::catalog::find(capability_id)
                .map(|b| b.title)
                .unwrap_or(capability_id);
            Err(AipError::PolicyDenied(format!(
                "能力 {title} 未加载到该人物，请在人物的「能力」页加载"
            )))
        }
    }
}

pub async fn person_report(
    pool: &sqlx::SqlitePool,
    person_id: &str,
) -> Result<Vec<PersonCapability>> {
    let active = super::person::get(pool, person_id).await?.lifecycle_state == "active";
    let mut global = report(pool).await?;
    for c in &mut global {
        if c.issues.is_empty() {
            match super::capability_deps::installed(pool, &c.id).await {
                Ok(cap) => {
                    if let Err(e) =
                        super::capability_deps::check(pool, &cap.manifest, Some(person_id)).await
                    {
                        c.issues.push(e.to_string())
                    }
                }
                Err(e) => c.issues.push(e.to_string()),
            }
        }
    }
    let loaded: Vec<(String, i64)> =
        sqlx::query_as("SELECT capability_id, enabled FROM person_capabilities WHERE person_id=?")
            .bind(person_id)
            .fetch_all(pool)
            .await?;
    fn is_loaded(loaded: &[(String, i64)], id: &str) -> bool {
        loaded.iter().any(|(x, e)| x == id && *e == 1)
    }
    let builtin = super::catalog::BUILTINS.iter().map(|b| PersonCapability {
        ready: active && is_loaded(&loaded, b.id),
        loaded: is_loaded(&loaded, b.id),
        id: b.id.to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        operations: vec![],
        permissions: vec![],
        granted: vec![],
        enabled: true,
        issues: vec![],
        title: Some(b.title.to_string()),
        description: Some(b.description.to_string()),
        core: b.core,
        external: false,
        details: b.details.to_string(),
    });
    let external = global.into_iter().map(|c| PersonCapability {
        ready: active && is_loaded(&loaded, &c.id) && c.enabled && c.issues.is_empty(),
        loaded: is_loaded(&loaded, &c.id),
        id: c.id,
        version: c.version,
        operations: c.operations,
        permissions: c.permissions,
        granted: c.granted,
        enabled: c.enabled,
        issues: c.issues,
        title: c.name.clone(),
        description: Some(if c.summary.is_empty() {
            c.operation_docs
                .values()
                .next()
                .cloned()
                .unwrap_or_default()
        } else {
            c.summary.clone()
        }),
        core: false,
        external: true,
        details: if c.description.is_empty() {
            c.readme.clone().unwrap_or_default()
        } else {
            c.description.clone()
        },
    });
    Ok(builtin.chain(external).collect())
}

pub async fn ensure_authorized(
    pool: &sqlx::SqlitePool,
    capability: &InstalledCapability,
) -> Result<()> {
    authorize_installation(pool, capability).await?;
    super::capability_deps::check(pool, &capability.manifest, None).await
}

pub(super) async fn authorize_installation(
    pool: &sqlx::SqlitePool,
    capability: &InstalledCapability,
) -> Result<()> {
    let installed: Option<(String, String, String, i64, Option<String>)> = sqlx::query_as(
        "SELECT version, root_path, manifest_sha256, enabled,entry_sha256 FROM capability_installations WHERE capability_id=?",
    )
    .bind(&capability.manifest.id)
    .fetch_optional(pool)
    .await?;
    let Some((version, root, manifest_hash, enabled, entry_hash)) = installed else {
        return Err(AipError::ConfigMissing(format!(
            "能力未安装：{}",
            capability.manifest.id
        )));
    };
    if enabled == 0 {
        return Err(AipError::PolicyDenied(format!(
            "能力未启用：{}",
            capability.manifest.id
        )));
    }
    if let Some(expected) = entry_hash {
        if digest_file(&capability.entry_path)? != expected {
            return Err(AipError::Conflict(format!(
                "能力入口已变化，请审核后升级 {}",
                capability.manifest.id
            )));
        }
    }
    if version != capability.manifest.version
        || root != capability.root.display().to_string()
        || manifest_hash != digest_file(&capability.manifest_path)?
    {
        return Err(AipError::Conflict(format!(
            "能力安装内容已变化：{}",
            capability.manifest.id
        )));
    }
    for permission in &capability.manifest.permissions {
        let granted: Option<(String,)> = sqlx::query_as(
            "SELECT permission FROM capability_grants WHERE capability_id=? AND permission=?",
        )
        .bind(&capability.manifest.id)
        .bind(permission)
        .fetch_optional(pool)
        .await?;
        if granted.is_none() {
            return Err(AipError::PolicyDenied(format!(
                "能力 {} 缺少权限授权：{permission}",
                capability.manifest.id
            )));
        }
    }
    Ok(())
}

pub async fn invoke(
    capability: &InstalledCapability,
    operation: &str,
    task_dir: &Path,
    request: Value,
    timeout_secs: u64,
    extra_env: Option<(&str, &str)>,
) -> Result<CapabilityResponse> {
    if capability
        .manifest
        .operation_specs
        .get(operation)
        .is_some_and(|s| s.external == "publish")
    {
        return Err(AipError::PolicyDenied(
            "外部提交必须创建带确认和持久回执的任务".into(),
        ));
    }
    invoke_task(
        capability,
        operation,
        task_dir,
        request,
        timeout_secs,
        extra_env,
    )
    .await
}

pub(super) async fn invoke_task(
    capability: &InstalledCapability,
    operation: &str,
    task_dir: &Path,
    mut request: Value,
    timeout_secs: u64,
    extra_env: Option<(&str, &str)>,
) -> Result<CapabilityResponse> {
    if !capability
        .manifest
        .operations
        .iter()
        .any(|op| op == operation)
    {
        return Err(AipError::PolicyDenied(format!(
            "能力 {} 未声明操作 {operation}",
            capability.manifest.id
        )));
    }
    let task_root = task_dir.canonicalize()?;
    let object = request
        .as_object_mut()
        .ok_or_else(|| invalid("请求必须是 JSON 对象"))?;
    if object.get("protocol").and_then(Value::as_u64) != Some(PROTOCOL_VERSION as u64)
        || object.get("capability").and_then(Value::as_str) != Some(capability.manifest.id.as_str())
        || object.get("operation").and_then(Value::as_str) != Some(operation)
    {
        return Err(invalid("请求 protocol、capability 或 operation 不匹配"));
    }
    let request_id = object
        .get("request_id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| invalid("缺少 request_id"))?
        .to_string();
    let output_rel = object
        .get("output_dir")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("缺少 output_dir"))?;
    if !safe_relative(output_rel) {
        return Err(invalid("output_dir 越界"));
    }
    let output_path = task_root.join(output_rel);
    std::fs::create_dir_all(&output_path)?;
    let output_real = output_path.canonicalize()?;
    if !output_real.starts_with(&task_root) {
        return Err(invalid("output_dir 符号链接越界"));
    }
    validate_inputs(&task_root, object.get("inputs"))?;

    let payload = serde_json::to_vec(&request)?;
    let mut command = super::runner::command(
        &capability.entry_path,
        &capability.root,
        &task_root,
        std::env::var_os("AIP_STRICT_ISOLATION").is_some(),
    )?;
    if let Some((name, value)) = extra_env {
        command.env(name, value);
    }
    let stdout = super::runner::run(command, payload, timeout_secs).await?;
    let response: CapabilityResponse = serde_json::from_slice(&stdout)
        .map_err(|e| invalid(format!("能力 stdout 不是单个有效 JSON 对象：{e}")))?;
    if response.protocol != PROTOCOL_VERSION || response.request_id != request_id {
        return Err(invalid("响应协议或 request_id 不匹配"));
    }
    if response.ok {
        for artifact in &response.artifacts {
            validate_artifact(&task_root, &output_real, artifact)?;
        }
    } else if response.error.is_none() {
        return Err(invalid("失败响应缺少 error"));
    }
    Ok(response)
}

pub(super) fn validate_inputs(task_root: &Path, inputs: Option<&Value>) -> Result<()> {
    let Some(inputs) = inputs else { return Ok(()) };
    let items = inputs
        .as_array()
        .ok_or_else(|| invalid("inputs 必须是数组"))?;
    for item in items {
        let path = item
            .get("path")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("input 缺少 path"))?;
        let expected = item
            .get("sha256")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid("input 缺少 sha256"))?;
        if !safe_relative(path) || !is_sha256(expected) {
            return Err(invalid("input path 或 sha256 无效"));
        }
        let file = task_root.join(path).canonicalize()?;
        if !file.starts_with(task_root) || digest_file(&file)? != expected.to_ascii_lowercase() {
            return Err(invalid(format!("INPUT_CHANGED：{path}")));
        }
    }
    Ok(())
}

pub(super) fn validate_artifact(
    task_root: &Path,
    output_root: &Path,
    artifact: &Artifact,
) -> Result<()> {
    if artifact.kind.trim().is_empty()
        || !safe_relative(&artifact.path)
        || !is_sha256(&artifact.sha256)
    {
        return Err(invalid("产物描述无效"));
    }
    let file = task_root.join(&artifact.path).canonicalize()?;
    if !file.starts_with(output_root) || digest_file(&file)? != artifact.sha256.to_ascii_lowercase()
    {
        return Err(invalid(format!("产物越界或摘要不匹配：{}", artifact.path)));
    }
    Ok(())
}

pub(super) fn digest_file(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    Ok(hex::encode(Sha256::digest(bytes)))
}

/// 清单摘要用于任务步骤追溯；执行前仍须通过 ensure_authorized 重新核对安装记录。
pub fn manifest_sha256(capability: &InstalledCapability) -> Result<String> {
    digest_file(&capability.manifest_path)
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn valid_identifier(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn valid_operation(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_')
}

/// 内置能力的使用门：人物未加载时拒绝。
pub async fn ensure_person_feature(
    pool: &sqlx::SqlitePool,
    person_id: &str,
    feature: &str,
) -> Result<()> {
    ensure_person_loaded(pool, person_id, feature).await
}

/// 能力市场条目：已知能力 + 工作区已安装但不在目录里的能力（自制 / 第三方）。
#[derive(Debug, Serialize)]
pub struct MarketItem {
    pub id: String,
    pub name: String,
    pub summary: String,
    pub description: String,
    pub provider: String,
    pub source_hint: String,
    pub installed: bool,
    pub enabled: bool,
    /// 工作区能否调用：已安装、已启用、已全部授权、无缺失项。
    pub ready: bool,
    pub operations: Vec<String>,
    /// 在 AIP 登记过的操作（有专门界面 / 编排入口）。
    pub registered: Vec<String>,
    pub issues: Vec<String>,
    pub loaded_by: Vec<String>,
}

/// 某能力已登记的操作：来自清单声明，宿主不内置清单。
async fn registered_operations(pool: &sqlx::SqlitePool, capability: &str) -> Result<Vec<String>> {
    Ok(super::operations::available(pool)
        .await?
        .into_iter()
        .filter(|s| s.capability == capability)
        .map(|s| s.operation)
        .collect())
}

/// 能力市场：已装的与可装的合并成一张表。
///
/// 每一行的文案都来自能力自己的清单——宿主不内置任何能力的介绍，
/// 也不按能力 ID 分支；新增能力不用改宿主。
pub async fn market(pool: &sqlx::SqlitePool) -> Result<Vec<MarketItem>> {
    let installed = report(pool).await?;
    let mut items: Vec<MarketItem> = Vec::new();
    // 还没装的：先列出来，人知道能装什么、从哪儿装。
    for (root, manifest) in available() {
        if installed.iter().any(|c| c.id == manifest.id) {
            continue;
        }
        let meta = manifest.meta.clone().unwrap_or_default();
        items.push(MarketItem {
            id: manifest.id.clone(),
            name: meta
                .name
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| manifest.id.clone()),
            summary: meta.summary.unwrap_or_default(),
            description: meta.description.unwrap_or_default(),
            provider: meta
                .provider
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "AIP 系列".to_string()),
            source_hint: root.display().to_string(),
            installed: false,
            enabled: false,
            ready: false,
            operations: manifest.operations.clone(),
            registered: registered_operations(pool, &manifest.id).await?,
            issues: Vec::new(),
            loaded_by: Vec::new(),
        });
    }
    // 已装的：以它自己的清单为准。
    for c in installed {
        let first_doc = c
            .operation_docs
            .values()
            .next()
            .cloned()
            .unwrap_or_default();
        items.push(MarketItem {
            name: c.name.clone().unwrap_or_else(|| c.id.clone()),
            summary: if c.summary.is_empty() {
                first_doc
            } else {
                c.summary.clone()
            },
            description: c.description.clone(),
            provider: c
                .provider
                .clone()
                .unwrap_or_else(|| "自制或第三方".to_string()),
            source_hint: c.root.clone(),
            ready: c.enabled
                && c.issues.is_empty()
                && c.permissions.iter().all(|p| c.granted.contains(p)),
            operations: c.operations.clone(),
            registered: registered_operations(pool, &c.id).await?,
            issues: c.issues.clone(),
            loaded_by: c.loaded_by.clone(),
            installed: true,
            enabled: c.enabled,
            id: c.id,
        });
    }
    Ok(items)
}

/// Count recent consecutive execution failures. A rejected input with a valid
/// non-retryable response does not establish a provider outage.
pub async fn cooling_down(
    pool: &sqlx::SqlitePool,
    person: &str,
    id: &str,
    operation: &str,
) -> Result<bool> {
    let n:i64=sqlx::query_scalar("SELECT count(*) FROM (
 SELECT i.state,i.response_json FROM capability_invocations i
 JOIN tasks t ON t.task_id=i.task_id
 JOIN capability_installations c ON c.capability_id=i.capability_id
 WHERE t.person_id=? AND i.capability_id=? AND i.operation=?
 AND julianday(i.updated_at)>=julianday(c.updated_at)
 AND julianday(i.updated_at)>julianday('now','-60 seconds')
 ORDER BY i.updated_at DESC,i.rowid DESC LIMIT 3)
 WHERE state='failed' AND (response_json IS NULL OR json_extract(response_json,'$.error.retryable')=1)")
 .bind(person).bind(id).bind(operation).fetch_one(pool).await?;
    Ok(n == 3)
}
