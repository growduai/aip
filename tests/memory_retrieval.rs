//! 迭代第 3 轮「记忆检索」（vai docs/iteration.md §二）：
//! 先过滤（Person / 审核状态 / 有效期 / 适用范围）再按相关性选择；
//! 冲突规则说明适用范围；同级冲突未解决时请求确认。

use std::sync::{Arc, Mutex};

use aip::app::{self, chat, persona};
use aip::ports::chat_model::{
    ChatMessage, ChatModel, FinishReason, ModelCapabilities, ModelError, ModelRequest,
};
use aip::services::{conversation, memory};

async fn setup(dir: &std::path::Path) -> sqlx::SqlitePool {
    app::workspace::init(dir, false).await.unwrap();
    let pool = app::open_workspace(dir).await.unwrap();
    app::person::create(&pool, &dir.join("people"), "大猫", "")
        .await
        .unwrap();
    pool
}

async fn add_active(pool: &sqlx::SqlitePool, pid: &str, content: &str, category: &str) -> String {
    let c = memory::propose(
        pool,
        pid,
        content,
        category,
        serde_json::json!([{"kind": "user_feedback"}]),
    )
    .await
    .unwrap();
    memory::accept(pool, pid, &c.candidate_id, None)
        .await
        .unwrap()
}

#[derive(Default)]
struct CapturingAdapter {
    requests: Mutex<Vec<Vec<ChatMessage>>>,
}

#[async_trait::async_trait]
impl ChatModel for CapturingAdapter {
    async fn complete(
        &self,
        req: &ModelRequest,
        _sink: &mut (dyn FnMut(String) + Send),
    ) -> Result<FinishReason, ModelError> {
        self.requests.lock().unwrap().push(req.messages.clone());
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

/// 挤出召回：超过检索上限的近期无关记忆存在时，
/// 与当前消息匹配的早期关键事实仍被选中。
#[tokio::test]
async fn r3_key_fact_survives_crowding_by_recent_irrelevant() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 早期关键事实：先写入
    let key = add_active(
        &pool,
        &pid,
        "密信的交接地点是渡口邮局，不是老邮局。",
        "fact",
    )
    .await;
    // 15 条近期无关 rule（rule 类排序在 fact 之前，旧朴素截取会把它挤出上限 10；
    // 内容与「密信/交接/地点」无共享词汇，是真无关）
    for i in 0..15 {
        add_active(
            &pool,
            &pid,
            &format!("行文偏好第{i}条：段落不超过五行，先给结论。"),
            "rule",
        )
        .await;
    }

    let picked = memory::select_for_context(&pool, &pid, None, "密信交接地点", 10)
        .await
        .unwrap();
    assert!(
        picked.iter().any(|m| m.memory.memory_id == key),
        "关键事实必须被召回（不被无关记忆挤出）：{:?}",
        picked.iter().map(|m| &m.memory.content).collect::<Vec<_>>()
    );
    assert_eq!(picked.len(), 10, "仍受上限约束");

    // 不带 query 相关性时（query 为空），按既有序截取——机制不回归
    let plain = memory::select_for_context(&pool, &pid, None, "", 10)
        .await
        .unwrap();
    assert_eq!(plain.len(), 10);
}

/// 适用范围过滤与标注：指定项目只召回全局记忆与该项目记忆。
#[tokio::test]
async fn r3_scope_filters_and_reports_project() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    let g = add_active(&pool, &pid, "全局偏好：结论先行。", "preference").await;
    let a = add_active(&pool, &pid, "邮局怪谈设定：密信在第三章交接。", "fact").await;
    let b = add_active(
        &pool,
        &pid,
        "另一部作品设定：主角在第五章得知密信。",
        "fact",
    )
    .await;
    memory::set_scope(&pool, &pid, &a, serde_json::json!({"project": "老邮局"}))
        .await
        .unwrap();
    memory::set_scope(
        &pool,
        &pid,
        &b,
        serde_json::json!({"project": "另一个作品"}),
    )
    .await
    .unwrap();

    // 项目视图：全局 + 该项目
    let picked = memory::select_for_context(&pool, &pid, Some("老邮局"), "", 10)
        .await
        .unwrap();
    let ids: Vec<&str> = picked.iter().map(|m| m.memory.memory_id.as_str()).collect();
    assert!(
        ids.contains(&g.as_str()) && ids.contains(&a.as_str()),
        "全局 + 项目记忆"
    );
    assert!(!ids.contains(&b.as_str()), "另一项目的记忆不得混入");

