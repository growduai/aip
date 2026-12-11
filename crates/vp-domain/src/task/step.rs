//! 任务步骤。
//!
//! 依据 `docs/kernel.md` §2.6.2：每个任务必须记录当前步骤与执行日志；
//! §2.6.3：恢复时必须根据任务步骤的**幂等性**决定是继续、重试还是要求人工处理，
//! 不能盲目重复执行所有步骤。
//!
//! 步骤的幂等键由调用方给出：同一个键意味着「同样的输入，同样的效果」，
//! 重跑不会造成额外副作用，可以放心重来；没有键的步骤不能自动重跑。
//!
//! **对外提交的键是例外**（`docs/kernel.md` §2.9.1）：带 [`外部提交键前缀`]
//! 的键意思是「这次提交尝试过」，不是「重跑安全」——外面的系统未必去重，
//! 同一篇发两次就是两篇。所以它永远不能当重跑的通行证，
//! 恢复遇到它按「结果未知」处理（[`TaskStep::是对外提交`]）。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 对外提交的幂等键前缀。
///
/// **前缀就是标记**：恢复时手里只有库里的步骤行，分不清哪个工具有副作用——
/// 把「这是对外提交」编码进键本身，恢复才能只看行就做出正确的决定。
/// 生成方（执行器）与消费方（恢复决策）都认这一个前缀，
/// 键的形状只有这一处定义。
pub const 外部提交键前缀: &str = "外部提交:";

/// 老数据的尝试号：没有这一列的行都是第一次。
fn 默认尝试号() -> i64 {
    1
}

/// 步骤之间的依赖：步骤名 → 它依赖的上游步骤名。
///
/// **依赖是显式的**：排在后面不等于依赖前面——没有依赖的两步可以并行，
/// 也不该因为「碰巧排得靠后」就被作废（`docs/kernel.md` §2.6.2）。
pub type 依赖表 = Vec<(String, Vec<String>)>;

/// 沿依赖图找后继（传递闭包）。
///
/// **为什么算闭包而不是一层**：A 依赖上游、B 依赖 A、C 依赖 B——
/// 动了 A，C 的输入也跟着换过了。只算一层就会漏掉 C，
/// 让「上一版的结果」继续冒充这次的事实。
///
/// **起点自己不在结果里**：重跑的那一步不是后继，它是**又试了一次**
/// （旧行由尝试号区分，`docs/kernel.md` §2.6.2）。
///
/// **有环也不怕**：走过的点不再走，闭包算得完。
pub fn 后继闭包(依赖: &依赖表, 起点: &str) -> Vec<String> {
    let mut 结果: Vec<String> = Vec::new();
    let mut 已看: Vec<String> = vec![起点.to_string()];
    let mut 待看: Vec<String> = vec![起点.to_string()];

    while let Some(当前) = 待看.pop() {
        for (名字, 上游) in 依赖 {
            if 上游.iter().any(|项| 项 == &当前) && !已看.contains(名字) {
                已看.push(名字.clone());
                结果.push(名字.clone());
                待看.push(名字.clone());
            }
        }
    }
    结果
}

/// 沿依赖图找上游（传递闭包）。
///
/// **方向跟 [`后继闭包`] 相反**：上游是「这一步的输入来自谁」，
/// 后继是「这一步的输出喂给谁」。重跑一步时，
/// 上游的产物是这次要用的输入——它们没重跑，结果还是上一次的；
/// 后继的产物作废了，因为它们的输入换过了（`docs/kernel.md` §2.6.2）。
///
/// **起点自己不在结果里**：这一步依赖谁，不等于它依赖自己。
pub fn 上游闭包(依赖: &依赖表, 起点: &str) -> Vec<String> {
    let mut 结果: Vec<String> = Vec::new();
    let mut 已看: Vec<String> = vec![起点.to_string()];
    let mut 待看: Vec<String> = vec![起点.to_string()];

    while let Some(当前) = 待看.pop() {
        for (名字, 上游) in 依赖 {
            if 名字 == &当前 {
                for 项 in 上游 {
                    if !已看.contains(项) {
                        已看.push(项.clone());
                        结果.push(项.clone());
                        待看.push(项.clone());
                    }
                }
            }
        }
    }
    结果
}

