//! 智能体运行时的行为测试。
//!
//! 依据 `docs/kernel.md` §4.2：智能体运行时负责任务规划、工具调用、
//! 多步骤执行、上下文管理与任务恢复。
//! 依据 §2.6.3：每一步都要能落库，应用异常退出后能读回来。

mod common;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use common::{假任务仓储, 假人格仓储, 回显工具, 失败工具, 契约};
use vp_agent_runtime::{
    AgentRuntime, ExecutionRequest, PlanStep, StandardPlanner, TaskPlan, Tool, ToolContext,
    ToolError, ToolOutput,
};
use vp_domain::artifact::KnowledgeClaimRef;
use vp_domain::persona::PersonaRelease;
use vp_domain::ports::{PersonaRepository, TaskRepository};
use vp_domain::task::{StepStatus, Task, TaskContextSnapshot, TaskStatus};
use vp_persona_runtime::runtime::PersonaRuntime;

/// 记录到的内容。
type 记录 = Arc<Mutex<Vec<String>>>;

/// 一个能记录自己收到什么的工具。
#[derive(Clone)]
struct 记录工具 {
    收到的输入: 记录,
    收到的提示: 记录,
}

impl 记录工具 {
    fn new() -> (Self, 记录, 记录) {
        let 输入 = Arc::new(Mutex::new(Vec::new()));
        let 提示 = Arc::new(Mutex::new(Vec::new()));
        (
            Self {
                收到的输入: 输入.clone(),
                收到的提示: 提示.clone(),
            },
            输入,
            提示,
        )
    }
}

impl Tool<'_> for 记录工具 {
    fn name(&self) -> &str {
        "记录"
    }

    fn invoke(
        &self,
        input: &str,
        context: &ToolContext<'_>,
    ) -> Result<ToolOutput, ToolError> {
        self.收到的输入.lock().unwrap().push(input.to_string());
        self.收到的提示
            .lock()
            .unwrap()
            .push(context.system_prompt.to_string());
        Ok(ToolOutput {
            output: format!("收到：{input}"),
            claim_refs: Vec::new(),
        })
    }
}

fn 人格仓储() -> 假人格仓储 {
    let repo = 假人格仓储::new();
    let contract = 契约();
    repo.保存资产(&contract, 1);
    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    repo.save_release(&release).expect("保存发布版本");
    repo.设生效版本("v-people-growdu", "rel-001");
    repo
}

fn 请求() -> ExecutionRequest {
    ExecutionRequest {
        person_id: "v-people-growdu".to_string(),
        task_id: "t-001".to_string(),
        task_type: "chat".to_string(),
        user_request: "逻辑解码怎么用？".to_string(),
        persona_release_id: None,
        knowledge_snapshot_id: "ks-001".to_string(),
        prompt_template_version: "tpl-001".to_string(),
        provider_id: "local".to_string(),
        model_id: "mock-text".to_string(),
        model_version: Some("1.0.0".to_string()),
        parameters: BTreeMap::new(),
        memory_selection: Vec::new(),
        memory_context: Vec::new(),
        knowledge_scope: Vec::new(),
        skill_versions: Vec::new(),
        tool_versions: Vec::new(),
        privacy_policy_version: "privacy-001".to_string(),
        content_ir_id: None,
        plan_override: None,
    }
}

fn 计划() -> TaskPlan {
    TaskPlan::new(vec![
        PlanStep::new("检索知识", "knowledge.search", "{request}"),
        PlanStep::new("生成回答", "expression.generate", "{history}"),
    ])
}

fn 规划器() -> StandardPlanner {
    StandardPlanner::new(计划())
}

#[test]
fn 工具列表会记下装进来的工具() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::new("knowledge.search")))
        .with_tool(Box::new(回显工具::new("expression.generate")));

    let mut 名字 = runtime.tool_names();
    名字.sort();
    assert_eq!(名字, vec!["expression.generate", "knowledge.search"]);
}

#[test]
fn 多步骤任务会跑到完成() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::new("knowledge.search")))
        .with_tool(Box::new(回显工具::new("expression.generate")));

    let 结局 = runtime.execute(请求()).expect("执行应当成功");

    assert_eq!(结局.task.status, TaskStatus::Completed);
    assert_eq!(结局.steps.len(), 2);
    assert!(结局.steps.iter().all(|s| s.status == StepStatus::Completed));
    assert_eq!(
        tasks.任务("t-001").expect("任务已经落库").status,
        TaskStatus::Completed
    );
}

