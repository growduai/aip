//! 宿主工具目录（detailed-design §7）：模型可调用工具的白名单实现。
//! 校验链：工具存在 → 参数 schema → 风险记录 → 执行；结果回填上限 32 KiB（§6.3）。
//! `task.*`、审批、删除类不是模型可调用工具——只能由用户经 CLI 触发。

use serde_json::{json, Value};
use sqlx::SqlitePool;

use crate::app::document;
use crate::error::{AipError, Result};
use crate::ids;

pub const MAX_RESULT_BYTES: usize = 32 * 1024;
pub const TOOL_CONTRACT_VERSION: i64 = 1;

pub struct ToolCtx<'a> {
    pub pool: &'a SqlitePool,
    pub ws_root: &'a std::path::Path,
    pub person_id: &'a str,
}

pub struct Executed {
    pub tool_id: &'static str,
    pub risk_level: &'static str,
    pub params_hash: String,
    pub params_summary: String,
    pub result: Value,
}

/// 工具描述（发给模型的约束协议说明，§7.1）。
pub const TOOL_INSTRUCTIONS: &str = r#"你可以使用宿主工具。调用方式：在回复中输出一个 JSON 对象：
{"tool": "<工具名>", "params": { ... }}
调用工具的那条消息只包含这一个 JSON 对象，不要混入其他文字或自拟的"工具结果"。
宿主执行后会把真实 JSON 结果作为 [工具结果] 消息回填给你，你可以继续调用或给出最终回答。
可用工具：
1. knowledge.search {"query": "...", "top_k": 1..8} —— 在该 Person 的授权知识库检索片段
2. document.read_revision {"document_id": "...", "revision": N} —— 读文档块结构；省略 revision 列出文档
3. draft.create {"name": "...", "content": "..."} —— 在草稿区创建新文档（L1）
4. patch.propose {"document_id": "...", "base_revision": N, "ops": [...]} —— 提交修订提案（不生效，待用户接受）
5. memory.propose {"content": "...", "category": "fact|preference|rule", "sources": [...]} —— 提交记忆/规则候选（待人工审核）
硬性规则：
- 用户要求检索的每个关键词都要单独发起一次 knowledge.search，不要合并、不要跳过、不要凭印象判断"检索不到"。
- 检索结果为空（hits 为 []）时：先换更具体的词再检索（如"设定""大纲""人物""章节名"），仍为空就明确回答「知识库中没有检索到相关内容」并把问题列入「待确认」——严禁在检索空手时编造任何作品名、设定、情节或数字。
- 事实必须逐字来自 [工具结果] 的 text 字段；严禁改写日期、数字、人名；工具没返回的内容一律放入「待确认」。
- 严禁自己编造或转述"工具结果"——只有宿主回填的 [工具结果] 是真实数据。
- draft.create 对同一产物只调用一次；重复调用会创建重复文档。
- 引用格式：（来源：<source_id>@rev<source_revision> span <span_start>-<span_end>）。
- 最终回答直接给出文本，不要再输出工具调用 JSON。"#;

fn risk_of(tool: &str) -> Result<&'static str> {
    Ok(match tool {
        "knowledge.search" | "document.read_revision" | "memory.propose" => "L0",
        "draft.create" | "patch.propose" => "L1",
        other => {
            return Err(AipError::Usage(format!(
                "未知工具：{other}（白名单外一律拒绝，§7.1）"
            )))
        }
    })
}

