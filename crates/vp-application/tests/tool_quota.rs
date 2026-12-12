//! 工具配额的测试。
//!
//! 依据 `docs/kernel.md` §2.9.1：配额是执行器上的第五道闸——
//! **闸的意义在于「不过就拦住」**，所以每一条都用真的调用去验，
//! 确认它真的会拦，而不是一路放行。
//!
//! **计数来源是审计表**：真的插审计行再数，不是界面上记的数。

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use vp_agent_runtime::{Tool, ToolContext};
use vp_application::services::executor::执行器工具;
use vp_application::services::tool::ToolService;
use vp_domain::governance::{AuditEvent, 通道调用动作};
use vp_domain::ports::{AuditRepository, ToolRepository};
use vp_domain::skill::tool::Tool as 工具模型;
use vp_executor_runtime::{执行通道, 通道错误};
use vp_storage::repository::{OwnedAuditRepository, OwnedToolRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 一个假通道：只管数自己被调了几次。
///
/// **计数用 `Arc<AtomicUsize>` 共享**：通道要过五道闸（并行分支起）
/// 得能搬进线程——`Rc` 过不了 `Send` 这一关，原子量才搬得动。
struct 假通道 {
    名称: String,
    权限: Vec<&'static str>,
    调用次数: Arc<AtomicUsize>,
}

impl 假通道 {
    fn 新(名称: &str) -> Self {
        Self {
            名称: 名称.to_string(),
            权限: vec!["execute"],
            调用次数: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// 计数器：搬走通道之后还能看它跑了几次。
    fn 计数器(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.调用次数)
    }
}

impl 执行通道 for 假通道 {
    fn 名称(&self) -> &str {
        &self.名称
    }

    fn 权限(&self) -> &[&'static str] {
        &self.权限
    }

    fn 需人工确认(&self) -> bool {
        false
    }

    fn 时限(&self) -> Duration {
        Duration::from_secs(5)
    }

    fn 执行(&self, _: &str) -> Result<String, 通道错误> {
        self.调用次数.fetch_add(1, Ordering::SeqCst);
        Ok("抓到了正文".to_string())
    }
}

/// 建一个带迁移的库。
fn 库() -> (tempfile::TempDir, std::path::PathBuf) {
    let 目录 = tempfile::tempdir().expect("创建临时目录");
    let 路径 = 目录.path().join("vpeople.sqlite");
    let 连接 = open_database(&路径).expect("打开数据库");
    apply_migrations(&连接).expect("执行迁移");
    (目录, 路径)
}

/// 建一条工具，配上配额。
fn 登记工具(仓储: &OwnedToolRepository, 工具标识: &str, 限额: Option<i64>, 窗口秒: Option<i64>) {
    let mut 工具 = 工具模型::new(工具标识, "显示名", "说明", r#"["execute"]"#).expect("工具参数合法");
    工具.设配额(限额, 窗口秒).expect("设配额");
    仓储.save_tool(&工具).expect("写工具");
}

/// 插一条「调过这个通道」的审计事件。
fn 记一次调用(仓储: &OwnedAuditRepository, 数字人: &str, 通道: &str, 什么时候: chrono::DateTime<chrono::Utc>) {
    let mut 事件 = AuditEvent::new(
        format!("a-{}", uuid::Uuid::new_v4()),
        通道调用动作,
    )
    .expect("审计事件合法");
    事件.person_id = Some(数字人.to_string());
    事件.target = Some(通道.to_string());
    事件.occurred_at = 什么时候;
    仓储.append_event(&事件).expect("写审计");
}

/// 一个空的执行上下文。
fn 上下文() -> &'static ToolContext<'static> {
    let 请求: &'static vp_agent_runtime::ExecutionRequest =
        Box::leak(Box::new(vp_agent_runtime::ExecutionRequest {
            person_id: "v-people-growdu".to_string(),
            task_id: "t-1".to_string(),
            task_type: "web".to_string(),
            user_request: "看看这个网页".to_string(),
            persona_release_id: None,
            knowledge_snapshot_id: "ks-1".to_string(),
            prompt_template_version: "pt-1".to_string(),
            provider_id: "mock".to_string(),
            model_id: "mock-text".to_string(),
            model_version: None,
            parameters: Default::default(),
            memory_selection: Vec::new(),
            knowledge_scope: Vec::new(),
            memory_context: Vec::new(),
            skill_versions: Vec::new(),
            tool_versions: Vec::new(),
            privacy_policy_version: "pp-1".to_string(),
            content_ir_id: None,
            plan_override: None,
        }));
    let 人格: &'static vp_persona_runtime::context::PersonaRuntimeContext =
        Box::leak(Box::new(vp_persona_runtime::context::PersonaRuntimeContext {
            persona_id: "v-people-growdu".to_string(),
            persona_release_id: "rel-1".to_string(),
            contract: vp_domain::persona::PersonaContract {
                schema_version: "1.0".into(),
                person_id: "v-people-growdu".into(),
                ..Default::default()
            },
            loaded_fields: Vec::new(),
            redlines: Vec::new(),
        }));
    Box::leak(Box::new(ToolContext {
        request: 请求,
        persona: 人格,
        history: &[],
        claim_refs: &[],
        system_prompt: "",
    }))
}

#[test]
fn 窗口内调超限额就拦住() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", Some(2), Some(3600));

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    // 头两次在额度内。
    工具.invoke("https://example.com", 上下文()).expect("第一次该放行");
    工具.invoke("https://example.com", 上下文()).expect("第二次该放行");

    // 第三次超了——**通道不许再跑**。
    let 错误 = 工具
        .invoke("https://example.com", 上下文())
        .expect_err("超配额就该拦住");
    assert!(错误.to_string().contains("超配额"), "{错误}");
}

#[test]
fn 超配额时通道一次都没跑() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", Some(1), Some(3600));

    let 通道 = 假通道::新("web.fetch");
    let 计数 = 通道.计数器();
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    工具.invoke("https://example.com", 上下文()).expect("第一次该放行");
    let _ = 工具.invoke("https://example.com", 上下文());

    // **拦住不只是报错**：通道真的一次都不许多跑。
    assert_eq!(计数.load(Ordering::SeqCst), 1, "超配额时通道不该再跑");
}

#[test]
fn 限额空就不拦() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", None, None);

    let 通道 = 假通道::新("web.fetch");
    let 计数 = 通道.计数器();
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    for _ in 0..5 {
        工具.invoke("https://example.com", 上下文()).expect("不限就该一直放行");
    }
    assert_eq!(计数.load(Ordering::SeqCst), 5);
}

