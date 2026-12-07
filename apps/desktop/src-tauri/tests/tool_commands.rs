//! 桌面端工具注册表命令的集成测试。
//!
//! 覆盖 `docs/ui.md` §4.8 的「工具」模块：首次启动有内置工具、启停会被记住。

use v_people_desktop_lib::tool::{
    delete_user_tool_of, get_user_tool_of, list_tool_versions_of, list_tools_of, list_user_tools_of,
    register_user_tool_of, set_tool_quota_of, toggle_tool_of, tool_quota_usage_of, 注册用户工具入参,
};
use v_people_desktop_lib::AppState;

mod common;

/// 建一个状态。
fn 状态(root: &std::path::Path) -> AppState {
    common::状态(root)
}

#[test]
fn 首次启动就有内置工具() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 工具们 = list_tools_of(&state).expect("列工具");

    assert!(!工具们.is_empty(), "首次启动就该种下内置工具");
    assert!(
        工具们.iter().any(|工具| 工具.tool_id == "knowledge.search"),
        "知识检索该在注册表里：{工具们:?}"
    );
    let 那条 = 工具们
        .iter()
        .find(|工具| 工具.tool_id == "knowledge.search")
        .expect("知识检索在");
    assert!(那条.enabled, "内置工具默认是能用的");
    assert!(那条.permissions.contains("read"), "它要 read 权限：{那条:?}");
}

#[test]
fn 停用工具会记住() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 停用 = toggle_tool_of(&state, "knowledge.search", false).expect("停用工具");
    assert!(!停用.enabled, "停用后 enabled 要为假");

    let 再列 = list_tools_of(&state).expect("列工具");
    let 那条 = 再列
        .iter()
        .find(|工具| 工具.tool_id == "knowledge.search")
        .expect("工具还在");
    assert!(!那条.enabled, "停用要记住了，不能重启就回来");
}

#[test]
fn 启停不存在的工具会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 错误 = toggle_tool_of(&state, "没有这个工具", true).expect_err("不存在的工具不能启停");

    assert!(错误.contains("没有这个工具"), "要说清是哪个工具：{错误}");
}

#[test]
fn 工具带着它的版本号() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 工具们 = list_tools_of(&state).expect("列工具");
    let 那条 = 工具们
        .iter()
        .find(|工具| 工具.tool_id == "knowledge.search")
        .expect("知识检索在");

    // 工具版本不能只活在库里——界面上要看得见。
    assert!(
        !那条.versions.is_empty(),
        "内置工具种下时就有版本，列表里却空着：{那条:?}"
    );
    assert_eq!(那条.versions[0], "1.0.0");
}

#[test]
fn 能列出某个工具的全部版本() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 版本 = list_tool_versions_of(&state, "knowledge.search").expect("列版本");

    assert_eq!(版本.len(), 1, "内置工具种下一版：{版本:?}");
    assert_eq!(版本[0].version, "1.0.0");
    assert_eq!(版本[0].tool_id, "knowledge.search");
}

#[test]
fn 没有的工具没有版本() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 版本 = list_tool_versions_of(&state, "没有这个工具").expect("列版本");

    assert!(版本.is_empty(), "没有的工具不该编出版本来：{版本:?}");
}

#[test]
fn 配额设了会记住() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 设好的 = set_tool_quota_of(&state, "web.fetch", Some(5), Some(3600)).expect("设配额");
    assert_eq!(设好的.quota_limit, Some(5));
    assert_eq!(设好的.quota_window_seconds, Some(3600));

    // **重新读一遍还是它**：配额存进注册表了，不是只在内存里。
    let 再列 = list_tools_of(&state).expect("列工具");
    let 那条 = 再列
        .iter()
        .find(|工具| 工具.tool_id == "web.fetch")
        .expect("浏览网页在");
    assert_eq!(那条.quota_limit, Some(5));
    assert_eq!(那条.quota_window_seconds, Some(3600));
}

#[test]
fn 配额只填一半会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 错误 = set_tool_quota_of(&state, "web.fetch", Some(5), None).expect_err("只填限额该报错");

    assert!(错误.contains("窗口"), "要说清缺哪个：{错误}");
}

#[test]
fn 配额余量是真的数出来的() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    set_tool_quota_of(&state, "web.fetch", Some(5), Some(3600)).expect("设配额");

    let 余量 = tool_quota_usage_of(&state, "web.fetch").expect("查余量");
    assert_eq!(余量.quota_limit, Some(5));
    assert_eq!(余量.quota_window_seconds, Some(3600));
    assert_eq!(余量.used, 0, "还没调过就是 0：{余量:?}");
    assert_eq!(余量.remaining, Some(5), "还剩 5 次：{余量:?}");
}

#[test]
fn 没配配额的工具余量是空的() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 余量 = tool_quota_usage_of(&state, "knowledge.search").expect("查余量");

    assert_eq!(余量.quota_limit, None);
    assert_eq!(余量.remaining, None, "不限就是没有「还剩几次」：{余量:?}");
}

