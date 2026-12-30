use crate::error::{AipError, Result};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::path::Path;
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepSpec {
    pub kind: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
}

pub(super) fn step_dir(root: &Path, task: &str, step: &str) -> Result<std::path::PathBuf> {
    let mut dir = root.canonicalize()?;
    for part in ["staging", "tasks", task, step] {
        if !super::capability::safe_relative(part) || Path::new(part).components().count() != 1 {
            return Err(AipError::Usage("任务路径无效".into()));
        }
        dir.push(part);
        if dir.is_symlink() {
            return Err(AipError::PolicyDenied("任务目录不能是符号链接".into()));
        }
    }
    Ok(dir)
}

#[async_trait::async_trait]
pub(super) trait WorkflowHook: Send + Sync {
    async fn validate(&self, pool: &SqlitePool, steps: &[StepSpec]) -> Result<()>;
    async fn prepare(
        &self,
        pool: &SqlitePool,
        ws_root: &Path,
        manifest: &crate::app::capability::CapabilityManifest,
        operation: &str,
        stage_id: Option<&str>,
        person_id: &str,
        person_revision: Option<&str>,
        task_dir: &Path,
        object: &mut serde_json::Map<String, serde_json::Value>,
    ) -> Result<()>;
    async fn accept(
        &self,
        pool: &SqlitePool,
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        person_id: &str,
        task_id: &str,
        script_hash: Option<&str>,
    ) -> Result<()>;
}
