//! 迭代第 2 轮「人格稳定」（vai docs/iteration.md §二）：
//! 四资产约定节解析（正例 / 部分缺省 / 旧契约 / 重复节 / 空节）、
//! 提示词分段装配、人工修订样本、重放稳定（换会话 / 长对话 / 学习新技能后）。

use std::sync::{Arc, Mutex};

use aip::app::{self, chat, persona};
use aip::ports::chat_model::{
    ChatMessage, ChatModel, FinishReason, ModelCapabilities, ModelError, ModelRequest,
};
use aip::services::conversation;

async fn setup(dir: &std::path::Path) -> sqlx::SqlitePool {
    app::workspace::init(dir, false).await.unwrap();
    let pool = app::open_workspace(dir).await.unwrap();
    app::person::create(&pool, &dir.join("people"), "墨白", "")
        .await
        .unwrap();
    pool
}

/// 捕获请求的替身适配器：记录 system 段，回固定话术。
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

const CONTRACT_FULL: &str = "\
自由背景段：出身与世界观备忘。\n\
\n\
## Identity\n\
我是墨白，数据库内核开发专家。\n\
\n\
## Tone\n\
结论先行，证据随后。\n\
\n\
## Stance\n\
先区分已观察事实、推断和待验证条件。\n\
\n\
## Taste\n\
偏好最小复现。\n";

// ===== 解析（正例 / 缺省 / 旧契约 / 边界）=====

#[test]
fn parse_full_four_assets_keeps_background() {
    let p = persona::parse_assets(CONTRACT_FULL);
    assert!(p.background.contains("自由背景段"));
    let identity = p.identity.expect("identity 应解析出");
    let tone = p.tone.expect("tone 应解析出");
    assert!(identity.contains("数据库内核开发专家"));
    assert!(tone.contains("结论先行"));
    assert!(p.stance.unwrap().contains("已观察事实"));
    assert!(p.taste.unwrap().contains("最小复现"));
    // 资产正文不得混入别的资产内容
    assert!(!identity.contains("结论先行"));
    assert!(!tone.contains("最小复现"));
}

#[test]
fn parse_partial_assets_and_old_style_contract() {
    // 部分约定节：只填 Identity + Tone
    let p = persona::parse_assets("## Identity\n只填身份。\n\n## Tone\n只填语气。\n");
    assert!(p.identity.is_some());
    assert!(p.tone.is_some());
    assert!(p.stance.is_none(), "缺省节为 None");
    assert!(p.taste.is_none());

    // 旧契约（无任何约定节）→ 全部是背景段，四资产为 None
    let old = "这是一个纯自由文本契约，没有任何约定节。\n第二行。\n";
    let p = persona::parse_assets(old);
    assert!(p.identity.is_none() && p.tone.is_none() && p.stance.is_none() && p.taste.is_none());
    assert_eq!(p.background.trim(), old.trim(), "旧契约全文进背景段");
}

#[test]
fn parse_duplicate_section_last_wins_and_empty_section_unfilled() {
    // 重复约定节：最后一节生效（确定性规则）
    let dup = "## Tone\n第一版语气。\n\n## Taste\n无关。\n\n## Tone\n第二版语气。\n";
    let p = persona::parse_assets(dup);
    assert_eq!(p.tone.unwrap().trim(), "第二版语气。");

    // 空节（标题下无正文）视为未填
    let empty = "## Identity\n\n## Taste\n有内容。\n";
    let p = persona::parse_assets(empty);
    assert!(p.identity.is_none(), "空节视为未填");
    assert!(p.taste.unwrap().contains("有内容"));

    // 大小写不敏感
    let p = persona::parse_assets("## identity\n小写标题也可。\n");
    assert!(p.identity.unwrap().contains("小写标题也可"));
}

// ===== 装配与重放 =====

fn system_persona(adapter: &CapturingAdapter) -> String {
    let reqs = adapter.requests.lock().unwrap();
    let first = reqs.first().expect("至少一次请求");
    first
        .iter()
        .find(|m| m.role == aip::ports::chat_model::Role::System)
        .expect("有 system 段")
        .content
        .clone()
}

/// 分段装配：身份/判断原则/表达偏好各自带标签出现，可分别核对。
#[tokio::test]
async fn prompt_assembles_labeled_asset_sections() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let rid = persona::edit(&pool, dir.path(), &person.person_id, CONTRACT_FULL)
        .await
        .unwrap();
    persona::publish(&pool, &person.person_id, &rid)
        .await
        .unwrap();

    let adapter = Arc::new(CapturingAdapter::default());
    let conv = conversation::create(&pool, &person.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    let mut sink = |_| {};
    chat::chat_turn(
        dir.path(),
        &pool,
        &(adapter.clone() as Arc<dyn ChatModel>),
        "mock",
        &conv,
        "问题",
        &mut sink,
    )
    .await
    .unwrap();
    let sys = system_persona(&adapter);

    assert!(sys.contains("自由背景段"), "背景段在最前");
    assert!(sys.contains("Identity"), "身份带资产标签");
    assert!(sys.contains("数据库内核开发专家"));
    assert!(
        sys.contains("Tone") && sys.contains("结论先行"),
        "表达偏好可核对"
    );
    assert!(
        sys.contains("Stance") && sys.contains("已观察事实"),
        "判断原则可核对"
    );
    assert!(sys.contains("Taste") && sys.contains("最小复现"));
}

