//! 用户自定义工具仓储的集成测试。
//!
//! 这一张表存「怎么调」：方法、地址、时限与密钥**引用**。
//! 工具本身在 `tools` 表里——权限闸与配额闸查的是注册表
//! （`docs/kernel.md` §2.9.1）。
//!
//! **最要紧的一条**：库里不能出现密钥本身。

use vp_domain::ports::{ToolRepository, UserToolRepository};
use vp_domain::skill::tool::Tool;
use vp_domain::skill::user_tool::UserTool;
use vp_storage::repository::{SqliteToolRepository, SqliteUserToolRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

fn 临时数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    (dir, conn)
}

/// 造一个用户工具。
fn 用户工具(id: &str, 方法: &str) -> UserTool {
    UserTool::new(
        id,
        "我的接口",
        "调一个自己的接口",
        方法,
        "https://example.com/api",
        20,
        None,
    )
    .expect("造用户工具")
}

#[test]
fn 用户工具能存取() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteUserToolRepository::new(&conn);
    // 外键指着 tools：注册表里得有这一行。
    SqliteToolRepository::new(&conn)
        .save_tool(&Tool::new("my.api", "我的接口", "说明", r#"["execute"]"#).expect("造工具"))
        .expect("写工具");

    仓储.save_user_tool(&用户工具("my.api", "GET")).expect("保存用户工具");

    let 读到 = 仓储.load_user_tool("my.api").expect("读取").expect("工具在");
    assert_eq!(读到.tool_id, "my.api");
    assert_eq!(读到.method, "GET");
    assert_eq!(读到.url, "https://example.com/api");
    assert_eq!(读到.timeout_seconds, 20);
    assert!(读到.secret_ref.is_none());
}

#[test]
fn 重复保存是改不是重置() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteUserToolRepository::new(&conn);
    SqliteToolRepository::new(&conn)
        .save_tool(&Tool::new("my.api", "我的接口", "说明", r#"["execute"]"#).expect("造工具"))
        .expect("写工具");

    let mut 工具 = 用户工具("my.api", "GET");
    仓储.save_user_tool(&工具).expect("保存");

    工具.method = "POST".to_string();
    工具.url = "https://example.com/v2".to_string();
    仓储.save_user_tool(&工具).expect("改一次");

    let 读到 = 仓储.load_user_tool("my.api").expect("读取").expect("工具在");
    assert_eq!(读到.method, "POST");
    assert_eq!(读到.url, "https://example.com/v2");
    assert_eq!(仓储.list_user_tools().expect("列表").len(), 1, "不该多出一行");
}

#[test]
fn 能列全部用户工具() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteUserToolRepository::new(&conn);
    let 工具仓储 = SqliteToolRepository::new(&conn);
    for id in ["my.a", "my.b"] {
        工具仓储
            .save_tool(&Tool::new(id, "我的接口", "说明", r#"["execute"]"#).expect("造工具"))
            .expect("写工具");
        仓储.save_user_tool(&用户工具(id, "GET")).expect("保存");
    }

    let 全部 = 仓储.list_user_tools().expect("列表");
    assert_eq!(全部.len(), 2);
    let 标识: Vec<&str> = 全部.iter().map(|工具| 工具.tool_id.as_str()).collect();
    assert!(标识.contains(&"my.a") && 标识.contains(&"my.b"), "{标识:?}");
}

#[test]
fn 能删掉用户工具() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteUserToolRepository::new(&conn);
    SqliteToolRepository::new(&conn)
        .save_tool(&Tool::new("my.api", "我的接口", "说明", r#"["execute"]"#).expect("造工具"))
        .expect("写工具");
    仓储.save_user_tool(&用户工具("my.api", "GET")).expect("保存");

    仓储.delete_user_tool("my.api").expect("删除");

    assert!(仓储.load_user_tool("my.api").expect("读取").is_none());
}

#[test]
fn 库里存的是引用不是密钥() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteUserToolRepository::new(&conn);
    SqliteToolRepository::new(&conn)
        .save_tool(&Tool::new("my.api", "我的接口", "说明", r#"["execute"]"#).expect("造工具"))
        .expect("写工具");

    let mut 工具 = 用户工具("my.api", "GET");
    工具.secret_ref = Some("env:MY_API_TOKEN".to_string());
    仓储.save_user_tool(&工具).expect("保存");

    // **直接翻表**：看看列里躺着的到底是什么。
    let 值: String = conn
        .query_row(
            "SELECT secret_ref FROM user_tools WHERE tool_id = 'my.api'",
            [],
            |行| 行.get(0),
        )
        .expect("读列");
    assert_eq!(值, "env:MY_API_TOKEN");
    assert!(!值.contains("sk-"), "密钥本身不能进库：{值}");
}

#[test]
fn 没有的工具读出来是空() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteUserToolRepository::new(&conn);

    assert!(仓储.load_user_tool("没有这个工具").expect("读取").is_none());
    assert!(仓储.list_user_tools().expect("列表").is_empty());
}
