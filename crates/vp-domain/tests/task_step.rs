//! 任务步骤与任务执行字段的契约测试。
//!
//! 对应 `docs/kernel.md` §2.6.2（任务执行要求）与 §2.6.3（任务恢复）：
//! 任务要记输入、当前步骤与错误；步骤要能按幂等性判断能否安全重来。

use chrono::Utc;
use vp_domain::task::{
    StepStatus, Task, TaskError, TaskStatus, TaskStep, TaskStepError,
};

fn 任务() -> Task {
    Task::new("v-people-growdu", "t-1", "chat").expect("任务参数应当合法")
}

fn 步骤() -> TaskStep {
    TaskStep::new("t-1", "step-1", 0, "检索知识").expect("步骤参数应当合法")
}

#[test]
fn 任务可以带输入当前步骤与错误() {
    let mut task = 任务();

    task.set_input("用户问：逻辑解码怎么用");
    task.set_current_step(2).expect("步骤序号应当合法");
    task.record_error("模型调用超时");

    assert_eq!(task.input.as_deref(), Some("用户问：逻辑解码怎么用"));
    assert_eq!(task.current_step, 2);
    assert_eq!(task.error.as_deref(), Some("模型调用超时"));
}

#[test]
fn 新任务没有输入也没有错误() {
    let task = 任务();
    assert_eq!(task.input, None);
    assert_eq!(task.error, None);
    assert_eq!(task.current_step, 0);
}

#[test]
fn 当前步骤不能是负数() {
    let mut task = 任务();
    assert!(task.set_current_step(-1).is_err());
    assert_eq!(task.current_step, 0, "非法赋值不应改动原值");
}

#[test]
fn 任务类型不能为空() {
    assert_eq!(
        Task::new("p-1", "t-1", "  ").unwrap_err(),
        TaskError::EmptyTaskType
    );
}

#[test]
fn 步骤状态可以按字符串往返() {
    for status in StepStatus::all() {
        assert_eq!(StepStatus::parse(status.as_str()).unwrap(), status);
    }
    assert!(StepStatus::parse("不存在的状态").is_err());
}

#[test]
fn 步骤状态标识互不重复() {
    let mut seen = std::collections::BTreeSet::new();
    for status in StepStatus::all() {
        assert!(seen.insert(status.as_str()), "{} 标识重复", status.as_str());
    }
}

#[test]
fn 步骤从待执行开始() {
    let step = 步骤();
    assert_eq!(step.status, StepStatus::Pending);
    assert_eq!(step.started_at, None);
    assert_eq!(step.finished_at, None);
}

#[test]
fn 步骤可以开始并留下开始时间() {
    let mut step = 步骤();
    step.start().expect("步骤应当可以开始");
    assert_eq!(step.status, StepStatus::Running);
    assert!(step.started_at.is_some());
}

#[test]
fn 步骤完成后记下输出与结束时间() {
    let mut step = 步骤();
    step.start().expect("步骤应当可以开始");
    step.complete("检索到 3 条知识").expect("步骤应当可以完成");

    assert_eq!(step.status, StepStatus::Completed);
    assert_eq!(step.output.as_deref(), Some("检索到 3 条知识"));
    assert!(step.finished_at.is_some());
}

#[test]
fn 步骤失败记下错误且可以重来() {
    let mut step = 步骤();
    step.start().expect("步骤应当可以开始");
    step.fail("工具超时").expect("步骤应当可以失败");

    assert_eq!(step.status, StepStatus::Failed);
    assert_eq!(step.error.as_deref(), Some("工具超时"));

    step.start().expect("失败步骤应当可以重试");
    assert_eq!(step.status, StepStatus::Running);
}

#[test]
fn 完成的步骤不能再重来() {
    let mut step = 步骤();
    step.start().expect("步骤应当可以开始");
    step.complete("完成").expect("步骤应当可以完成");

    assert!(step.start().is_err());
    assert_eq!(step.status, StepStatus::Completed);
}

#[test]
fn 跳过的步骤是终态() {
    let mut step = 步骤();
    step.skip().expect("步骤应当可以跳过");
    assert_eq!(step.status, StepStatus::Skipped);
    assert!(step.start().is_err());
}

#[test]
fn 步骤不能为空名() {
    assert_eq!(
        TaskStep::new("t-1", "step-1", 0, "  ").unwrap_err(),
        TaskStepError::EmptyName
    );
}

#[test]
fn 步骤序号不能为负() {
    assert_eq!(
        TaskStep::new("t-1", "step-1", -1, "检索").unwrap_err(),
        TaskStepError::NegativeSeq
    );
}

#[test]
fn 有幂等键的步骤说明它可以安全重来() {
    let mut step = 步骤();
    assert!(!step.has_idempotency_key());
    step.set_idempotency_key("search:逻辑解码");
    assert!(step.has_idempotency_key());
}

#[test]
fn 步骤可以序列化往返() {
    let mut step = 步骤();
    step.start().expect("步骤应当可以开始");
    step.complete("输出").expect("步骤应当可以完成");

    let json = serde_json::to_string(&step).expect("步骤应当可以序列化");
    let 读回: TaskStep = serde_json::from_str(&json).expect("步骤应当可以反序列化");
    assert_eq!(读回, step);
}

#[test]
fn 未结束的状态都需要在启动时扫描恢复() {
    let 需要恢复 = [
        TaskStatus::Created,
        TaskStatus::Validating,
        TaskStatus::Pending,
        TaskStatus::Running,
        TaskStatus::WaitingTool,
        TaskStatus::Reviewing,
        TaskStatus::Paused,
        TaskStatus::Failed,
    ];
    for status in TaskStatus::all() {
        assert_eq!(
            status.is_recoverable(),
            需要恢复.contains(&status),
            "{status:?} 的可恢复判定不对"
        );
    }
}

#[test]
fn 结束的状态不用恢复() {
    for status in [
        TaskStatus::Completed,
        TaskStatus::Cancelled,
        TaskStatus::Rejected,
        TaskStatus::Archived,
    ] {
        assert!(!status.is_recoverable(), "{status:?} 不该需要恢复");
    }
}

#[test]
fn 任务时间戳在流转中正确记账() {
    let mut task = 任务();
    task.transition_to(TaskStatus::Validating).unwrap();
    task.transition_to(TaskStatus::Pending).unwrap();
    task.transition_to(TaskStatus::Running).unwrap();

    assert!(task.started_at.is_some());
    assert_eq!(task.finished_at, None);
    assert!(task.created_at <= Utc::now());
}