#[test]
fn 技能工作流给出的计划优先于默认计划() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::new("knowledge.search")))
        .with_tool(Box::new(回显工具::new("expression.generate")));

    let mut 请求 = 请求();
    // 技能只走一步，而且不是默认计划里的那两步。
    请求.plan_override = Some(TaskPlan::new(vec![PlanStep::new(
        "技能的第一步",
        "knowledge.search",
        "{request}",
    )]));

    let 结局 = runtime.execute(请求).expect("执行应当成功");

    assert_eq!(结局.steps.len(), 1, "技能说走一步就走一步");
    assert_eq!(结局.steps[0].name, "技能的第一步");
}

#[test]
fn 每一步都会落库() {    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::new("knowledge.search")))
        .with_tool(Box::new(回显工具::new("expression.generate")));

    runtime.execute(请求()).expect("执行应当成功");

    let 步骤列表 = tasks.步骤("t-001");
    assert_eq!(步骤列表.len(), 2);
    assert_eq!(步骤列表[0].seq, 0);
    assert_eq!(步骤列表[0].name, "检索知识");
    assert_eq!(步骤列表[1].seq, 1);
    assert_eq!(步骤列表[1].name, "生成回答");
    assert!(
        步骤列表.iter().all(|s| s.status == StepStatus::Completed),
        "库里留下的步骤要是完成态，不能停在执行中"
    );
}

#[test]
fn 执行中的步骤会先落库再执行() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::new("knowledge.search")))
        .with_tool(Box::new(回显工具::new("expression.generate")));

    runtime.execute(请求()).expect("执行应当成功");

    // 执行中途崩溃时，靠的就是「执行中」这一步已经落过库。
    let 序列 = tasks.步骤保存序列();
    assert!(
        序列.iter().any(|(_, 状态)| *状态 == StepStatus::Running),
        "执行中的步骤要落过库，否则崩溃后无从判断跑到哪了"
    );
    assert!(
        序列.iter().any(|(_, 状态)| *状态 == StepStatus::Pending),
        "待执行的步骤要落过库"
    );
    assert!(
        序列.iter().any(|(_, 状态)| *状态 == StepStatus::Completed),
        "完成的步骤要落过库"
    );
}

#[test]
fn 执行上下文会被冻结下来() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::new("knowledge.search")))
        .with_tool(Box::new(回显工具::new("expression.generate")));

    let 结局 = runtime.execute(请求()).expect("执行应当成功");

    let 快照 = tasks.上下文("t-001").expect("上下文快照要落库");
    assert_eq!(快照.task_id, "t-001");
    assert_eq!(快照.persona_release_id, "rel-001");
    assert_eq!(快照.knowledge_snapshot_id, "ks-001");
    assert_eq!(快照.prompt_template_version, "tpl-001");
    assert_eq!(快照.provider_id, "local");
    assert_eq!(快照.model_id, "mock-text");
    assert_eq!(快照.model_version.as_deref(), Some("1.0.0"));
    assert_eq!(快照.privacy_policy_version, "privacy-001");
    assert_eq!(结局.context, 快照);
}