#[test]
fn 次数是从审计表数出来的() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", Some(3), Some(3600));

    // **真的插两条审计行**：配额不是界面上记的数。
    记一次调用(&审计仓储, "v-people-growdu", "web.fetch", chrono::Utc::now());
    记一次调用(&审计仓储, "v-people-growdu", "web.fetch", chrono::Utc::now());

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    // 额度 3，已经用掉 2——还剩一次。
    工具.invoke("https://example.com", 上下文()).expect("还剩一次就该放行");
    let 错误 = 工具
        .invoke("https://example.com", 上下文())
        .expect_err("用完了就该拦住");
    assert!(错误.to_string().contains("超配额"), "{错误}");
}

#[test]
fn 窗口外的不算() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", Some(1), Some(60));

    // 窗口外的那次不算数。
    记一次调用(
        &审计仓储,
        "v-people-growdu",
        "web.fetch",
        chrono::Utc::now() - Duration::from_secs(600),
    );

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    工具.invoke("https://example.com", 上下文()).expect("窗口外的不算");
}

#[test]
fn 别人的调用不算() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", Some(1), Some(3600));

    // 别的数字人调的不算这一个数字人的额度。
    记一次调用(&审计仓储, "v-people-别人", "web.fetch", chrono::Utc::now());

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    工具.invoke("https://example.com", 上下文()).expect("别人的不算");
}

