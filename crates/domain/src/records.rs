use serde::{Deserialize, Serialize};
use serde_json::Value;
#[derive(Debug, Serialize)]
pub struct TaskInfo {
    pub task_id: String,
    pub person_id: String,
    pub person_revision: Option<String>,
    pub title: String,
    pub goal: String,
    pub state: String,
    pub stop_reason: Option<String>,
    pub steps: Vec<StepInfo>,
}
#[derive(Debug, Serialize)]
pub struct StepInfo {
    pub step_id: String,
    pub ordinal: i64,
    pub kind: String,
    pub status: String,
    pub output_refs: serde_json::Value,
    /// 执行时刻的输入版本快照（Person head commit / 产物哈希，第 4 轮）
    pub input_version: serde_json::Value,
    /// 步骤验证结果（checks 数组，第 4 轮）
    pub verify_result: Option<serde_json::Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepSpec {
    pub kind: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub content: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonaRevision {
    pub revision_id: String,
    pub status: String,
    pub created_at: String,
    pub published_at: Option<String>,
}
#[derive(Debug, Serialize)]
pub struct Grant {
    pub grant_id: String,
    pub root_path: String,
    pub access_levels: Vec<String>,
    pub formats: Vec<String>,
    pub status: String,
    pub granted_at: String,
}
#[derive(Debug, Clone, Serialize)]
pub struct DocumentInfo {
    pub document_id: String,
    pub person_id: String,
    pub grant_id: String,
    pub rel_path: String,
    pub current_revision: i64,
    pub status: String,
}
#[derive(Debug, Serialize)]
pub struct ImportOutcome {
    pub document_id: String,
    pub source_id: String,
    pub revision: i64,
    pub blocks: usize,
    pub chunks: usize,
    pub original_hash: String,
}
#[derive(Debug, Serialize, Clone)]
pub struct SearchHit {
    pub source_id: String,
    pub source_revision: i64,
    pub chunk_id: String,
    pub span_start: usize,
    pub span_end: usize,
    pub heading_path: String,
    pub text: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryCandidate {
    pub candidate_id: String,
    pub person_id: String,
    pub content: String,
    pub category: String,
    pub source_refs: serde_json::Value,
    pub status: String,
    pub created_at: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    pub memory_id: String,
    pub content: String,
    pub category: String,
    pub status: String,
    pub effective_until: Option<String>,
    /// 适用范围（JSON 对象：{"project": "..."}；空对象 = 全局生效，迁移 0016）
    #[serde(default)]
    pub scope: serde_json::Value,
}
#[derive(Debug, Clone, Serialize)]
pub struct ContextMemory {
    pub memory: Memory,
    /// 同适用范围、同条件、不同行为的另一条 active 记忆 id；无冲突为 None
    pub conflict_with: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fallback {
    pub below_bytes: u64,
    pub from: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback: Option<Fallback>,
    /// Zero-based index of an earlier verified deliverable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_from: Option<usize>,
    pub kind: String,
    #[serde(default)]
    pub operation: Option<String>,
    #[serde(default)]
    pub contains: Vec<String>,
    #[serde(default)]
    pub min_bytes: usize,
    #[serde(default)]
    pub json_keys: Vec<String>,
    #[serde(default)]
    pub options: Option<Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spec {
    pub objective: String,
    pub targets: Vec<Target>,
    #[serde(default = "budget")]
    pub max_actions: usize,
    #[serde(default)]
    pub max_retries: usize,
    #[serde(default)]
    pub deadline: Option<i64>,
    #[serde(default)]
    pub providers: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Action {
    pub provider: String,
    pub operation: String,
    pub input: String,
    pub output: String,
    pub target: usize,
    pub final_step: bool,
    pub manifest: String,
}
#[derive(Serialize)]
pub struct Experience {
    pub provider: String,
    pub operation: String,
    pub manifest: String,
    pub verified: i64,
    pub rejected: i64,
}
fn budget() -> usize {
    16
}

pub fn can_run(state: &str) -> bool {
    matches!(state, "Planned" | "Paused" | "Running")
}
#[test]
fn terminal_states_cannot_run() {
    for s in [
        "Completed",
        "Failed",
        "Cancelled",
        "NeedsHuman",
        "ReviewRequired",
    ] {
        assert!(!can_run(s))
    }
}
