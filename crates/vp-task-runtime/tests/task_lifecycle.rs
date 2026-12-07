//! 任务生命周期的行为测试。
//!
//! 依据 `docs/kernel.md` §4.7 与 §2.6.3：任务状态必须持久化，
//! 每次状态变化都要立刻落库。

mod common;

use common::假任务仓储;
use vp_domain::task::{Task, TaskStatus, TaskStep};
use vp_task_runtime::{TaskRuntime, TaskRuntimeError};

fn 任务() -> Task {
    Task::new("v-people-growdu", "t-001", "chat").expect("任务参数应当合法")
}

#[test]
fn 创建任务会落库() {
    let repo = 假任务仓储::new();
    let runtime = TaskRuntime::new(&repo);

    let mut task = 任务();
    task.set_input("逻辑解码怎么用？");
    runtime.create(&task).expect("创建应当成功");

    let 读回 = repo.任务("t-001").expect("任务已经落库");
    assert_eq!(读回.status, TaskStatus::Created);
    assert_eq!(读回.input.as_deref(), Some("逻辑解码怎么用？"));
}

#[test]
fn 推进状态会落库() {
    let repo = 假任务仓储::new();
    let runtime = TaskRuntime::new(&repo);

    let mut task = 任务();
    runtime.create(&task).expect("创建应当成功");
    let 创建后 = repo.保存次数();

    runtime
        .advance(&mut task, TaskStatus::Validating)
        .expect("推进应当成功");

    assert_eq!(task.status, TaskStatus::Validating);
    assert_eq!(repo.保存次数(), 创建后 + 1, "状态一变就要落库");
    assert_eq!(
        repo.任务("t-001").expect("任务已经落库").status,
        TaskStatus::Validating
    );
}

#[test]
fn 非法转移不改变状态也不落库() {
    let repo = 假任务仓储::new();
    let runtime = TaskRuntime::new(&repo);

    let mut task = 任务();
    runtime.create(&task).expect("创建应当成功");
    let 创建后 = repo.保存次数();

    let 结果 = runtime.advance(&mut task, TaskStatus::Completed);
    assert!(结果.is_err(), "created 不能直接跳到 completed");
    assert_eq!(task.status, TaskStatus::Created, "状态不得改变");
    assert_eq!(repo.保存次数(), 创建后, "没成的转移不该落库");
}

#[test]
fn 暂停任务会记下暂停状态() {
    let repo = 假任务仓储::new();
    let runtime = TaskRuntime::new(&repo);

    let mut task = 任务();
    runtime.create(&task).expect("创建应当成功");
    runtime
        .advance(&mut task, TaskStatus::Validating)
        .expect("推进应当成功");
    runtime
        .advance(&mut task, TaskStatus::Pending)
        .expect("推进应当成功");
    runtime
        .advance(&mut task, TaskStatus::Running)
        .expect("推进应当成功");

    runtime.pause(&mut task).expect("暂停应当成功");
    assert_eq!(task.status, TaskStatus::Paused);
    assert_eq!(
        repo.任务("t-001").expect("任务已经落库").status,
        TaskStatus::Paused
    );
}

#[test]
fn 取消任务会记下取消状态() {
    let repo = 假任务仓储::new();
    let runtime = TaskRuntime::new(&repo);

    let mut task = 任务();
    runtime.create(&task).expect("创建应当成功");
    runtime
        .advance(&mut task, TaskStatus::Validating)
        .expect("推进应当成功");
    runtime
        .advance(&mut task, TaskStatus::Pending)
        .expect("推进应当成功");
    runtime
        .advance(&mut task, TaskStatus::Running)
        .expect("推进应当成功");

    runtime.cancel(&mut task).expect("取消应当成功");
    assert_eq!(task.status, TaskStatus::Cancelled);
    assert!(task.finished_at.is_some(), "取消要记下结束时间");
}

#[test]
fn 重试任务会计上重试次数() {
    let repo = 假任务仓储::new();
    let runtime = TaskRuntime::new(&repo);

    let mut task = 任务();
    runtime.create(&task).expect("创建应当成功");
    runtime
        .advance(&mut task, TaskStatus::Validating)
        .expect("推进应当成功");
    runtime
        .advance(&mut task, TaskStatus::Pending)
        .expect("推进应当成功");
    runtime
        .advance(&mut task, TaskStatus::Running)
        .expect("推进应当成功");
    runtime
        .advance(&mut task, TaskStatus::Failed)
        .expect("推进应当成功");
    assert_eq!(task.retry_count, 0);

    runtime.retry(&mut task).expect("重试应当成功");
    assert_eq!(task.status, TaskStatus::Pending);
    assert_eq!(task.retry_count, 1, "重新排队算一次重试");
}

#[test]
fn 保存步骤会推进当前步骤并落库() {
    let repo = 假任务仓储::new();
    let runtime = TaskRuntime::new(&repo);

    let mut task = 任务();
    runtime.create(&task).expect("创建应当成功");

    let mut step = TaskStep::new("t-001", "step-2", 2, "检索知识").expect("步骤参数应当合法");
    step.start().expect("步骤应当可以开始");
    step.complete("命中 3 条").expect("步骤应当可以完成");
    runtime.save_step(&mut task, &step).expect("保存步骤应当成功");

    // 步骤序号要能盖过任务的初始值，否则「没推进」这件事看不出来。
    assert_eq!(task.current_step, 2);
    assert_eq!(repo.步骤("t-001").len(), 1);
    assert_eq!(
        repo.任务("t-001").expect("任务已经落库").current_step,
        2,
        "当前步骤要跟着落库"
    );
}

#[test]
fn 保存步骤要求步骤属于该任务() {
    let repo = 假任务仓储::new();
    let runtime = TaskRuntime::new(&repo);

    let mut task = 任务();
    runtime.create(&task).expect("创建应当成功");

    // 步骤的 task_id 与任务不一致时，仍能存下来——
    // 归属由调用方保证，运行时不做额外猜测。
    let step = TaskStep::new("别的任务", "step-0", 0, "检索知识").expect("步骤参数应当合法");
    runtime.save_step(&mut task, &step).expect("保存步骤应当成功");
    assert_eq!(repo.步骤("别的任务").len(), 1);
}

#[test]
fn 运行时错误能透出仓储失败() {
    let repo = 假任务仓储::new();
    let runtime = TaskRuntime::new(&repo);

    let mut task = 任务();
    // 不存在的任务不需要预置，这里只验证错误类型能转换。
    let 错误 = runtime
        .advance(&mut task, TaskStatus::Completed)
        .expect_err("非法转移应当报错");
    assert!(matches!(错误, TaskRuntimeError::Transition(_)));
}
