//! 工具注册表仓储的集成测试。
//!
//! 工具表描述「这个工具是什么、要什么权限、能不能用」，
//! 版本表描述「某次执行用的是哪一版」——与技能同一套路。

use vp_domain::ports::ToolRepository;
use vp_domain::skill::tool::{Tool, ToolVersion};
use vp_storage::repository::SqliteToolRepository;
use vp_storage::sqlite::{apply_migrations, open_database};

fn 临时数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    (dir, conn)
}

fn 工具(id: &str) -> Tool {
    Tool::new(id, id, "说明", r#"["read"]"#).expect("造工具")
}

#[test]
fn 工具能存取() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteToolRepository::new(&conn);

    仓储.save_tool(&工具("knowledge.search")).expect("保存工具");

    let 读到 = 仓储.load_tool("knowledge.search").expect("读取工具").expect("工具在");
    assert_eq!(读到.tool_id, "knowledge.search");
    assert_eq!(读到.permissions, r#"["read"]"#);
    assert!(读到.enabled, "默认是能用的");
}

#[test]
fn 停用的工具不列在可用清单里() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteToolRepository::new(&conn);

    let mut 停用的 = 工具("expression.generate");
    停用的.enabled = false;
    仓储.save_tool(&停用的).expect("保存工具");

    assert_eq!(仓储.list_tools(true).expect("列工具").len(), 0, "停用的不算能用");
    assert_eq!(仓储.list_tools(false).expect("列工具").len(), 1, "全部清单里还有它");
}

#[test]
fn 工具版本能存取且按新旧排() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteToolRepository::new(&conn);
    仓储.save_tool(&工具("knowledge.search")).expect("保存工具");

    仓储
        .save_version(&ToolVersion::new("v1", "knowledge.search", "1.0.0").expect("造版本"))
        .expect("保存版本");
    仓储
        .save_version(&ToolVersion::new("v2", "knowledge.search", "1.10.0").expect("造版本"))
        .expect("保存版本");

    let 版本们 = 仓储.list_versions("knowledge.search").expect("列版本");
    assert_eq!(版本们.len(), 2);
    // 版本号不是字符串大小：1.10.0 比 1.0.0 新。
    assert_eq!(版本们[0].version, "1.10.0", "新的在前：{版本们:?}");

    let 最新 = 仓储
        .latest_version("knowledge.search")
        .expect("取最新版本")
        .expect("有版本");
    assert_eq!(最新.version, "1.10.0");
}

#[test]
fn 重复保存同一个工具是覆盖写入() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteToolRepository::new(&conn);

    仓储.save_tool(&工具("knowledge.search")).expect("保存工具");
    let mut 改过的 = 工具("knowledge.search");
    改过的.permissions = r#"["read","write"]"#.to_string();
    仓储.save_tool(&改过的).expect("覆盖保存");

    let 读到 = 仓储.load_tool("knowledge.search").expect("读取工具").expect("工具在");
    assert_eq!(读到.permissions, r#"["read","write"]"#);
    assert_eq!(仓储.list_tools(false).expect("列工具").len(), 1, "不该多出工具");
}

#[test]
fn 配额能存取() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteToolRepository::new(&conn);

    let mut 带配额的 = 工具("web.fetch");
    带配额的.设配额(Some(5), Some(3600)).expect("设配额");
    仓储.save_tool(&带配额的).expect("保存工具");

    let 读到 = 仓储.load_tool("web.fetch").expect("读取工具").expect("工具在");
    assert_eq!(读到.quota_limit, Some(5));
    assert_eq!(读到.quota_window_seconds, Some(3600));
    assert_eq!(读到.配额(), Some((5, 3600)));
}

#[test]
fn 没配配额的读出来是空() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteToolRepository::new(&conn);

    仓储.save_tool(&工具("web.fetch")).expect("保存工具");

    let 读到 = 仓储.load_tool("web.fetch").expect("读取工具").expect("工具在");
    assert_eq!(读到.quota_limit, None, "没配就是不限");
    assert_eq!(读到.quota_window_seconds, None);
    assert_eq!(读到.配额(), None);
}

#[test]
fn 清掉配额就是回到不限() {
    let (_dir, conn) = 临时数据库();
    let 仓储 = SqliteToolRepository::new(&conn);

    let mut 带配额的 = 工具("web.fetch");
    带配额的.设配额(Some(5), Some(3600)).expect("设配额");
    仓储.save_tool(&带配额的).expect("保存工具");

    // 清掉：两个都空 = 不限。
    带配额的.设配额(None, None).expect("清配额");
    仓储.save_tool(&带配额的).expect("保存工具");

    let 读到 = 仓储.load_tool("web.fetch").expect("读取工具").expect("工具在");
    assert_eq!(读到.quota_limit, None);
    assert_eq!(读到.quota_window_seconds, None);
}