/// 计划内容的摘要。
///
/// **认的是内容**：步骤或依赖改了，摘要就变；只改版本号，摘要不变——
/// 摘要说明的是「跑的是哪一套步骤与依赖」，不是「这是第几次改的」。
///
/// **算法只有这一处**：别处自己拼一份摘要，两边就会算出不一样的值，
/// 任务再说不出自己跑的是哪一版计划（`docs/kernel.md` §2.6.2）。
pub fn 计划摘要(计划: &依赖表) -> String {
    let 文本 = 计划
        .iter()
        .map(|(名字, 上游)| format!("{名字}<-{}", 上游.join(",")))
        .collect::<Vec<_>>()
        .join("\n");
    vp_common::文本摘要(&文本)
}

/// 任务步骤状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStatus {
    /// 待执行。
    Pending,
    /// 执行中。
    Running,
    /// 已完成。
    Completed,
    /// 执行失败。
    Failed,
    /// 已跳过。
    Skipped,
    /// 已失效：这一版不算数了。
    ///
    /// **不是失败**：失败是「这一步没做完」，已失效是「做完了，但不算数」——
    /// 输入换过了，它的结果说的是上一次的事。重跑会把被换掉的那几行
    /// 标成这个状态（`docs/kernel.md` §2.6.2）。
    Invalidated,
}

/// 步骤状态字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的步骤状态：{0}")]
pub struct StepStatusParseError(pub String);

impl StepStatus {
    /// 全部步骤状态。
    pub fn all() -> [StepStatus; 6] {
        [
            StepStatus::Pending,
            StepStatus::Running,
            StepStatus::Completed,
            StepStatus::Failed,
            StepStatus::Skipped,
            StepStatus::Invalidated,
        ]
    }

    /// 状态的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            StepStatus::Pending => "pending",
            StepStatus::Running => "running",
            StepStatus::Completed => "completed",
            StepStatus::Failed => "failed",
            StepStatus::Skipped => "skipped",
            StepStatus::Invalidated => "invalidated",
        }
    }

    /// 解析状态字符串。
    pub fn parse(text: &str) -> Result<Self, StepStatusParseError> {
        StepStatus::all()
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| StepStatusParseError(text.to_string()))
    }

    /// 是否为终态：此后不再执行。
    ///
    /// **已失效也是终态**：那一版已经被换掉了，再跑它没有意义——
    /// 要跑就追加一次新尝试。
    pub fn is_terminal(&self) -> bool {
        matches!(
            self,
            StepStatus::Completed | StepStatus::Skipped | StepStatus::Invalidated
        )
    }
}

impl std::str::FromStr for StepStatus {
    type Err = StepStatusParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        StepStatus::parse(text)
    }
}

/// 任务步骤参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TaskStepError {
    #[error("步骤缺少 step_id")]
    EmptyStepId,

    #[error("步骤缺少 task_id")]
    EmptyTaskId,

    #[error("步骤缺少名称")]
    EmptyName,

    #[error("步骤序号不能为负")]
    NegativeSeq,

    #[error("步骤当前状态是 {current:?}，不接受该操作")]
    UnexpectedStatus { current: StepStatus },

    #[error("步骤缺少幂等键，不能自动重跑")]
    MissingIdempotencyKey,
}

/// 非法步骤状态转移。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("步骤状态不能从 {from:?} 转移到 {to:?}")]
pub struct StepTransitionError {
    pub from: StepStatus,
    pub to: StepStatus,
}

