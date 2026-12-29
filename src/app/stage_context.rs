//! 阶段上下文：上游已接受的审核产物、与该产物同稿的录音、人物素材。
//!
//! 能力清单声明某个阶段需要哪些上游材料（`context`），宿主按声明取来放进请求；
//! 取不到就停下报「还缺什么」，不替能力方编造。
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::path::Path;

use crate::error::{AipError, Result};

/// 取上游已接受的审核产物。
pub async fn artifact(pool: &SqlitePool, root: &Path, task_id: &str) -> Result<Value> {
    let review = super::script_review::review(pool, root, task_id, None, None).await?;
    if review["status"] != "accepted" {
        return Err(AipError::Conflict("上游产物还没通过审核".into()));
    }
    Ok(review)
}

/// 取与上游产物同稿的录音。
pub async fn recording(
    pool: &SqlitePool,
    root: &Path,
    person_id: &str,
    task_id: &str,
) -> Result<Value> {
    super::recording::recording(pool, root, person_id, task_id, None, None).await
}

/// 按声明收集上下文：返回（上下文，缺失项及其原因）。
///
/// 缺失项不是错误——制作流程要先告诉人「还差什么」，再由人补齐。
pub async fn collect(
    pool: &SqlitePool,
    root: &Path,
    person_id: &str,
    task_id: Option<&str>,
    items: &[String],
) -> (Value, Vec<Value>) {
    let mut context = json!({});
    let mut missing: Vec<Value> = Vec::new();
    for item in items {
        match item.as_str() {
            super::pipeline::CONTEXT_ARTIFACT => {
                let Some(task) = task_id else {
                    missing.push(json!({"item": item, "reason": "上游阶段还没产出"}));
                    continue;
                };
                match artifact(pool, root, task).await {
                    Ok(value) => context["artifact"] = value,
                    Err(error) => missing.push(json!({"item": item, "reason": error.to_string()})),
                }
            }
            super::pipeline::CONTEXT_RECORDING => {
                let Some(task) = task_id else {
                    missing.push(json!({"item": item, "reason": "上游阶段还没产出"}));
                    continue;
                };
                match recording(pool, root, person_id, task).await {
                    Ok(value) => context["recording"] = value,
                    Err(error) => missing.push(json!({"item": item, "reason": error.to_string()})),
                }
            }
            _ => {}
        }
    }
    (context, missing)
}
