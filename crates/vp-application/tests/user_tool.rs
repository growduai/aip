//! 用户自定义工具的集成测试。
//!
//! 依据 `docs/kernel.md` §2.9.1：用户工具**也是执行通道**——走出这个进程，
//! 一样过五道闸（权限、配额、人工确认、超时、审计）。
//!
//! **盯住这条链**：注册一个 HTTP 工具 → 工具注册表里有它（权限闸与
//! 配额闸查的就是那儿）→ 技能的工作流引用它能过发布校验 → 执行器调它
//! 真的发了一次 HTTP。
//!
//! 少一环，这个功能就是「界面上看着能用」。

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;

use chrono::Utc;
use vp_agent_runtime::{Tool, ToolContext};
use vp_application::services::governance::{GovernanceService, 治理仓储};
use vp_application::services::persona::PersonaService;
use vp_application::services::tool::{ToolService, 注册用户工具入参};
use vp_application::services::tools::用户工具执行器;
use vp_domain::governance::AuditEvent;
use vp_domain::ports::{
    AuditRepository, PersonRepository, ToolRepository, UserToolRepository, VPerson,
};
use vp_domain::skill::user_tool::UserTool;
use vp_domain::task::{StepStatus, TaskStatus, TaskStep};
use vp_executor_runtime::user::用户工具通道;
use vp_storage::repository::{
    OwnedAuditRepository, OwnedEvaluationRepository, OwnedFeedbackRepository,
    OwnedPersonRepository, OwnedPersonaRepository, OwnedProposalRepository,
    OwnedReleaseRepository, OwnedSkillRepository, OwnedTaskRepository, OwnedToolRepository,
    OwnedUserToolRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建一个带迁移的库。
fn 库() -> (tempfile::TempDir, std::path::PathBuf) {
    let 目录 = tempfile::tempdir().expect("创建临时目录");
    let 路径 = 目录.path().join("vpeople.sqlite");
    let 连接 = open_database(&路径).expect("打开数据库");
    apply_migrations(&连接).expect("执行迁移");
    (目录, 路径)
}

/// 起一个假服务器：收一个请求，回一句固定的话。
fn 假服务器(回应: &'static str) -> (String, thread::JoinHandle<String>) {
    let 监听 = TcpListener::bind("127.0.0.1:0").expect("绑定端口");
    let 地址 = format!("http://{}/api", 监听.local_addr().expect("读地址"));
    let 句柄 = thread::spawn(move || {
        let (mut 流, _) = 监听.accept().expect("接受连接");
        let 请求 = 读完整请求(&mut 流);
        let 响应 = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{回应}",
            回应.len()
        );
        流.write_all(响应.as_bytes()).expect("写响应");
        流.flush().expect("刷响应");
        请求
    });
    (地址, 句柄)
}

/// 读完整请求：先读到头，再按 content-length 补齐正文。
fn 读完整请求(流: &mut TcpStream) -> String {
    let mut 全部: Vec<u8> = Vec::new();
    let mut 缓冲 = [0u8; 4096];
    loop {
        let 读到的 = match 流.read(&mut 缓冲) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => break,
        };
        全部.extend_from_slice(&缓冲[..读到的]);

        let 文本 = String::from_utf8_lossy(&全部).to_string();
        if let Some(头尾) = 文本.find("\r\n\r\n") {
            let 需要 = 文本[..头尾]
                .lines()
                .find(|行| 行.to_ascii_lowercase().starts_with("content-length:"))
                .and_then(|行| 行.split(':').nth(1))
                .and_then(|值| 值.trim().parse::<usize>().ok())
                .unwrap_or(0);
            if 文本.len() - 头尾 - 4 >= 需要 {
                break;
            }
        }
    }
    String::from_utf8_lossy(&全部).to_string()
}