/// 任务步骤。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskStep {
    pub step_id: String,
    pub task_id: String,
    /// 步骤序号，从 0 开始递增。
    pub seq: i64,
    /// 第几次尝试。
    ///
    /// **一次执行一次尝试**：重跑不覆盖旧的步骤行，同一步骤的第 N 次执行
    /// 是新的一行，尝试号是 N（`docs/kernel.md` §2.6.2）。
    /// 老数据没有这一列，按第一次算。
    #[serde(default = "默认尝试号")]
    pub attempt: i64,
    pub name: String,
    pub status: StepStatus,
    /// 这一步依赖哪几步（上游步骤名）。
    ///
    /// **依赖是显式的**：排在后面不等于依赖前面。写清楚依赖，
    /// 「重跑一步要作废哪些」才答得上来（`docs/kernel.md` §2.6.2）。
    /// 老数据没有这一列，按「不依赖谁」算。
    #[serde(default)]
    pub depends_on: Vec<String>,
    /// 这一步调的是哪个工具。
    ///
    /// **沉淀技能要用它**：从一次任务里提取「这套做法」，靠的就是
    /// 每一步调了什么工具。老任务的步骤没有这个值。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// 这一步的输入**模板**（带 `{request}` 这类占位符）。
    ///
    /// **沉淀技能要用它**：记下来的只是解析后的输入，模板丢了，
    /// 技能里就会固化住第一次的那句请求。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_template: Option<String>,
    /// 幂等键：同一个键的步骤可以安全重跑。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
    /// 步骤输入。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload: Option<String>,
    /// 步骤输出。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<String>,
    /// 步骤错误。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
}

impl TaskStep {
    /// 新建一个处于待执行状态的步骤。
    pub fn new(
        task_id: impl Into<String>,
        step_id: impl Into<String>,
        seq: i64,
        name: impl Into<String>,
    ) -> Result<Self, TaskStepError> {
        let task_id = task_id.into();
        let step_id = step_id.into();
        let name = name.into();

        if step_id.trim().is_empty() {
            return Err(TaskStepError::EmptyStepId);
        }
        if task_id.trim().is_empty() {
            return Err(TaskStepError::EmptyTaskId);
        }
        if name.trim().is_empty() {
            return Err(TaskStepError::EmptyName);
        }
        if seq < 0 {
            return Err(TaskStepError::NegativeSeq);
        }

        Ok(Self {
            step_id,
            task_id,
            seq,
            attempt: 默认尝试号(),
            name,
            status: StepStatus::Pending,
            depends_on: Vec::new(),
            tool: None,
            input_template: None,
            idempotency_key: None,
            payload: None,
            output: None,
            error: None,
            started_at: None,
            finished_at: None,
        })
    }

    /// 记下这是第几次尝试。
    ///
    /// **从 1 起**：第 0 次不存在——没有尝试过的事没有行。
    pub fn set_attempt(&mut self, attempt: i64) {
        self.attempt = attempt.max(1);
    }

    /// 记下这一步依赖哪几步。
    pub fn set_depends_on(&mut self, 上游: Vec<String>) {
        self.depends_on = 上游;
    }

    /// 标成「已失效」：这一版不算数了。
    ///
    /// **不是失败**：失败是「没做完」，已失效是「做完了，但输入换过了」。
    /// 重跑某一步时，它**后面**的步骤既有行都要标成这个状态——
    /// 那些结果说的是上一次的事，不该再被当成这次的事实。
    ///
    /// 已经是已失效的再标一次不算错：标两次与标一次是一回事。
    pub fn invalidate(&mut self) -> Result<(), TaskStepError> {
        if self.status == StepStatus::Invalidated {
            return Ok(());
        }
        self.status = StepStatus::Invalidated;
        self.finished_at = Some(Utc::now());
        Ok(())
    }

    /// 这一行还算不算数。
    ///
    /// **只认没失效的行**：一条任务重跑过之后，同一个步骤名有好几行，
    /// 失效的那些是历史，不是当前事实。
    pub fn 是当前事实(&self) -> bool {
        self.status != StepStatus::Invalidated
    }

    /// 记下这一步调的是哪个工具。
    pub fn set_tool(&mut self, tool: impl Into<String>) {
        self.tool = Some(tool.into());
    }

    /// 设置幂等键。
    pub fn set_idempotency_key(&mut self, key: impl Into<String>) {
        self.idempotency_key = Some(key.into());
    }

    /// 是否带幂等键。
    pub fn has_idempotency_key(&self) -> bool {
        self.idempotency_key
            .as_ref()
            .map(|k| !k.trim().is_empty())
            .unwrap_or(false)
    }

