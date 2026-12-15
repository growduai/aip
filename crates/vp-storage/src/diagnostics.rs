//! 日志与诊断。
//!
//! 依据 `docs/v-people-single-machine-architecture-v1.2.md` §12 的 P6：
//! 「用户可以查看和管理所有本地数据」。
//!
//! 日志落在实例自己的 `data/logs/` 里：出了事要能查，
//! 但日志不能跑到别处去——它是本机的东西。

use std::io::Write;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::error::StorageError;

/// 一条日志。
///
/// 结构定义在领域层（`vp_domain::instance`）——端口接口要提到它，
/// 而端口属于领域层。这里只是把它带出来。
pub use vp_domain::instance::LogEntry;

/// 诊断报告。
///
/// 结构定义在领域层（`vp_domain::instance`）——端口接口要提到它，
/// 而端口属于领域层。这里只是把它带出来。
pub use vp_domain::instance::DiagnosticReport;

/// 诊断包与任务摘要。
///
/// 结构定义在领域层（`vp_domain::instance`）——端口接口要提到它们，
/// 而端口属于领域层。这里只是把它们带出来。
pub use vp_domain::instance::{DiagnosticBundle, DiagnosticTask};

/// 单个日志文件的大小上限。超过就轮转。
pub const 单文件上限: u64 = 5 * 1024 * 1024;

/// 保留多少个日志文件。超出的从最旧的删。
pub const 保留份数: usize = 30;

/// 日志目录。
fn 日志目录(root: &Path) -> PathBuf {
    root.join("data").join("logs")
}

/// 日志文件大小（不存在就是 0）。
fn 文件大小(路径: &Path) -> u64 {
    std::fs::metadata(路径).map(|m| m.len()).unwrap_or(0)
}

/// 轮转：把当前的日志挪成带序号的，再开一个新的。
///
/// 序号从 1 开始，命名用 `-` 而不是 `.`：`vpeople-2026-11-28-1.log`
/// 在字典序里排在 `vpeople-2026-11-28.log` **前面**，读日志时倒着读
/// 才先读到最新的那个。
fn 轮转(目录: &Path, 日期: &str) -> Result<(), StorageError> {
    let 当前 = 目录.join(format!("vpeople-{日期}.log"));
    if !当前.exists() {
        return Ok(());
    }
    let mut 序号 = 1u32;
    loop {
        let 目标 = 目录.join(format!("vpeople-{日期}-{序号}.log"));
        if !目标.exists() {
            std::fs::rename(&当前, &目标)?;
            return Ok(());
        }
        序号 += 1;
        if 序号 > 1000 {
            // 轮转不了就别把日志写崩了：留着当前文件继续写。
            return Ok(());
        }
    }
}

/// 清理旧日志：只留最新的 `保留份数` 个。
///
/// 日志是本机的东西，但也不能无限长——磁盘满了谁都别想用。
fn 清理旧日志(目录: &Path) -> Result<(), StorageError> {
    let mut 文件: Vec<PathBuf> = std::fs::read_dir(目录)?
        .filter_map(|项| 项.ok().map(|项| 项.path()))
        .filter(|路径| {
            路径
                .file_name()
                .and_then(|名| 名.to_str())
                .map(|名| 名.starts_with("vpeople-") && 名.ends_with(".log"))
                .unwrap_or(false)
        })
        .collect();
    文件.sort();

    if 文件.len() <= 保留份数 {
        return Ok(());
    }
    for 路径 in 文件.iter().take(文件.len() - 保留份数) {
        let _ = std::fs::remove_file(路径);
    }
    Ok(())
}

/// 写一条日志。
///
/// 写不进去也不能把应用搞崩：日志是给人看的，
/// 不能因为磁盘满了就让数字人罢工。
pub fn write_log(root: &Path, level: &str, message: &str) -> Result<(), StorageError> {
    let 目录 = 日志目录(root);
    std::fs::create_dir_all(&目录)?;

    // 到了上限就轮转：日志不能无限长。
    let 日期 = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let 当前 = 目录.join(format!("vpeople-{日期}.log"));
    if 文件大小(&当前) > 单文件上限 {
        let _ = 轮转(&目录, &日期);
    }

    let 文件名 = format!("vpeople-{日期}.log");
    let 行 = format!(
        "{} [{}] {}\n",
        chrono::Utc::now().to_rfc3339(),
        level.to_ascii_uppercase(),
        message
    );

    use std::io::Write;
    let mut 文件 = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(目录.join(文件名))?;
    文件.write_all(行.as_bytes())?;

    // 写完顺手清一遍旧的：日志是本机的东西，也不能无限长。
    let _ = 清理旧日志(&目录);
    Ok(())
}