/// 一个空的执行上下文。
fn 上下文() -> &'static ToolContext<'static> {
    let 请求: &'static vp_agent_runtime::ExecutionRequest =
        Box::leak(Box::new(vp_agent_runtime::ExecutionRequest {
            person_id: "v-people-growdu".to_string(),
            task_id: "t-1".to_string(),
            task_type: "web".to_string(),
            user_request: "调一下我的接口".to_string(),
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
fn 注册用户工具会在注册表里也留一行() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 用户工具仓储 = OwnedUserToolRepository::open(&路径).expect("开用户工具仓储");

    let 服务 = ToolService::new(&工具仓储).with_user_tools(&用户工具仓储);
    let 工具 = 服务
        .注册用户工具(&注册用户工具入参 {
            tool_id: "my.api".to_string(),
            display_name: "我的接口".to_string(),
            description: "调一个自己的接口".to_string(),
            method: "GET".to_string(),
            url: "https://example.com/api".to_string(),
            timeout_seconds: 20,
            secret_ref: None,
        })
        .expect("注册用户工具");

    assert_eq!(工具.tool_id, "my.api");

    // **注册表里也得有一行**：权限闸与配额闸查的是注册表——
    // 只在用户工具表里写，等于没有权限、没有配额。
    let 注册表里 = 工具仓储.load_tool("my.api").expect("读工具").expect("工具在");
    assert_eq!(注册表里.display_name, "我的接口");
    let 权限: Vec<String> = serde_json::from_str(&注册表里.permissions).expect("权限是 JSON");
    assert_eq!(权限, vec!["execute".to_string()]);
    assert!(注册表里.enabled, "注册了就是能用的");
}

#[test]
fn 重复注册不动用户改过的配额与停用() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 用户工具仓储 = OwnedUserToolRepository::open(&路径).expect("开用户工具仓储");

    let 服务 = ToolService::new(&工具仓储).with_user_tools(&用户工具仓储);
    服务
        .注册用户工具(&注册用户工具入参 {
            tool_id: "my.api".to_string(),
            display_name: "我的接口".to_string(),
            description: "说明".to_string(),
            method: "GET".to_string(),
            url: "https://example.com/api".to_string(),
            timeout_seconds: 20,
            secret_ref: None,
        })
        .expect("注册");

    // 用户改了配额与停用状态。
    let mut 工具 = 工具仓储.load_tool("my.api").expect("读工具").expect("工具在");
    工具.设配额(Some(3), Some(3600)).expect("设配额");
    工具.enabled = false;
    工具仓储.save_tool(&工具).expect("写工具");

    // 再注册一次（改了地址）。
    服务
        .注册用户工具(&注册用户工具入参 {
            tool_id: "my.api".to_string(),
            display_name: "我的接口（改了地址）".to_string(),
            description: "说明".to_string(),
            method: "GET".to_string(),
            url: "https://example.com/v2".to_string(),
            timeout_seconds: 20,
            secret_ref: None,
        })
        .expect("再注册");

    let 再读 = 工具仓储.load_tool("my.api").expect("读工具").expect("工具在");
    assert_eq!(再读.quota_limit, Some(3), "用户的配额不该被注册抹掉");
    assert_eq!(再读.quota_window_seconds, Some(3600));
    assert!(!再读.enabled, "用户的停用不该被注册抹掉");
    assert_eq!(再读.display_name, "我的接口（改了地址）");
}

#[test]
fn 删除用户工具会把注册表里那一行也删掉() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 用户工具仓储 = OwnedUserToolRepository::open(&路径).expect("开用户工具仓储");

    let 服务 = ToolService::new(&工具仓储).with_user_tools(&用户工具仓储);
    服务
        .注册用户工具(&注册用户工具入参 {
            tool_id: "my.api".to_string(),
            display_name: "我的接口".to_string(),
            description: "说明".to_string(),
            method: "GET".to_string(),
            url: "https://example.com/api".to_string(),
            timeout_seconds: 20,
            secret_ref: None,
        })
        .expect("注册");

    服务.删除用户工具("my.api").expect("删除");

    // 留着注册表那一行的话，权限闸还认这个工具，而它已经调不了了——
    // 界面上看着有、实际跑不通。
    assert!(工具仓储.load_tool("my.api").expect("读工具").is_none());
    assert!(用户工具仓储
        .load_user_tool("my.api")
        .expect("读用户工具")
        .is_none());
}

#[test]
fn 技能工作流引用用户工具能过发布校验() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 用户工具仓储 = OwnedUserToolRepository::open(&路径).expect("开用户工具仓储");

    // 先注册用户工具：它进了注册表，发布校验才认它。
    ToolService::new(&工具仓储)
        .with_user_tools(&用户工具仓储)
        .注册用户工具(&注册用户工具入参 {
            tool_id: "my.api".to_string(),
            display_name: "我的接口".to_string(),
            description: "说明".to_string(),
            method: "GET".to_string(),
            url: "https://example.com/api".to_string(),
            timeout_seconds: 20,
            secret_ref: None,
        })
        .expect("注册用户工具");

    let feedback_repo = OwnedFeedbackRepository::open(&路径).expect("开反馈仓储");
    let proposal_repo = OwnedProposalRepository::open(&路径).expect("开提案仓储");
    let evaluation_repo = OwnedEvaluationRepository::open(&路径).expect("开评测仓储");
    let audit_repo = OwnedAuditRepository::open(&路径).expect("开审计仓储");
    let release_repo = OwnedReleaseRepository::open(&路径).expect("开发布仓储");
    let skill_repo = OwnedSkillRepository::open(&路径).expect("开技能仓储");
    let person_repo = OwnedPersonRepository::open(&路径).expect("开数字人仓储");
    let persona_repo = OwnedPersonaRepository::open(&路径).expect("开人格仓储");
    let task_repo = OwnedTaskRepository::open(&路径).expect("开任务仓储");

    person_repo
        .upsert_person(&VPerson {
            person_id: "v-people-growdu".into(),
            display_name: "Growdu".into(),
            positioning: "技术型数字人".into(),
            instance_id: "inst-001".into(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .expect("保存数字人");

    let persona = PersonaService::new(&persona_repo, &task_repo);
    let 服务 = GovernanceService::new(
        治理仓储 {
            feedback: &feedback_repo,
            proposals: &proposal_repo,
            evaluations: &evaluation_repo,
            audits: &audit_repo,
            releases: &release_repo,
            skills: &skill_repo,
            tools: &工具仓储,
        },
        persona,
    );

    // 一个调用户工具的步骤。
    let mut 步 = TaskStep::new("t-1", "t-1-step-0", 0, "调我的接口").expect("造步骤");
    步.tool = Some("my.api".into());
    步.input_template = Some("{request}".into());
    步.status = StepStatus::Completed;

    let 提案 = 服务
        .提出技能提案(
            "v-people-growdu",
            "t-1",
            "chat",
            TaskStatus::Completed,
            &[步],
        )
        .expect("提出技能提案");
    服务
        .审批提案(&提案.proposal_id, "human:owner")
        .expect("批准提案");

    // **发布校验要认用户工具**：只认内置目录的话，用户工具永远过不了
    // 校验，等于加不了。
    let 结果 = 服务
        .发布技能提案(&提案.proposal_id)
        .expect("发布技能提案");

    assert_eq!(结果.version, "1.0.0");
}

#[test]
fn 执行器调用户工具真的发了一次http() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 用户工具仓储 = OwnedUserToolRepository::open(&路径).expect("开用户工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");

    let (地址, 句柄) = 假服务器("{\"ok\":true}");

    let 服务 = ToolService::new(&工具仓储).with_user_tools(&用户工具仓储);
    let 工具 = 服务
        .注册用户工具(&注册用户工具入参 {
            tool_id: "my.api".to_string(),
            display_name: "我的接口".to_string(),
            description: "说明".to_string(),
            method: "GET".to_string(),
            url: 地址.clone(),
            timeout_seconds: 20,
            secret_ref: None,
        })
        .expect("注册用户工具");

    let 执行器 = 用户工具执行器(
        用户工具通道::new(&工具),
        Some(&工具仓储),
        None,
        Some(&审计仓储),
    );
    let 输出 = 执行器.invoke("你好", 上下文()).expect("该调通");

    assert!(输出.output.contains("\"ok\":true"), "正文要回来：{}", 输出.output);

    let 请求 = 句柄.join().expect("服务器线程结束");
    assert!(请求.starts_with("GET /api"), "方法与地址要对：{请求}");
}

#[test]
fn 用户工具也过配额闸() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 用户工具仓储 = OwnedUserToolRepository::open(&路径).expect("开用户工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");

    let (地址, 句柄) = 假服务器("{\"ok\":true}");

    let 服务 = ToolService::new(&工具仓储).with_user_tools(&用户工具仓储);
    let 工具 = 服务
        .注册用户工具(&注册用户工具入参 {
            tool_id: "my.api".to_string(),
            display_name: "我的接口".to_string(),
            description: "说明".to_string(),
            method: "GET".to_string(),
            url: 地址.clone(),
            timeout_seconds: 20,
            secret_ref: None,
        })
        .expect("注册用户工具");

    // 给它设个配额：用户工具一样受配额管。
    服务
        .设配额("my.api", Some(1), Some(3600))
        .expect("设配额");

    let 执行器 = 用户工具执行器(
        用户工具通道::new(&工具),
        Some(&工具仓储),
        None,
        Some(&审计仓储),
    );
    执行器.invoke("你好", 上下文()).expect("第一次该放行");

    let 错误 = 执行器
        .invoke("你好", 上下文())
        .expect_err("超配额就该拦住");
    assert!(错误.to_string().contains("超配额"), "{错误}");

    // 让服务器线程收工：第二次没真的调出去（配额拦在前头）。
    drop(句柄);
}

#[test]
fn 用户工具的调用也留审计() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 用户工具仓储 = OwnedUserToolRepository::open(&路径).expect("开用户工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");

    let (地址, _句柄) = 假服务器("{\"ok\":true}");

    let 服务 = ToolService::new(&工具仓储).with_user_tools(&用户工具仓储);
    let 工具 = 服务
        .注册用户工具(&注册用户工具入参 {
            tool_id: "my.api".to_string(),
            display_name: "我的接口".to_string(),
            description: "说明".to_string(),
            method: "GET".to_string(),
            url: 地址.clone(),
            timeout_seconds: 20,
            secret_ref: None,
        })
        .expect("注册用户工具");

    let 执行器 = 用户工具执行器(
        用户工具通道::new(&工具),
        Some(&工具仓储),
        None,
        Some(&审计仓储),
    );
    执行器.invoke("你好", 上下文()).expect("该调通");

    // **审计永远要留**：没留痕的对外动作等于没发生过。
    let 事件 = 审计仓储
        .list_events("v-people-growdu")
        .expect("列审计");
    assert!(
        事件.iter().any(|事件| 事件.target.as_deref() == Some("my.api")),
        "调用要留一条审计：{事件:?}"
    );
}

