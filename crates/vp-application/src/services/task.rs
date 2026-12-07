//! 任务编排服务。
//!
//! 依据 `docs/ui.md` §4.6.4：任务列表要能查看详情、暂停、继续、取消、重试、
//! 删除任务记录；启动时还要能扫描出未完成的任务并给出恢复决策
//! （`docs/kernel.md` §2.6.3）。

use vp_domain::ports::{RepositoryError, TaskRepository};
use vp_domain::task::{Task, TaskContextSnapshot, TaskStatus, TaskStep, 任务命中};
use vp_task_runtime::recovery::{decide_recovery, scan_recoverable, RecoveryDecision};
use vp_task_runtime::lifecycle::TaskRuntime;

/// 任务编排错误。
#[derive(Debug, thiserror::Error)]
pub enum TaskServiceError {
    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    #[error("找不到任务：{0}")]
    NotFound(String),

    #[error("状态转移不合法：{0}")]
    Transition(#[from] vp_domain::task::TaskTransitionError),

    #[error("任务运行时错误：{0}")]
    Runtime(#[from] vp_task_runtime::TaskRuntimeError),
}

/// 任务详情。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskDetail {
    pub task: Task,
    /// 任务步骤，按步骤序号排列。
    pub steps: Vec<TaskStep>,
    /// 执行上下文快照。
    pub context: Option<TaskContextSnapshot>,
}

/// 一个任务的恢复决策。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPlan {
    pub task: Task,
    pub decision: RecoveryDecision,
}

/// 任务编排服务。
pub struct TaskService<'a> {
    tasks: &'a dyn TaskRepository,
}

impl<'a> TaskService<'a> {
    pub fn new(tasks: &'a dyn TaskRepository) -> Self {
        Self { tasks }
    }

    /// 列出某个数字人的任务。状态列表为空表示全部。
    pub fn list(
        &self,
        person_id: &str,
        statuses: &[TaskStatus],
    ) -> Result<Vec<Task>, TaskServiceError> {
        Ok(self.tasks.list_tasks(person_id, statuses)?)
    }

    /// 按技能反查：这个技能跑过哪些任务。
    ///
    /// 口径在仓储那一层定死了（`docs/kernel.md` §7.6）：技能出现在
    /// 执行上下文里就算它跑过这个任务。
    pub fn 按技能查(
        &self,
        person_id: &str,
        skill_id: &str,
    ) -> Result<Vec<任务命中>, TaskServiceError> {
        Ok(self.tasks.list_tasks_by_skill(person_id, skill_id)?)
    }

    /// 按工具反查：这个工具出现在哪些任务里。
    ///
    /// 两个来源都算：执行上下文登记过（计划用它），或者某一步真的
    /// 调过它（真的调了它）。命中的记录会说清是哪一种。
    pub fn 按工具查(
        &self,
        person_id: &str,
        tool_id: &str,
    ) -> Result<Vec<任务命中>, TaskServiceError> {
        Ok(self.tasks.list_tasks_by_tool(person_id, tool_id)?)
    }

    /// 任务详情：主记录、步骤与执行上下文。
    pub fn detail(&self, task_id: &str) -> Result<TaskDetail, TaskServiceError> {
        let task = self.load(task_id)?;
        let steps = self.tasks.list_steps(task_id)?;
        let context = self.tasks.load_context(task_id)?;
        Ok(TaskDetail {
            task,
            steps,
            context,
        })
    }

    /// 暂停任务。
    pub fn pause(&self, task_id: &str) -> Result<Task, TaskServiceError> {
        let mut task = self.load(task_id)?;
        let runtime = TaskRuntime::new(self.tasks);
        runtime.pause(&mut task)?;
        Ok(task)
    }

    /// 继续任务：暂停的任务回到排队状态。
    pub fn resume(&self, task_id: &str) -> Result<Task, TaskServiceError> {
        let mut task = self.load(task_id)?;
        let runtime = TaskRuntime::new(self.tasks);
        runtime.advance(&mut task, TaskStatus::Pending)?;
        Ok(task)
    }

    /// 取消任务。
    pub fn cancel(&self, task_id: &str) -> Result<Task, TaskServiceError> {
        let mut task = self.load(task_id)?;
        let runtime = TaskRuntime::new(self.tasks);
        runtime.cancel(&mut task)?;
        Ok(task)
    }

    /// 重试任务：失败的任务回到排队状态。
    pub fn retry(&self, task_id: &str) -> Result<Task, TaskServiceError> {
        let mut task = self.load(task_id)?;
        let runtime = TaskRuntime::new(self.tasks);
        runtime.retry(&mut task)?;
        Ok(task)
    }

    /// 删除任务记录。产物与消息只是解绑，不会被删掉。
    pub fn delete(&self, task_id: &str) -> Result<(), TaskServiceError> {
        self.load(task_id)?;
        self.tasks.delete_task(task_id)?;
        Ok(())
    }

    /// 扫描未完成的任务，给出每个任务的恢复决策。
    pub fn recover(&self, person_id: &str) -> Result<Vec<RecoveryPlan>, TaskServiceError> {
        let scanned = scan_recoverable(self.tasks, person_id)?;
        Ok(scanned
            .into_iter()
            .map(|(task, decision)| RecoveryPlan { task, decision })
            .collect())
    }

    /// 判断某个任务该怎么恢复。
    pub fn decide(&self, task_id: &str) -> Result<RecoveryDecision, TaskServiceError> {
        let task = self.load(task_id)?;
        let steps = self.tasks.list_steps(task_id)?;
        Ok(decide_recovery(&task, &steps))
    }

    /// 读回任务，不存在就报错。
    fn load(&self, task_id: &str) -> Result<Task, TaskServiceError> {
        self.tasks
            .load_task(task_id)?
            .ok_or_else(|| TaskServiceError::NotFound(task_id.to_string()))
    }
}
