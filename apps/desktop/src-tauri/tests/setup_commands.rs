//! 桌面端首次启动向导命令的集成测试。
//!
//! 依据 `docs/design-alignment-v1.0.md` G-08：
//! 「多实例并存时的资源占用与首次启动向导——首版可简化」。
//!
//! 关键口径：向导只在真正空白的实例上出现；改名要改到界面上
//! 真正读的那份数据上，不能只改到启动时的快照。

mod common;

use v_people_desktop_lib::commands::instance_info;
use v_people_desktop_lib::setup::{complete_setup_of, get_setup_status_of, rename_person_of};

#[test]
fn 新实例要走向导() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::无人格状态(root.path());

    let 状态 = get_setup_status_of(&state).expect("应当能读到向导状态");

    assert!(!状态.setup_completed, "新实例应当走向导");
}

#[test]
fn 标完之后不再走向导() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::无人格状态(root.path());

    complete_setup_of(&state).expect("应当能标记向导已完成");
    let 状态 = get_setup_status_of(&state).expect("应当能读到向导状态");

    assert!(状态.setup_completed, "标完之后不该再走向导");
}

#[test]
fn 改名后状态里是新名字() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::无人格状态(root.path());

    let 状态 = rename_person_of(&state, "Growdu").expect("应当能改名");

    assert_eq!(状态.display_name, "Growdu");
}

#[test]
fn 改名后实例信息里也是新名字() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::无人格状态(root.path());

    rename_person_of(&state, "Growdu").expect("应当能改名");

    // 界面上显示的名字来自实例信息：这里改了，那边也要跟着变。
    let 信息 = instance_info(&state).expect("应当能读到实例信息");
    assert_eq!(信息.display_name, "Growdu", "实例信息里也要是新名字");
}

#[test]
fn 空名字改名会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::无人格状态(root.path());

    assert!(
        rename_person_of(&state, "   ").is_err(),
        "空名字不能写进去"
    );
}
