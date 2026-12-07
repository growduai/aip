//! 实例锁的集成测试。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §5.2：
//! 「每个目录可由一个独立应用进程打开。应用应使用实例锁，
//! 防止同一数据目录被多个进程以不安全方式同时操作。」
//!
//! 单机单实例的推论：同一数据目录同时开两个应用实例，
//! 两边都以为自己独占这份数据——迁移会撞、备份会互相覆盖、
//! 恢复会把对方的库换掉。锁就是在这个场景下把第二个进程挡在门外。

use vp_storage::instance_lock::{acquire, lock_path};
use vp_storage::StorageError;

#[test]
fn 同一数据目录只能拿一次锁() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path();

    let 第一个 = acquire(root).expect("第一次应当拿到锁");
    let 第二次 = acquire(root);

    assert!(
        第二次.is_err(),
        "同一个数据目录不该被第二个进程打开，实际是：{第二次:?}"
    );
    match 第二次 {
        Err(StorageError::InstanceLocked(path)) => {
            assert_eq!(path, lock_path(root), "报错要指明是哪个实例目录被占");
        }
        其他 => panic!("应当报实例被占用，实际是：{其他:?}"),
    }

    drop(第一个);
}

#[test]
fn 锁释放后能重新拿到() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path();

    let 第一个 = acquire(root).expect("第一次应当拿到锁");
    drop(第一个);

    let 第二次 = acquire(root);
    assert!(第二次.is_ok(), "锁释放后应当能重新拿到，实际是：{第二次:?}");
}

#[test]
fn 锁文件落在实例目录里() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path();

    let _锁 = acquire(root).expect("应当拿到锁");

    assert!(lock_path(root).exists(), "锁文件要落在实例目录里");
    assert_eq!(
        lock_path(root),
        root.join("data").join("instance.lock"),
        "锁文件位置是约定好的，不能随手改"
    );
}
