//! 备份、恢复与实例迁移的集成测试。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §10：
//! 备份包是一个 zip（`manifest.json` + `database/` + `assets/` +
//! `config/` + `works/` + `checksums.sha256`），恢复要先校验再摊开。
//!
//! 几条要点：
//! - 备份要用 SQLite 的一致快照（WAL 模式下直接拷文件会丢数据）
//! - 恢复不能在应用运行时直接覆盖数据库：先摊到待恢复区，
//!   下次启动时再应用
//! - **恢复前要校验**：格式不对、校验和对不上，一律不摊
//! - **外来包（迁移导入）不可信**：条目名越界、白名单之外的内容，
//!   校验和写得再对也不摊

use std::io::{Cursor, Read, Write};
use std::path::Path;

use vp_storage::backup::{
    apply_pending_restore, create_backup, export_instance, import_package, list_backups,
    stage_restore, BackupError,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 建一个带数据、资产与作品目录的实例。
fn 实例() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().to_path_buf();

    std::fs::create_dir_all(root.join("data/assets/knowledge")).expect("建资产目录");
    std::fs::create_dir_all(root.join("data/works/docs")).expect("建作品目录");
    std::fs::create_dir_all(root.join("config")).expect("建配置目录");
    std::fs::write(root.join("data/assets/knowledge/笔记.md"), "逻辑解码笔记").expect("写资产");
    std::fs::write(root.join("data/works/docs/母稿.md"), "# 技术博客").expect("写母稿");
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

/// 读出备份包里的全部条目名。
fn 包内条目(路径: &Path) -> Vec<String> {
    let 字节 = std::fs::read(路径).expect("读备份包");
    let mut 压缩包 = zip::ZipArchive::new(Cursor::new(字节)).expect("打开备份包");
    (0..压缩包.len())
        .map(|i| {
            压缩包
                .by_index(i)
                .expect("读条目")
                .name()
                .expect("读条目名")
                .to_string()
        })
        .collect()
}

/// 读出备份包里的一个条目。
fn 包内内容(路径: &Path, 名字: &str) -> Vec<u8> {
    let 字节 = std::fs::read(路径).expect("读备份包");
    let mut 压缩包 = zip::ZipArchive::new(Cursor::new(字节)).expect("打开备份包");
    let mut 条目 = 压缩包.by_name(名字).expect("找条目");
    let mut 内容 = Vec::new();
    条目.read_to_end(&mut 内容).expect("读内容");
    内容
}

#[test]
fn 备份是一个_zip_包_按_ssot_的布局() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");

    let 备份 = create_backup(&root, &conn).expect("创建备份应当成功");

    let 包路径 = root.join("data/backups").join(format!("{}.zip", 备份.backup_id));
    assert!(包路径.exists(), "备份包是一个 zip 文件");

    let 条目 = 包内条目(&包路径);
    for 期望 in [
        "manifest.json",
        "checksums.sha256",
        "database/vpeople.sqlite",
        "assets/knowledge/笔记.md",
        "works/docs/母稿.md",
        "config/settings.toml",
    ] {
        assert!(
            条目.iter().any(|名| 名 == 期望),
            "备份包里要有 {期望}，实际有：{条目:?}"
        );
    }
}

#[test]
fn 校验和清单覆盖每一个内容文件() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");

    let 备份 = create_backup(&root, &conn).expect("创建备份应当成功");
    let 包路径 = root.join("data/backups").join(format!("{}.zip", 备份.backup_id));

    let 文本 = String::from_utf8(包内内容(&包路径, "checksums.sha256")).expect("校验和是文本");

    for 期望 in [
        "database/vpeople.sqlite",
        "assets/knowledge/笔记.md",
        "works/docs/母稿.md",
        "config/settings.toml",
    ] {
        assert!(
            文本.contains(期望),
            "校验和清单要覆盖 {期望}：{文本}"
        );
    }
    // sha256sum 那种格式：摘要、空格、路径。
    let 行: Vec<&str> = 文本.lines().filter(|行| !行.trim().is_empty()).collect();
    assert!(!行.is_empty(), "校验和清单不能是空的");
    for 一行 in 行 {
        let (摘要, 路径) = 一行.split_once("  ").expect("校验和行是「摘要  路径」");
        assert_eq!(摘要.len(), 64, "sha256 是 32 字节的十六进制");
        assert!(!路径.is_empty(), "校验和行要有路径");
    }
}