/// 执行一个工具调用。所有模型意图只走这里（§7.1 校验链）。
pub async fn execute(tool: &str, params: &Value, ctx: &ToolCtx<'_>) -> Result<Executed> {
    let risk = risk_of(tool)?;
    let params_hash = ids::sha256_hex(params.to_string().as_bytes());
    let params_summary = truncate_line(&params.to_string(), 120);
    let result = match tool {
        "knowledge.search" => {
            let query = params
                .get("query")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AipError::Usage("knowledge.search 缺 query".into()))?;
            let top_k = params
                .get("top_k")
                .and_then(|v| v.as_u64())
                .unwrap_or(8)
                .min(8) as usize;
            let hits = document::search(ctx.pool, ctx.person_id, query, top_k).await?;
            json!({"ok": true, "hits": hits})
        }
        "document.read_revision" => {
            let doc_id = params
                .get("document_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AipError::Usage("document.read_revision 缺 document_id".into()))?;
            match params.get("revision").and_then(|v| v.as_i64()) {
                Some(rev) => {
                    let blocks = document::doc_blocks(
                        ctx.pool,
                        ctx.ws_root,
                        ctx.person_id,
                        doc_id,
                        Some(rev),
                    )
                    .await?;
                    json!({"ok": true, "document_id": doc_id, "revision": rev, "blocks": blocks})
                }
                None => {
                    let docs = document::doc_list(ctx.pool, ctx.person_id).await?;
                    json!({"ok": true, "documents": docs})
                }
            }
        }
        "draft.create" => {
            let name = params
                .get("name")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AipError::Usage("draft.create 缺 name".into()))?;
            let content = params
                .get("content")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AipError::Usage("draft.create 缺 content".into()))?;
            // 内容幂等（真实模型联调：glm 会重复调用 draft.create）：
            // 同 Person 同内容的活动草稿已存在 → 返回既有 ID，不重复创建
            let content_hash = ids::sha256_hex(content.as_bytes());
            let existing: Option<(String,)> = sqlx::query_as(
                "SELECT d.document_id FROM documents d \
                 JOIN document_revisions r ON r.person_id=d.person_id AND r.document_id=d.document_id \
                 AND r.revision=1 \
                 WHERE d.person_id=? AND d.status='active' AND r.content_hash=?",
            )
            .bind(ctx.person_id)
            .bind(&content_hash)
            .fetch_optional(ctx.pool)
            .await?;
            if let Some((doc_id,)) = existing {
                json!({"ok": true, "document_id": doc_id, "deduped": true,
                       "note": "同内容草稿已存在，未重复创建"})
            } else {
                let o = document::draft_create(ctx.pool, ctx.ws_root, ctx.person_id, name, content)
                    .await?;
                json!({"ok": true, "document_id": o.document_id, "revision": o.revision})
            }
        }
        "patch.propose" => {
            let doc_id = params
                .get("document_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AipError::Usage("patch.propose 缺 document_id".into()))?;
            let base = params
                .get("base_revision")
                .and_then(|v| v.as_i64())
                .ok_or_else(|| AipError::Usage("patch.propose 缺 base_revision".into()))?;
            let ops: Vec<crate::services::patch::PatchOp> = serde_json::from_value(
                params
                    .get("ops")
                    .cloned()
                    .ok_or_else(|| AipError::Usage("patch.propose 缺 ops".into()))?,
            )?;
            let patch =
                document::patch_propose(ctx.pool, ctx.ws_root, ctx.person_id, doc_id, base, ops)
                    .await?;
            json!({
                "ok": true,
                "patch_id": patch.patch_id,
                "document_id": patch.document_id,
                "base_revision": patch.base_revision,
                "note": "提案已生成，等待用户接受后应用"
            })
        }
        "memory.propose" => {
            let content = params
                .get("content")
                .and_then(|v| v.as_str())
                .ok_or_else(|| AipError::Usage("memory.propose 缺 content".into()))?;
            let category = params
                .get("category")
                .and_then(|v| v.as_str())
                .unwrap_or("fact");
            let sources = params.get("sources").cloned().unwrap_or_else(|| json!([]));
            let c = crate::services::memory::propose(
                ctx.pool,
                ctx.person_id,
                content,
                category,
                sources,
            )
            .await?;
            json!({"ok": true, "candidate_id": c.candidate_id, "status": "pending",
                   "note": "候选已进入待审队列，用户审核后生效"})
        }
        _ => unreachable!("risk_of 已拦截未知工具"),
    };
    Ok(Executed {
        tool_id: match tool {
            "knowledge.search" => "knowledge.search",
            "document.read_revision" => "document.read_revision",
            "draft.create" => "draft.create",
            "memory.propose" => "memory.propose",
            _ => "patch.propose",
        },
        risk_level: risk,
        params_hash,
        params_summary,
        result,
    })
}

fn truncate_line(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let head: String = s.chars().take(max).collect();
        head + "…"
    }
}

/// 结果信封：超 32KiB 截断并标记（§6.3；全文不落消息，仅摘要回填）。
pub fn envelope(mut result: Value) -> String {
    let mut body = serde_json::to_string(&result).unwrap_or_default();
    if body.len() > MAX_RESULT_BYTES {
        result =
            json!({"ok": true, "truncated": true, "note": "结果超上限，已截断；请缩小查询范围"});
        body = serde_json::to_string(&result).unwrap_or_default();
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_tool_rejected_by_risk_table() {
        let err = risk_of("shell.exec").unwrap_err();
        assert_eq!(err.code(), "E_USAGE");
    }

    #[test]
    fn oversized_results_are_truncated() {
        let big = json!({"hits": [{"text": "x".repeat(64 * 1024)}]});
        let env = envelope(big);
        assert!(env.len() <= MAX_RESULT_BYTES);
        assert!(env.contains("truncated"));
    }

    /// 反幻觉守卫（2026-12-24 真实工作区回归发现：MiniMax 在检索空手时
    /// 编造作品名与设定）——工具指令必须显式约束空结果处置。
    #[test]
    fn tool_instructions_guard_against_empty_result_hallucination() {
        assert!(
            TOOL_INSTRUCTIONS.contains("检索结果为空"),
            "指令须含空结果处置规则"
        );
        assert!(
            TOOL_INSTRUCTIONS.contains("严禁在检索空手时编造"),
            "指令须显式禁止检索空手时编造"
        );
    }
}