    /// 这一步是不是对外提交。
    ///
    /// 看的是幂等键的前缀，不是工具名——恢复时没有工具注册表可查，
    /// 有副作用的标记只能跟着键走。对外提交的结果停在「执行中」
    /// 就是「结果未知」：请求可能已经出去了，自动重发不可做。
    pub fn 是对外提交(&self) -> bool {
        self.idempotency_key
            .as_deref()
            .map(|k| k.starts_with(外部提交键前缀))
            .unwrap_or(false)
    }

    /// 造一个对外提交的幂等键。
    ///
    /// 生成方只认这一个造法：前缀 + 通道名 + 内容摘要。
    /// 同一份内容得到同一个键——「同一件事只尝试过这一种」才指得出来。
    pub fn 外部提交键(通道名: &str, 内容摘要: &str) -> String {
        format!("{外部提交键前缀}{通道名}:{内容摘要}")
    }

    /// 开始执行这一步。
    ///
    /// 失败的步骤可以重新开始；已完成的步骤不能重来。
    pub fn start(&mut self) -> Result<(), TaskStepError> {
        match self.status {
            StepStatus::Pending | StepStatus::Failed => {}
            current => return Err(TaskStepError::UnexpectedStatus { current }),
        }

        self.status = StepStatus::Running;
        self.started_at = Some(Utc::now());
        self.finished_at = None;
        self.error = None;
        Ok(())
    }

    /// 完成这一步并记下输出。
    pub fn complete(&mut self, output: impl Into<String>) -> Result<(), TaskStepError> {
        if self.status != StepStatus::Running {
            return Err(TaskStepError::UnexpectedStatus { current: self.status });
        }
        self.status = StepStatus::Completed;
        self.output = Some(output.into());
        self.error = None;
        self.finished_at = Some(Utc::now());
        Ok(())
    }

    /// 标记这一步失败。
    pub fn fail(&mut self, error: impl Into<String>) -> Result<(), TaskStepError> {
        if self.status != StepStatus::Running {
            return Err(TaskStepError::UnexpectedStatus { current: self.status });
        }
        self.status = StepStatus::Failed;
        self.error = Some(error.into());
        self.finished_at = Some(Utc::now());
        Ok(())
    }

    /// 跳过这一步。
    pub fn skip(&mut self) -> Result<(), TaskStepError> {
        match self.status {
            StepStatus::Pending | StepStatus::Failed => {}
            current => return Err(TaskStepError::UnexpectedStatus { current }),
        }
        self.status = StepStatus::Skipped;
        self.finished_at = Some(Utc::now());
        Ok(())
    }

