//! 技能工作流解析的测试。
//!
//! 技能的工作流写着两件事：这个技能服务哪些任务类型，
//! 以及每个任务类型下按什么顺序调哪些工具。
//! 执行上下文固定的是技能**版本**，所以工作流跟着版本走
//! （`docs/kernel.md` §13.4）。

use vp_agent_runtime::plan::{SkillWorkflow, TaskPlan};

#[test]
fn 工作流能解析出服务哪些任务类型() {
    let 工作流 = SkillWorkflow::parse(
        r#"{"task_types": ["article", "script"], "steps": [{"name": "写", "tool": "generate"}]}"#,
    )
    .expect("解析应当成功");

    assert_eq!(
        工作流.task_types,
        vec!["article".to_string(), "script".to_string()]
    );
    assert_eq!(工作流.steps.len(), 1);
}

#[test]
fn 工作流缺任务类型就是空列表() {
    let 工作流 = SkillWorkflow::parse(r#"{"steps": [{"name": "写", "tool": "generate"}]}"#)
        .expect("解析应当成功");

    assert!(工作流.task_types.is_empty(), "没写任务类型就是哪儿都不服务");
}

#[test]
fn 工作流能变成任务计划() {
    let 计划 = TaskPlan::from_workflow(
        r#"{"steps": [{"name": "检索知识", "tool": "knowledge_search", "input": "{request}"}]}"#,
    )
    .expect("解析应当成功");

    assert_eq!(计划.steps.len(), 1);
    assert_eq!(计划.steps[0].name, "检索知识");
    assert_eq!(计划.steps[0].tool, "knowledge_search");
    assert_eq!(计划.steps[0].input, "{request}");
}

#[test]
fn 步骤没写输入就是空串() {
    let 计划 = TaskPlan::from_workflow(r#"{"steps": [{"name": "写", "tool": "generate"}]}"#)
        .expect("解析应当成功");

    assert_eq!(计划.steps[0].input, "");
}

#[test]
fn 坏工作流会报错而不是悄悄用空计划() {
    assert!(
        SkillWorkflow::parse("这不是 JSON").is_err(),
        "解析不了就要报错，不能当成没工作流"
    );
    assert!(
        TaskPlan::from_workflow(r#"{"steps": [{"name": "缺工具名"}]}"#).is_err(),
        "步骤没写调哪个工具就不能跑"
    );
}

#[test]
fn 工作流能说出自己服务不服务某个任务类型() {
    let 工作流 = SkillWorkflow::parse(
        r#"{"task_types": ["article"], "steps": [{"name": "写", "tool": "generate"}]}"#,
    )
    .expect("解析应当成功");

    assert!(工作流.服务("article"));
    assert!(!工作流.服务("chat"));
}
