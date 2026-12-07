//! 桌面端备份与恢复命令的集成测试。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 的 P6：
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
    // 备份是一个 zip 包，数据库快照在包里的 database/vpeople.sqlite。
    let 包路径 = root.path().join("data/backups").join(format!("{}.zip", 备份.backup_id));
    assert!(包路径.exists(), "备份包要存在，实际路径：{}", 包路径.display());

    let 临时 = tempfile::tempdir().expect("创建临时目录");
    let 快照路径 = 临时.path().join("vpeople.sqlite");
    std::fs::write(&快照路径, 取包内文件(&包路径, "database/vpeople.sqlite"))
        .expect("写出数据库快照");

    let conn = vp_storage::sqlite::open_database(&快照路径).expect("打开备份里的数据库");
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
    造一份备份(
        root.path(),
        "backup-future",
        999,
        &root.path().join("data/vpeople.sqlite"),
    );

    let 结果 = restore_backup_of(&state, "backup-future");

    assert!(结果.is_err(), "新版本的备份不能恢复");
    let 错误 = 结果.unwrap_err();
    assert!(
        错误.contains("更新版本"),
        "要说清是版本问题：{错误}"
    );
}

/// 从 zip 包里取一个文件。
fn 取包内文件(包路径: &std::path::Path, 名字: &str) -> Vec<u8> {
    use std::io::Read;

    let 字节 = std::fs::read(包路径).expect("读备份包");
    let mut 压缩包 =
        zip::ZipArchive::new(std::io::Cursor::new(字节)).expect("打开备份包");
    let mut 条目 = 压缩包.by_name(名字).expect("找条目");
    let mut 内容 = Vec::new();
    条目.read_to_end(&mut 内容).expect("读内容");
    内容
}

/// 造一份指定 schema 版本的备份包。
fn 造一份备份(root: &std::path::Path, 备份标识: &str, schema版本: i64, 数据库源: &std::path::Path) {
    let 目录 = root.join("data/backups");
    std::fs::create_dir_all(&目录).expect("建备份目录");

    let 文件 = std::fs::File::create(目录.join(format!("{备份标识}.zip"))).expect("建备份包");
    let mut 写 = zip::ZipWriter::new(文件);
    let 选项 = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let 数据库 = std::fs::read(数据库源).expect("读数据库");
    写.start_file("database/vpeople.sqlite", 选项).expect("写数据库");
    std::io::Write::write_all(&mut 写, &数据库).expect("写数据库");

    let 清单 = serde_json::json!({
        "backup_id": 备份标识,
        "created_at": "2026-11-28T00:00:00Z",
        "schema_version": schema版本,
        "database_bytes": 数据库.len(),
        "asset_bytes": 0,
        "path": 目录.join(format!("{备份标识}.zip")).to_string_lossy(),
    });
    写.start_file("manifest.json", 选项).expect("写清单");
    std::io::Write::write_all(&mut 写, &serde_json::to_vec_pretty(&清单).expect("序列化清单"))
        .expect("写清单");

    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(&数据库);
    let 摘要: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    写.start_file("checksums.sha256", 选项).expect("写校验和");
    std::io::Write::write_all(&mut 写, format!("{摘要}  database/vpeople.sqlite\n").as_bytes())
        .expect("写校验和");

    写.finish().expect("收尾");
}