#[test]
fn 恢复出来的任务沿用冻结的快照() {
    // **人格在任务跑一半时发了新版**：恢复后用的得还是启动时那一版，
    // 库里的快照也不许被覆盖——不然库里记的就成了「最后那次跑的时候
    // 环境是什么样」（`docs/kernel.md` §7.3.1）。
    let persona_repo = 人格仓储();
    let 新版本 = PersonaRelease::new_draft("rel-002", &契约()).expect("创建草稿");
    persona_repo.save_release(&新版本).expect("保存发布版本");
    persona_repo.设生效版本("v-people-growdu", "rel-002");
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    // 一条停在排队态的任务，库里已经有一份启动时冻下的快照。
    let mut 任务 = Task::new("v-people-growdu", "t-001", "chat").expect("创建任务");
    任务.transition_to(TaskStatus::Validating).expect("进入校验");
    任务.transition_to(TaskStatus::Pending).expect("进入排队");
    tasks.save_task(&任务).expect("保存任务");
    let 冻结时刻 = chrono::Utc::now() - chrono::Duration::hours(1);
    let 快照 = TaskContextSnapshot {
        task_id: "t-001".into(),
        persona_release_id: "rel-001".into(),
        knowledge_snapshot_id: "ks-冻结".into(),
        memory_selection: Vec::new(),
        skill_versions: Vec::new(),
        prompt_template_version: "tpl-冻结".into(),
        provider_id: "local".into(),
        model_id: "mock-text".into(),
        model_version: None,
        model_parameters: Default::default(),
        tool_versions: Vec::new(),
        privacy_policy_version: "privacy-001".into(),
        content_ir_id: None,
        engine_commits: Vec::new(),
        identity_bundle_digest: None,
        rewrite_reason: None,
        plan_version: 0,
        plan_digest: String::new(),
        input_digest: String::new(),
        created_at: 冻结时刻,
    };
    tasks.save_context(&快照).expect("冻结快照");

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::new("knowledge.search")))
        .with_tool(Box::new(回显工具::new("expression.generate")));
    // 请求里没指定人格版本：按「现在生效的那一版」是 rel-002。
    let 结局 = runtime.execute_existing(任务, 请求()).expect("恢复执行应当成功");

    assert_eq!(结局.context, 快照, "恢复后用的还是启动时那一份");
    let 库里 = tasks.上下文("t-001").expect("快照还在");
    assert_eq!(库里.persona_release_id, "rel-001", "不许换成现在生效的那一版");
    assert_eq!(库里.created_at, 冻结时刻, "冻结的时刻也不许被改");
}

#[test]
fn 后一步能拿到前一步的输出() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = StandardPlanner::new(TaskPlan::new(vec![
        PlanStep::new("第一步", "记录", "{request}"),
        PlanStep::new("第二步", "记录", "{history}"),
    ]));

    let (工具, 收到的输入, _) = 记录工具::new();
    let runtime = AgentRuntime::new(&persona, &tasks, &planner).with_tool(Box::new(工具));

    runtime.execute(请求()).expect("执行应当成功");

    let 输入列表 = 收到的输入.lock().unwrap().clone();
    assert_eq!(输入列表.len(), 2);
    assert_eq!(输入列表[0], "逻辑解码怎么用？", "第一步拿到用户请求");
    assert_eq!(
        输入列表[1], "收到：逻辑解码怎么用？",
        "第二步要拿到第一步的输出"
    );
}

#[test]
fn 工具能拿到人格提示() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = StandardPlanner::new(TaskPlan::new(vec![PlanStep::new(
        "第一步",
        "记录",
        "{request}",
    )]));

    let (工具, _, 收到的提示) = 记录工具::new();
    let runtime = AgentRuntime::new(&persona, &tasks, &planner).with_tool(Box::new(工具));

    runtime.execute(请求()).expect("执行应当成功");

    let 提示列表 = 收到的提示.lock().unwrap().clone();
    assert!(提示列表[0].contains("Growdu"), "提示里要有人格身份");
    assert!(提示列表[0].contains("技术型数字人"), "提示里要有定位");
    assert!(提示列表[0].contains("数据库工程师"), "提示里要说出受众");
    assert!(提示列表[0].contains("不编造技术事实"), "提示里要有红线");
}

#[test]
fn 知识引用会被带到结局里() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::with_claims(
            "knowledge.search",
            vec![KnowledgeClaimRef {
                knowledge_id: "k-001".into(),
                chunk_id: Some("c-000".into()),
                source_uri: None,
            }],
        )))
        .with_tool(Box::new(回显工具::new("expression.generate")));

    let 结局 = runtime.execute(请求()).expect("执行应当成功");
    assert_eq!(结局.claim_refs.len(), 1);
    assert_eq!(结局.claim_refs[0].knowledge_id, "k-001");
}

#[test]
fn 工具失败时任务标记为失败() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(失败工具::new("knowledge.search")))
        .with_tool(Box::new(回显工具::new("expression.generate")));

    let 结果 = runtime.execute(请求());
    assert!(结果.is_err(), "工具失败要让整次执行失败");

    let task = tasks.任务("t-001").expect("任务已经落库");
    assert_eq!(task.status, TaskStatus::Failed);
    assert!(task.error.is_some(), "要记下错误");

    let 步骤列表 = tasks.步骤("t-001");
    assert_eq!(步骤列表.len(), 1);
    assert_eq!(步骤列表[0].status, StepStatus::Failed);
}

