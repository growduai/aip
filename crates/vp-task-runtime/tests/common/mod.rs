//! 任务运行时的测试替身。
//!
//! 这里刻意不依赖任何存储实现：任务运行时只认 `vp_domain::ports` 里的
//! 仓储接口，换成任何实现都应当能工作。

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::BTreeMap;

use vp_domain::ports::{RepositoryError, TaskRepository};
use vp_domain::task::{Task, TaskContextSnapshot, TaskStatus, TaskStep};

/// 内存任务仓储。
pub struct 假任务仓储 {
    任务: RefCell<BTreeMap<String, Task>>,
    步骤: RefCell<BTreeMap<String, Vec<TaskStep>>>,
    上下文: RefCell<BTreeMap<String, TaskContextSnapshot>>,
    /// 保存次数，用来断言「状态一变就落库」。
    保存次数: RefCell<usize>,
}

impl 假任务仓储 {
    pub fn new() -> Self {
        Self {
            任务: RefCell::new(BTreeMap::new()),
            步骤: RefCell::new(BTreeMap::new()),
            上下文: RefCell::new(BTreeMap::new()),
            保存次数: RefCell::new(0),
        }
    }

    /// 保存任务主记录的次数。
    pub fn 保存次数(&self) -> usize {
        *self.保存次数.borrow()
    }

    /// 读回任务主记录。
    pub fn 任务(&self, task_id: &str) -> Option<Task> {
        self.任务.borrow().get(task_id).cloned()
    }

    /// 读回某个任务的步骤。
    pub fn 步骤(&self, task_id: &str) -> Vec<TaskStep> {
        self.步骤.borrow().get(task_id).cloned().unwrap_or_default()
    }
}

impl Default for 假任务仓储 {
    fn default() -> Self {
        Self::new()
    }
}

impl TaskRepository for 假任务仓储 {
    fn save_task(&self, task: &Task) -> Result<(), RepositoryError> {
        *self.保存次数.borrow_mut() += 1;
        self.任务
            .borrow_mut()
            .insert(task.task_id.clone(), task.clone());
        Ok(())
    }

    fn load_task(&self, task_id: &str) -> Result<Option<Task>, RepositoryError> {
        Ok(self.任务.borrow().get(task_id).cloned())
    }

    fn delete_task(&self, task_id: &str) -> Result<(), RepositoryError> {
        self.任务.borrow_mut().remove(task_id);
        self.步骤.borrow_mut().remove(task_id);
        self.上下文.borrow_mut().remove(task_id);
        Ok(())
    }

    fn save_context(&self, snapshot: &TaskContextSnapshot) -> Result<(), RepositoryError> {
        self.上下文
            .borrow_mut()
            .insert(snapshot.task_id.clone(), snapshot.clone());
        Ok(())
    }

    fn load_context(&self, task_id: &str) -> Result<Option<TaskContextSnapshot>, RepositoryError> {
        Ok(self.上下文.borrow().get(task_id).cloned())
    }

    fn save_step(&self, step: &TaskStep) -> Result<(), RepositoryError> {
        let mut 全部 = self.步骤.borrow_mut();
        let 列表 = 全部.entry(step.task_id.clone()).or_default();
        match 列表.iter_mut().find(|s| s.step_id == step.step_id) {
            Some(已有) => *已有 = step.clone(),
            None => 列表.push(step.clone()),
        }
        列表.sort_by_key(|s| s.seq);
        Ok(())
    }

    fn list_steps(&self, task_id: &str) -> Result<Vec<TaskStep>, RepositoryError> {
        Ok(self.步骤.borrow().get(task_id).cloned().unwrap_or_default())
    }

    fn list_tasks(
        &self,
        person_id: &str,
        statuses: &[TaskStatus],
    ) -> Result<Vec<Task>, RepositoryError> {
        Ok(self
            .任务
            .borrow()
            .values()
            .filter(|t| t.person_id == person_id)
            .filter(|t| statuses.is_empty() || statuses.contains(&t.status))
            .cloned()
            .collect())
    }
}