    /// 把这一步退回待执行，等着重跑。
    ///
    /// 恢复出来的任务重跑前要先退一次（`docs/kernel.md` §2.6.3）：
    /// 上次停在 `running` 或 `failed` 的步骤不算做过。
    ///
    /// **已经是 `pending` 的也照退**：恢复流程先把失败的步骤退回
    /// `pending`，重跑时再退一次——第二次不能报错，
    /// 否则恢复出来的任务一跑就砸。
    ///
    /// 已完成的步骤不能退：那是已经交付出去的东西。
    pub fn reset(&mut self) -> Result<(), TaskStepError> {
        match self.status {
            StepStatus::Pending | StepStatus::Running | StepStatus::Failed => {}
            current => return Err(TaskStepError::UnexpectedStatus { current }),
        }
        self.status = StepStatus::Pending;
        self.started_at = None;
        self.finished_at = None;
        self.error = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 步骤状态标识与数据库默认值一致() {
        // 数据库里 task_steps.status 的默认值是 pending。
        assert_eq!(StepStatus::Pending.as_str(), "pending");
    }

    #[test]
    fn 步骤终态没有后继() {
        assert!(StepStatus::Completed.is_terminal());
        assert!(StepStatus::Skipped.is_terminal());
        assert!(!StepStatus::Failed.is_terminal());
    }

    #[test]
    fn 幂等键为空串不算有幂等键() {
        let mut step = TaskStep::new("t-1", "s-1", 0, "检索").unwrap();
        step.set_idempotency_key("  ");
        assert!(!step.has_idempotency_key());
    }

    #[test]
    fn 对外提交认前缀不认别的键() {
        let mut 提交 = TaskStep::new("t-1", "s-1", 0, "发布").unwrap();
        提交.set_idempotency_key(TaskStep::外部提交键("wechat.draft", "abc"));
        assert!(提交.是对外提交(), "带前缀的键是对外提交");

        let mut 检索 = TaskStep::new("t-1", "s-2", 1, "检索").unwrap();
        检索.set_idempotency_key("knowledge.search:逻辑解码");
        assert!(!检索.是对外提交(), "普通幂等键不是对外提交");

        let 没键 = TaskStep::new("t-1", "s-3", 2, "成片").unwrap();
        assert!(!没键.是对外提交(), "没有键更谈不上对外提交");
    }

    #[test]
    fn 对外提交的键同一内容同一个() {
        // 重试时重新算键，两次要一样——不然「同一件事」就指不出来了。
        let 一 = TaskStep::外部提交键("wechat.draft", "摘要一");
        let 二 = TaskStep::外部提交键("wechat.draft", "摘要一");
        assert_eq!(一, 二);
        assert!(一.starts_with(外部提交键前缀));
    }

    #[test]
    fn 步骤可以序列化往返() {
        let mut step = TaskStep::new("t-1", "s-1", 3, "检索").unwrap();
        step.set_idempotency_key("k");
        step.start().unwrap();
        step.complete("输出").unwrap();

        let json = serde_json::to_string(&step).unwrap();
        let 读回: TaskStep = serde_json::from_str(&json).unwrap();
        assert_eq!(读回.seq, 3);
        assert_eq!(读回.status, StepStatus::Completed);
    }

    #[test]
    fn 待执行的步骤可以再退一次() {
        // 恢复流程先退一次，重跑时再退一次——第二次不能报错。
        let mut step = TaskStep::new("t-1", "s-1", 0, "检索").unwrap();
        step.reset().unwrap();
        step.reset().unwrap();
        assert_eq!(step.status, StepStatus::Pending);
    }

    #[test]
    fn 已完成的步骤不能重跑() {
        let mut step = TaskStep::new("t-1", "s-1", 0, "检索").unwrap();
        step.start().unwrap();
        step.complete("输出").unwrap();

        assert!(step.reset().is_err());
        assert_eq!(step.status, StepStatus::Completed);
    }

    #[test]
    fn 新步骤的尝试号是一() {
        let step = TaskStep::new("t-1", "s-1", 0, "检索").unwrap();
        assert_eq!(step.attempt, 1, "第一次执行就是第一次尝试");
    }

    #[test]
    fn 尝试号从一开始() {
        let mut step = TaskStep::new("t-1", "s-1", 0, "检索").unwrap();
        step.set_attempt(0);
        assert_eq!(step.attempt, 1, "第 0 次不存在");
        step.set_attempt(3);
        assert_eq!(step.attempt, 3);
    }

    #[test]
    fn 失效的行不算当前事实() {
        let mut step = TaskStep::new("t-1", "s-1", 0, "检索").unwrap();
        assert!(step.是当前事实());

        step.start().unwrap();
        step.complete("输出").unwrap();
        assert!(step.是当前事实());

        step.invalidate().unwrap();
        assert!(!step.是当前事实(), "输入换过了，这一版不算数");
        assert_eq!(step.status, StepStatus::Invalidated);
    }

    #[test]
    fn 标两次失效不算错() {
        let mut step = TaskStep::new("t-1", "s-1", 0, "检索").unwrap();
        step.invalidate().unwrap();
        step.invalidate().expect("再标一次不该报错");
        assert_eq!(step.status, StepStatus::Invalidated);
    }

    #[test]
    fn 失效是终态() {
        assert!(StepStatus::Invalidated.is_terminal());
    }

    #[test]
    fn 失效的行不能再退() {
        // 退回去重跑的是「没做完」的步骤；已失效的那版已经被换掉了。
        let mut step = TaskStep::new("t-1", "s-1", 0, "检索").unwrap();
        step.invalidate().unwrap();
        assert!(step.reset().is_err());
    }

    #[test]
    fn 新步骤不依赖谁() {
        let step = TaskStep::new("t-1", "s-1", 0, "写母稿").unwrap();
        assert!(step.depends_on.is_empty(), "第一件事没有上游");
    }

    #[test]
    fn 后继闭包沿依赖一路走到底() {
        // 写母稿 → 图文编译 → 成片：动了头一个，后面两个都算后继。
        let 依赖: 依赖表 = vec![
            ("写母稿".to_string(), vec![]),
            ("图文编译".to_string(), vec!["写母稿".to_string()]),
            ("成片".to_string(), vec!["图文编译".to_string()]),
        ];
        let 后继 = 后继闭包(&依赖, "写母稿");
        assert!(后继.contains(&"图文编译".to_string()));
        assert!(后继.contains(&"成片".to_string()), "闭包要一路走到底");
        assert!(!后继.contains(&"写母稿".to_string()), "起点自己不是后继");
    }

    #[test]
    fn 不在下游的步骤不算后继() {
        // 两条支线：动了这边，另一边不受影响。
        let 依赖: 依赖表 = vec![
            ("母稿".to_string(), vec![]),
            ("图文".to_string(), vec!["母稿".to_string()]),
            ("成片".to_string(), vec!["图文".to_string()]),
            ("封面".to_string(), vec!["母稿".to_string()]),
        ];
        let 后继 = 后继闭包(&依赖, "图文");
        assert_eq!(后继, vec!["成片".to_string()], "只走这条支线");
        assert!(!后继.contains(&"封面".to_string()));
    }

    #[test]
    fn 依赖成环也算得完() {
        // 环是不该出现的，但真出现了也不能把程序挂住。
        let 依赖: 依赖表 = vec![
            ("甲".to_string(), vec!["乙".to_string()]),
            ("乙".to_string(), vec!["甲".to_string()]),
        ];
        let 后继 = 后继闭包(&依赖, "甲");
        assert_eq!(后继.len(), 1, "环上的点各算一次");
    }

    #[test]
    fn 步骤记下依赖() {
        let mut step = TaskStep::new("t-1", "s-1", 1, "图文编译").unwrap();
        step.set_depends_on(vec!["写母稿".to_string()]);
        assert_eq!(step.depends_on, vec!["写母稿".to_string()]);
    }

    #[test]
    fn 上游闭包往回走() {
        // **上游是「输入来自谁」**：成片的输入来自图文编译，
        // 图文编译的输入来自写母稿——走到底就是写母稿。
        let 依赖: 依赖表 = vec![
            ("写母稿".to_string(), vec![]),
            ("图文编译".to_string(), vec!["写母稿".to_string()]),
            ("成片".to_string(), vec!["图文编译".to_string()]),
        ];
        let 上游 = 上游闭包(&依赖, "成片");
        assert!(上游.contains(&"图文编译".to_string()));
        assert!(上游.contains(&"写母稿".to_string()), "闭包要一路走到底");
        assert!(!上游.contains(&"成片".to_string()), "起点自己不是上游");
        assert!(
            上游闭包(&依赖, "写母稿").is_empty(),
            "头一步没有上游"
        );
    }

    #[test]
    fn 计划摘要认的是内容() {
        // **改了依赖就是另一版计划**：摘要跟着变。
        let 甲: 依赖表 = vec![
            ("写母稿".to_string(), vec![]),
            ("图文编译".to_string(), vec!["写母稿".to_string()]),
        ];
        let 乙: 依赖表 = vec![
            ("写母稿".to_string(), vec![]),
            ("图文编译".to_string(), vec![]),
        ];
        assert_ne!(计划摘要(&甲), 计划摘要(&乙), "依赖改了摘要就变");

        // **同样的内容摘要一样**：同一版计划算两次得同一个值。
        assert_eq!(计划摘要(&甲), 计划摘要(&甲.clone()));
    }
}
