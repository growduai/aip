//! 任务规划。
//!
//! 依据 `kernel.md` §4.2：智能体运行时负责任务规划。
//! 计划是一串步骤，每一步指明要调哪个工具、输入是什么。
//!
//! 步骤输入里的占位符在**执行时**替换，不是规划时：
//! `{history}` 要等前面的步骤跑完才有内容。

use std::collections::BTreeMap;

/// 用户请求的占位符。
pub const REQUEST_PLACEHOLDER: &str = "{request}";

/// 前面步骤输出的占位符。
pub const HISTORY_PLACEHOLDER: &str = "{history}";

/// 人格提示的占位符。
pub const PERSONA_PLACEHOLDER: &str = "{persona}";

/// 计划里的一步。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanStep {
    /// 步骤名。会记进任务步骤表。
    pub name: String,
    /// 要调用的工具名。
    pub tool: String,
    /// 这一步的输入。可以带占位符。
    pub input: String,
}

impl PlanStep {
    /// 新建一个计划步骤。
    pub fn new(
        name: impl Into<String>,
        tool: impl Into<String>,
        input: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            tool: tool.into(),
            input: input.into(),
        }
    }

    /// 把输入里的占位符换掉。
    ///
    /// 未识别的占位符原样留着：模板写错了要看得见，
    /// 而不是悄悄变成一段空字符串。
    pub fn resolve(&self, request: &str, history: &str, persona: &str) -> String {
        self.input
            .replace(REQUEST_PLACEHOLDER, request)
            .replace(HISTORY_PLACEHOLDER, history)
            .replace(PERSONA_PLACEHOLDER, persona)
    }
}

/// 一份任务计划。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaskPlan {
    pub steps: Vec<PlanStep>,
}

impl TaskPlan {
    /// 新建一份计划。
    pub fn new(steps: Vec<PlanStep>) -> Self {
        Self { steps }
    }

    /// 计划里有没有步骤。
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

/// 任务规划器。
pub trait Planner {
    /// 按任务类型与用户请求给出计划。
    fn plan(&self, task_type: &str, request: &str) -> TaskPlan;
}

/// 标准规划器：按任务类型套模板，没有对应模板时用默认模板。
///
/// P3 的规划是确定性的：同一类任务每次都走同一条步骤序列。
/// 这样任务恢复时才能按步骤序号对上号。
#[derive(Debug, Clone)]
pub struct StandardPlanner {
    templates: BTreeMap<String, TaskPlan>,
    fallback: TaskPlan,
}

impl StandardPlanner {
    /// 建规划器。`fallback` 是没有专属模板时用的计划。
    pub fn new(fallback: TaskPlan) -> Self {
        Self {
            templates: BTreeMap::new(),
            fallback,
        }
    }

    /// 给某个任务类型配一份专属模板。
    pub fn with_template(mut self, task_type: impl Into<String>, plan: TaskPlan) -> Self {
        self.templates.insert(task_type.into(), plan);
        self
    }

    /// 某个任务类型的模板。
    pub fn template_of(&self, task_type: &str) -> &TaskPlan {
        self.templates
            .get(task_type)
            .unwrap_or(&self.fallback)
    }
}

impl Planner for StandardPlanner {
    fn plan(&self, task_type: &str, _request: &str) -> TaskPlan {
        self.template_of(task_type).clone()
    }
}