#[test]
fn 写方法在确认闸就绪前跑不了() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 用户工具仓储 = OwnedUserToolRepository::open(&路径).expect("开用户工具仓储");
    let 审计仓储 = OwnedAuditRepository::open(&路径).expect("开审计仓储");

    let (地址, _句柄) = 假服务器("{\"ok\":true}");

    let 服务 = ToolService::new(&工具仓储).with_user_tools(&用户工具仓储);
    let 工具 = 服务
        .注册用户工具(&注册用户工具入参 {
            tool_id: "my.write".to_string(),
            display_name: "我的写接口".to_string(),
            description: "说明".to_string(),
            method: "POST".to_string(),
            url: 地址.clone(),
            timeout_seconds: 20,
            secret_ref: None,
        })
        .expect("注册用户工具");

    let 执行器 = 用户工具执行器(
        用户工具通道::new(&工具),
        Some(&工具仓储),
        None,
        Some(&审计仓储),
    );
    let 错误 = 执行器
        .invoke("{\"a\":1}", 上下文())
        .expect_err("没有批准就写不了外面");

    assert!(
        错误.to_string().contains("点头") || 错误.to_string().contains("确认"),
        "要说清是等人点头：{错误}"
    );
}

/// 插一条「调过这个通道」的审计事件（配额的计数来源）。
#[allow(dead_code)]
fn 记一次调用(仓储: &OwnedAuditRepository, 数字人: &str, 通道: &str) {
    let mut 事件 = AuditEvent::new(
        format!("a-{}", uuid::Uuid::new_v4()),
        vp_domain::governance::通道调用动作,
    )
    .expect("审计事件合法");
    事件.person_id = Some(数字人.to_string());
    事件.target = Some(通道.to_string());
    事件.occurred_at = Utc::now();
    仓储.append_event(&事件).expect("写审计");
}

