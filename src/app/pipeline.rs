//! 流水线解析：阶段顺序、每阶段做什么、要不要人工门、需要哪些上游材料，
//! 全部由能力清单的 `pipelines` 段声明。
//!
//! 宿主只认协议：它按声明推进制作记录，遇到不认识的能力就停下报错，不猜。
//! 阶段 id、阶段顺序与上下文需求都不在宿主代码里——换个能力换个顺序，
//! 宿主不改。
use serde_json::Value;
use sqlx::SqlitePool;

use crate::error::{AipError, Result};

/// 上游已接受的人工审核产物。
pub const CONTEXT_ARTIFACT: &str = "artifact";
/// 与该产物同稿的录音。
pub const CONTEXT_RECORDING: &str = "recording";
/// 人物素材（声音、形象、品牌）。
pub const CONTEXT_IDENTITY: &str = "identity";
/// 清单可以声明的上下文项全集。
pub const CONTEXT_ITEMS: [&str; 3] = [CONTEXT_ARTIFACT, CONTEXT_RECORDING, CONTEXT_IDENTITY];

/// 一个阶段的声明。
#[derive(Debug, Clone)]
pub struct Stage {
    pub id: String,
    /// 阶段序号：声明里的先后次序。
    pub ordinal: usize,
    pub operation: String,
    /// 该阶段结束后是否需要人工审核。
    pub review: bool,
    /// 该阶段需要的上游材料。
    pub context: Vec<String>,
    /// 该阶段是否要人物素材文件。
    pub assets: bool,
    /// 上游材料取自哪个阶段；缺省表示上一个阶段。
    pub from: Option<String>,
    /// 该阶段交付的产物类型；缺省表示该阶段只有一个产物。
    pub artifact: Option<String>,
    /// 阶段标题：能力清单里该操作的标题；没有就用操作名。
    pub title: String,
}

/// 一条流水线：能力方声明的阶段序列。
#[derive(Debug, Clone)]
pub struct Pipeline {
    pub capability: String,
    pub name: String,
    pub stages: Vec<Stage>,
}

impl Pipeline {
    /// 第一个阶段：流水线的入口。
    pub fn entry(&self) -> &Stage {
        &self.stages[0]
    }

    pub fn stage(&self, id: &str) -> Option<&Stage> {
        self.stages.iter().find(|s| s.id == id)
    }

    /// 阶段 id 列表，用于核对旧记录属于哪条流水线。
    pub fn stage_ids(&self) -> Vec<String> {
        self.stages.iter().map(|s| s.id.clone()).collect()
    }
}

/// 从清单声明取出流水线。
pub fn from_manifest(
    capability: &str,
    manifest: &super::capability::CapabilityManifest,
) -> Vec<Pipeline> {
    let mut out = Vec::new();
    for (name, declaration) in &manifest.pipelines {
        let stages = declaration
            .stages
            .iter()
            .enumerate()
            .map(|(index, s)| Stage {
                id: s.id.clone(),
                ordinal: index,
                operation: s.operation.clone(),
                review: s.review,
                context: s.context.clone(),
                assets: s.assets,
                from: s.from.clone(),
                artifact: s.artifact.clone(),
                title: manifest
                    .operation_specs
                    .get(&s.operation)
                    .and_then(|d| d.title.clone())
                    .unwrap_or_else(|| s.operation.clone()),
            })
            .collect();
        out.push(Pipeline {
            capability: capability.to_string(),
            name: name.clone(),
            stages,
        });
    }
    out
}

/// 工作区当前可用的流水线：来自已安装能力的清单声明。
pub async fn list(pool: &SqlitePool) -> Result<Vec<Pipeline>> {
    available(pool, None).await
}

pub async fn available(pool: &SqlitePool, person: Option<&str>) -> Result<Vec<Pipeline>> {
    let mut out = Vec::new();
    for cap in super::capability::usable(pool, person).await? {
        let m = &cap.manifest;
        out.extend(from_manifest(&m.id, m).into_iter().filter(|p| {
            p.stages
                .iter()
                .all(|s| m.operation_specs.contains_key(&s.operation))
        }));
    }
    Ok(out)
}

impl Pipeline {
    pub fn selector(&self) -> String {
        format!("{}:{}", self.capability, self.name)
    }
}

pub async fn resolve(pool: &SqlitePool, name: &str) -> Result<Pipeline> {
    select(list(pool).await?, Some(name))
}

pub fn select(mut all: Vec<Pipeline>, wanted: Option<&str>) -> Result<Pipeline> {
    if let Some(name) = wanted {
        all.retain(|p| p.name == name || p.selector() == name);
    }
    match all.len() {
        0 => Err(AipError::Usage(format!(
            "没有可用的流水线 {}，请检查清单、权限、依赖和人物加载状态",
            wanted.unwrap_or_default()
        ))),
        1 => Ok(all.pop().unwrap()),
        _ => {
            let names = all
                .iter()
                .map(Pipeline::selector)
                .collect::<Vec<_>>()
                .join("、");
            Err(AipError::Usage(format!(
                "有多个可用流水线，请用 --pipeline 指定：{names}"
            )))
        }
    }
}

/// 按阶段 id 反查流水线：旧制作记录只留了阶段 id，按声明的阶段序列认领它。
pub async fn resolve_by_stages(
    pool: &SqlitePool,
    stage_ids: &[String],
) -> Result<Option<Pipeline>> {
    if stage_ids.is_empty() {
        return Ok(None);
    }
    let mut hits: Vec<Pipeline> = Vec::new();
    for pipeline in list(pool).await? {
        let ids = pipeline.stage_ids();
        if stage_ids.iter().all(|id| ids.contains(id)) {
            hits.push(pipeline);
        }
    }
    match hits.len() {
        0 => Ok(None),
        1 => Ok(hits.pop()),
        _ => Err(AipError::Usage(
            "多个流水线都包含这些阶段，无法判断这份制作记录属于哪一条".into(),
        )),
    }
}

/// 流水线对外的展示：给 CLI 与 Web 共用的一行说明。
pub async fn overview(pool: &SqlitePool) -> Result<Vec<Value>> {
    let mut out = Vec::new();
    for pipeline in list(pool).await? {
        out.push(serde_json::json!({
            "capability": pipeline.capability,
            "pipeline": pipeline.name,
            "stages": pipeline.stages.iter().map(|s| serde_json::json!({
                "stage_id": s.id,
                "operation": s.operation,
                "review": s.review,
                "context": s.context,
            })).collect::<Vec<Value>>(),
        }));
    }
    Ok(out)
}
