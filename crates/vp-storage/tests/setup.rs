//! 首次启动向导的集成测试。
//!
//! 依据 `docs/design-alignment-v1.0.md` G-08：
//! 「多实例并存时的资源占用与首次启动向导——首版可简化」。
//!
//! 向导只在**真正空白的实例**上出现：已经用过的实例再弹一次
//! 「欢迎使用 v-people」是骚扰，不是引导。

use vp_storage::bootstrap::ensure_instance;
use vp_storage::setup::{complete_setup, rename_person, setup_status};
use vp_storage::sqlite::open_database;

/// 建一个空白的实例目录：有库、有表、有数字人，但没人用过。
fn 空白实例() -> (tempfile::TempDir, std::path::PathBuf, String) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().to_path_buf();

    let 实例 = ensure_instance(&root, "v-people").expect("初始化实例");
    assert!(实例.person_created, "这应当是一个全新实例");

    (dir, root, 实例.person_id)
}

#[test]
fn 空白实例要走向导() {
    let (_dir, root, _person) = 空白实例();

    let 状态 = setup_status(&root).expect("应当能读到向导状态");

    assert!(!状态.setup_completed, "空白实例应当走向导");
}

#[test]
fn 走过向导之后不再走向导() {
    let (_dir, root, _person) = 空白实例();

    complete_setup(&root).expect("应当能标记向导已完成");
    let 状态 = setup_status(&root).expect("应当能读到向导状态");

    assert!(状态.setup_completed, "标完之后不该再走向导");
}

#[test]
fn 已经用过的旧实例不再走向导() {
    let (_dir, root, person_id) = 空白实例();

    // 造一条对话：说明这个实例已经被人用过了。
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    conn.execute(
        "INSERT INTO conversations (conversation_id, person_id, title, created_at, updated_at)
         VALUES ('c1', ?1, '第一次对话', '2026-11-28T00:00:00Z', '2026-11-28T00:00:00Z')",
        [person_id],
    )
    .expect("插入对话");
    drop(conn);

    let 状态 = setup_status(&root).expect("应当能读到向导状态");

    assert!(
        状态.setup_completed,
        "已经用过的实例不该再弹首次启动向导"
    );
}

#[test]
fn 改名后显示名跟着变() {
    let (_dir, root, _person) = 空白实例();

    rename_person(&root, "Growdu").expect("应当能改名");
    let 状态 = setup_status(&root).expect("应当能读到向导状态");
    assert_eq!(状态.display_name, "Growdu", "状态里要带着新名字");

    // 界面上读的是人数表，名字也得落在那里。
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    let 名字: String = conn
        .query_row("SELECT display_name FROM v_people LIMIT 1", [], |row| {
            row.get(0)
        })
        .expect("应当能读到数字人");
    assert_eq!(名字, "Growdu", "人数表里的显示名也要跟着改");
}

#[test]
fn 空名字不能改() {
    let (_dir, root, _person) = 空白实例();

    assert!(
        rename_person(&root, "   ").is_err(),
        "空名字不能写进去"
    );
}