/// 一个没挂用户工具仓储的服务：答不上来，而不是答一个空的。
#[test]
fn 没挂用户工具仓储就答不上来() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");

    let 服务 = ToolService::new(&工具仓储);
    let 错误 = 服务
        .注册用户工具(&注册用户工具入参 {
            tool_id: "my.api".to_string(),
            display_name: "我的接口".to_string(),
            description: "说明".to_string(),
            method: "GET".to_string(),
            url: "https://example.com/api".to_string(),
            timeout_seconds: 20,
            secret_ref: None,
        })
        .expect_err("没挂仓储就注册不了");

    assert!(错误.to_string().contains("仓储"), "{错误}");
}

/// 内置工具名不能被用户占用。
#[test]
fn 用户工具不能跟内置工具撞名() {
    let (_目录, 路径) = 库();
    let 工具仓储 = OwnedToolRepository::open(&路径).expect("开工具仓储");
    let 用户工具仓储 = OwnedUserToolRepository::open(&路径).expect("开用户工具仓储");

    let 服务 = ToolService::new(&工具仓储).with_user_tools(&用户工具仓储);
    let 错误 = 服务
        .注册用户工具(&注册用户工具入参 {
            tool_id: "web.fetch".to_string(),
            display_name: "我的浏览".to_string(),
            description: "说明".to_string(),
            method: "GET".to_string(),
            url: "https://example.com/api".to_string(),
            timeout_seconds: 20,
            secret_ref: None,
        })
        .expect_err("跟内置工具撞名不行");

    assert!(错误.to_string().contains("内置工具"), "{错误}");
}

/// 用户工具的模型：形态只有一个——HTTP。
#[test]
fn 用户工具模型只认http() {
    let 错误 = UserTool::new(
        "my.api",
        "我的接口",
        "说明",
        "GET",
        "not-a-url",
        20,
        None,
    )
    .expect_err("不是 http 的地址不行");

    assert!(错误.to_string().contains("http"), "{错误}");
}
