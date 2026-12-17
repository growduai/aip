//! E2E-02（离线骨架）：用户修订后学习个人规则——候选未审核时上下文与输出
//! 逐字节一致（INV-04）、frozen 评测基线不过 → 回归门接受 → 新样例增益可测
//! （G4：同一 frozen suite 前后对照）、Person 隔离（INV-02）
//! （testing.md §5；detailed-design §17.3：frozen 样例未见过，候选未审核时
//! run 输出逐字节一致）。

use std::path::Path;
use std::sync::{Arc, Mutex};

use vpeople::app::{self, chat, document, learning};
use vpeople::ports::chat_model::{
    ChatModel, FinishReason, ModelCapabilities, ModelError, ModelRequest,
};
use vpeople::services::{conversation, memory};

/// 规则文本（用户修订意见整理出的候选形态）。
const RULE: &str = "纪要必须分节：决策/行动项/待确认；每条事实标注来源";

/// 无规则时的基线输出：平铺、无章节、无来源（未达 frozen 期望形态）。
const FLAT: &str = "# 会议纪要\n\n周五发布，张三负责发布公告。\n";

/// 规则生效后的输出：分节 + 来源标注 + 待确认（frozen 期望形态）。
const RULED: &str = "# 会议纪要\n\n## 决策\n\n- 发布日期定为周五（来源：meeting.md@rev1）\n\n## 行动项\n\n- 张三负责发布公告\n\n## 待确认\n\n- 无\n";

