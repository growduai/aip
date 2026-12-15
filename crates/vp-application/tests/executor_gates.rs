//! 执行器闸的测试。
//!
//! 依据 `docs/kernel.md` §2.9.1：权限、人工确认、超时、审计。
//!
//! **闸的意义在于「不过就拦住」**：所以每一条都用「注入了缺陷」的通道来验，
//! 确认它真的会拦，而不是一路放行。

use std::time::Duration;

use vp_agent_runtime::{Tool, ToolContext};
use vp_application::commands::executor::发布结果文案;
use vp_application::services::executor::{确认闸, 批准确认闸, 执行器工具, 记批准};
use vp_domain::ports::{ApprovalRepository, AuditRepository, SkillRepository, ToolRepository};
use vp_domain::skill::tool::{Tool as 工具模型, 浏览网页工具名};
use vp_domain::skill::Skill;
use vp_executor_runtime::{执行通道, 通道错误};
use vp_storage::repository::{
    OwnedApprovalRepository, OwnedAuditRepository, OwnedSkillRepository, OwnedToolRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 一个假通道：行为可调，用来验证闸。
struct 假通道 {
    名称: String,
    权限: Vec<&'static str>,
    需确认: bool,
    时限: Duration,
    /// 执行了几次。闸放行了才会加。
    调用次数: std::sync::atomic::AtomicUsize,
    /// 执行时返回什么。
    结果: String,
    /// 执行时报什么错。设了就不看 `结果`——**动作已经发出去了，
    /// 只是回信不对**，这正是「失败不等于没发出去」的那一类。
    失败: Option<String>,
}

impl 假通道 {
    fn 新(名称: &str) -> Self {
        Self {
            名称: 名称.to_string(),
            权限: vec!["execute"],
            需确认: false,
            时限: Duration::from_secs(5),
            调用次数: std::sync::atomic::AtomicUsize::new(0),
            结果: "抓到了正文".to_string(),
            失败: None,
        }
    }
}

impl 执行通道 for 假通道 {
    fn 名称(&self) -> &str {
        &self.名称
    }

    fn 权限(&self) -> &[&str] {
        &self.权限
    }

    fn 需人工确认(&self) -> bool {
        self.需确认
    }

    fn 时限(&self) -> Duration {
        self.时限
    }

    fn 执行(&self, _: &str) -> Result<String, 通道错误> {
        self.调用次数.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if let Some(理由) = &self.失败 {
            return Err(通道错误::Failed {
                name: self.名称.clone(),
                reason: 理由.clone(),
            });
        }
        Ok(self.结果.clone())
    }
}

/// 一个假确认闸：说批准就批准。
struct 假确认闸 {
    批准: bool,
}

impl 确认闸 for 假确认闸 {
    fn 已批准(&self, _: &str, _: &str, _: &str) -> bool {
        self.批准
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

/// 建一个工具注册表里的一条工具。
fn 登记工具(仓储: &OwnedToolRepository, 工具标识: &str, 权限: &str) {
    let 工具 = 工具模型::new(工具标识, "显示名", "说明", 权限).expect("工具参数合法");
    仓储.save_tool(&工具).expect("写工具");
}

/// 建一个技能，带权限。
fn 登记技能(仓储: &OwnedSkillRepository, 技能标识: &str, 权限: &str) {
    let mut 技能 = Skill::new(技能标识, "显示名", "说明").expect("技能参数合法");
    技能.permissions = Some(权限.to_string());
    仓储.save_skill(&技能).expect("写技能");
}

/// 一个空的执行上下文。
fn 上下文(技能: Vec<&str>) -> &'static ToolContext<'static> {
    // 借用一个静态的请求：测试里够用。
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
        skill_versions: 技能
            .iter()
            .map(|标识| vp_domain::task::SkillVersionRef {
                skill_id: (*标识).to_string(),
                version: "1.0.0".to_string(),
            })
            .collect(),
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
fn 权限够就放行而且真的调了通道() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", r#"["execute"]"#);

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    let 结果 = 工具
        .invoke("https://example.com", 上下文(Vec::new()))
        .expect("权限够就该放行");

    assert_eq!(结果.output, "抓到了正文");
}

#[test]
fn 注册表里没有这个工具就拒绝() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    let 错误 = 工具
        .invoke("https://example.com", 上下文(Vec::new()))
        .expect_err("没登记的工具不该能跑");

    assert!(
        错误.to_string().contains("权限"),
        "错误里要说清是权限的事：{错误}"
    );
}

#[test]
fn 注册表把权限收紧了就不再放行() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    // 用户把权限收成空——通道就该真的不能用了。
    登记工具(&工具仓储, "web.fetch", "[]");

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    let 错误 = 工具
        .invoke("https://example.com", 上下文(Vec::new()))
        .expect_err("权限被收紧就该拦住");

    assert!(错误.to_string().contains("权限"), "{错误}");
}

#[test]
fn 调用方技能没有权限就拒绝() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 技能仓储 = OwnedSkillRepository::open(&路径).expect("开技能仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", r#"["execute"]"#);
    // 这个技能只有读权限。
    登记技能(&技能仓储, "knowledge-qa", r#"["read"]"#);

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_skills(&技能仓储)
        .with_audit(&审计仓储);

    let 错误 = 工具
        .invoke("https://example.com", 上下文(vec!["knowledge-qa"]))
        .expect_err("没权限的技能不该能调这个通道");

    assert!(错误.to_string().contains("权限"), "{错误}");
}

#[test]
fn 调用方技能有权限就放行() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 技能仓储 = OwnedSkillRepository::open(&路径).expect("开技能仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", r#"["execute"]"#);
    登记技能(&技能仓储, "web-brief", r#"["execute","write"]"#);

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_skills(&技能仓储)
        .with_audit(&审计仓储);

    let 结果 = 工具
        .invoke("https://example.com", 上下文(vec!["web-brief"]))
        .expect("有权限就该放行");

    assert_eq!(结果.output, "抓到了正文");
}

#[test]
fn 有副作用的通道在确认闸就绪前一律跑不了() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "publish.post", r#"["publish"]"#);

    let mut 通道 = 假通道::新("publish.post");
    通道.权限 = vec!["publish"];
    通道.需确认 = true;
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    let 错误 = 工具
        .invoke("发出去", 上下文(Vec::new()))
        .expect_err("没确认闸就不能跑有副作用的动作");

    assert!(错误.to_string().contains("点头"), "{错误}");
}

#[test]
fn 确认闸说批准了就放行() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    let 批准仓储 = OwnedApprovalRepository::open(&路径).expect("开批准仓储");
    登记工具(&工具仓储, "publish.post", r#"["publish"]"#);
    // **要去指出是哪一条批准**：执行前得把它标成用掉。
    记批准(&批准仓储, "v-people-growdu", "publish.post", "t-1", "human:owner")
        .expect("记批准");

    let mut 通道 = 假通道::新("publish.post");
    通道.权限 = vec!["publish"];
    通道.需确认 = true;
    let 确认 = 假确认闸 { 批准: true };
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储)
        .with_approval(&确认)
        .with_approvals(&批准仓储);

    let 结果 = 工具
        .invoke("发出去", 上下文(Vec::new()))
        .expect("批准了就该放行");

    assert_eq!(结果.output, "抓到了正文");
}

#[test]
fn 批准记录能按主题翻回去看() {
    // **留痕要能翻回去看**（`docs/ui.md` §发布到渠道）：只会记不会查的账，
    // 等于没让人核对过「刚才那次发布是谁点的头」。
    let (_目录, 路径) = 库();
    let 批准仓储 = OwnedApprovalRepository::open(&路径).expect("开批准仓储");
    记批准(&批准仓储, "v-people-growdu", "wechat.draft", "art-1", "human:owner")
        .expect("记第一条");
    记批准(&批准仓储, "v-people-growdu", "wechat.draft", "art-2", "human:owner")
        .expect("记别一篇的");
    // 同一篇第二次批准（第一次用掉之后的重批）也该列出来。
    记批准(&批准仓储, "v-people-growdu", "wechat.draft", "art-1", "human:owner")
        .expect("重批一次");

    let 记录 = 批准仓储
        .list_subject_approvals("v-people-growdu", "wechat.draft", "art-1", 20)
        .expect("查批准记录");
    assert_eq!(记录.len(), 2, "别一篇的不能混进来：{:?}", 记录);
    assert!(记录.iter().all(|一条| 一条.subject_id == "art-1"));
    // 都还没被用掉。
    assert!(记录.iter().all(|一条| 一条.consumed_at.is_none()));

    // 别的数字人的账不串门。
    let 别人的 = 批准仓储
        .list_subject_approvals("另一个人", "wechat.draft", "art-1", 20)
        .expect("查别人的");
    assert!(别人的.is_empty(), "数字人之间不许互相看见批准：{:?}", 别人的);
}

#[test]
fn 需确认却没有批准仓储就不发() {
    // **指不出是哪一条批准，就不发**：发出去以后说不清这条批准用过没有，
    // 恢复扫描一重试又发一遍（`docs/kernel.md` §6.1）。
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "publish.post", r#"["publish"]"#);

    let mut 通道 = 假通道::新("publish.post");
    通道.权限 = vec!["publish"];
    通道.需确认 = true;
    let 确认 = 假确认闸 { 批准: true };
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储)
        .with_approval(&确认);

    let 错误 = 工具
        .invoke("发出去", 上下文(Vec::new()))
        .expect_err("没有批准仓储就不该发");

    assert!(错误.to_string().contains("已用"), "{错误}");
}

