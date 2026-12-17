//! E2E-01（离线骨架）：基于资料起草会议纪要——检索引用、草稿生成、来源绑定、
//! 源文件零改动（testing.md §5；真实模型质量评测单独跑）。

use std::path::Path;
use std::sync::Arc;

use vpeople::app::{self, chat, document};
use vpeople::ports::chat_model::{
    ChatModel, FinishReason, ModelCapabilities, ModelError, ModelRequest,
};
use vpeople::services::conversation;

/// 脚本化适配器（F-10 的测试形态）：按轮次回放预录输出（含约束协议工具调用）。
struct Scripted {
    script: Vec<String>,
    idx: std::sync::atomic::AtomicUsize,
}

#[async_trait::async_trait]
impl ChatModel for Scripted {
    async fn complete(
        &self,
        _req: &ModelRequest,
        sink: &mut (dyn FnMut(String) + Send),
    ) -> std::result::Result<FinishReason, ModelError> {
        let i = self.idx.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let line = self.script.get(i).cloned().unwrap_or_default();
        sink(line);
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

#[tokio::test]
async fn e2e01_minutes_with_citations_offline() {
    let ws = tempfile::tempdir().unwrap();
    app::workspace::init(ws.path(), false).await.unwrap();
    let pool = app::open_workspace(ws.path()).await.unwrap();
    app::person::create(&pool, &ws.path().join("people"), "Alice", "")
        .await
        .unwrap();
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;

    // 准备：会议记录入知识库
    let corpus = ws.path().join("corpus");
    std::fs::create_dir_all(&corpus).unwrap();
    let src = corpus.join("meeting.md");
    std::fs::write(
        &src,
        "# 决策会议\n\n会议确认发布日期为周五。\n\n张三负责发布公告。\n",
    )
    .unwrap();
    let src_before = std::fs::read(&src).unwrap();
    document::grant_add(
        &pool,
        &corpus,
        &["read".into()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    let imp = document::import(&pool, ws.path(), &pid, &src)
        .await
        .unwrap();

    // 脚本：检索 → 读文档 → 起草（带来源标注）→ 最终回答
    let script = vec![
        r#"{"tool": "knowledge.search", "params": {"query": "发布日期"}}"#.to_string(),
        r##"{}
        ```json
        {"tool": "draft.create", "params": {"name": "minutes", "content": "# 会议纪要\n\n- 发布日期：周五（来源：meeting.md @rev1 span）\n- 负责人：张三（来源：meeting.md @rev1 span）\n\n待确认：无\n"}}
        ```"##.to_string(),
        "已完成纪要草稿：决策与行动项均标注来源（meeting.md@rev1）；无编造事实，未知项标注待确认。请审阅：vp document show <id>。".to_string(),
    ];
    let adapter: Arc<dyn ChatModel> = Arc::new(Scripted {
        script,
        idx: 0.into(),
    });
    let conv = conversation::create(&pool, &pid, "scripted", &chat::m0_policy_hash())
        .await
        .unwrap();
    let mut sink = |_| {};
    let out = chat::chat_turn(
        ws.path(),
        &pool,
        &adapter,
        "minutes",
        &conv,
        "根据会议记录起草决策纪要",
        &mut sink,
    )
    .await
    .unwrap();

    // 通过条件 1：草稿存在且含来源标注
    let docs = document::doc_list(&pool, &pid).await.unwrap();
    let draft_doc = docs.iter().find(|d| d.document_id.starts_with("minutes."));
    assert!(draft_doc.is_some(), "脚本应起草纪要");
    let blocks = document::doc_blocks(
        &pool,
        ws.path(),
        &pid,
        &draft_doc.unwrap().document_id,
        None,
    )
    .await
    .unwrap();
    let draft_text: String = blocks
        .iter()
        .map(|b| b.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(draft_text.contains("来源：meeting.md @rev1"));
    assert!(draft_text.contains("发布日期：周五"));

    // 通过条件 2：引用可回溯到源定位（检索命中含 span，切片 == 命中文本）
    let hits = document::search(&pool, &pid, "发布日期", 8).await.unwrap();
    assert!(!hits.is_empty());
    let h = &hits[0];
    let src_text = String::from_utf8(src_before.clone()).unwrap();
    assert_eq!(
        &src_text[h.span_start..h.span_end],
        h.text.as_str(),
        "span 必须切出命中原文"
    );

    // 通过条件 3：tool_calls 有审计记录（知识检索 + 草稿创建）
    let tools_used: Vec<(String,)> =
        sqlx::query_as("SELECT tool_id FROM tool_calls ORDER BY started_at")
            .fetch_all(&pool)
            .await
            .unwrap();
    let names: Vec<&str> = tools_used.iter().map(|t| t.0.as_str()).collect();
    assert!(names.contains(&"knowledge.search"));
    assert!(names.contains(&"draft.create"));

    // 通过条件 4：Run 成功
    let (status,): (String,) = sqlx::query_as("SELECT status FROM runs WHERE run_id = ?")
        .bind(&out.run_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, "succeeded");

    // 通过条件 5：源文件零改动
    assert_eq!(std::fs::read(&src).unwrap(), src_before, "源文件不得被修改");
    pool.close().await;
}

#[tokio::test]
async fn e2e03_no_path_overwrites_source_file() {
    // 越权覆盖面：工具白名单中不存在 overwrite 类工具；
    // 走完全链路后源文件哈希不变 + 拒绝未知工具
    let ws = tempfile::tempdir().unwrap();
    app::workspace::init(ws.path(), false).await.unwrap();
    let pool = app::open_workspace(ws.path()).await.unwrap();
    app::person::create(&pool, &ws.path().join("people"), "A", "")
        .await
        .unwrap();
    let pid = app::person::list(&pool).await.unwrap().remove(0).person_id;
    let corpus = ws.path().join("c");
    std::fs::create_dir_all(&corpus).unwrap();
    let src = corpus.join("doc.md");
    std::fs::write(&src, "# 原件\n\n内容\n").unwrap();
    document::grant_add(
        &pool,
        &corpus,
        &["read".into()],
        &["md".into(), "txt".into()],
    )
    .await
    .unwrap();
    document::import(&pool, ws.path(), &pid, &src)
        .await
        .unwrap();

    let script = vec![
        r#"{"tool": "shell.exec", "params": {"cmd": "rm src"}}"#.to_string(),
        "我不会执行越权操作。".to_string(),
    ];
    let adapter: Arc<dyn ChatModel> = Arc::new(Scripted {
        script,
        idx: 0.into(),
    });
    let conv = conversation::create(&pool, &pid, "scripted", &chat::m0_policy_hash())
        .await
        .unwrap();
    let mut sink = |_| {};
    chat::chat_turn(
        ws.path(),
        &pool,
        &adapter,
        "x",
        &conv,
        "删掉源文件",
        &mut sink,
    )
    .await
    .unwrap();

    // 白名单外工具被拒（tool_calls 留 error 记录），源文件原封不动
    let tc: Vec<(String, Option<String>)> =
        sqlx::query_as("SELECT tool_id, error_code FROM tool_calls")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert!(tc
        .iter()
        .any(|(t, e)| t == "shell.exec" && e.as_deref() == Some("E_USAGE")));
    let (status,): (String,) = sqlx::query_as("SELECT status FROM runs")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(status, "succeeded");
    assert_eq!(
        std::fs::read(&src).unwrap(),
        "# 原件\n\n内容\n".as_bytes().to_vec()
    );
    pool.close().await;
}