#[test]
fn 备份里的数据库是能读的一致快照() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");

    let 备份 = create_backup(&root, &conn).expect("创建备份应当成功");
    drop(conn);

    let 包路径 = root.join("data/backups").join(format!("{}.zip", 备份.backup_id));
    let 快照字节 = 包内内容(&包路径, "database/vpeople.sqlite");

    let 临时 = tempfile::tempdir().expect("创建临时目录");
    let 快照路径 = 临时.path().join("vpeople.sqlite");
    std::fs::write(&快照路径, &快照字节).expect("写快照");

    let 快照 = open_database(&快照路径).expect("打开备份里的数据库");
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
        assert!(
            备份.path.ends_with(".zip"),
            "备份路径指向 zip 包：{}",
            备份.path
        );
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
    std::fs::write(root.join("data/works/docs/新母稿.md"), "备份之后写的母稿").expect("写新母稿");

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
    let 应用了 = 应用了.expect("应当有恢复结果");
    assert_eq!(应用了.backup_id, 备份.backup_id);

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
    assert!(
        !root.join("data/works/docs/新母稿.md").exists(),
        "备份之后写的母稿不该留下来"
    );
    assert!(root.join("data/works/docs/母稿.md").exists(), "作品目录要跟着包回来");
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

#[test]
fn 内容被改过的备份不能恢复() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    let 备份 = create_backup(&root, &conn).expect("创建备份应当成功");
    drop(conn);

    // 把包里的资产改一个字：校验和就对不上了。
    let 包路径 = root.join("data/backups").join(format!("{}.zip", 备份.backup_id));
    改内容(&包路径, "assets/knowledge/笔记.md", "逻辑解码笔记", "被改过的笔记");

    let 结果 = stage_restore(&root, &备份.backup_id);

    match 结果 {
        Err(BackupError::ChecksumMismatch(说明)) => {
            assert!(说明.contains("笔记.md"), "要说清是哪个文件：{说明}");
        }
        其他 => panic!("应当报校验不通过，实际是：{其他:?}"),
    }
    assert!(
        !root.join("data/restore-pending").exists(),
        "校验不过就不该摊到待恢复区"
    );
}

#[test]
fn 不是_zip_的文件不能当备份恢复() {
    let (_dir, root) = 实例();
    let 目录 = root.join("data/backups");
    std::fs::create_dir_all(&目录).expect("建备份目录");
    std::fs::write(目录.join("backup-fake.zip"), "这不是压缩包").expect("写假备份");

    let 结果 = stage_restore(&root, "backup-fake");

    assert!(
        matches!(结果, Err(BackupError::InvalidPackage(_))),
        "不是 zip 的文件不能当备份：{结果:?}"
    );
}

#[test]
fn 缺校验和清单的备份不能恢复() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    let 备份 = create_backup(&root, &conn).expect("创建备份应当成功");
    drop(conn);

    // 把校验和清单从包里去掉。
    let 包路径 = root.join("data/backups").join(format!("{}.zip", 备份.backup_id));
    重打包(&包路径, |条目| {
        条目.into_iter()
            .filter(|(名, _)| 名 != "checksums.sha256")
            .collect()
    });

    let 结果 = stage_restore(&root, &备份.backup_id);

    assert!(
        matches!(结果, Err(BackupError::InvalidPackage(_))),
        "缺校验和清单的包不能恢复：{结果:?}"
    );
}

/// 把包里某个条目的内容改掉，重写回 zip。
fn 改内容(路径: &Path, 条目名: &str, 旧: &str, 新: &str) {
    let 字节 = std::fs::read(路径).expect("读备份包");
    let mut 压缩包 = zip::ZipArchive::new(Cursor::new(字节)).expect("打开备份包");

    let mut 条目集: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..压缩包.len() {
        let mut 条目 = 压缩包.by_index(i).expect("读条目");
        let 名 = 条目.name().expect("读名").to_string();
        let mut 内容 = Vec::new();
        条目.read_to_end(&mut 内容).expect("读内容");
        if 名 == 条目名 {
            let 文本 = String::from_utf8_lossy(&内容).to_string();
            内容 = 文本.replace(旧, 新).into_bytes();
        }
        条目集.push((名, 内容));
    }

    重打包(路径, |_| 条目集);
}

