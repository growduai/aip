//! 任务恢复决策的行为测试。
//!
//! 依据 `docs/kernel.md` §2.6.3：恢复时必须根据任务步骤的**幂等性**决定
//! 是继续、重试还是要求人工处理，不能盲目重复执行所有步骤。

mod common;

use common::假任务仓储;
use vp_domain::ports::TaskRepository;
use vp_domain::task::{StepStatus, Task, TaskStatus, TaskStep};
use vp_task_runtime::{decide_recovery, scan_recoverable, RecoveryDecision};

fn 运行中的任务() -> Task {
    let mut task = Task::new("v-people-growdu", "t-001", "chat").expect("任务参数应当合法");
    task.transition_to(TaskStatus::Validating).unwrap();
    task.transition_to(TaskStatus::Pending).unwrap();
    task.transition_to(TaskStatus::Running).unwrap();
    task
}

fn 步骤(seq: i64, status: StepStatus, 幂等键: Option<&str>) -> TaskStep {
    命名步骤(seq, "检索知识", status, 幂等键)
}

/// 一条**指定名字**的步骤行：并行分支的每步各有各的名字，
/// 「当前那一步」不止一个，决策得看全部没做完的分支。
fn 命名步骤(seq: i64, 名字: &str, status: StepStatus, 幂等键: Option<&str>) -> TaskStep {
    let mut step = TaskStep::new("t-001", format!("step-{seq}"), seq, 名字)
        .expect("步骤参数应当合法");
    if let Some(键) = 幂等键 {
        step.set_idempotency_key(键);
    }
    match status {
        StepStatus::Pending => {}
        StepStatus::Running => {
            step.start().unwrap();
        }
        StepStatus::Completed => {
            step.start().unwrap();
            step.complete("输出").unwrap();
        }
        StepStatus::Failed => {
            step.start().unwrap();
            step.fail("超时").unwrap();
        }
        StepStatus::Skipped => {
            step.skip().unwrap();
        }
        StepStatus::Invalidated => {
            step.invalidate().unwrap();
        }
    }
    step
}

#[test]
fn 已结束的任务不需要恢复() {
    let mut task = 运行中的任务();
    task.transition_to(TaskStatus::Completed).unwrap();

    let decision = decide_recovery(&task, &[]);
    assert_eq!(decision, RecoveryDecision::Finished);
}

#[test]
fn 没有步骤时从当前步骤继续() {
    let task = 运行中的任务();

    let decision = decide_recovery(&task, &[]);
    assert_eq!(
        decision,
        RecoveryDecision::Resume {
            task_id: "t-001".into(),
            next_step: 0,
        }
    );
}

#[test]
fn 完成的步骤之后从下一步继续() {
    let mut task = 运行中的任务();
    task.set_current_step(0).unwrap();

    let decision = decide_recovery(&task, &[步骤(0, StepStatus::Completed, None)]);
    assert_eq!(
        decision,
        RecoveryDecision::Resume {
            task_id: "t-001".into(),
            next_step: 1,
        },
        "做完的步骤不该重跑"
    );
}

#[test]
fn 跳过的步骤之后从下一步继续() {
    let mut task = 运行中的任务();
    task.set_current_step(0).unwrap();

    let decision = decide_recovery(&task, &[步骤(0, StepStatus::Skipped, None)]);
    assert_eq!(
        decision,
        RecoveryDecision::Resume {
            task_id: "t-001".into(),
            next_step: 1,
        }
    );
}

#[test]
fn 待执行的步骤从该步继续() {
    let mut task = 运行中的任务();
    task.set_current_step(0).unwrap();

    let decision = decide_recovery(&task, &[步骤(0, StepStatus::Pending, None)]);
    assert_eq!(
        decision,
        RecoveryDecision::Resume {
            task_id: "t-001".into(),
            next_step: 0,
        }
    );
}

#[test]
fn 失败的步骤要重试() {
    let mut task = 运行中的任务();
    task.set_current_step(0).unwrap();

    let decision = decide_recovery(&task, &[步骤(0, StepStatus::Failed, None)]);
    assert_eq!(
        decision,
        RecoveryDecision::Retry {
            task_id: "t-001".into(),
            step_id: "step-0".into(),
            step_seq: 0,
        },
        "失败意味着这一步没做完，可以重来"
    );
}

#[test]
fn 执行中且有幂等键的步骤要重试() {
    let mut task = 运行中的任务();
    task.set_current_step(0).unwrap();

    let decision = decide_recovery(
        &task,
        &[步骤(0, StepStatus::Running, Some("search:逻辑解码"))],
    );
    assert_eq!(
        decision,
        RecoveryDecision::Retry {
            task_id: "t-001".into(),
            step_id: "step-0".into(),
            step_seq: 0,
        }
    );
}