#[test]
fn 通道声明的时限超过上限就拒绝() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", r#"["execute"]"#);

    let mut 通道 = 假通道::新("web.fetch");
    通道.时限 = Duration::from_secs(600);
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储)
        .with_timeout_cap(Duration::from_secs(30));

    let 错误 = 工具
        .invoke("https://example.com", 上下文(Vec::new()))
        .expect_err("时限超上限就该拦住");

    assert!(错误.to_string().contains("时限"), "{错误}");
}

#[test]
fn 成功也留审计() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", r#"["execute"]"#);

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    工具
        .invoke("https://example.com", 上下文(Vec::new()))
        .expect("该放行");

    let 事件 = 审计仓储
        .list_events("v-people-growdu")
        .expect("读审计事件");
    assert_eq!(事件.len(), 1, "成功也要留痕：{事件:?}");
    assert_eq!(事件[0].action, "executor.channel_called");
    assert_eq!(事件[0].target.as_deref(), Some("web.fetch"));
    assert!(
        事件[0].detail.as_deref().unwrap_or("").contains("成功"),
        "明细里要说是成了还是败了：{事件:?}"
    );
}

#[test]
fn 失败也留审计() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    登记工具(&工具仓储, "web.fetch", r#"["execute"]"#);

    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_audit(&审计仓储);

    // 没登记的工具会被权限闸拦住——失败也要留痕。
    let 空工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 空工具 = 执行器工具::new(Box::new(假通道::新("别的工具")))
        .with_registry(&空工具仓储)
        .with_audit(&审计仓储);
    let _ = 工具;

    空工具
        .invoke("x", 上下文(Vec::new()))
        .expect_err("没登记就该被拦");

    let 事件 = 审计仓储
        .list_events("v-people-growdu")
        .expect("读审计事件");
    assert_eq!(事件.len(), 1, "失败也要留痕：{事件:?}");
    assert!(
        事件[0].detail.as_deref().unwrap_or("").contains("失败"),
        "明细里要说是败了：{事件:?}"
    );
}