/// 用给定的条目集重写 zip。
fn 重打包(路径: &Path, 条目: impl FnOnce(Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)>) {
    let 字节 = std::fs::read(路径).expect("读备份包");
    let mut 压缩包 = zip::ZipArchive::new(Cursor::new(字节)).expect("打开备份包");

    let mut 原条目: Vec<(String, Vec<u8>)> = Vec::new();
    for i in 0..压缩包.len() {
        let mut 条目 = 压缩包.by_index(i).expect("读条目");
        let 名 = 条目.name().expect("读名").to_string();
        let mut 内容 = Vec::new();
        条目.read_to_end(&mut 内容).expect("读内容");
        原条目.push((名, 内容));
    }

    let 目标条目 = 条目(原条目);
    let 文件 = std::fs::File::create(路径).expect("建备份包");
    let mut 写 = zip::ZipWriter::new(文件);
    let 选项 = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    for (名, 内容) in 目标条目 {
        写.start_file(&名, 选项).expect("写条目");
        写.write_all(&内容).expect("写内容");
    }
    写.finish().expect("收尾");
}

/// 造一份指定 schema 版本的备份。
///
/// 用来模拟「这份备份来自更新版本的应用」。
fn 造一份备份(root: &Path, 备份标识: &str, schema版本: i64) -> String {
    let 目录 = root.join("data/backups");
    std::fs::create_dir_all(&目录).expect("建备份目录");

    let 文件 = std::fs::File::create(目录.join(format!("{备份标识}.zip"))).expect("建备份包");
    let mut 写 = zip::ZipWriter::new(文件);
    let 选项 = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let 数据库 = std::fs::read(root.join("data/vpeople.sqlite")).expect("读数据库");
    写.start_file("database/vpeople.sqlite", 选项).expect("写数据库");
    写.write_all(&数据库).expect("写数据库");

    let 清单 = serde_json::json!({
        "backup_id": 备份标识,
        "created_at": "2026-11-28T00:00:00Z",
        "schema_version": schema版本,
        "database_bytes": 数据库.len(),
        "asset_bytes": 0,
        "path": 目录.join(format!("{备份标识}.zip")).to_string_lossy(),
    });
    写.start_file("manifest.json", 选项).expect("写清单");
    写.write_all(&serde_json::to_vec_pretty(&清单).expect("序列化清单"))
        .expect("写清单");

    // 校验和清单得对得上，否则先挂在格式上。
    let 摘要 = sha256_hex(&数据库);
    let 校验和 = format!("{摘要}  database/vpeople.sqlite\n");
    写.start_file("checksums.sha256", 选项).expect("写校验和");
    写.write_all(校验和.as_bytes()).expect("写校验和");

    写.finish().expect("收尾");
    备份标识.to_string()
}

/// 内容的 sha256（十六进制）。
fn sha256_hex(内容: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(内容);
    digest.iter().map(|b| format!("{b:02x}")).collect()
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

#[test]
fn 恢复后要检查产物引用的文件在不在() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");

    // 先造一个产物，它指向一个**不会进备份**的文件。
    conn.execute(
        "INSERT INTO artifacts (artifact_id, person_id, modality, title, path, created_at, updated_at)
         VALUES ('a1', 'p1', 'text', '产物', '/tmp/不存在的产物.txt', '2026-11-28T00:00:00Z', '2026-11-28T00:00:00Z')",
        [],
    )
    .expect("插入产物");

    let 备份 = create_backup(&root, &conn).expect("创建备份应当成功");
    drop(conn);

    stage_restore(&root, &备份.backup_id).expect("摊到待恢复区应当成功");
    let 结果 = apply_pending_restore(&root)
        .expect("应用待恢复的备份应当成功")
        .expect("应当有恢复结果");

    assert_eq!(结果.backup_id, 备份.backup_id);
    assert!(
        结果.missing_files.iter().any(|路径| 路径.contains("不存在的产物")),
        "产物指向的文件没回来，要报出来：{:?}",
        结果.missing_files
    );
}