#[test]
fn 执行中的对外提交步骤不自动重发() {
    let mut task = 运行中的任务();
    task.set_current_step(0).unwrap();

    // 对外提交的键停在「执行中」＝请求可能已经出去了。
    // 它有键，但那个键记的是「尝试过」——重试就是再发一遍。
    let 键 = TaskStep::外部提交键("wechat.draft", "abc");
    let decision = decide_recovery(&task, &[步骤(0, StepStatus::Running, Some(&键))]);
    match decision {
        RecoveryDecision::ExternalUnknown { reason, .. } => {
            assert!(!reason.is_empty(), "要说清先去核实、别直接重发");
            assert!(
                reason.contains("核实") && reason.contains("重新确认"),
                "原因要指到「先核实再重发」上，实际是：{reason}"
            );
        }
        other => panic!("对外提交的结果未知不该自动重试，实际是 {other:?}"),
    }
}

#[test]
fn 对外提交的步骤失败了仍然可以重试() {
    let mut task = 运行中的任务();
    task.set_current_step(0).unwrap();

    // 通道的契约是「失败＝没发出去」（取令牌、本地核验这类
    // 碰网络之前的错），所以失败不是结果未知，照常可重试。
    let 键 = TaskStep::外部提交键("wechat.draft", "abc");
    let decision = decide_recovery(&task, &[步骤(0, StepStatus::Failed, Some(&键))]);
    assert_eq!(
        decision,
        RecoveryDecision::Retry {
            task_id: "t-001".into(),
            step_id: "step-0".into(),
            step_seq: 0,
        }
    );
}

#[test]
fn 执行中且没有幂等键的步骤要人工处理() {
    let mut task = 运行中的任务();
    task.set_current_step(0).unwrap();

    let decision = decide_recovery(&task, &[步骤(0, StepStatus::Running, None)]);
    match decision {
        RecoveryDecision::NeedsHuman {
            task_id,
            step_id,
            step_seq,
            reason,
        } => {
            assert_eq!(task_id, "t-001");
            assert_eq!(step_id, "step-0");
            assert_eq!(step_seq, 0);
            assert!(!reason.is_empty(), "要说清楚为什么不能自动重跑");
        }
        other => panic!("应当要求人工处理，实际是 {other:?}"),
    }
}

#[test]
fn 找不到当前步骤时退回最后一步() {
    let mut task = 运行中的任务();
    // current_step 指向一个不存在的步骤。
    task.set_current_step(7).unwrap();

    let decision = decide_recovery(&task, &[步骤(0, StepStatus::Completed, None)]);
    assert_eq!(
        decision,
        RecoveryDecision::Resume {
            task_id: "t-001".into(),
            next_step: 1,
        }
    );
}

#[test]
fn 已失效的步骤要人工处理() {
    // **输入换过了，上一版不算数**：机器不替人拍板，
    // 要重跑它得先有人确认（`docs/kernel.md` §2.6.3）。
    let mut task = 运行中的任务();
    task.set_current_step(0).unwrap();

    let decision = decide_recovery(&task, &[步骤(0, StepStatus::Invalidated, None)]);
    match decision {
        RecoveryDecision::NeedsHuman { reason, .. } => {
            assert!(!reason.is_empty(), "要说清楚为什么不能自动重跑");
            assert!(
                reason.contains("输入"),
                "原因要指到「输入换过了」上，实际是：{reason}"
            );
        }
        other => panic!("已失效的步骤应当要求人工处理，实际是 {other:?}"),
    }
}

#[test]
fn 失效的行不参与恢复判断() {
    // **只认没失效的行**：同一个步骤有两行——上一行失效了、
    // 这一行做完了。恢复看的是做完的那一行，不看失效的那一行。
    let mut task = 运行中的任务();
    task.set_current_step(0).unwrap();

    let 旧行 = 步骤(0, StepStatus::Invalidated, None);
    let mut 新行 = 步骤(1, StepStatus::Completed, None);
    新行.set_attempt(2);

    let decision = decide_recovery(&task, &[旧行, 新行]);
    assert_eq!(
        decision,
        RecoveryDecision::Resume {
            task_id: "t-001".into(),
            next_step: 2,
        },
        "失效的那一行不算做过：从做完的那一行接着走"
    );
}

#[test]
fn 扫描只找可恢复的任务() {
    let repo = 假任务仓储::new();

    let 未完成 = 运行中的任务();
    repo.save_task(&未完成).unwrap();

    let mut 已完成 = 运行中的任务();
    已完成.task_id = "t-002".into();
    已完成.transition_to(TaskStatus::Completed).unwrap();
    repo.save_task(&已完成).unwrap();

    let 扫描 = scan_recoverable(&repo, "v-people-growdu").expect("扫描应当成功");
    assert_eq!(扫描.len(), 1, "已结束的任务不参与恢复");
    assert_eq!(扫描[0].0.task_id, "t-001");
}

#[test]
fn 扫描给出每个任务的恢复决策() {
    let repo = 假任务仓储::new();

    let mut task = 运行中的任务();
    task.set_current_step(0).unwrap();
    repo.save_task(&task).unwrap();

    let mut step = 步骤(0, StepStatus::Running, None);
    step.task_id = "t-001".into();
    repo.save_step(&step).unwrap();

    let 扫描 = scan_recoverable(&repo, "v-people-growdu").expect("扫描应当成功");
    assert_eq!(扫描.len(), 1);
    assert!(
        matches!(扫描[0].1, RecoveryDecision::NeedsHuman { .. }),
        "没有幂等键的执行中步骤应当要求人工处理"
    );
}

