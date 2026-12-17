//! M3 切片 11：学习闭环——候选（D14）、审核四操作、回归门、上下文注入、隔离。

use std::path::Path;

use vpeople::app::{self, chat, document, learning};
use vpeople::services::memory;
use vpeople::services::tools;

async fn setup(ws: &Path) -> sqlx::SqlitePool {
    app::workspace::init(ws, false).await.unwrap();
    let pool = app::open_workspace(ws).await.unwrap();
    app::person::create(&pool, &ws.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

fn rule_sources() -> serde_json::Value {
    serde_json::json!([{"kind": "reject_reason", "run_id": "r1"}])
}

#[tokio::test]
async fn propose_review_accept_memory_in_context() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 模型提议规则候选（D14：规则即记忆 category=rule）
    let c = memory::propose(
        &pool,
        &pid,
        "决策与讨论事项分节；无负责人写待确认",
        "rule",
        rule_sources(),
    )
    .await
    .unwrap();
    assert_eq!(c.status, "pending");
    // 未审核候选不重复创建
    let dup = memory::propose(
        &pool,
        &pid,
        "决策与讨论事项分节；无负责人写待确认",
        "rule",
        rule_sources(),
    )
    .await;
    assert!(dup.is_err());

    // 无来源引用被拒（§3.8 不变量）
    let err = memory::propose(&pool, &pid, "无来源规则", "rule", serde_json::json!([]))
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_USAGE");

    // 审核前不在上下文（INV-04）
    let ctx = memory::active_for_context(&pool, &pid, 10).await.unwrap();
    assert!(ctx.is_empty());

    // 接受（无 suite → 仅人工裁决生效）→ 进入上下文
    let (mid, report) = learning::accept_rule_candidate(
        &pool,
        ws.path(),
        &pid,
        &c.candidate_id,
        None,
        None,
        None,
        "x",
    )
    .await
    .unwrap();
    assert!(mid.is_some() && report.is_none());
    let ctx = memory::active_for_context(&pool, &pid, 10).await.unwrap();
    assert!(ctx.iter().any(|m| m.content.contains("决策与讨论事项分节")));

    // 过期 → 退出上下文
    memory::expire(&pool, &pid, &mid.unwrap()).await.unwrap();
    assert!(memory::active_for_context(&pool, &pid, 10)
        .await
        .unwrap()
        .is_empty());
    pool.close().await;
}

#[tokio::test]
async fn rule_acceptance_requires_regression_gate_pass() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 产物草稿：包含必需章节 + 来源标注
    let draft = document::draft_create(
        &pool,
        ws.path(),
        &pid,
        "_minutes",
        "# 会议纪要\n\n## 决策\n\n- 决策A\n\n## 行动项\n\n- 发布公告\n\n（来源：doc.md@rev1）\n",
    )
    .await
    .unwrap();

    // suite：要求章节齐全且带引用
    let suite_dir = ws
        .path()
        .join("people")
        .join(&pid)
        .join("evaluations")
        .join("suite-minutes");
    std::fs::create_dir_all(&suite_dir).unwrap();
    std::fs::write(
        suite_dir.join("suite.json"),
        r##"{"schema_version":1,"suite_id":"suite-minutes","task_template":"纪要",
             "cases":[{"case_id":"c1","frozen":true,
             "expected":{"must_contain_sections":["决策","行动项"],"require_citations":true}}]}"##,
    )
    .unwrap();

    let c = memory::propose(&pool, &pid, "纪要必须分节且带来源", "rule", rule_sources())
        .await
        .unwrap();

    // 回归通过 → 接受生效
    let (mid, report) = learning::accept_rule_candidate(
        &pool,
        ws.path(),
        &pid,
        &c.candidate_id,
        None,
        Some("suite-minutes"),
        Some(&draft.document_id),
        "scripted",
    )
    .await
    .unwrap();
    assert_eq!(report.as_ref().unwrap().verdict, "pass");
    assert!(mid.is_some());
    pool.close().await;
}

#[tokio::test]
async fn regression_failure_blocks_activation() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let draft = document::draft_create(&pool, ws.path(), &pid, "_bad", "随便一段没有章节的内容\n")
        .await
        .unwrap();
    let suite_dir = ws
        .path()
        .join("people")
        .join(&pid)
        .join("evaluations")
        .join("suite-bad");
    std::fs::create_dir_all(&suite_dir).unwrap();
    std::fs::write(
        suite_dir.join("suite.json"),
        r##"{"schema_version":1,"suite_id":"suite-bad","task_template":"t",
             "cases":[{"case_id":"c1","frozen":true,
             "expected":{"must_contain_sections":["决策"],"require_citations":true}}]}"##,
    )
    .unwrap();

    let c = memory::propose(&pool, &pid, "规则R", "rule", rule_sources())
        .await
        .unwrap();
    let (mid, report) = learning::accept_rule_candidate(
        &pool,
        ws.path(),
        &pid,
        &c.candidate_id,
        None,
        Some("suite-bad"),
        Some(&draft.document_id),
        "scripted",
    )
    .await
    .unwrap();
    assert!(mid.is_none(), "回归失败不得激活");
    assert_eq!(report.unwrap().verdict, "failed");
    // 候选仍 pending
    assert_eq!(memory::pending_count(&pool, &pid).await.unwrap(), 1);
    pool.close().await;
}

#[tokio::test]
async fn memory_propose_tool_in_chat_loop() {
    use std::sync::Arc;
    use vpeople::ports::chat_model::{
        ChatModel, FinishReason, ModelCapabilities, ModelError, ModelRequest,
    };
    use vpeople::services::conversation;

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

    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let adapter: Arc<dyn ChatModel> = Arc::new(Scripted(
        vec![
            r##"用户说得对，我把这条整理成候选规则。
        ```json
        {"tool": "memory.propose", "params": {"content": "纪要分节：决策/行动项/待确认", "category": "rule", "sources": [{"kind": "user_feedback"}]}}
        ```"##.to_string(),
            "候选已提交待审。".to_string(),
        ],
        0.into(),
    ));
    let conv = conversation::create(&pool, &pid, "scripted", &chat::m0_policy_hash())
        .await
        .unwrap();
    let mut sink = |_| {};
    chat::chat_turn(
        ws.path(),
        &pool,
        &adapter,
        "scripted",
        &conv,
        "以后纪要都要分节",
        &mut sink,
    )
    .await
    .unwrap();

    assert_eq!(
        memory::pending_count(&pool, &pid).await.unwrap(),
        1,
        "工具提议进入待审队列"
    );
    let _ = tools::TOOL_INSTRUCTIONS;
    pool.close().await;
}

#[tokio::test]
async fn learn_start_creates_activity_and_skill() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let (activity, skill) = learning::start(&pool, &pid, "学会写纪要", Some("会议纪要起草"))
        .await
        .unwrap();
    assert!(!activity.is_empty());
    let (state,): (String,) = sqlx::query_as("SELECT state FROM skills WHERE skill_id=?")
        .bind(skill.as_ref().unwrap())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(state, "learning");
    pool.close().await;
}