    // 全局视图（对话无项目绑定）：全部可见，靠标注说明适用范围
    let all = memory::select_for_context(&pool, &pid, None, "", 10)
        .await
        .unwrap();
    let a_row = all.iter().find(|m| m.memory.memory_id == a).unwrap();
    assert_eq!(
        a_row.memory.scope.get("project").and_then(|v| v.as_str()),
        Some("老邮局"),
        "scope 随行返回供标注"
    );

    // 越权防护：他人 Person 的记忆不可见
    let other = app::person::create(&pool, &dir.path().join("people"), "别人", "")
        .await
        .unwrap();
    let picked2 = memory::select_for_context(&pool, &other.person_id, None, "密信", 10)
        .await
        .unwrap();
    assert!(picked2.is_empty(), "Person 隔离");
}

/// 冲突标识：同范围同条件不同行为 → 未解决冲突标记；
/// 另一范围的同形规则不误判；旧记忆 superseded 后标记消失。
#[tokio::test]
async fn r3_conflicting_rules_flagged_with_scope_and_confirmation() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 同项目、同条件、不同行为 → 冲突
    let m1 = add_active(&pool, &pid, "写密信交接时，地点用渡口邮局。", "rule").await;
    let m2 = add_active(&pool, &pid, "写密信交接时，地点用老邮局。", "rule").await;
    memory::set_scope(&pool, &pid, &m1, serde_json::json!({"project": "老邮局"}))
        .await
        .unwrap();
    memory::set_scope(&pool, &pid, &m2, serde_json::json!({"project": "老邮局"}))
        .await
        .unwrap();

    let picked = memory::select_for_context(&pool, &pid, Some("老邮局"), "", 10)
        .await
        .unwrap();
    let flagged: Vec<&str> = picked
        .iter()
        .filter_map(|m| m.conflict_with.as_deref())
        .collect();
    assert_eq!(flagged.len(), 2, "冲突对两条都带标记：{flagged:?}");
    assert!(
        picked
            .iter()
            .all(|m| m.conflict_with.is_none() || m.memory.status == "active"),
        "只有 active 参与冲突"
    );

    // 另一范围的同形规则不误判
    let m3 = add_active(&pool, &pid, "写密信交接时，地点用渡口邮局。", "rule").await;
    memory::set_scope(
        &pool,
        &pid,
        &m3,
        serde_json::json!({"project": "另一个作品"}),
    )
    .await
    .unwrap();
    let picked_b = memory::select_for_context(&pool, &pid, Some("另一个作品"), "", 10)
        .await
        .unwrap();
    assert!(
        picked_b.iter().all(|m| m.conflict_with.is_none()),
        "不同范围不构成同级冲突"
    );

    // 裁决后（旧记忆 superseded）标记消失
    sqlx::query("UPDATE memories SET status='superseded' WHERE person_id=? AND memory_id=?")
        .bind(&pid)
        .bind(&m1)
        .execute(&pool)
        .await
        .unwrap();
    let picked2 = memory::select_for_context(&pool, &pid, Some("老邮局"), "", 10)
        .await
        .unwrap();
    assert!(
        picked2.iter().all(|m| m.conflict_with.is_none()),
        "冲突解决后无标记"
    );
}

/// 过期不召回；未审核候选不召回（INV-04）。
#[tokio::test]
async fn r3_expired_and_pending_not_recalled() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    add_active(&pool, &pid, "过期事实：旧版交接地点。", "fact").await;
    sqlx::query("UPDATE memories SET effective_until='2020-01-01T00:00:00Z' WHERE person_id=?")
        .bind(&pid)
        .execute(&pool)
        .await
        .unwrap();
    memory::propose(
        &pool,
        &pid,
        "未审核候选：不该出现的设定。",
        "fact",
        serde_json::json!([{"kind": "user_feedback"}]),
    )
    .await
    .unwrap();

    let picked = memory::select_for_context(&pool, &pid, None, "交接地点", 10)
        .await
        .unwrap();
    assert!(picked.is_empty(), "过期与未审核均不召回：{picked:?}");
}