/// 读最近的日志，按时间倒序。
pub fn read_logs(root: &Path, limit: usize) -> Result<Vec<LogEntry>, StorageError> {
    let 目录 = 日志目录(root);
    if !目录.exists() {
        return Ok(Vec::new());
    }

    let mut 文件名列表: Vec<PathBuf> = std::fs::read_dir(&目录)?
        .filter_map(|项| 项.ok().map(|项| 项.path()))
        .filter(|路径| 路径.extension().map(|后缀| 后缀 == "log").unwrap_or(false))
        .collect();
    文件名列表.sort();

    let mut 条目 = Vec::new();
    for 路径 in 文件名列表.into_iter().rev() {
        let 原文 = std::fs::read_to_string(&路径)?;
        for 行 in 原文.lines().rev() {
            if let Some(记录) = 解析日志行(行) {
                // 已经是「新的在前」地读，直接往后接就行。
                条目.push(记录);
                if 条目.len() >= limit {
                    return Ok(条目);
                }
            }
        }
    }
    Ok(条目)
}

/// 解析一行日志。
fn 解析日志行(行: &str) -> Option<LogEntry> {
    // 格式：`<时刻> [级别] <内容>`
    let 头 = 行.split_once(" [")?;
    let 级别与内容 = 头.1.split_once("] ")?;
    Some(LogEntry {
        level: 级别与内容.0.to_ascii_lowercase(),
        message: 级别与内容.1.to_string(),
        at: 头.0.to_string(),
    })
}

/// 出一份诊断报告。
///
/// 报告只读不改：诊断是给人看现状的，不是给人改数据的。
pub fn diagnose(
    root: &Path,
    conn: &Connection,
    app_version: &str,
    provider_id: &str,
) -> Result<DiagnosticReport, StorageError> {
    let 数据库 = crate::bootstrap::database_path(root);
    let schema_version = crate::sqlite::current_schema_version(conn)?;
    let latest_schema_version = crate::sqlite::migrations()
        .last()
        .map(|迁移| 迁移.version)
        .unwrap_or(0);
    let table_count = crate::sqlite::user_tables(conn).len();

    let (asset_files, asset_bytes) = 统计目录(&root.join("data").join("assets"))?;
    let backup_count = crate::backup::list_backups(root)
        .map(|列表| 列表.len())
        .unwrap_or(0);

    Ok(DiagnosticReport {
        app_version: app_version.to_string(),
        root: root.to_string_lossy().to_string(),
        database: 数据库.to_string_lossy().to_string(),
        schema_version,
        latest_schema_version,
        table_count,
        asset_files,
        asset_bytes,
        backup_count,
        provider_id: provider_id.to_string(),
    })
}

/// 统计一个目录里的文件数与字节数。
fn 统计目录(目录: &Path) -> Result<(usize, u64), StorageError> {
    if !目录.exists() {
        return Ok((0, 0));
    }

    let mut 文件数 = 0usize;
    let mut 字节数 = 0u64;
    for 项 in std::fs::read_dir(目录)? {
        let 项 = 项?;
        let 路径 = 项.path();
        if 路径.is_dir() {
            let (子文件, 子字节) = 统计目录(&路径)?;
            文件数 += 子文件;
            字节数 += 子字节;
        } else {
            文件数 += 1;
            字节数 += std::fs::metadata(&路径)?.len();
        }
    }
    Ok((文件数, 字节数))
}