#[test]
fn 注册用户工具能存下来() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 工具 = register_user_tool_of(&state, &注册用户工具入参 {
        tool_id: "my.api".to_string(),
        display_name: "我的接口".to_string(),
        description: "调一个自己的接口".to_string(),
        method: "GET".to_string(),
        url: "https://example.com/api".to_string(),
        timeout_seconds: 20,
        secret_ref: None,
    })
    .expect("注册用户工具");

    assert_eq!(工具.tool_id, "my.api");
    assert_eq!(工具.method, "GET");
    assert_eq!(工具.timeout_seconds, 20);
    assert!(工具.read_only, "GET 是只读的，不用人点头");

    // **重新读一遍还是它**：存进库了，不是只在内存里。
    let 再读 = get_user_tool_of(&state, "my.api").expect("读用户工具");
    assert_eq!(再读.url, "https://example.com/api");
}

#[test]
fn 用户工具也进工具注册表() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    register_user_tool_of(&state, &注册用户工具入参 {
        tool_id: "my.api".to_string(),
        display_name: "我的接口".to_string(),
        description: "说明".to_string(),
        method: "GET".to_string(),
        url: "https://example.com/api".to_string(),
        timeout_seconds: 20,
        secret_ref: None,
    })
    .expect("注册用户工具");

    // **注册表里也得有一行**：权限闸与配额闸查的是注册表。
    let 工具们 = list_tools_of(&state).expect("列工具");
    let 那条 = 工具们
        .iter()
        .find(|工具| 工具.tool_id == "my.api")
        .expect("用户工具在注册表里");
    assert!(那条.permissions.contains("execute"), "它要 execute：{那条:?}");
}

#[test]
fn 用户工具能列出来() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    register_user_tool_of(&state, &注册用户工具入参 {
        tool_id: "my.api".to_string(),
        display_name: "我的接口".to_string(),
        description: "说明".to_string(),
        method: "GET".to_string(),
        url: "https://example.com/api".to_string(),
        timeout_seconds: 20,
        secret_ref: None,
    })
    .expect("注册用户工具");

    let 用户工具 = list_user_tools_of(&state).expect("列用户工具");
    assert_eq!(用户工具.len(), 1);
    assert_eq!(用户工具[0].tool_id, "my.api");
}

#[test]
fn 密钥只存引用不存密钥本身() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 工具 = register_user_tool_of(&state, &注册用户工具入参 {
        tool_id: "my.api".to_string(),
        display_name: "我的接口".to_string(),
        description: "说明".to_string(),
        method: "GET".to_string(),
        url: "https://example.com/api".to_string(),
        timeout_seconds: 20,
        secret_ref: Some("env:MY_API_TOKEN".to_string()),
    })
    .expect("注册用户工具");

    // **界面与库里都只有引用**：密钥本身不进数据库、不进界面
    // （`docs/kernel.md` §5.4）。
    assert_eq!(工具.secret_ref, Some("env:MY_API_TOKEN".to_string()));
    assert!(
        !工具.secret_ref.as_deref().unwrap_or("").contains("sk-"),
        "不能是密钥本身：{工具:?}"
    );
}

#[test]
fn 写方法标出来要人点头() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 工具 = register_user_tool_of(&state, &注册用户工具入参 {
        tool_id: "my.write".to_string(),
        display_name: "我的写接口".to_string(),
        description: "说明".to_string(),
        method: "POST".to_string(),
        url: "https://example.com/api".to_string(),
        timeout_seconds: 20,
        secret_ref: None,
    })
    .expect("注册用户工具");

    assert!(!工具.read_only, "POST 有外部副作用，要人点头");
}

#[test]
fn 用户工具能删掉() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    register_user_tool_of(&state, &注册用户工具入参 {
        tool_id: "my.api".to_string(),
        display_name: "我的接口".to_string(),
        description: "说明".to_string(),
        method: "GET".to_string(),
        url: "https://example.com/api".to_string(),
        timeout_seconds: 20,
        secret_ref: None,
    })
    .expect("注册用户工具");

    delete_user_tool_of(&state, "my.api").expect("删除用户工具");

    assert!(list_user_tools_of(&state).expect("列用户工具").is_empty());
    // 注册表里那一行也删了——留着它，权限闸还认这个工具，
    // 而它已经调不了了。
    let 工具们 = list_tools_of(&state).expect("列工具");
    assert!(
        !工具们.iter().any(|工具| 工具.tool_id == "my.api"),
        "注册表里也不该还有它"
    );
}

#[test]
fn 跟内置工具撞名会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 错误 = register_user_tool_of(&state, &注册用户工具入参 {
        tool_id: "web.fetch".to_string(),
        display_name: "我的浏览".to_string(),
        description: "说明".to_string(),
        method: "GET".to_string(),
        url: "https://example.com/api".to_string(),
        timeout_seconds: 20,
        secret_ref: None,
    })
    .expect_err("跟内置工具撞名不行");

    assert!(错误.contains("内置工具"), "要说清为什么：{错误}");
}

#[test]
fn 密钥填了密钥本身会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = 状态(root.path());

    let 错误 = register_user_tool_of(&state, &注册用户工具入参 {
        tool_id: "my.api".to_string(),
        display_name: "我的接口".to_string(),
        description: "说明".to_string(),
        method: "GET".to_string(),
        url: "https://example.com/api".to_string(),
        timeout_seconds: 20,
        secret_ref: Some("sk-真的密钥".to_string()),
    })
    .expect_err("密钥本身不能当引用收");

    assert!(错误.contains("引用"), "要说清要填引用：{错误}");
}