/// 对话集成：上下文标注适用范围，冲突时写入「请确认」。
#[tokio::test]
async fn r3_chat_context_labels_scope_and_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let pid = &person.person_id;

    let a = add_active(&pool, pid, "邮局怪谈设定：密信在第三章交接。", "fact").await;
    memory::set_scope(&pool, pid, &a, serde_json::json!({"project": "老邮局"}))
        .await
        .unwrap();
    add_active(&pool, pid, "写密信交接时，地点用渡口邮局。", "rule").await;
    add_active(&pool, pid, "写密信交接时，地点用老邮局。", "rule").await;
    let rid = persona::edit(&pool, dir.path(), pid, "纯文本契约")
        .await
        .unwrap();
    persona::publish(&pool, pid, &rid).await.unwrap();

    let adapter = Arc::new(CapturingAdapter::default());
    let conv = conversation::create(&pool, pid, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    let mut sink = |_| {};
    chat::chat_turn(
        dir.path(),
        &pool,
        &(adapter.clone() as Arc<dyn ChatModel>),
        "mock",
        &conv,
        "继续写密信交接",
        &mut sink,
    )
    .await
    .unwrap();

    let reqs = adapter.requests.lock().unwrap();
    // 记忆段是独立的第二条 system 消息——收集全部 system 段再找
    let sys_all = reqs
        .first()
        .unwrap()
        .iter()
        .filter(|m| m.role == aip::ports::chat_model::Role::System)
        .map(|m| m.content.clone())
        .collect::<Vec<_>>()
        .join("\n---\n");
    let mem_seg = sys_all
        .split("(该 Person 的已审核记忆)")
        .nth(1)
        .expect("有记忆段");
    assert!(
        mem_seg.contains("适用项目：老邮局"),
        "记忆段标注适用范围：{mem_seg}"
    );
    assert!(
        mem_seg.contains("未解决的同级冲突") && mem_seg.contains("请向用户确认"),
        "冲突未解决时请求确认：{mem_seg}"
    );
}

#[tokio::test]
async fn conversation_memory_survives_revert_and_only_reaches_original_chat() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let pid = &person.person_id;
    let rid = persona::edit(&pool, dir.path(), pid, "纯文本契约")
        .await
        .unwrap();
    persona::publish(&pool, pid, &rid).await.unwrap();
    let first = conversation::create(&pool, pid, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    let other = conversation::create(&pool, pid, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    let base = aip::core::timeline::commit(&pool, dir.path(), pid, "main", "base", "user")
        .await
        .unwrap();
    let note = "密信交接只用紫色信封";
    let id = add_active(&pool, pid, note, "preference").await;
    memory::set_scope(
        &pool,
        pid,
        &id,
        serde_json::json!({"conversation":first.conversation_id}),
    )
    .await
    .unwrap();
    app::timeline_ops::revert(&pool, dir.path(), pid, "main", &base)
        .await
        .unwrap();
    for (conv, expected) in [(&first, true), (&other, false)] {
        let adapter = Arc::new(CapturingAdapter::default());
        chat::chat_turn(
            dir.path(),
            &pool,
            &(adapter.clone() as Arc<dyn ChatModel>),
            "mock",
            conv,
            "继续写密信交接",
            &mut |_| {},
        )
        .await
        .unwrap();
        let requests = adapter.requests.lock().unwrap();
        assert_eq!(
            requests[0].iter().any(|m| m.content.contains(note)),
            expected
        );
    }
}

#[cfg(unix)]
#[tokio::test]
async fn first_request_only_advertises_person_authorized_operations() {
    use aip::app::capability;
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let plugin = tempfile::tempdir().unwrap();
    let entry = plugin.path().join("entry");
    std::fs::write(&entry, "#!/bin/sh\nexit 1").unwrap();
    std::fs::set_permissions(entry, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::write(
        plugin.path().join("capability.toml"),
        r#"id="sample"
version="1.0.0"
protocol=1
entry="entry"
permissions=[]
operations=["text.transform"]
[chat_operations]
"text.transform"="unique_transform_description"
"#,
    )
    .unwrap();
    let cap = capability::load(plugin.path()).unwrap();
    capability::install(&pool, &cap).await.unwrap();
    capability::set_enabled(&pool, "sample", true)
        .await
        .unwrap();
    for enabled in [false, true, false] {
        capability::set_person(&pool, &pid, "sample", enabled)
            .await
            .unwrap();
        let conv = conversation::create(&pool, &pid, "mock", &chat::m0_policy_hash())
            .await
            .unwrap();
        let adapter = Arc::new(CapturingAdapter::default());
        chat::chat_turn(
            dir.path(),
            &pool,
            &(adapter.clone() as Arc<dyn ChatModel>),
            "mock",
            &conv,
            "整理文本",
            &mut |_| {},
        )
        .await
        .unwrap();
        let reqs = adapter.requests.lock().unwrap();
        assert_eq!(
            reqs[0]
                .iter()
                .any(|m| m.content.contains("unique_transform_description")),
            enabled
        );
        assert_eq!(reqs[0].last().unwrap().content, "整理文本");
    }
}