/// 清空日志：把日志目录里的本仓日志全部删掉。
///
/// 轮转与清理旧文件是自动的，「现在全清」是用户显式要的动作——
/// 界面上先确认，这里只管删干净。
pub fn 清空日志(root: &Path) -> Result<(), StorageError> {
    let 目录 = 日志目录(root);
    if !目录.exists() {
        return Ok(());
    }
    for 项 in std::fs::read_dir(&目录)? {
        let 项 = 项?;
        let 路径 = 项.path();
        let 是本仓日志 = 路径
            .file_name()
            .and_then(|名| 名.to_str())
            .map(|名| 名.starts_with("vpeople-") && 名.ends_with(".log"))
            .unwrap_or(false);
        if 是本仓日志 {
            std::fs::remove_file(&路径)?;
        }
    }
    Ok(())
}

/// 最近的任务摘要：诊断包里给支持看的那份账。
///
/// **错误截到前 200 字**：退出码在错误文本的开头，够定位即可；
/// 整段错误可能带着中间产物的话，那不属于诊断包该带的东西。
pub fn 最近任务摘要(
    conn: &Connection,
    limit: usize,
) -> Result<Vec<DiagnosticTask>, StorageError> {
    let mut stmt =
        conn.prepare("SELECT task_id, task_type, status, error FROM tasks ORDER BY created_at DESC LIMIT ?1")?;
    let 行集 = stmt.query_map([limit as i64], |row| {
        Ok(DiagnosticTask {
            task_id: row.get(0)?,
            task_type: row.get(1)?,
            status: row.get(2)?,
            error: row.get::<_, Option<String>>(3)?.map(|错| 截断(&错, 200)),
        })
    })?;
    let mut 摘要 = Vec::new();
    for 行 in 行集 {
        摘要.push(行?);
    }
    Ok(摘要)
}

/// 把文本截到前 `上限` 个字符，**别切在多字节字符中间**。
fn 截断(文本: &str, 上限: usize) -> String {
    if 文本.chars().count() <= 上限 {
        return 文本.to_string();
    }
    文本.chars().take(上限).collect()
}

/// 导出诊断包：内容写成一个 zip（`report.json` + 可选的 `logs.txt`），
/// 落进导出目录，返回包的路径。
///
/// **脱敏在装配时做完**（产品化设计 §9.2）：写包的只管落盘，
/// 不做二次过滤——谁装配谁担保里面没有密钥与源资料。
pub fn 导出诊断包(root: &Path, 包: &DiagnosticBundle) -> Result<String, StorageError> {
    let 导出目录 = root.join("data").join("exports");
    std::fs::create_dir_all(&导出目录)?;

    let 时刻 = chrono::Utc::now();
    let 文件名 = format!(
        "diagnostics-{}-{:09}.zip",
        时刻.format("%Y%m%d-%H%M%S"),
        时刻.timestamp_subsec_nanos()
    );
    let 包路径 = 导出目录.join(&文件名);
    let 文件 = std::fs::File::create(&包路径)?;
    let mut 压缩包 = zip::ZipWriter::new(文件);
    let 选项 =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

    let 报告 = serde_json::to_vec_pretty(包)
        .map_err(|错误| StorageError::InvalidData(format!("诊断包序列化失败：{错误}")))?;
    // zip 的错误按「包写坏了」报：写不进一个本地新文件，多半是磁盘的事。
    let mut 落条目 = |名: &str, 内容: &[u8]| -> Result<(), StorageError> {
        压缩包
            .start_file(名, 选项)
            .map_err(|错误| StorageError::InvalidData(format!("诊断包写 {名} 失败：{错误}")))?;
        压缩包
            .write_all(内容)
            .map_err(|错误| StorageError::InvalidData(format!("诊断包写 {名} 失败：{错误}")))?;
        Ok(())
    };
    落条目("report.json", &报告)?;

    if let Some(日志) = &包.logs {
        let 文本 = 日志
            .iter()
            .map(|条目| format!("{} [{}] {}\n", 条目.at, 条目.level.to_ascii_uppercase(), 条目.message))
            .collect::<String>();
        落条目("logs.txt", 文本.as_bytes())?;
    }

    压缩包
        .finish()
        .map_err(|错误| StorageError::InvalidData(format!("诊断包收尾失败：{错误}")))?;
    Ok(包路径.to_string_lossy().to_string())
}