#[test]
fn 计划里的工具不存在时直接拒绝() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner);

    let 结果 = runtime.execute(请求());
    assert!(结果.is_err(), "工具不存在不能开工");
    let task = tasks.任务("t-001").expect("任务已经落库");
    // 校验不通过就是 `rejected`：停在 `validating` 不动的话，
    // 恢复扫描会一直把它当成没做完的任务（`docs/kernel.md` §2.6.1）。
    assert_eq!(task.status, TaskStatus::Rejected);
}

#[test]
fn 空计划被拒绝() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = StandardPlanner::new(TaskPlan::default());

    let runtime = AgentRuntime::new(&persona, &tasks, &planner);

    let 结果 = runtime.execute(请求());
    assert!(结果.is_err(), "空计划不能开工");
    let task = tasks.任务("t-001").expect("任务已经落库");
    assert_eq!(task.status, TaskStatus::Rejected);
}

#[test]
fn 有幂等键的步骤会记下幂等键() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::idempotent("knowledge.search")))
        .with_tool(Box::new(回显工具::idempotent("expression.generate")));

    runtime.execute(请求()).expect("执行应当成功");

    let 步骤列表 = tasks.步骤("t-001");
    assert!(步骤列表[0].has_idempotency_key(), "有幂等键的步骤要记下来");
    assert!(步骤列表[1].has_idempotency_key());
}

#[test]
fn 没有幂等键的步骤不会瞎记() {
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::new("knowledge.search")))
        .with_tool(Box::new(回显工具::new("expression.generate")));

    runtime.execute(请求()).expect("执行应当成功");

    let 步骤列表 = tasks.步骤("t-001");
    assert!(!步骤列表[0].has_idempotency_key());
    assert!(!步骤列表[1].has_idempotency_key());
}

/// 产出里带禁语的工具。
struct 禁语工具;

impl Tool<'_> for 禁语工具 {
    fn name(&self) -> &str {
        "expression.generate"
    }

    fn invoke(
        &self,
        _input: &str,
        _context: &ToolContext<'_>,
    ) -> Result<ToolOutput, ToolError> {
        Ok(ToolOutput {
            output: "这是未经证实的绝对化宣传".into(),
            claim_refs: Vec::new(),
        })
    }
}

#[test]
fn 产出出现禁语时任务不算完成() {
    // 人格一致性检查要真的生效：禁语是用户自己定的硬约束，
    // 产出踩了就不能当作做完了（`docs/kernel.md` §2.1.3 第 6 条）。
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::new("knowledge.search")))
        .with_tool(Box::new(禁语工具));

    let 错误 = runtime
        .execute(请求())
        .expect_err("出现禁语的产出不能算做完");

    assert!(
        matches!(错误, vp_agent_runtime::AgentError::Consistency(_)),
        "实际错误是：{错误:?}"
    );
    assert!(
        错误.to_string().contains("未经证实的绝对化宣传"),
        "原因里要说得清是哪句禁语：{错误}"
    );

    let task = tasks.任务("t-001").expect("任务已经落库");
    assert_eq!(task.status, TaskStatus::Failed, "违规的任务不能是完成");
    assert!(task.error.is_some(), "任务要记下为什么失败");

    // 出问题的是最后一步：中间检索到的原文里可能就写着那些词，
    // 拿它当违规是误判。
    let 步骤列表 = tasks.步骤("t-001");
    assert_eq!(步骤列表[0].status, StepStatus::Completed);
    assert_eq!(步骤列表[1].status, StepStatus::Failed);
}

#[test]
fn 中间步骤出现禁语不算违规() {
    // 只有给人看的最终产出要过关：中间步骤是过程，不是答案。
    let persona_repo = 人格仓储();
    let persona = PersonaRuntime::new(&persona_repo);
    let tasks = 假任务仓储::new();
    let planner = 规划器();

    let runtime = AgentRuntime::new(&persona, &tasks, &planner)
        .with_tool(Box::new(回显工具::new("knowledge.search")))
        .with_tool(Box::new(回显工具::new("expression.generate")));

    let 结局 = runtime
        .execute(请求())
        .expect("中间步骤带禁语不该拦住任务");

    assert_eq!(结局.task.status, TaskStatus::Completed);
}