#[test]
fn 内置目录里的浏览网页是执行权限不是读权限() {
    // 读本地的东西是 read，走出这个进程去拿外面的东西是 execute——
    // 两者权限不同，「能对外做事」得单独授权。
    let 说明 = vp_domain::skill::tool::查工具(浏览网页工具名).expect("目录里有浏览网页");

    assert_eq!(说明.权限, &["execute"]);
}

#[test]
fn 没有批准就拦住有副作用的通道() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 批准仓储 = OwnedApprovalRepository::open(&路径).expect("开批准仓储");
    登记工具(&工具仓储, "wechat.draft", r#"["publish"]"#);

    let mut 通道 = 假通道::新("wechat.draft");
    通道.权限 = vec!["publish"];
    通道.需确认 = true;
    let 闸 = 批准确认闸::new(&批准仓储);
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_approval(&闸)
        .with_approvals(&批准仓储);

    let 错误 = 工具
        .invoke("写出去", 上下文(Vec::new()))
        .expect_err("没人点头就不该跑");

    assert!(错误.to_string().contains("点头"), "{错误}");
}

#[test]
fn 批准只能用一次() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 批准仓储 = OwnedApprovalRepository::open(&路径).expect("开批准仓储");
    登记工具(&工具仓储, "wechat.draft", r#"["publish"]"#);

    // 有人点头了。
    记批准(&批准仓储, "v-people-growdu", "wechat.draft", "art-1", "human:owner")
        .expect("记批准");

    let mut 通道 = 假通道::新("wechat.draft");
    通道.权限 = vec!["publish"];
    通道.需确认 = true;
    let 闸 = 批准确认闸::new(&批准仓储);
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_approval(&闸)
        .with_approvals(&批准仓储);

    // 输入里带 subject_id——批准是对着「这一篇」点的。
    let 输入 = r#"{"subject_id":"art-1","title":"这一篇","content":"正文"}"#;

    // 第一次：放行。
    工具
        .invoke(输入, 上下文(Vec::new()))
        .expect("批准过了就该放行");

    // 第二次：批准已经用掉了，得重新点头。
    let 错误 = 工具
        .invoke(输入, 上下文(Vec::new()))
        .expect_err("批准用掉了就不该再放行");

    assert!(错误.to_string().contains("点头"), "{错误}");
}

