//! 任务生命周期状态机。
//!
//! 依据 `docs/kernel.md` §2.6.1：状态是跨层共享契约，数据库枚举、Worker 逻辑、
//! 前端状态标签、事件名必须一一对应。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 任务状态，共 12 个。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Created,
    Validating,
    Pending,
    Running,
    WaitingTool,
    Reviewing,
    Paused,
    Completed,
    Failed,
    Cancelled,
    Rejected,
    Archived,
}

/// 状态字符串解析失败。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("未知的任务状态：{0}")]
pub struct TaskStatusParseError(pub String);

impl TaskStatus {
    /// 全部状态。
    pub fn all() -> [TaskStatus; 12] {
        [
            TaskStatus::Created,
            TaskStatus::Validating,
            TaskStatus::Pending,
            TaskStatus::Running,
            TaskStatus::WaitingTool,
            TaskStatus::Reviewing,
            TaskStatus::Paused,
            TaskStatus::Completed,
            TaskStatus::Failed,
            TaskStatus::Cancelled,
            TaskStatus::Rejected,
            TaskStatus::Archived,
        ]
    }

    /// 状态的稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            TaskStatus::Created => "created",
            TaskStatus::Validating => "validating",
            TaskStatus::Pending => "pending",
            TaskStatus::Running => "running",
            TaskStatus::WaitingTool => "waiting_tool",
            TaskStatus::Reviewing => "reviewing",
            TaskStatus::Paused => "paused",
            TaskStatus::Completed => "completed",
            TaskStatus::Failed => "failed",
            TaskStatus::Cancelled => "cancelled",
            TaskStatus::Rejected => "rejected",
            TaskStatus::Archived => "archived",
        }
    }

    /// 解析状态字符串。
    ///
    /// 同时实现 `std::str::FromStr`，便于与标准库约定保持一致。
    pub fn parse(text: &str) -> Result<Self, TaskStatusParseError> {
        TaskStatus::all()
            .into_iter()
            .find(|s| s.as_str() == text)
            .ok_or_else(|| TaskStatusParseError(text.to_string()))
    }

    /// 是否为终态：此后不再有任何流转。
    pub fn is_terminal(&self) -> bool {
        matches!(self, TaskStatus::Rejected | TaskStatus::Archived)
    }

    /// 是否需要在启动时扫描恢复。
    ///
    /// 依据 `docs/kernel.md` §2.6.3：应用异常退出后要能识别尚未执行、
    /// 正在执行但未完成、以及失败等待重试的任务。已结束的任务不参与恢复。
    pub fn is_recoverable(&self) -> bool {
        matches!(
            self,
            TaskStatus::Created
                | TaskStatus::Validating
                | TaskStatus::Pending
                | TaskStatus::Running
                | TaskStatus::WaitingTool
                | TaskStatus::Reviewing
                | TaskStatus::Paused
                | TaskStatus::Failed
        )
    }

    /// 允许的后继状态。
    ///
    /// 依据 `docs/kernel.md` §2.6.1 的状态图。
    pub fn allowed_transitions(&self) -> &'static [TaskStatus] {
        use TaskStatus::*;
        match self {
            Created => &[Validating],
            Validating => &[Pending, Rejected],
            Pending => &[Running],
            Running => &[WaitingTool, Reviewing, Completed, Failed, Cancelled, Paused],
            WaitingTool => &[Running],
            Reviewing => &[Running, Completed],
            Paused => &[Pending],
            Failed => &[Pending],
            Completed => &[Archived],
            Cancelled => &[Archived],
            Rejected => &[],
            Archived => &[],
        }
    }
}

/// 非法状态转移。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("任务状态不能从 {from:?} 转移到 {to:?}")]
pub struct TaskTransitionError {
    pub from: TaskStatus,
    pub to: TaskStatus,
}

/// 任务创建参数错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TaskError {
    #[error("任务缺少 task_id")]
    EmptyTaskId,
    #[error("任务缺少 person_id")]
    EmptyPersonId,
    #[error("任务缺少 task_type")]
    EmptyTaskType,

    #[error("当前步骤序号不能为负")]
    NegativeStep,
}

impl std::str::FromStr for TaskStatus {
    type Err = TaskStatusParseError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        TaskStatus::parse(text)
    }
}

/// 任务主记录。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub person_id: String,
    pub task_id: String,
    pub task_type: String,
    pub status: TaskStatus,
    /// 任务输入：用户的原始请求。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    /// 当前执行到第几步。
    pub current_step: i64,
    /// 最近一次错误。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub retry_count: u32,
    pub created_at: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
    /// 用户选好的执行上下文选项。
    ///
    /// 依据 `docs/ui.md` §4.6.3：用户必须能看见并调整执行上下文。
    /// 选项跟着任务走，隔一会儿才跑或者重试时用的还是同一份选择。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_options: Option<crate::task::options::TaskExecutionOptions>,
    /// 计划审批：这条任务的计划批没批。
    ///
    /// **记的是「批的是哪一版」**：光记「批过了」不够——
    /// 计划改了以后，旧的那笔批批的其实是另一份计划
    /// （`docs/kernel.md` §2.6.4）。老任务没有审批。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_approval: Option<crate::task::plan::计划审批>,
}