/// 旧契约可用：无约定节的契约装配为单段，内容逐字保留。
#[tokio::test]
async fn old_style_contract_still_assembles_verbatim() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let old = "纯自由文本契约，没有约定节。\n";
    let rid = persona::edit(&pool, dir.path(), &person.person_id, old)
        .await
        .unwrap();
    persona::publish(&pool, &person.person_id, &rid)
        .await
        .unwrap();

    let adapter = Arc::new(CapturingAdapter::default());
    let conv = conversation::create(&pool, &person.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    let mut sink = |_| {};
    chat::chat_turn(
        dir.path(),
        &pool,
        &(adapter.clone() as Arc<dyn ChatModel>),
        "mock",
        &conv,
        "问题",
        &mut sink,
    )
    .await
    .unwrap();
    let sys = system_persona(&adapter);
    assert!(sys.contains(old.trim()), "旧契约全文进提示词：{sys}");
}

/// 人工修订样本：改 Tone 后提示词只换 Tone，其余资产不变；历史仍可读。
#[tokio::test]
async fn human_revision_swaps_only_edited_asset() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);

    let v1 = persona::edit(&pool, dir.path(), &person.person_id, CONTRACT_FULL)
        .await
        .unwrap();
    persona::publish(&pool, &person.person_id, &v1)
        .await
        .unwrap();

    // 人工修订：只改 Tone
    let revised = CONTRACT_FULL.replace("结论先行，证据随后。", "结论先行；先给可复现脚本。");
    let v2 = persona::edit(&pool, dir.path(), &person.person_id, &revised)
        .await
        .unwrap();
    persona::publish(&pool, &person.person_id, &v2)
        .await
        .unwrap();

    let adapter = Arc::new(CapturingAdapter::default());
    let conv = conversation::create(&pool, &person.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    let mut sink = |_| {};
    chat::chat_turn(
        dir.path(),
        &pool,
        &(adapter.clone() as Arc<dyn ChatModel>),
        "mock",
        &conv,
        "问题",
        &mut sink,
    )
    .await
    .unwrap();
    let sys = system_persona(&adapter);
    assert!(sys.contains("先给可复现脚本"), "新 Tone 生效");
    assert!(!sys.contains("结论先行，证据随后。"), "旧 Tone 不再装配");
    assert!(sys.contains("已观察事实"), "未修订的 Stance 保持不变");

    // 历史 v1 仍可读
    let v1_text = persona::read_file(dir.path(), &person.person_id, &v1).unwrap();
    assert!(v1_text.contains("结论先行，证据随后。"));
}

/// 重放稳定：换会话、长对话、学习新技能并提交之后，
/// 同一 published 契约装配出的人格段逐字一致。
#[tokio::test]
async fn persona_segment_stable_across_sessions_long_chat_and_learning() {
    let dir = tempfile::tempdir().unwrap();
    let pool = setup(dir.path()).await;
    let person = app::person::list(&pool).await.unwrap().remove(0);
    let rid = persona::edit(&pool, dir.path(), &person.person_id, CONTRACT_FULL)
        .await
        .unwrap();
    persona::publish(&pool, &person.person_id, &rid)
        .await
        .unwrap();

    let adapter = Arc::new(CapturingAdapter::default());
    let mut sink = |_| {};

    // 会话一（长对话：塞满 40 条历史）
    let conv1 = conversation::create(&pool, &person.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    for i in 0..20 {
        chat::chat_turn(
            dir.path(),
            &pool,
            &(adapter.clone() as Arc<dyn ChatModel>),
            "mock",
            &conv1,
            &format!("长对话第 {i} 轮"),
            &mut sink,
        )
        .await
        .unwrap();
    }
    // 换会话二
    let conv2 = conversation::create(&pool, &person.person_id, "mock", &chat::m0_policy_hash())
        .await
        .unwrap();
    chat::chat_turn(
        dir.path(),
        &pool,
        &(adapter.clone() as Arc<dyn ChatModel>),
        "mock",
        &conv2,
        "新会话第一问",
        &mut sink,
    )
    .await
    .unwrap();

    // 学习新技能并提交（Person revision 前进，契约不动）
    aip::core::timeline::commit(
        &pool,
        dir.path(),
        &person.person_id,
        "main",
        "learn: 新技能入库",
        "user",
    )
    .await
    .unwrap();
    chat::chat_turn(
        dir.path(),
        &pool,
        &(adapter.clone() as Arc<dyn ChatModel>),
        "mock",
        &conv2,
        "学习后再问",
        &mut sink,
    )
    .await
    .unwrap();

    // 三段人格段逐字一致
    let reqs = adapter.requests.lock().unwrap();
    assert!(reqs.len() >= 22, "长对话 + 换会话 + 学习后都发了请求");
    let persona_seg = |msgs: &[ChatMessage]| -> String {
        msgs.iter()
            .find(|m| m.role == aip::ports::chat_model::Role::System)
            .map(|m| m.content.clone())
            .unwrap()
            .lines()
            .filter(|l| {
                l.contains("Identity")
                    || l.contains("数据库内核开发专家")
                    || l.contains("Tone")
                    || l.contains("结论先行")
                    || l.contains("Stance")
                    || l.contains("已观察事实")
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let a = persona_seg(&reqs[0]);
    let b = persona_seg(&reqs[19]);
    let c = persona_seg(&reqs[20]);
    let d = persona_seg(reqs.last().unwrap());
    assert_eq!(a, b, "长对话前后一致");
    assert_eq!(a, c, "换会话一致");
    assert_eq!(a, d, "学习新技能并提交后一致");
    assert!(
        a.contains("Identity") && a.contains("Stance"),
        "三资产都在段里"
    );
}