#[test]
fn 批准只对它批准的那件事有效() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 批准仓储 = OwnedApprovalRepository::open(&路径).expect("开批准仓储");
    登记工具(&工具仓储, "wechat.draft", r#"["publish"]"#);

    // 批准的是这一篇。
    记批准(&批准仓储, "v-people-growdu", "wechat.draft", "art-1", "human:owner")
        .expect("记批准");

    let mut 通道 = 假通道::新("wechat.draft");
    通道.权限 = vec!["publish"];
    通道.需确认 = true;
    let 闸 = 批准确认闸::new(&批准仓储);
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_approval(&闸)
        .with_approvals(&批准仓储);

    // 换一篇——没批准过，不该放行。
    let 输入 = r#"{"subject_id":"art-2","title":"另一篇","content":"正文"}"#;
    let 错误 = 工具
        .invoke(输入, 上下文(Vec::new()))
        .expect_err("批准的是另一篇，不该放行");

    assert!(错误.to_string().contains("点头"), "{错误}");
}

#[test]
fn 通道执行失败也已经把批准用掉了() {
    // **失败不等于没发出去**（`docs/kernel.md` §2.9.1）：超时、回信没收到
    // 这些失败，外面可能已经收到了。批准要是留着，恢复扫描一重试
    // 就悄悄又发一遍——所以批准在执行**之前**就用掉了。
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 批准仓储 = OwnedApprovalRepository::open(&路径).expect("开批准仓储");
    登记工具(&工具仓储, "wechat.draft", r#"["publish"]"#);

    记批准(&批准仓储, "v-people-growdu", "wechat.draft", "art-1", "human:owner")
        .expect("记批准");

    let mut 通道 = 假通道::新("wechat.draft");
    通道.权限 = vec!["publish"];
    通道.需确认 = true;
    通道.失败 = Some("回信没收到".to_string());
    let 闸 = 批准确认闸::new(&批准仓储);
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_approval(&闸)
        .with_approvals(&批准仓储);

    let 输入 = r#"{"subject_id":"art-1","title":"这一篇","content":"正文"}"#;
    工具
        .invoke(输入, 上下文(Vec::new()))
        .expect_err("通道失败，执行器报失败是对的");

    assert!(
        批准仓储
            .find_unconsumed_approval("v-people-growdu", "wechat.draft", "art-1")
            .expect("读批准")
            .is_none(),
        "失败也要把批准用掉：外面可能已经收到了"
    );

    // 再跑一次：得重新点头。
    let 错误 = 工具
        .invoke(输入, 上下文(Vec::new()))
        .expect_err("批准用掉了就不该再放行");
    assert!(错误.to_string().contains("点头"), "{错误}");
}

#[test]
fn 结果未知不报失败批准也照样用掉了() {
    // 通道报「未知」时执行器是成功的（`Ok`）——但批准一样用掉了：
    // 未知也是一种「可能发出去了」，不能留着让它再发一遍。
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 批准仓储 = OwnedApprovalRepository::open(&路径).expect("开批准仓储");
    登记工具(&工具仓储, "wechat.draft", r#"["publish"]"#);

    记批准(&批准仓储, "v-people-growdu", "wechat.draft", "art-1", "human:owner")
        .expect("记批准");

    let mut 通道 = 假通道::新("wechat.draft");
    通道.权限 = vec!["publish"];
    通道.需确认 = true;
    通道.结果 = r#"{"status":"unknown","message":"草稿这笔没记下结果"}"#.to_string();
    let 闸 = 批准确认闸::new(&批准仓储);
    let 工具 = 执行器工具::new(Box::new(通道))
        .with_registry(&工具仓储)
        .with_approval(&闸)
        .with_approvals(&批准仓储);

    let 输入 = r#"{"subject_id":"art-1","title":"这一篇","content":"正文"}"#;
    工具
        .invoke(输入, 上下文(Vec::new()))
        .expect("未知不是执行器的失败");

    assert!(
        批准仓储
            .find_unconsumed_approval("v-people-growdu", "wechat.draft", "art-1")
            .expect("读批准")
            .is_none(),
        "结果未知也要把批准用掉"
    );
}

#[test]
fn 发布结果未知要说清先看草稿箱() {
    // **别把 JSON 甩给人看**（`docs/kernel.md` §2.9.1）：结果不确定时
    // 界面要说的是「先去看草稿箱，别直接重发」。
    let 文案 = 发布结果文案(
        r#"{"status":"unknown","message":"草稿这笔没记下结果：微信返回错误 40013"}"#,
    );

    assert!(文案.contains("不确定"), "{文案}");
    assert!(文案.contains("草稿箱"), "{文案}");
    assert!(文案.contains("重发要重新确认"), "{文案}");
    assert!(!文案.contains("status"), "不要把 JSON 原样摆给人看：{文案}");
}

#[test]
fn 发布结果成功原样给() {
    let 成功 = "已写进公众号草稿箱：draft-1";
    assert_eq!(发布结果文案(成功), 成功);
}

#[test]
fn 对外提交的通道带外部提交键() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    登记工具(&工具仓储, "publish.post", r#"["publish"]"#);

    let mut 通道 = 假通道::新("publish.post");
    通道.权限 = vec!["publish"];
    通道.需确认 = true;
    let 工具 = 执行器工具::new(Box::new(通道));

    let 键 = 工具
        .idempotency_key(r#"{"subject_id":"art-1","title":"标题"}"#)
        .expect("有副作用的通道要有键");

    assert!(
        键.starts_with(vp_domain::task::外部提交键前缀),
        "对外提交的键要带前缀：{键}"
    );
    assert!(键.contains("publish.post"), "键里要认得出通道：{键}");

    // 同一份内容同一个键——「同一件事只尝试过这一种」才指得出来。
    let 再算 = 工具
        .idempotency_key(r#"{"subject_id":"art-1","title":"标题"}"#)
        .expect("有副作用的通道要有键");
    assert_eq!(键, 再算);

    // 换了内容就是另一次提交，键要跟着换。
    let 另一篇 = 工具
        .idempotency_key(r#"{"subject_id":"art-2","title":"另一篇"}"#)
        .expect("有副作用的通道要有键");
    assert_ne!(键, 另一篇);
}

#[test]
fn 只读通道不带幂等键() {
    // 浏览网页没有副作用：给键就是告诉恢复「可以自动重试」，
    // 而要不要重试该由调用方（创作编排那样）自己决定。
    let 通道 = 假通道::新("web.fetch");
    let 工具 = 执行器工具::new(Box::new(通道));

    assert!(
        工具.idempotency_key("看看这个网页").is_none(),
        "没有副作用的通道不给键"
    );
}