#[test]
fn 配额数不出来就不放行() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    登记工具(&工具仓储, "web.fetch", Some(2), Some(3600));

    // **没有审计仓储就数不出用了多少**：那等于没有配额，
    // 不能因为数不出来就照跑。
    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道)).with_registry(&工具仓储);

    let 错误 = 工具
        .invoke("https://example.com", 上下文())
        .expect_err("数不出配额就不该放行");
    assert!(错误.to_string().contains("配额"), "{错误}");
}

#[test]
fn 配额没配全就不放行() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");

    // 限额填了、窗口没填——说不清的配额。
    let mut 工具 = 工具模型::new("web.fetch", "显示名", "说明", r#"["execute"]"#).expect("工具参数合法");
    工具.quota_limit = Some(2);
    工具仓储.save_tool(&工具).expect("写工具");

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    let 错误 = 工具
        .invoke("https://example.com", 上下文())
        .expect_err("配额没配全就不该放行");
    assert!(错误.to_string().contains("配额"), "{错误}");
}

#[test]
fn 配额只填一半存不进去() {
    let mut 工具 = 工具模型::new("web.fetch", "显示名", "说明", r#"["execute"]"#).expect("工具参数合法");

    let 错 = 工具.设配额(Some(5), None).expect_err("只填限额该被拦");
    assert!(错.to_string().contains("窗口"), "{错}");

    let 错 = 工具.设配额(None, Some(3600)).expect_err("只填窗口该被拦");
    assert!(错.to_string().contains("限额"), "{错}");
}

#[test]
fn 配额的值不合法存不进去() {
    let mut 工具 = 工具模型::new("web.fetch", "显示名", "说明", r#"["execute"]"#).expect("工具参数合法");

    assert!(工具.设配额(Some(0), Some(3600)).is_err(), "限额要是正数");
    assert!(工具.设配额(Some(-1), Some(3600)).is_err(), "限额要是正数");
    assert!(工具.设配额(Some(5), Some(0)).is_err(), "窗口要是正数");
}

#[test]
fn 余量是从审计表数出来的() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", Some(5), Some(3600));

    记一次调用(&审计仓储, "v-people-growdu", "web.fetch", chrono::Utc::now());
    记一次调用(&审计仓储, "v-people-growdu", "web.fetch", chrono::Utc::now());
    记一次调用(&审计仓储, "v-people-growdu", "web.fetch", chrono::Utc::now());

    let 服务 = ToolService::new(&工具仓储).with_audit(&审计仓储);
    let 余量 = 服务.配额余量("web.fetch", "v-people-growdu").expect("查余量");

    assert_eq!(余量.quota_limit, Some(5));
    assert_eq!(余量.quota_window_seconds, Some(3600));
    assert_eq!(余量.used, 3, "已用要从审计表数出来");
    assert_eq!(余量.remaining, Some(2), "还剩 = 限额 - 已用");
}

#[test]
fn 不限时余量是空() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", None, None);

    let 服务 = ToolService::new(&工具仓储).with_audit(&审计仓储);
    let 余量 = 服务.配额余量("web.fetch", "v-people-growdu").expect("查余量");

    assert_eq!(余量.quota_limit, None);
    assert_eq!(余量.remaining, None, "不限就是没有「还剩几次」");
}

#[test]
fn 设配额之后注册表里就是新的() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    登记工具(&工具仓储, "web.fetch", None, None);

    let 服务 = ToolService::new(&工具仓储);
    let 工具 = 服务.设配额("web.fetch", Some(3), Some(60)).expect("设配额");

    assert_eq!(工具.quota_limit, Some(3));
    assert_eq!(工具.quota_window_seconds, Some(60));

    // 存进去的也要是新的——**界面上说的要算数**。
    let 读到 = 工具仓储.load_tool("web.fetch").expect("读工具").expect("工具在");
    assert_eq!(读到.配额(), Some((3, 60)));
}
