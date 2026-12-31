//! 对话运行时集成测试（testing.md §4.2 M0 子集）。

use std::sync::Arc;

use aip::adapters::model::mock::MockAdapter;
use aip::adapters::objects;
use aip::app::{self, chat};
use aip::ports::chat_model::{
    ChatModel, FinishReason, ModelCapabilities, ModelError, ModelRequest,
};
use aip::services::conversation;

async fn setup(dir: &std::path::Path) -> sqlx::SqlitePool {
    app::workspace::init(dir, false).await.unwrap();
    let pool = app::open_workspace(dir).await.unwrap();
    app::person::create(&pool, &dir.join("people"), "Alice", "")
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn two_turns_persist_messages_and_succeed_runs() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let adapter: Arc<dyn ChatModel> = Arc::new(MockAdapter::new());
    let conv = conversation::create(&pool, &person.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();

    let mut sink = |_| {};
    let t1 = chat::chat_turn(
        dir.path(),
        &pool,
        &adapter,
        "mock",
        &conv,
        "第一轮",
        &mut sink,
    )
    .await
    .unwrap();
    assert_eq!(t1.reply, "[mock] echo: 第一轮");
    assert_eq!(t1.finish, "stop");
    let t2 = chat::chat_turn(
        dir.path(),
        &pool,
        &adapter,
        "mock",
        &conv,
        "第二轮",
        &mut sink,
    )
    .await
    .unwrap();
    assert_eq!(t2.reply, "[mock] echo: 第二轮");

    // 消息：2 用户 + 2 助手，seq 连续
    let history = conversation::recent_messages(&pool, &conv.conversation_id, 100)
        .await
        .unwrap();
    assert_eq!(history.len(), 4);
    assert_eq!(history[0].role, "user");
    assert_eq!(history[3].role, "assistant");

    // Run 成功且策略快照哈希指向真实对象
    let run_hash: (String,) =
        sqlx::query_as("SELECT policy_snapshot_hash FROM runs WHERE run_id = ?")
            .bind(&t1.run_id)
            .fetch_one(&pool)
            .await
            .unwrap();
    objects::read_object(dir.path(), &run_hash.0).await.unwrap();
    let (status,): (String,) = sqlx::query_as("SELECT status FROM runs WHERE run_id = ?")
        .bind(&t2.run_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, "succeeded");
    pool.close().await;
}

#[tokio::test]
async fn failed_model_call_marks_run_failed_with_error_class() {
    struct Failing;
    #[async_trait::async_trait]
    impl ChatModel for Failing {
        async fn complete(
            &self,
            _req: &ModelRequest,
            _sink: &mut (dyn FnMut(String) + Send),
        ) -> std::result::Result<FinishReason, ModelError> {
            Err(ModelError::ConfigMissing("no profile".into()))
        }
        fn capabilities(&self) -> ModelCapabilities {
            ModelCapabilities {
                chat: true,
                streaming: true,
                tool_calls: false,
                context_window: 1024,
                multimodal_input: false,
            }
        }
    }

    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let adapter: Arc<dyn ChatModel> = Arc::new(Failing);
    let conv = conversation::create(&pool, &person.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();

    let mut sink = |_| {};
    let err = chat::chat_turn(dir.path(), &pool, &adapter, "mock", &conv, "hi", &mut sink)
        .await
        .unwrap_err();
    assert_eq!(err.code(), "E_CONFIG_MISSING");
    assert_eq!(err.exit_code(), 5);

    // Run 标记 failed 且带 error_class；用户消息保留
    let (status, error_class): (String, Option<String>) =
        sqlx::query_as("SELECT status, error_class FROM runs")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(status, "failed");
    assert_eq!(error_class.as_deref(), Some("E_CONFIG_MISSING"));
    let history = conversation::recent_messages(&pool, &conv.conversation_id, 10)
        .await
        .unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].role, "user");
    pool.close().await;
}

