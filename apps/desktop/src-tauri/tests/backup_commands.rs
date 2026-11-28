//! 桌面端备份与恢复命令的集成测试。
//!
//! 依据 `v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「可以完整备份并恢复到另一台机器」。

mod common;

use v_people_desktop_lib::backup::{
    create_backup_of, list_backups_of, restore_backup_of,
};
use vp_domain::ports::PersonRepository;

#[test]
fn 能建备份也能列出来() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 备份 = create_backup_of(&state).expect("建备份应当成功");
    assert!(!备份.backup_id.is_empty());
    assert!(备份.database_bytes > 0, "备份要记下数据库有多大");

    let 列表 = list_backups_of(&state).expect("列备份应当成功");
    assert_eq!(列表.len(), 1);
    assert_eq!(列表[0].backup_id, 备份.backup_id);
}

#[test]
fn 恢复要重启之后才生效() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 备份 = create_backup_of(&state).expect("建备份应当成功");

    let 提示 = restore_backup_of(&state, &备份.backup_id).expect("恢复应当成功");
    assert!(
        提示.contains("重启"),
        "恢复要明说重启才生效：{提示}"
    );
}

#[test]
fn 恢复不存在的备份会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(restore_backup_of(&state, "不存在的备份").is_err());
}

#[test]
fn 备份里带着真实数据() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    state
        .people
        .lock()
        .expect("数字人仓储可用")
        .upsert_person(&vp_domain::ports::VPerson {
            person_id: "v-people-growdu".into(),
            display_name: "Growdu".into(),
            positioning: "技术型数字人".into(),
            instance_id: "inst-001".into(),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        })
        .expect("写数字人");

    let 备份 = create_backup_of(&state).expect("建备份应当成功");
    let 快照 = root
        .path()
        .join("data/backups")
        .join(&备份.backup_id)
        .join("vpeople.sqlite");
    assert!(快照.exists(), "备份里要有数据库快照，实际路径：{}；备份路径：{}", 快照.display(), 备份.path);

    let conn = vp_storage::sqlite::open_database(&快照).expect("打开备份里的数据库");
    let 名字: String = conn
        .query_row(
            "SELECT display_name FROM v_people WHERE person_id = 'v-people-growdu'",
            [],
            |row| row.get(0),
        )
        .expect("备份里要能查到刚写的数字人");
    assert_eq!(名字, "Growdu", "备份里要有真实数据");
}

#[test]
fn 恢复新版本的备份会被挡住并说清原因() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    // 造一份「来自更新版本」的备份：清单里的 schema 版本比应用新。
    let 目录 = root.path().join("data/backups/backup-future");
    std::fs::create_dir_all(&目录).expect("建备份目录");
    std::fs::copy(
        root.path().join("data/vpeople.sqlite"),
        目录.join("vpeople.sqlite"),
    )
    .expect("拷数据库");
    std::fs::write(
        目录.join("manifest.json"),
        r#"{"backup_id":"backup-future","created_at":"2026-11-28T00:00:00Z",
             "schema_version":999,"database_bytes":1,"asset_bytes":0,"path":"/tmp/x"}"#,
    )
    .expect("写清单");

    let 结果 = restore_backup_of(&state, "backup-future");

    assert!(结果.is_err(), "新版本的备份不能恢复");
    let 错误 = 结果.unwrap_err();
    assert!(
        错误.contains("更新版本"),
        "要说清是版本问题：{错误}"
    );
}