/// 记录型脚本适配器（F-10 测试形态）：把每次收到的上下文逐字节记档；
/// 上下文含已审核规则 → 按规则输出，否则基线输出。规则影响只经由
/// 真实机制（上下文注入）生效，不靠测试侧硬编码分支。
struct Learner {
    rule: String,
    requests: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl ChatModel for Learner {
    async fn complete(
        &self,
        req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> std::result::Result<FinishReason, ModelError> {
        let ctx = req
            .messages
            .iter()
            .map(|m| format!("{}:{}", m.role.as_str(), m.content))
            .collect::<Vec<_>>()
            .join("\n");
        self.requests.lock().unwrap().push(ctx);
        let ruled = req.messages.iter().any(|m| m.content.contains(&self.rule));
        let reply = if ruled { RULED } else { FLAT };
        sink(reply.to_string());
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
    app::person::create(&pool, &ws.join("people"), "Bob", "")
        .await
        .unwrap();
    pool
}

async fn turn(
    ws: &Path,
    pool: &sqlx::SqlitePool,
    adapter: &Arc<dyn ChatModel>,
    person_id: &str,
    input: &str,
) -> chat::TurnOutput {
    let conv = conversation::create(pool, person_id, "scripted", &chat::m0_policy_hash())
        .await
        .unwrap();
    let mut sink = |_| {};
    chat::chat_turn(ws, pool, adapter, "scripted", &conv, input, &mut sink)
        .await
        .unwrap()
}

#[tokio::test]
async fn e2e02_unreviewed_candidate_byte_invisible_then_measurable_gain() {
    let ws = tempfile::tempdir().unwrap();
    let pool = setup(ws.path()).await;
    let people = app::person::list(&pool).await.unwrap();
    let pid_a = people
        .iter()
        .find(|p| p.display_name == "Alice")
        .unwrap()
        .person_id
        .clone();
    let pid_b = people
        .iter()
        .find(|p| p.display_name == "Bob")
        .unwrap()
        .person_id
        .clone();

    // 冻结评测集：固定期望形态（frozen 样例是期望，不是模型见过的输入）
    let suite_dir = ws
        .path()
        .join("people")
        .join(&pid_a)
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

    let learner = Arc::new(Learner {
        rule: RULE.to_string(),
        requests: Mutex::new(Vec::new()),
    });
    let adapter: Arc<dyn ChatModel> = learner.clone();

    // 步骤 1（基线）：frozen 样例 1 上执行任务——基线输出
    let sample1 = "根据产品评审会记录起草纪要";
    let r1 = turn(ws.path(), &pool, &adapter, &pid_a, sample1).await;
    assert_eq!(r1.reply, FLAT, "基线：无规则时平铺输出");
    assert_eq!((r1.finish).as_str(), "stop");
    let (run_status,): (String,) = sqlx::query_as("SELECT status FROM runs WHERE run_id=?")
        .bind(&r1.run_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(run_status, "succeeded");

    // 步骤 2：用户重排文档并说明原因 → 候选规则（来源引用必备，§3.8）
    let c = memory::propose(
        &pool, &pid_a, RULE, "rule",
        serde_json::json!([{"kind": "user_feedback"}, {"kind": "reject_reason", "run_id": r1.run_id}]),
    )
    .await
    .unwrap();
    assert_eq!(c.status, "pending");
    assert!(
        memory::active_for_context(&pool, &pid_a, 10)
            .await
            .unwrap()
            .is_empty(),
        "未审核候选不进入上下文（INV-04）"
    );

    // 步骤 3（关键断言）：候选未审核时重跑同任务——上下文与输出逐字节一致
    let r2 = turn(ws.path(), &pool, &adapter, &pid_a, sample1).await;
    {
        let reqs = learner.requests.lock().unwrap();
        assert_eq!(reqs.len(), 2);
        assert_eq!(
            reqs[0], reqs[1],
            "候选未审核时模型收到的上下文逐字节一致（§17.3/INV-04）"
        );
        assert!(!reqs[1].contains(RULE));
    }
    assert_eq!(
        r2.reply, r1.reply,
        "候选未审核时 run 输出逐字节一致（§17.3）"
    );

    // 基线评测：同一 frozen suite 下基线不过（增益对照的前半）
    let d_base = document::draft_create(&pool, ws.path(), &pid_a, "_baseline", FLAT)
        .await
        .unwrap();
    let rep_base = learning::run_suite(
        &pool,
        ws.path(),
        &pid_a,
        "suite-minutes",
        &d_base.document_id,
        "scripted",
    )
    .await
    .unwrap();
    assert_eq!(
        rep_base.verdict, "failed",
        "基线输出不满足 frozen 期望（分节+来源）"
    );

    // 步骤 4：用户接受候选（回归门：示范产物过 frozen suite 才激活）
    let d_demo = document::draft_create(&pool, ws.path(), &pid_a, "_demo", RULED)
        .await
        .unwrap();
    let (mid, rep) = learning::accept_rule_candidate(
        &pool,
        ws.path(),
        &pid_a,
        &c.candidate_id,
        None,
        Some("suite-minutes"),
        Some(&d_demo.document_id),
        "scripted",
    )
    .await
    .unwrap();
    assert!(mid.is_some(), "回归通过 → 激活");
    assert_eq!(rep.as_ref().unwrap().verdict, "pass");
    assert_eq!(
        rep.as_ref().unwrap().suite_hash,
        rep_base.suite_hash,
        "同一 frozen suite 才构成增益对照"
    );
    assert_eq!(memory::pending_count(&pool, &pid_a).await.unwrap(), 0);
    assert!(
        memory::active_for_context(&pool, &pid_a, 10)
            .await
            .unwrap()
            .iter()
            .any(|m| m.content.contains(RULE)),
        "审核后规则进入上下文装配"
    );

    // 步骤 5（增益）：未见过的新会议记录上重做任务——输出更符合规则且可测
    let sample2 = "根据 12 月迭代站会记录起草纪要";
    let r3 = turn(ws.path(), &pool, &adapter, &pid_a, sample2).await;
    {
        let reqs = learner.requests.lock().unwrap();
        assert!(reqs[2].contains(RULE), "学习后上下文含规则");
        assert!(reqs[2].contains(sample2), "新样例输入在场");
    }
    assert_eq!(r3.reply, RULED, "新样例输出符合规则（分节+来源+待确认）");
    let d_after = document::draft_create(&pool, ws.path(), &pid_a, "_after", RULED)
        .await
        .unwrap();
    let rep_after = learning::run_suite(
        &pool,
        ws.path(),
        &pid_a,
        "suite-minutes",
        &d_after.document_id,
        "scripted",
    )
    .await
    .unwrap();
    assert_eq!(
        rep_after.verdict, "pass",
        "学习后同一 frozen suite 通过（增益 > 0，G4）"
    );
    assert!(rep_after.failed == 0 && rep_base.failed > 0);

    // 评测记录可追溯：三次评测（基线/回归门/学习后）绑定 suite_hash
    let (n_evals,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM evaluation_runs WHERE person_id=?")
            .bind(&pid_a)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(n_evals, 3, "基线、回归门、学习后评测全部落库");

    // 步骤 6（隔离）：Person B 不继承 A 的规则（INV-02）
    let rb = turn(ws.path(), &pool, &adapter, &pid_b, sample2).await;
    {
        let reqs = learner.requests.lock().unwrap();
        assert!(!reqs[3].contains(RULE), "B 的上下文不含 A 的规则");
    }
    assert_eq!(rb.reply, FLAT, "B 的行为不变");
    assert!(memory::active_for_context(&pool, &pid_b, 10)
        .await
        .unwrap()
        .is_empty());
    let (n_b,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM evaluation_runs WHERE person_id=?")
        .bind(&pid_b)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n_b, 0, "B 无 A 的评测记录");
    pool.close().await;
}
