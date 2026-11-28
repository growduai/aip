//! 备份与恢复的集成测试。
//!
//! 依据 `v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「可以完整备份并恢复到另一台机器」「应用升级不破坏用户数据」。
//!
//! 两条要点：
//! - 备份要用 SQLite 的一致快照（WAL 模式下直接拷文件会丢数据）
//! - 恢复不能在应用运行时直接覆盖数据库：先摊到待恢复区，
//!   下次启动时再应用

use vp_storage::backup::{
    apply_pending_restore, create_backup, list_backups, stage_restore, BackupError,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建一个带数据与资产的实例目录。
fn 实例() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().to_path_buf();

    std::fs::create_dir_all(root.join("data/assets/knowledge")).expect("建资产目录");
    std::fs::create_dir_all(root.join("config")).expect("建配置目录");
    std::fs::write(root.join("data/assets/knowledge/笔记.md"), "逻辑解码笔记").expect("写资产");
    std::fs::write(root.join("config/settings.toml"), "theme = \"dark\"").expect("写配置");

    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    conn.execute(
        "INSERT INTO v_people (person_id, display_name, positioning, instance_id, created_at, updated_at)
         VALUES ('p1', 'Growdu', '技术型数字人', 'inst-1', '2026-11-28T00:00:00Z', '2026-11-28T00:00:00Z')",
        [],
    )
    .expect("插入数字人");
    drop(conn);

    (dir, root)
}

#[test]
fn 备份包含数据库资产与配置() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");

    let 备份 = create_backup(&root, &conn).expect("创建备份应当成功");

    let 备份目录 = root.join("data/backups").join(&备份.backup_id);
    assert!(备份目录.join("vpeople.sqlite").exists(), "备份里要有数据库");
    assert!(
        备份目录.join("assets/knowledge/笔记.md").exists(),
        "备份里要有资产"
    );
    assert!(
        备份目录.join("config/settings.toml").exists(),
        "备份里要有配置"
    );
    assert!(备份目录.join("manifest.json").exists(), "备份里要有清单");
}

#[test]
fn 备份里的数据库是能读的一致快照() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");

    let 备份 = create_backup(&root, &conn).expect("创建备份应当成功");
    drop(conn);

    let 快照 = open_database(&root.join("data/backups").join(&备份.backup_id).join("vpeople.sqlite"))
        .expect("打开备份里的数据库");
    let 数量: i64 = 快照
        .query_row("SELECT COUNT(*) FROM v_people", [], |row| row.get(0))
        .expect("查数字人数量");
    assert_eq!(数量, 1, "备份里的数据要读得出来");
}

#[test]
fn 备份能一个一个列出来() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");

    create_backup(&root, &conn).expect("创建备份应当成功");
    create_backup(&root, &conn).expect("再创建一次应当成功");

    let 列表 = list_backups(&root).expect("列备份应当成功");
    assert_eq!(列表.len(), 2);
    for 备份 in &列表 {
        assert!(!备份.backup_id.is_empty());
        assert!(备份.database_bytes > 0, "备份要记下数据库有多大");
    }
}

#[test]
fn 恢复要先摊到待恢复区再在启动时应用() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    let 备份 = create_backup(&root, &conn).expect("创建备份应当成功");
    drop(conn);

    // 备份之后又改了数据与资产。
    {
        let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
        conn.execute(
            "UPDATE v_people SET display_name = '改过的名字' WHERE person_id = 'p1'",
            [],
        )
        .expect("改名字");
    }
    std::fs::write(root.join("data/assets/knowledge/新笔记.md"), "备份之后写的").expect("写新资产");

    stage_restore(&root, &备份.backup_id).expect("摊到待恢复区应当成功");
    assert!(
        root.join("data/restore-pending").exists(),
        "恢复要先摊在待恢复区，不能在运行时直接覆盖"
    );

    // 摊到待恢复区时，正在用的库还没动：应用开着数据库时换掉它，
    // 连接会拿着旧文件继续跑。
    {
        let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
        let 名字: String = conn
            .query_row("SELECT display_name FROM v_people WHERE person_id = 'p1'", [], |row| {
                row.get(0)
            })
            .expect("查名字");
        assert_eq!(名字, "改过的名字", "摊到待恢复区不该动正在用的库");
    }

    let 应用了 = apply_pending_restore(&root).expect("应用待恢复的备份应当成功");
    assert_eq!(应用了.as_deref(), Some(备份.backup_id.as_str()));

    // 数据回到备份时的样子。
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    let 名字: String = conn
        .query_row("SELECT display_name FROM v_people WHERE person_id = 'p1'", [], |row| {
            row.get(0)
        })
        .expect("查名字");
    assert_eq!(名字, "Growdu", "恢复后要回到备份时的数据");
    drop(conn);

    assert!(
        !root.join("data/assets/knowledge/新笔记.md").exists(),
        "备份之后写的资产不该留下来"
    );
    assert!(root.join("data/assets/knowledge/笔记.md").exists());
    assert!(!root.join("data/restore-pending").exists(), "应用完待恢复区要清掉");
}

#[test]
fn 没有待恢复的备份时不动任何东西() {
    let (_dir, root) = 实例();

    let 应用了 = apply_pending_restore(&root).expect("不该报错");

    assert_eq!(应用了, None);
    assert!(root.join("data/vpeople.sqlite").exists(), "数据库不该被动过");
}

#[test]
fn 恢复不存在的备份会报错() {
    let (_dir, root) = 实例();

    let 结果 = stage_restore(&root, "不存在的备份");

    assert!(matches!(结果, Err(BackupError::NotFound(_))));
}

/// 造一份指定 schema 版本的备份。
///
/// 用来模拟「这份备份来自更新版本的应用」。
fn 造一份备份(root: &std::path::Path, 备份标识: &str, schema版本: i64) -> String {
    let 目录 = root.join("data/backups").join(备份标识);
    std::fs::create_dir_all(&目录).expect("建备份目录");
    std::fs::copy(
        root.join("data/vpeople.sqlite"),
        目录.join("vpeople.sqlite"),
    )
    .expect("拷贝数据库");
    let 清单 = serde_json::json!({
        "backup_id": 备份标识,
        "created_at": "2026-11-28T00:00:00Z",
        "schema_version": schema版本,
        "database_bytes": 1,
        "asset_bytes": 0,
        "path": 目录.to_string_lossy(),
    });
    std::fs::write(
        目录.join("manifest.json"),
        serde_json::to_vec_pretty(&清单).expect("序列化清单"),
    )
    .expect("写清单");
    备份标识.to_string()
}

#[test]
fn 恢复来自更新版本的备份会被挡住() {
    let (_dir, root) = 实例();
    let 备份 = 造一份备份(&root, "backup-future", 999);

    let 结果 = stage_restore(&root, &备份);

    match 结果 {
        Err(BackupError::IncompatibleSchema {
            backup_version,
            app_version,
        }) => {
            assert_eq!(backup_version, 999, "要报出备份的版本");
            assert!(app_version < 999, "要报出当前应用认到的版本");
        }
        其他 => panic!("应当报版本不兼容，实际是：{其他:?}"),
    }
    assert!(
        !root.join("data/restore-pending").exists(),
        "版本不兼容就不该摊到待恢复区"
    );
}

#[test]
fn 恢复旧版本的备份是允许的() {
    let (_dir, root) = 实例();
    let 备份 = 造一份备份(&root, "backup-old", 1);

    let 结果 = stage_restore(&root, &备份);

    assert!(
        结果.is_ok(),
        "旧版本的备份恢复后会自动迁移，不该拦住：{结果:?}"
    );
}
