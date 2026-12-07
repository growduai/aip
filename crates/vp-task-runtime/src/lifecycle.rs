//! 任务生命周期。
//!
//! 依据 `docs/kernel.md` §4.7：任务运行时负责创建与调度任务、维护 12 态状态机、
//! 管理步骤、任务持久化、取消、暂停与重试。
//!
//! 每次状态变化都要立刻落库：任务执行状态必须持久化，
//! 不能只依赖 Rust Worker 的内存状态（`docs/kernel.md` §2.6.3）。

use vp_domain::ports::{RepositoryError, TaskRepository};
use vp_domain::task::{Task, TaskError, TaskStatus, TaskStep, TaskStepError, TaskTransitionError};

/// 任务运行时错误。
#[derive(Debug, thiserror::Error)]
pub enum TaskRuntimeError {
    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    #[error("任务状态转移不合法：{0}")]
    Transition(#[from] TaskTransitionError),

    #[error("任务步骤操作不合法：{0}")]
    Step(#[from] TaskStepError),

    #[error("任务操作不合法：{0}")]
    Task(#[from] TaskError),
}

/// 任务运行时。
///
/// 只认仓储接口：换成任何实现都应当能工作。
pub struct TaskRuntime<'a> {
    repo: &'a dyn TaskRepository,
}

impl<'a> TaskRuntime<'a> {
    /// 绑定一个任务仓储。
    pub fn new(repo: &'a dyn TaskRepository) -> Self {
        Self { repo }
    }

    /// 创建任务并落库。
    pub fn create(&self, task: &Task) -> Result<(), TaskRuntimeError> {
        self.repo.save_task(task)?;
        Ok(())
    }

    /// 把任务推进到下一个状态并落库。
    ///
    /// 非法转移会被拒绝，任务状态保持原样，也不会落库。
    pub fn advance(
        &self,
        task: &mut Task,
        next: TaskStatus,
    ) -> Result<(), TaskRuntimeError> {
        task.transition_to(next)?;
        self.repo.save_task(task)?;
        Ok(())
    }

    /// 暂停任务。
    pub fn pause(&self, task: &mut Task) -> Result<(), TaskRuntimeError> {
        self.advance(task, TaskStatus::Paused)
    }

    /// 取消任务。
    pub fn cancel(&self, task: &mut Task) -> Result<(), TaskRuntimeError> {
        self.advance(task, TaskStatus::Cancelled)
    }

    /// 重试任务：失败或暂停的任务回到排队状态。
    ///
    /// 重试次数由状态机记账（重新排队时加一），这里不另外维护计数。
    pub fn retry(&self, task: &mut Task) -> Result<(), TaskRuntimeError> {
        self.advance(task, TaskStatus::Pending)
    }

    /// 进入校验：新建的任务先要过一遍合法性检查。
    pub fn 开始校验(&self, task: &mut Task) -> Result<(), TaskRuntimeError> {
        self.advance(task, TaskStatus::Validating)
    }

    /// 校验不通过：任务被判为不合法，直接结束。
    ///
    /// 终态，不再归档（`docs/kernel.md` §2.6.1）。
    pub fn 校验不通过(&self, task: &mut Task) -> Result<(), TaskRuntimeError> {
        self.advance(task, TaskStatus::Rejected)
    }

    /// 等待外部工具：这一步要等外面的东西回来。
    pub fn 等待工具(&self, task: &mut Task) -> Result<(), TaskRuntimeError> {
        self.advance(task, TaskStatus::WaitingTool)
    }

    /// 工具回来了：接着跑。
    pub fn 工具已返回(&self, task: &mut Task) -> Result<(), TaskRuntimeError> {
        self.advance(task, TaskStatus::Running)
    }

    /// 提交复核：跑完了，但要过一遍复核才算完。
    pub fn 提交复核(&self, task: &mut Task) -> Result<(), TaskRuntimeError> {
        self.advance(task, TaskStatus::Reviewing)
    }

    /// 复核不通过：需要修订，回到运行中。
    ///
    /// 回到 `running` 而不是直接失败：修订就是再跑一遍。
    pub fn 需要修订(&self, task: &mut Task) -> Result<(), TaskRuntimeError> {
        self.advance(task, TaskStatus::Running)
    }

    /// 复核通过：任务完成。
    pub fn 复核通过(&self, task: &mut Task) -> Result<(), TaskRuntimeError> {
        self.advance(task, TaskStatus::Completed)
    }

    /// 归档：完成或取消的任务收进归档。
    ///
    /// `rejected` 是终态，不进归档（`docs/kernel.md` §2.6.1）。
    pub fn 归档(&self, task: &mut Task) -> Result<(), TaskRuntimeError> {
        self.advance(task, TaskStatus::Archived)
    }

    /// 保存任务步骤并推进任务的当前步骤。
    ///
    /// 步骤先落库，任务后落库：中途崩溃时步骤已经记下来了，
    /// 恢复时不会把做过的步骤当成没做。
    pub fn save_step(&self, task: &mut Task, step: &TaskStep) -> Result<(), TaskRuntimeError> {
        self.repo.save_step(step)?;
        task.set_current_step(step.seq)?;
        self.repo.save_task(task)?;
        Ok(())
    }
}
