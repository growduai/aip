//! 日志与诊断的集成测试。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「用户可以查看和管理所有本地数据」——出了事要能查。

use vp_storage::diagnostics::{
    diagnose, read_logs, write_log, 导出诊断包, 清空日志, 最近任务摘要,
};
use vp_domain::instance::{
    DiagnosticBundle, DiagnosticConfigSummary, DiagnosticReport, EnginePin,
};
use vp_storage::sqlite::{apply_migrations, open_database};

fn 实例() -> (tempfile::TempDir, std::path::PathBuf) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path().to_path_buf();
    std::fs::create_dir_all(root.join("data/assets/knowledge")).expect("建资产目录");
    std::fs::write(root.join("data/assets/knowledge/笔记.md"), "内容").expect("写资产");

    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    drop(conn);
    (dir, root)
}

#[test]
fn 写的日志能读回来() {
    let (_dir, root) = 实例();

    write_log(&root, "info", "应用启动").expect("写日志应当成功");
    write_log(&root, "error", "出了点事").expect("写日志应当成功");

    let 日志 = read_logs(&root, 10).expect("读日志应当成功");

    assert_eq!(日志.len(), 2);
    assert_eq!(日志[0].message, "出了点事", "最近的排在前面");
    assert_eq!(日志[0].level, "error");
    assert_eq!(日志[1].message, "应用启动");
    assert_eq!(日志[1].level, "info");
    assert!(!日志[0].at.is_empty(), "每条日志都要带时刻");
}

#[test]
fn 没有日志时读出空列表() {
    let (_dir, root) = 实例();

    assert!(read_logs(&root, 10).expect("读日志不报错").is_empty());
}

#[test]
fn 日志只带最近的几条() {
    let (_dir, root) = 实例();

    for 序 in 0..5 {
        write_log(&root, "info", &format!("第 {序} 条")).expect("写日志应当成功");
    }

    let 日志 = read_logs(&root, 2).expect("读日志应当成功");

    assert_eq!(日志.len(), 2);
    assert_eq!(日志[0].message, "第 4 条");
}

#[test]
fn 诊断报告说清实例的现状() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");

    let 报告 = diagnose(&root, &conn, "0.1.0", "local").expect("出诊断报告应当成功");

    assert_eq!(报告.app_version, "0.1.0");
    assert_eq!(报告.provider_id, "local");
    assert_eq!(报告.schema_version, 报告.latest_schema_version, "迁移都应用过了");
    assert_eq!(报告.table_count, 36, "业务表 36 张");
    assert_eq!(报告.asset_files, 1);
    assert!(报告.asset_bytes > 0);
    assert_eq!(报告.backup_count, 0);
    assert!(报告.root.contains("vpeople") || !报告.root.is_empty());
}

#[test]
fn 诊断报告数得出备份数量() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    vp_storage::backup::create_backup(&root, &conn).expect("建备份应当成功");

    let 报告 = diagnose(&root, &conn, "0.1.0", "local").expect("出诊断报告应当成功");

    assert_eq!(报告.backup_count, 1);
}

#[test]
fn 日志超过上限会轮转() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path();

    // 写一个超大的当天日志：写下一条就该轮转了。
    let 日志目录 = root.join("data/logs");
    std::fs::create_dir_all(&日志目录).expect("建日志目录");
    let 日期 = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let 当前 = 日志目录.join(format!("vpeople-{日期}.log"));
    std::fs::write(&当前, vec![b'x'; (vp_storage::diagnostics::单文件上限 + 1) as usize])
        .expect("写大日志");

    write_log(root, "info", "轮转之后的一条").expect("写日志应当成功");

    let 轮转件 = 日志目录.join(format!("vpeople-{日期}-1.log"));
    assert!(轮转件.exists(), "超上限的日志要轮转成带序号的");
    assert!(
        当前.exists(),
        "轮转之后要开一个新的当天日志"
    );
}

#[test]
fn 旧日志只留固定份数() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let root = dir.path();
    let 日志目录 = root.join("data/logs");
    std::fs::create_dir_all(&日志目录).expect("建日志目录");

    // 造一堆旧日志。
    for 序号 in 0..(vp_storage::diagnostics::保留份数 + 5) {
        std::fs::write(
            日志目录.join(format!("vpeople-2020-01-{:02}.log", 序号)),
            "旧日志",
        )
        .expect("写旧日志");
    }

    write_log(root, "info", "新的一条").expect("写日志应当成功");

    let 剩下 = std::fs::read_dir(&日志目录)
        .expect("读日志目录")
        .filter_map(|项| 项.ok())
        .filter(|项| {
            项.path()
                .file_name()
                .and_then(|名| 名.to_str())
                .map(|名| 名.starts_with("vpeople-"))
                .unwrap_or(false)
        })
        .count();

    assert!(
        剩下 <= vp_storage::diagnostics::保留份数 + 1,
        "旧日志要清掉，剩下 {剩下} 份"
    );
}