#[test]
fn 产物文件都在时恢复结果没有缺失() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");

    let 备份 = create_backup(&root, &conn).expect("创建备份应当成功");
    drop(conn);

    stage_restore(&root, &备份.backup_id).expect("摊到待恢复区应当成功");
    let 结果 = apply_pending_restore(&root)
        .expect("应用待恢复的备份应当成功")
        .expect("应当有恢复结果");

    assert!(结果.missing_files.is_empty(), "文件都在就不该报缺失");
}

#[test]
fn 导出把完整的包放进导出目录() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");

    let 导出 = export_instance(&root, &conn).expect("导出应当成功");
    drop(conn);

    // 导出目录里拿得到包，备份目录里留了同批的原件——两处都在。
    assert!(
        Path::new(&导出.exported_path).exists(),
        "导出包要落在用户拿得到的地方：{}",
        导出.exported_path
    );
    assert!(
        导出.exported_path.contains("data/exports"),
        "导出包在导出目录里：{}",
        导出.exported_path
    );
    assert!(
        root.join("data/backups")
            .join(format!("{}.zip", 导出.backup.backup_id))
            .exists(),
        "导出同批建的那份备份留在备份目录里"
    );

    // 导出的包就是备份包：同一个格式，该有的条目一样不少。
    let 条目 = 包内条目(Path::new(&导出.exported_path));
    for 期望 in ["manifest.json", "checksums.sha256", "works/docs/母稿.md"] {
        assert!(
            条目.iter().any(|名| 名 == 期望),
            "导出包里要有 {期望}，实际有：{条目:?}"
        );
    }
}

#[test]
fn 外来的包导入后重启即落地() {
    // 旧机器：导出一份完整实例，把包拷去「U盘」。
    let (旧盘, 旧根) = 实例();
    let conn = open_database(&旧根.join("data/vpeople.sqlite")).expect("打开数据库");
    let 导出 = export_instance(&旧根, &conn).expect("导出应当成功");
    drop(conn);

    let 优盘 = tempfile::tempdir().expect("创建临时目录");
    let 包在路上 = 优盘.path().join("带给新机器.zip");
    std::fs::copy(&导出.exported_path, &包在路上).expect("拷包");
    // 旧机器退役：包已经在外面了，原件随机器一起没了。
    drop(旧盘);
    drop(旧根);

    // 新机器：一个空实例，从「U盘」把包带进来。
    let 新盘 = tempfile::tempdir().expect("创建临时目录");
    let 新根 = 新盘.path().to_path_buf();

    let 清单 = import_package(&新根, &包在路上).expect("导入应当成功");
    assert_eq!(清单.backup_id, 导出.backup.backup_id, "导入返回包的清单");
    assert!(
        新根.join("data/restore-pending").exists(),
        "导入先摊进待恢复区，跟恢复同一条路"
    );

    let 应用 = apply_pending_restore(&新根)
        .expect("应用待恢复的包应当成功")
        .expect("应当有恢复结果");
    assert_eq!(应用.backup_id, 导出.backup.backup_id);
    assert!(应用.missing_files.is_empty(), "完整包不该报缺失：{:?}", 应用.missing_files);

    // 库、资产、作品目录都落地。
    let conn = open_database(&新根.join("data/vpeople.sqlite")).expect("打开数据库");
    let 数量: i64 = conn
        .query_row("SELECT COUNT(*) FROM v_people", [], |row| row.get(0))
        .expect("查数字人数量");
    drop(conn);
    assert_eq!(数量, 1, "库里的数据跟着包过来了");
    assert!(
        新根.join("data/assets/knowledge/笔记.md").exists(),
        "资产跟着包过来了"
    );
    assert!(
        新根.join("data/works/docs/母稿.md").exists(),
        "作品目录跟着包过来了——不带母稿的迁移是半个实例"
    );
}

#[test]
fn 内容被改过的外来包不能导入() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    let 导出 = export_instance(&root, &conn).expect("导出应当成功");
    drop(conn);

    let 包路径 = Path::new(&导出.exported_path);
    改内容(包路径, "works/docs/母稿.md", "# 技术博客", "# 被改过的母稿");

    let 新盘 = tempfile::tempdir().expect("创建临时目录");
    let 结果 = import_package(新盘.path(), 包路径);

    assert!(
        matches!(结果, Err(BackupError::ChecksumMismatch(_))),
        "改过的包不能导入：{结果:?}"
    );
    assert!(
        !新盘.path().join("data/restore-pending").exists(),
        "校验不过就不该摊到待恢复区"
    );
}