impl Task {
    /// 创建处于 `created` 状态的任务。
    pub fn new(
        person_id: impl Into<String>,
        task_id: impl Into<String>,
        task_type: impl Into<String>,
    ) -> Result<Self, TaskError> {
        let person_id = person_id.into();
        let task_id = task_id.into();
        let task_type = task_type.into();
        if person_id.trim().is_empty() {
            return Err(TaskError::EmptyPersonId);
        }
        if task_id.trim().is_empty() {
            return Err(TaskError::EmptyTaskId);
        }
        if task_type.trim().is_empty() {
            return Err(TaskError::EmptyTaskType);
        }
        Ok(Self {
            person_id,
            task_id,
            task_type,
            status: TaskStatus::Created,
            input: None,
            current_step: 0,
            error: None,
            retry_count: 0,
            created_at: Utc::now(),
            started_at: None,
            finished_at: None,
            execution_options: None,
            plan_approval: None,
        })
    }

    /// 记录任务输入。
    pub fn set_input(&mut self, input: impl Into<String>) {
        self.input = Some(input.into());
    }

    /// 记录当前执行到第几步。
    pub fn set_current_step(&mut self, step: i64) -> Result<(), TaskError> {
        if step < 0 {
            return Err(TaskError::NegativeStep);
        }
        self.current_step = step;
        Ok(())
    }

    /// 记录最近一次错误。
    pub fn record_error(&mut self, error: impl Into<String>) {
        self.error = Some(error.into());
    }

    /// 推进到下一个状态。
    ///
    /// 非法转移会被拒绝并保持原状态不变；重试、开始与结束时间一并记账。
    pub fn transition_to(&mut self, next: TaskStatus) -> Result<(), TaskTransitionError> {
        if !self.status.allowed_transitions().contains(&next) {
            return Err(TaskTransitionError {
                from: self.status,
                to: next,
            });
        }

        let now = Utc::now();
        if next == TaskStatus::Running && self.started_at.is_none() {
            self.started_at = Some(now);
        }
        if next == TaskStatus::Pending && self.started_at.is_some() {
            // 已经启动过的任务被重新排队，说明这是一次重试。
            self.retry_count += 1;
        }
        if matches!(
            next,
            TaskStatus::Completed
                | TaskStatus::Failed
                | TaskStatus::Cancelled
                | TaskStatus::Rejected
                | TaskStatus::Archived
        ) {
            self.finished_at = Some(now);
        }

        self.status = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn 状态标识互不重复() {
        let mut seen = BTreeSet::new();
        for s in TaskStatus::all() {
            assert!(seen.insert(s.as_str()), "{} 标识重复", s.as_str());
        }
    }

    #[test]
    fn 每个状态都有明确的后继定义() {
        for s in TaskStatus::all() {
            // 允许的后继必须都是已知状态。
            for next in s.allowed_transitions() {
                assert!(
                    TaskStatus::all().contains(next),
                    "{s:?} 的后继 {next:?} 不是已知状态"
                );
            }
        }
    }

    #[test]
    fn 终态没有后继() {
        for s in TaskStatus::all() {
            if s.is_terminal() {
                assert!(
                    s.allowed_transitions().is_empty(),
                    "{s:?} 是终态却仍有后继 {:?}",
                    s.allowed_transitions()
                );
            }
        }
    }

    #[test]
    fn 转移不会改变已结束任务的状态() {
        let mut task = Task::new("p-1", "t-1", "chat").unwrap();
        task.transition_to(TaskStatus::Validating).unwrap();
        task.transition_to(TaskStatus::Rejected).unwrap();
        let before = task.clone();
        assert!(task.transition_to(TaskStatus::Pending).is_err());
        assert_eq!(task.status, before.status, "非法转移后状态不得改变");
    }

    #[test]
    fn 重复启动不会覆盖开始时间() {
        let mut task = Task::new("p-1", "t-1", "chat").unwrap();
        task.transition_to(TaskStatus::Validating).unwrap();
        task.transition_to(TaskStatus::Pending).unwrap();
        task.transition_to(TaskStatus::Running).unwrap();
        let first = task.started_at;
        task.transition_to(TaskStatus::WaitingTool).unwrap();
        task.transition_to(TaskStatus::Running).unwrap();
        assert_eq!(task.started_at, first, "开始时间只应记录首次进入运行");
    }

    #[test]
    fn 未知状态字符串被拒绝() {
        assert!("不存在的状态".parse::<TaskStatus>().is_err());
        assert!("".parse::<TaskStatus>().is_err());
    }
}