#[test]
fn 扫描只看当前数字人的任务() {
    let repo = 假任务仓储::new();

    let task = 运行中的任务();
    repo.save_task(&task).unwrap();

    let mut 别人的 = Task::new("v-people-别人", "t-other", "chat").expect("任务参数应当合法");
    别人的
        .transition_to(TaskStatus::Validating)
        .unwrap();
    别人的.transition_to(TaskStatus::Pending).unwrap();
    别人的.transition_to(TaskStatus::Running).unwrap();
    repo.save_task(&别人的).unwrap();

    let 扫描 = scan_recoverable(&repo, "v-people-growdu").expect("扫描应当成功");
    assert_eq!(扫描.len(), 1);
    assert_eq!(扫描[0].0.task_id, "t-001");
}

// ── 并行分支：恢复决策看全部没做完的分支，安全优先 ────────────────────

#[test]
fn 并行分支停在执行中没键的照样要人工处理() {
    // **这是旧判据的盲区**：只看「当前那一步」（按 seq 挑最大）的话，
    // 那条没键的分支会被排在前面的待执行行盖过去，机器就接着跑了。
    let mut task = 运行中的任务();
    task.set_current_step(1).unwrap();

    let steps = vec![
        命名步骤(0, "画封面", StepStatus::Running, None),
        命名步骤(1, "写正文", StepStatus::Pending, None),
    ];
    match decide_recovery(&task, &steps) {
        RecoveryDecision::NeedsHuman { step_seq, reason, .. } => {
            assert_eq!(step_seq, 0, "挡人的是那条没键的分支");
            assert!(reason.contains("幂等键"), "{reason}");
        }
        other => panic!("没键的执行中分支要人工处理，实际是 {other:?}"),
    }
}

#[test]
fn 并行分支里对外提交的结果未知压过别的分支() {
    // 另一条分支已经完成也不行：结果未知的那条没核实之前，
    // 机器不许动这个任务。
    let mut task = 运行中的任务();
    task.set_current_step(1).unwrap();

    let 键 = TaskStep::外部提交键("wechat.draft", "abc");
    let steps = vec![
        命名步骤(0, "发草稿", StepStatus::Running, Some(&键)),
        命名步骤(1, "写正文", StepStatus::Completed, None),
    ];
    match decide_recovery(&task, &steps) {
        RecoveryDecision::ExternalUnknown { step_seq, .. } => assert_eq!(step_seq, 0),
        other => panic!("结果未知不该被完成的分支盖过去，实际是 {other:?}"),
    }
}

#[test]
fn 并行分支一条失败另一条完成了要重试失败那条() {
    let mut task = 运行中的任务();
    task.set_current_step(1).unwrap();

    let steps = vec![
        命名步骤(0, "画封面", StepStatus::Failed, None),
        命名步骤(1, "写正文", StepStatus::Completed, None),
    ];
    assert_eq!(
        decide_recovery(&task, &steps),
        RecoveryDecision::Retry {
            task_id: "t-001".into(),
            step_id: "step-0".into(),
            step_seq: 0,
        }
    );
}

#[test]
fn 并行分支多条失败取序号最小的那条重试() {
    // **结论不随扫描顺序漂**：两条都可重试，取 seq 最小的，说得出是哪条。
    let mut task = 运行中的任务();
    task.set_current_step(1).unwrap();

    let steps = vec![
        命名步骤(0, "画封面", StepStatus::Failed, None),
        命名步骤(1, "写正文", StepStatus::Failed, None),
    ];
    match decide_recovery(&task, &steps) {
        RecoveryDecision::Retry { step_seq, .. } => assert_eq!(step_seq, 0),
        other => panic!("该重试最早失败的那条，实际是 {other:?}"),
    }
}

#[test]
fn 并行分支下别的步骤只剩已失效的行也要人工处理() {
    // **逐个名字看**：写正文已完成、画封面只剩已失效的行——
    // 画封面的输入换过了、结果没跟着重跑，机器不替人拍板。
    let mut task = 运行中的任务();
    task.set_current_step(1).unwrap();

    let steps = vec![
        命名步骤(0, "画封面", StepStatus::Invalidated, None),
        命名步骤(1, "写正文", StepStatus::Completed, None),
    ];
    match decide_recovery(&task, &steps) {
        RecoveryDecision::NeedsHuman { step_id, reason, .. } => {
            assert_eq!(step_id, "step-0");
            assert!(reason.contains("换过了"), "{reason}");
        }
        other => panic!("只剩已失效的行该要人工处理，实际是 {other:?}"),
    }
}

#[test]
fn 并行分支只待执行的从最早那条接着跑() {
    let mut task = 运行中的任务();
    task.set_current_step(1).unwrap();

    let steps = vec![
        命名步骤(0, "画封面", StepStatus::Pending, None),
        命名步骤(1, "写正文", StepStatus::Pending, None),
    ];
    assert_eq!(
        decide_recovery(&task, &steps),
        RecoveryDecision::Resume {
            task_id: "t-001".into(),
            next_step: 0,
        }
    );
}