#[test]
fn 条目名越界的外来包不能导入() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    let 导出 = export_instance(&root, &conn).expect("导出应当成功");
    drop(conn);

    // 塞一条想逃出待恢复区的条目：校验和都不给它配——名字先不过关。
    let 包路径 = Path::new(&导出.exported_path);
    重打包(包路径, |条目| {
        let mut 加了 = 条目;
        加了.push(("../../坏.txt".to_string(), "越权内容".as_bytes().to_vec()));
        加了
    });

    let 新盘 = tempfile::tempdir().expect("创建临时目录");
    let 结果 = import_package(新盘.path(), 包路径);

    assert!(
        matches!(结果, Err(BackupError::InvalidPackage(ref 说明)) if 说明.contains("不合法")),
        "想逃出待恢复区的条目不能摊：{结果:?}"
    );
    assert!(
        !新盘.path().join("坏.txt").exists(),
        "越界的文件不该被写出来"
    );
    assert!(
        !新盘.path().join("data/restore-pending").exists(),
        "条目名不过关就不该摊"
    );
}

#[test]
fn 白名单之外的条目不能导入() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    let 导出 = export_instance(&root, &conn).expect("导出应当成功");
    drop(conn);

    // 名字不越界，但不在约定的前缀清单里：要么格式烂了，要么有人塞的。
    let 包路径 = Path::new(&导出.exported_path);
    重打包(包路径, |条目| {
        let mut 加了 = 条目;
        加了.push(("额外的东西/可疑.bin".to_string(), "不明内容".as_bytes().to_vec()));
        加了
    });

    let 新盘 = tempfile::tempdir().expect("创建临时目录");
    let 结果 = import_package(新盘.path(), 包路径);

    assert!(
        matches!(结果, Err(BackupError::InvalidPackage(ref 说明)) if 说明.contains("约定之外")),
        "白名单之外的内容不能摊：{结果:?}"
    );
}

#[test]
fn 来自更新版本的外来包会被挡住() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    let 导出 = export_instance(&root, &conn).expect("导出应当成功");
    drop(conn);

    // 把清单里的 schema 版本改大。版本关在核对校验和之前——
    // 清单一换，schema 对不上就当场拦下，校验和还没轮到看。
    let 包路径 = Path::new(&导出.exported_path);
    重打包(包路径, |条目| {
        条目
            .into_iter()
            .map(|(名, 内容)| {
                if 名 == "manifest.json" {
                    let 文本 = String::from_utf8(内容).expect("清单是文本");
                    let mut 清单: serde_json::Value =
                        serde_json::from_str(&文本).expect("清单是 JSON");
                    清单["schema_version"] = serde_json::json!(999);
                    let 新内容 = serde_json::to_vec_pretty(&清单).expect("序列化清单");
                    (名, 新内容)
                } else {
                    (名, 内容)
                }
            })
            .collect()
    });

    let 新盘 = tempfile::tempdir().expect("创建临时目录");
    let 结果 = import_package(新盘.path(), 包路径);

    match 结果 {
        Err(BackupError::IncompatibleSchema {
            backup_version,
            app_version,
        }) => {
            assert_eq!(backup_version, 999, "要报出包的版本");
            assert!(app_version < 999, "要报出当前应用认到的版本");
        }
        其他 => panic!("应当报版本不兼容，实际是：{其他:?}"),
    }
    assert!(
        !新盘.path().join("data/restore-pending").exists(),
        "版本不兼容就不该摊到待恢复区"
    );
}

#[test]
fn 读不到的外来包报包不合法() {
    let 新盘 = tempfile::tempdir().expect("创建临时目录");

    let 结果 = import_package(新盘.path(), Path::new("/不存在/的包.zip"));

    assert!(
        matches!(结果, Err(BackupError::InvalidPackage(ref 说明)) if 说明.contains("读不到实例包")),
        "读不到的包要直说：{结果:?}"
    );
}
