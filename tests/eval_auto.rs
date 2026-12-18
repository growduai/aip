//! 评测自动化闭环（§10 --auto）：任务真实执行 → 草稿捕获 → 断言 → 指标落库。

use std::path::Path;
use std::sync::Arc;

use vpeople::app::{self, document, learning};
use vpeople::ports::chat_model::{
    ChatModel, FinishReason, ModelCapabilities, ModelError, ModelRequest,
};

/// 脚本化模型（F-10 形态）：按轮次回放预录输出。
struct Scripted(Vec<String>, std::sync::atomic::AtomicUsize);

#[async_trait::async_trait]
impl ChatModel for Scripted {
    async fn complete(
        &self,
        _req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> std::result::Result<FinishReason, ModelError> {
        let i = self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        sink(self.0.get(i).cloned().unwrap_or_default());
        Ok(FinishReason::Stop)
    }
    fn capabilities(&self) -> ModelCapabilities {
        ModelCapabilities {
            chat: true,
            streaming: true,
            tool_calls: false,
            context_window: 8192,
            multimodal_input: false,
        }
    }
}

async fn setup(ws: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws, false).await.unwrap();
    let pool = app::open_workspace(ws).await.unwrap();
    app::person::create(&pool, &ws.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

async fn make_suite(ws: &Path, _pool: &sqlx::SqlitePool, pid: &str, suite_id: &str) {
    let suite_dir = ws
        .join("people")
        .join(pid)
        .join("evaluations")
        .join(suite_id);
    std::fs::create_dir_all(&suite_dir).unwrap();
    std::fs::write(
        suite_dir.join("suite.json"),
        r##"{"schema_version":1,"suite_id":"SID","task_template":"根据会议记录起草决策纪要",
             "cases":[{"case_id":"c1","frozen":true,
             "expected":{"must_contain_sections":["决策","行动项","待确认"],"require_citations":true}}]}"##
            .replace("SID", suite_id),
    )
    .unwrap();
    let _ = learning::load_suite(ws, pid, suite_id).unwrap();
    eprintln!(
        "[dbg] make_suite done: {}",
        ws.join("people")
            .join(pid)
            .join("evaluations")
            .join(suite_id)
            .join("suite.json")
            .exists()
    );
}

fn good_script() -> Scripted {
    Scripted(
        vec![
            r#"{"tool": "knowledge.search", "params": {"query": "发布日期"}}"#.into(),
            r##"```json
            {"tool": "draft.create", "params": {"name": "minutes", "content": "# 决策纪要\n\n## 决策\n\n- 发布日期：12 月 24 日（来源：meeting.md@rev1 span 215-282）\n\n## 行动项\n\n- 预热宣传从 12 月 17 日开始（来源：meeting.md@rev1 span 286-351）\n\n## 待确认\n\n- 预算审批结果尚未下来（来源：meeting.md@rev1 span 427-490）\n"}}
            ```"##.into(),
            "纪要已起草完成，全部事实带来源标注。".into(),
        ],
        0.into(),
    )
}

#[tokio::test]
async fn auto_eval_produces_report_bound_to_tuple() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 知识源：会议记录（来源存在性 + span 越界检查依赖原文对象）
    let corpus = ws.path().join("c");
    std::fs::create_dir_all(&corpus).unwrap();
    std::fs::write(corpus.join("meeting.md"),
        "# 产品发布决策会议\n\n经过讨论，团队确认新版本发布日期定在 12 月 24 日。\n\n市场部提出需要提前一周开始预热宣传。\n\n## 决策事项\n\n1. 发布日期：12 月 24 日（由技术负责人王强确认）。\n2. 预热宣传从 12 月 17 日开始，由市场部李娜负责。\n3. 客服团队需要在发布前准备好 FAQ 文档。\n\n## 遗留问题\n\n预算审批结果尚未下来，等待财务部周五回复。\n").unwrap();
    document::grant_add(
        &pool,
        &corpus,
        &["read".into()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    document::import(&pool, ws.path(), &pid, &corpus.join("meeting.md"))
        .await
        .unwrap();
    make_suite(ws.path(), &pool, &pid, "suite-auto").await;

    let adapter: Arc<dyn ChatModel> = Arc::new(good_script());
    make_suite(ws.path(), &pool, &pid, "suite-auto").await;
    eprintln!(
        "[dbg] suite exists: {}",
        ws.path()
            .join("people")
            .join(&pid)
            .join("evaluations")
            .join("suite-auto")
            .join("suite.json")
            .exists()
    );
    let r = learning::run_auto_evaluation(
        &pool,
        ws.path(),
        &pid,
        "suite-auto",
        &adapter,
        "minimax",
        "MiniMax-M3.1-Flash",
        "580s",
    )
    .await
    .unwrap();

    eprintln!("[dbg] failures: {:?}", r.eval.failures);
    eprintln!("[dbg] metrics: {}", r.metrics);
    assert_eq!(r.eval.verdict, "pass");
    assert_eq!(r.metrics["completion_rate"], 1.0);
    assert_eq!(r.metrics["citations_total"], 3);
    assert_eq!(r.metrics["citations_resolved"], 3);

    // 四元组落库：evaluation_runs 绑定 suite_hash + artifact + metrics
    let (suite_hash, artifact): (String, String) = sqlx::query_as(
        "SELECT suite_hash, artifact_doc_id FROM evaluation_runs ORDER BY started_at DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(suite_hash, r.eval.suite_hash);
    assert_eq!(artifact, r.draft_document_id);
    pool.close().await;
}

#[tokio::test]
async fn auto_eval_fails_on_garbage_draft_with_failures_listed() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    make_suite(ws.path(), &pool, &pid, "suite-strict").await;

    // 脚本：直接起草不合格内容（无章节、无引用）
    let adapter: Arc<dyn ChatModel> = Arc::new(Scripted(
        vec![
            r#"{}
        ```json
        {"tool": "draft.create", "params": {"name": "bad", "content": "随便一段话"}}
        ```"#
                .into(),
            "done".into(),
        ],
        0.into(),
    ));
    let r = learning::run_auto_evaluation(
        &pool,
        ws.path(),
        &pid,
        "suite-strict",
        &adapter,
        "minimax",
        "MiniMax-M3.1-Flash",
        "580s",
    )
    .await
    .unwrap();
    assert_eq!(r.eval.verdict, "failed");
    assert!(r.eval.failures.iter().any(|f| f.contains("决策")));
    assert_eq!(r.metrics["completion_rate"], 0.0);
    pool.close().await;
}

#[tokio::test]
async fn auto_eval_aborts_when_model_never_drafts() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    make_suite(ws.path(), &pool, &pid, "suite-none").await;

    let adapter: Arc<dyn ChatModel> =
        Arc::new(Scripted(vec!["我觉得无法完成该任务。".into()], 0.into()));
    let err = learning::run_auto_evaluation(
        &pool,
        ws.path(),
        &pid,
        "suite-none",
        &adapter,
        "minimax",
        "MiniMax-M3.1-Flash",
        "580s",
    )
    .await
    .unwrap_err();
    assert!(err.to_string().contains("未产出草稿"));
    pool.close().await;
}