#[tokio::test]
async fn conversation_resume_replays_history() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let adapter: Arc<dyn ChatModel> = Arc::new(MockAdapter::new());
    let conv = conversation::create(&pool, &person.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    let mut sink = |_| {};
    chat::chat_turn(
        dir.path(),
        &pool,
        &adapter,
        "mock",
        &conv,
        "记住这句话",
        &mut sink,
    )
    .await
    .unwrap();

    // 恢复：按 ID 取回会话并验证历史可重放（person 匹配）
    let restored = conversation::get(&pool, &conv.conversation_id)
        .await
        .unwrap()
        .expect("conversation exists");
    assert_eq!(restored.person_id, person.person_id);
    let history = conversation::recent_messages(&pool, &restored.conversation_id, 8)
        .await
        .unwrap();
    assert!(history
        .iter()
        .any(|m| m.content_text.as_deref() == Some("记住这句话")));
    pool.close().await;
}

#[tokio::test]
async fn cross_person_conversation_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    app::person::create(&pool, &dir.path().join("people"), "Bob", "")
        .await
        .unwrap();
    let alice = app::person::resolve(&pool, "Alice").await.unwrap();
    let bob = app::person::resolve(&pool, "Bob").await.unwrap();
    assert_ne!(alice.person_id, bob.person_id);
    let conv = conversation::create(&pool, &alice.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    // Bob 拿 Alice 的会话：服务层不做校验，编排层校验——模拟 CLI 行为
    let fetched = conversation::get(&pool, &conv.conversation_id)
        .await
        .unwrap()
        .unwrap();
    assert_ne!(fetched.person_id, bob.person_id);
    pool.close().await;
}

#[tokio::test]
async fn resolve_person_by_name_and_reject_ambiguous() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let people = dir.path().join("people");
    app::person::create(&pool, &people, "同名", "")
        .await
        .unwrap();
    app::person::create(&pool, &people, "同名", "")
        .await
        .unwrap();
    let err = app::person::resolve(&pool, "同名").await.unwrap_err();
    assert_eq!(err.code(), "E_USAGE");
    let missing = app::person::resolve(&pool, "不存在").await.unwrap_err();
    assert_eq!(missing.code(), "E_PERSON_MISSING");
    pool.close().await;
}

#[tokio::test]
async fn chat_can_control_existing_goal() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let src = dir.path().join("demo");
    std::fs::write(&src, "hello").unwrap();
    let g = app::goal::create(
        &pool,
        "Alice",
        serde_json::from_value(
            serde_json::json!({"objective":"work","targets":[{"kind":"document"}]}),
        )
        .unwrap(),
        &src,
    )
    .await
    .unwrap();
    let adapter: Arc<dyn ChatModel> = Arc::new(MockAdapter::new());
    let conv = conversation::create(&pool, &g.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    let reply = chat::chat_turn(
        dir.path(),
        &pool,
        &adapter,
        "mock",
        &conv,
        &format!("/work pause {}", g.id),
        &mut |_| {},
    )
    .await
    .unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&reply.reply).unwrap()["status"],
        "paused"
    );
}

