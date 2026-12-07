//! 桌面端单实例的集成测试。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §5.2：
//! 「每个目录可由一个独立应用进程打开。应用应使用实例锁，
//! 防止同一数据目录被多个进程以不安全方式同时操作。」
//!
//! 单机单实例是硬约束：两个实例抢同一个数据目录，
//! 迁移会撞、备份会互相覆盖、恢复会把对方的库换掉。

use v_people_desktop_lib::AppState;

#[test]
fn 同一个数据目录开不了第二个实例() {
    let root = tempfile::tempdir().expect("创建临时目录");

    let _第一个 = AppState::open(root.path(), "v-people").expect("第一个实例应当能开");

    let 第二个 = AppState::open(root.path(), "v-people");
    assert!(
        第二个.is_err(),
        "同一个数据目录不该被打开两次，实际是：{第二个:?}"
    );
    let 错误 = 第二个.unwrap_err().to_string();
    assert!(
        错误.contains("占用"),
        "报错要说清是实例目录被占用：{错误}"
    );
}

#[test]
fn 实例退出后同一个目录能再开() {
    let root = tempfile::tempdir().expect("创建临时目录");

    let 第一个 = AppState::open(root.path(), "v-people").expect("第一个实例应当能开");
    drop(第一个);

    let 第二个 = AppState::open(root.path(), "v-people");
    assert!(
        第二个.is_ok(),
        "实例退出后应当能再开同一个目录，实际是：{第二个:?}"
    );
}

#[test]
fn 锁冲突时要能说出是哪个目录() {
    let root = tempfile::tempdir().expect("创建临时目录");

    let _第一个 = AppState::open(root.path(), "v-people").expect("第一个实例应当能开");

    let 错误 = AppState::open(root.path(), "v-people")
        .unwrap_err()
        .to_string();
    assert!(
        错误.contains(&root.path().to_string_lossy().to_string()),
        "报错要指明是哪个目录被占用：{错误}"
    );
}
