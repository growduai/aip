//! 桌面端工具注册表命令的集成测试。
//!
//! 覆盖 `ui.md` §4.8 的「工具」模块：首次启动有内置工具、启停会被记住。

use v_people_desktop_lib::tool::{list_tools_of, toggle_tool_of};
use v_people_desktop_lib::AppState;

mod common;

/// 建一个状态。
fn 状态(root: &std::path::Path) -> AppState {
    common::状态(root)
}

#[test]
fn 首次启动就有内置工具() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 工具们 = list_tools_of(&state).expect("列工具");

    assert!(!工具们.is_empty(), "首次启动就该种下内置工具");
    assert!(
        工具们.iter().any(|工具| 工具.tool_id == "knowledge.search"),
        "知识检索该在注册表里：{工具们:?}"
    );
    let 那条 = 工具们
        .iter()
        .find(|工具| 工具.tool_id == "knowledge.search")
        .expect("知识检索在");
    assert!(那条.enabled, "内置工具默认是能用的");
    assert!(那条.permissions.contains("read"), "它要 read 权限：{那条:?}");
}

#[test]
fn 停用工具会记住() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 停用 = toggle_tool_of(&state, "knowledge.search", false).expect("停用工具");
    assert!(!停用.enabled, "停用后 enabled 要为假");

    let 再列 = list_tools_of(&state).expect("列工具");
    let 那条 = 再列
        .iter()
        .find(|工具| 工具.tool_id == "knowledge.search")
        .expect("工具还在");
    assert!(!那条.enabled, "停用要记住了，不能重启就回来");
}

#[test]
fn 启停不存在的工具会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 错误 = toggle_tool_of(&state, "没有这个工具", true).expect_err("不存在的工具不能启停");

    assert!(错误.contains("没有这个工具"), "要说清是哪个工具：{错误}");
}