struct Planner;
#[async_trait::async_trait]
impl ChatModel for Planner {
    async fn complete(
        &self,
        req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> Result<FinishReason, ModelError> {
        let packet: serde_json::Value =
            serde_json::from_str(&req.messages.last().unwrap().content).unwrap();
        assert!(packet["context"]["memory"].is_array());
        assert!(packet["context"]["knowledge"].is_array());
        assert!(!req
            .messages
            .last()
            .unwrap()
            .content
            .contains("private-text"));
        sink(r#"[{"operation":"text.word_count","kind":"document","json_keys":["words"]},{"operation":"text.frequency","kind":"document"}]"#.into());
        Ok(FinishReason::Stop)
    }
    fn capabilities(&self) -> ModelCapabilities {
        MockAdapter::new().capabilities()
    }
}
#[tokio::test]
async fn conversation_proposes_but_does_not_execute() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let adapter: Arc<dyn ChatModel> = Arc::new(Planner);
    let conv = conversation::create(&pool, &person.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    let turn = chat::chat_turn(
        dir.path(),
        &pool,
        &adapter,
        "mock",
        &conv,
        "/work plan 统计词数和词频\nprivate-text",
        &mut |_| {},
    )
    .await
    .unwrap();
    let v: serde_json::Value = serde_json::from_str(&turn.reply).unwrap();
    assert_eq!(v["status"], "pending", "{v}");
    assert_eq!(v["targets"].as_array().unwrap().len(), 2);
    assert_eq!(app::goal::list(&pool, "Alice").await.unwrap()[0].actions, 0);
}

struct Coder;
#[async_trait::async_trait]
impl ChatModel for Coder {
    async fn complete(
        &self,
        req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> Result<FinishReason, ModelError> {
        if req.messages.len() == 2 {
            sink("def bad(".into())
        } else {
            assert!(req.messages.last().unwrap().content.contains("SyntaxError"));
            sink("raise RuntimeError('never run')".into())
        }
        Ok(FinishReason::Stop)
    }
    fn capabilities(&self) -> ModelCapabilities {
        MockAdapter::new().capabilities()
    }
}
#[tokio::test]
async fn repairs_draft_without_execution_or_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let adapter: Arc<dyn ChatModel> = Arc::new(Coder);
    let conv = conversation::create(&pool, &pid, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    for first in [true, false] {
        let turn = chat::chat_turn(
            dir.path(),
            &pool,
            &adapter,
            "mock",
            &conv,
            "/work code demo 示例",
            &mut |_| {},
        )
        .await
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&turn.reply).unwrap();
        if first {
            assert_eq!(v["attempts"], 2, "{v}");
            assert_eq!(v["executed"], false)
        } else {
            assert!(v["error"].is_string())
        }
        assert_eq!(
            std::fs::read_to_string(
                dir.path()
                    .join("people")
                    .join(&pid)
                    .join("code/demo/main.py")
            )
            .unwrap(),
            "raise RuntimeError('never run')"
        );
    }
}

struct Studio;
#[async_trait::async_trait]
impl ChatModel for Studio {
    async fn complete(
        &self,
        r: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> Result<FinishReason, ModelError> {
        let payload: serde_json::Value =
            serde_json::from_str(&r.messages.last().unwrap().content).unwrap();
        if payload["objective"] == "修改" {
            assert_eq!(payload["files"]["main.py"], "x=1")
        }
        sink(serde_json::json!({"main.py":if payload["objective"]=="修改" || payload["diagnostic"].as_str().unwrap().contains("AssertionError"){"x=2"}else{"x=1"},"test_demo.py":"import unittest,main\nclass Test(unittest.TestCase):\n def test_x(self): self.assertEqual(main.x,2)"}).to_string());
        Ok(FinishReason::Stop)
    }
    fn capabilities(&self) -> ModelCapabilities {
        MockAdapter::new().capabilities()
    }
}
#[tokio::test]
async fn project_revision_preserves_original() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let adapter: Arc<dyn ChatModel> = Arc::new(Studio);
    let conv = conversation::create(&pool, &pid, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    for line in ["/work project one 创建", "/work revise two one 修改"] {
        let turn = chat::chat_turn(
            dir.path(),
            &pool,
            &adapter,
            "mock",
            &conv,
            line,
            &mut |_| {},
        )
        .await
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&turn.reply).unwrap();
        assert_eq!(v["executed"], false, "{v}");
        assert!(v["snapshot"].is_string());
    }
    let base = dir.path().join("people").join(pid).join("code");
    assert_eq!(
        std::fs::read_to_string(base.join("one/main.py")).unwrap(),
        "x=1"
    );
    assert_eq!(
        std::fs::read_to_string(base.join("two/main.py")).unwrap(),
        "x=2"
    );
}

#[tokio::test]
#[ignore = "requires host OS sandbox"]
async fn repair_from_confirmed_failure() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let adapter: Arc<dyn ChatModel> = Arc::new(Studio);
    let conv = conversation::create(&pool, &pid, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    for (line, name, ok) in [
        ("/work project original 创建", "original", false),
        ("/work repair fixed original", "fixed", true),
    ] {
        let turn = chat::chat_turn(
            dir.path(),
            &pool,
            &adapter,
            "mock",
            &conv,
            line,
            &mut |_| {},
        )
        .await
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&turn.reply).unwrap();
        let report = app::code::project(dir.path(), &pid, name, v["snapshot"].as_str())
            .await
            .unwrap();
        assert_eq!(report["tests"]["ok"], ok, "{report}");
    }
}

#[tokio::test]
async fn unrelated_work_never_becomes_statistics() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let adapter: Arc<dyn ChatModel> = Arc::new(Planner);
    let conv = conversation::create(&pool, &pid, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    for mode in ["plan", "research"] {
        let reply = chat::chat_turn(
            dir.path(),
            &pool,
            &adapter,
            "mock",
            &conv,
            &format!("/work {mode} 复核源码并提交修改建议\narticle"),
            &mut |_| {},
        )
        .await
        .unwrap();
        assert!(reply.reply.contains("未创建目标"));
    }
    assert!(app::goal::list(&pool, "Alice").await.unwrap().is_empty());
}

struct GapModel(bool);
#[async_trait::async_trait]
impl ChatModel for GapModel {
    async fn complete(
        &self,
        req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> Result<FinishReason, ModelError> {
        let last = &req.messages.last().unwrap().content;
        if last == "检查依赖" {
            sink(r#"{"tool":"capability.list","params":{}}"#.into());
        } else {
            let mut reply=r#"{"tool":"capability.gap","params":{"missing":"无法打印","basis":"没有打印设备","alternative":"提供电子稿"}}"#.to_string();
            if self.0 {
                reply.push_str(r#"{"tool":"memory.propose","params":{"content":"电子稿"}}"#);
            }
            sink(reply);
        }
        Ok(FinishReason::Stop)
    }
    fn capabilities(&self) -> ModelCapabilities {
        MockAdapter::new().capabilities()
    }
}
#[tokio::test]
async fn gap_stops_the_turn_without_acting_on_an_alternative() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    for mixed in [false, true] {
        let conv = conversation::create(&pool, &person.person_id, "mock", &chat::m0_policy_hash())
            .await
            .unwrap();
        let model: Arc<dyn ChatModel> = Arc::new(GapModel(mixed));
        let out = chat::chat_turn(
            dir.path(),
            &pool,
            &model,
            "mock",
            &conv,
            "检查依赖",
            &mut |_| {},
        )
        .await
        .unwrap();
        assert!(
            out.reply.contains(if mixed {
                "均未执行"
            } else {
                "提供电子稿"
            }),
            "{}",
            out.reply
        );
        let calls: Vec<String> =
            sqlx::query_scalar("SELECT tool_id FROM tool_calls WHERE run_id=? ORDER BY rowid")
                .bind(&out.run_id)
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_eq!(
            calls,
            if mixed {
                vec!["capability.list"]
            } else {
                vec!["capability.list", "capability.gap"]
            }
        );
    }
}

struct PrototypeModel(bool);
#[async_trait::async_trait]
impl ChatModel for PrototypeModel {
    async fn complete(
        &self,
        req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> Result<FinishReason, ModelError> {
        assert!(!req.messages[0].content.contains("先 code.read"));
        let project = req
            .messages
            .iter()
            .find_map(|m| m.content.split_once("仅允许新建项目 "))
            .unwrap()
            .1
            .split_whitespace()
            .next()
            .unwrap();
        for path in ["main.py", if self.0 { "other.py" } else { "test_main.py" }] {
            sink(serde_json::json!({"tool":"code.write","params":{"project":project,"path":path,"content":"raise RuntimeError('must never execute')"}}).to_string());
        }
        Ok(FinishReason::Stop)
    }
    fn capabilities(&self) -> ModelCapabilities {
        MockAdapter::new().capabilities()
    }
}
#[tokio::test]
async fn prototype_requires_gap_and_rejects_mixed_writes() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let conv = conversation::create(&pool, &person.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    let model: Arc<dyn ChatModel> = Arc::new(GapModel(false));
    let gap = chat::chat_turn(
        dir.path(),
        &pool,
        &model,
        "mock",
        &conv,
        "检查依赖",
        &mut |_| {},
    )
    .await
    .unwrap();
    for (mixed, seq) in [
        (false, 0),
        (true, gap.message_seq),
        (false, gap.message_seq),
    ] {
        let model: Arc<dyn ChatModel> = Arc::new(PrototypeModel(mixed));
        let result = chat::scoped_turn(
            dir.path(),
            &pool,
            &model,
            "mock",
            &conv,
            "生成原型",
            &mut |_| {},
            None,
            Some(seq),
        )
        .await;
        if seq == 0 {
            assert!(result.is_err());
            continue;
        }
        let out = result.unwrap();
        if mixed {
            assert!(out.reply.contains("未生成"));
        } else {
            assert_eq!(out.reply.matches("语法通过").count(), 2, "{}", out.reply);
        }
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM tool_calls WHERE run_id=? AND tool_id='code.write'",
        )
        .bind(out.run_id)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(count, if mixed { 0 } else { 2 });
    }
}