/// 造一个诊断包：内容随便填，够写包就行。
fn 诊断包(root: &std::path::Path, 带日志: Option<Vec<vp_domain::instance::LogEntry>>) -> DiagnosticBundle {
    DiagnosticBundle {
        report: DiagnosticReport {
            app_version: "0.1.0".to_string(),
            root: root.to_string_lossy().to_string(),
            database: root.join("data/vpeople.sqlite").to_string_lossy().to_string(),
            schema_version: 1,
            latest_schema_version: 1,
            table_count: 36,
            asset_files: 1,
            asset_bytes: 2,
            backup_count: 0,
            provider_id: "local".to_string(),
        },
        os: "linux".to_string(),
        arch: "x86_64".to_string(),
        generated_at: "2026-12-14T00:00:00Z".to_string(),
        engines: vec![EnginePin {
            name: "aim".to_string(),
            commit: "0123456789abcdef0123456789abcdef01234567".to_string(),
        }],
        config: DiagnosticConfigSummary {
            switches: vec![("privacy.allow_remote_calls".to_string(), false)],
            providers: vec![],
            model_profile_count: 0,
        },
        recent_tasks: vec![],
        logs: 带日志,
    }
}

#[test]
fn 清空日志把日志删干净() {
    let (_dir, root) = 实例();
    write_log(&root, "info", "一条").expect("写日志");
    write_log(&root, "error", "两条").expect("写日志");
    assert!(!read_logs(&root, 10).expect("读日志").is_empty());

    清空日志(&root).expect("清空日志应当成功");

    assert!(read_logs(&root, 10).expect("读日志").is_empty(), "清空之后不该再有日志");
}

#[test]
fn 清空日志对没有日志的实例不动任何东西() {
    let (_dir, root) = 实例();
    清空日志(&root).expect("没有日志时清空也不该报错");
}

#[test]
fn 任务摘要只带标识类型状态与截断的错误() {
    let (_dir, root) = 实例();
    let conn = open_database(&root.join("data/vpeople.sqlite")).expect("打开数据库");
    conn.execute(
        "INSERT INTO v_people (person_id, display_name, positioning, instance_id, created_at, updated_at)
         VALUES ('p1', '数字人', '定位', 'inst-1', '2026-12-14T00:00:00Z', '2026-12-14T00:00:00Z')",
        [],
    )
    .expect("建数字人");
    // 错误文本故意超长：截断要发生在字符边界上，不切出半个字。
    let 长错误 = "退出码 1：".to_string() + &"中间产物的话说了一遍又一遍又一遍".repeat(20);
    conn.execute(
        "INSERT INTO tasks (task_id, person_id, task_type, status, error, created_at)
         VALUES ('t1', 'p1', 'blog', 'failed', ?1, '2026-12-14T00:00:00Z')",
        [&长错误],
    )
    .expect("建任务");

    let 摘要 = 最近任务摘要(&conn, 20).expect("查任务摘要应当成功");

    assert_eq!(摘要.len(), 1);
    assert_eq!(摘要[0].task_id, "t1");
    assert_eq!(摘要[0].status, "failed");
    let 错误 = 摘要[0].error.as_ref().expect("失败任务要带错误");
    assert_eq!(错误.chars().count(), 200, "错误截到前 200 字");
    assert!(长错误.starts_with(错误), "截出来的是原文的前缀");
    // 300 字的原文只留 200 字：中间产物的长篇大论不进诊断包。
    assert!(长错误.chars().count() > 200);
}

#[test]
fn 诊断包落进导出目录且勾了日志才带_logs() {
    let (_dir, root) = 实例();
    write_log(&root, "info", "一条日志").expect("写日志");

    // 不带日志：包里没有 logs.txt。
    let 无日志 = DiagnosticBundle {
        logs: None,
        ..诊断包(&root, None)
    };
    let 路径 = 导出诊断包(&root, &无日志).expect("导出应当成功");
    assert!(路径.contains("data/exports"), "包在导出目录里：{路径}");
    assert!(std::path::Path::new(&路径).exists());
    let 字节 = std::fs::read(&路径).expect("读包");
    let mut 压缩包 = zip::ZipArchive::new(std::io::Cursor::new(字节)).expect("打开包");
    let 条目: Vec<String> = (0..压缩包.len())
        .map(|序| {
            压缩包
                .by_index(序)
                .expect("读条目")
                .name()
                .expect("读条目名")
                .to_string()
        })
        .collect();
    assert!(条目.contains(&"report.json".to_string()), "包里要有 report.json：{条目:?}");
    assert!(!条目.contains(&"logs.txt".to_string()), "没勾日志就不该有 logs.txt：{条目:?}");

    // 带日志：包里有 logs.txt，内容能对上。
    let 日志 = read_logs(&root, 10).expect("读日志");
    let 带日志 = 诊断包(&root, Some(日志));
    let 路径 = 导出诊断包(&root, &带日志).expect("导出应当成功");
    let 字节 = std::fs::read(&路径).expect("读包");
    let mut 压缩包 = zip::ZipArchive::new(std::io::Cursor::new(字节)).expect("打开包");
    let mut 条目 = 压缩包
        .by_name("logs.txt")
        .expect("勾了日志就该有 logs.txt");
    let mut 内容 = String::new();
    std::io::Read::read_to_string(&mut 条目, &mut 内容).expect("读日志片段");
    assert!(内容.contains("一条日志"), "日志片段要有内容：{内容}");
}
