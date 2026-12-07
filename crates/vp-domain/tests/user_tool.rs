//! 用户自定义工具的领域规则测试。
//!
//! 依据 `docs/kernel.md` §2.9.1：用户工具**也是执行通道**，
//! 形态只有一个：HTTP（方法 + 地址 + 超时）+ 可选的**密钥引用**。
//!
//! **这些校验的意义是「说不清的工具进不来」**：地址不是 http、时限是零、
//! 方法不认识、密钥引用不是引用——每一条都是「界面上看着能用，
//! 跑起来才发现不行」。所以每一条都要被真的拦一次。

use vp_domain::skill::user_tool::{
    UserTool, UserToolError, 密钥引用前缀, 只读方法, 用户工具方法, 用户工具时限上限,
};

/// 造一个合法的用户工具。
fn 合法() -> UserTool {
    UserTool::new(
        "my.api",
        "我的接口",
        "调一个自己的接口",
        "GET",
        "https://example.com/api",
        20,
        None,
    )
    .expect("这些参数是合法的")
}

#[test]
fn 合法的工具能建出来() {
    let 工具 = 合法();

    assert_eq!(工具.tool_id, "my.api");
    assert_eq!(工具.method, "GET");
    assert_eq!(工具.timeout_seconds, 20);
    assert!(工具.secret_ref.is_none(), "没填就不该有密钥引用");
}

#[test]
fn 方法会被归成大写() {
    let 工具 = UserTool::new(
        "my.api",
        "我的接口",
        "说明",
        "get",
        "https://example.com/api",
        20,
        None,
    )
    .expect("小写方法也要认");

    assert_eq!(工具.method, "GET", "方法统一大写：不然「get」与「GET」是两种东西");
}

#[test]
fn 只读方法不触发人工确认() {
    let 只读 = 合法();
    assert!(只读.是只读(), "GET 不改外面的世界");
    assert!(只读方法.contains(&只读.method.as_str()));

    let 写 = UserTool::new(
        "my.write",
        "我的写接口",
        "说明",
        "POST",
        "https://example.com/api",
        20,
        None,
    )
    .expect("POST 合法");
    assert!(!写.是只读(), "POST 有外部副作用");
}

#[test]
fn 权限是执行() {
    let 工具 = 合法();

    assert_eq!(工具.权限(), vec!["execute".to_string()]);
}

#[test]
fn 缺标识不行() {
    let 错误 = UserTool::new("", "显示名", "说明", "GET", "https://example.com", 20, None)
        .expect_err("没有标识就分不清是哪一个工具");

    assert_eq!(错误, UserToolError::EmptyToolId);
}

#[test]
fn 缺显示名不行() {
    let 错误 = UserTool::new("my.api", "  ", "说明", "GET", "https://example.com", 20, None)
        .expect_err("没有显示名就分不清是哪一个工具");

    assert_eq!(错误, UserToolError::EmptyDisplayName);
}

#[test]
fn 跟内置工具撞名不行() {
    // 撞了名就分不清调的是哪一个——而且内置工具的行为会被用户改掉。
    let 错误 = UserTool::new(
        "web.fetch",
        "我的浏览",
        "说明",
        "GET",
        "https://example.com",
        20,
        None,
    )
    .expect_err("跟内置工具撞名不行");

    assert_eq!(错误, UserToolError::BuiltinConflict("web.fetch".to_string()));
}

#[test]
fn 方法不认识不行() {
    let 错误 = UserTool::new(
        "my.api",
        "显示名",
        "说明",
        "TRACE",
        "https://example.com",
        20,
        None,
    )
    .expect_err("不认识的方法不能收");

    assert_eq!(错误, UserToolError::BadMethod("TRACE".to_string()));
    // 方法清单是写死的：只有这五个。
    assert_eq!(
        用户工具方法,
        &["GET", "POST", "PUT", "PATCH", "DELETE"]
    );
}

#[test]
fn 地址不是http不行() {
    let 错误 = UserTool::new(
        "my.api",
        "显示名",
        "说明",
        "GET",
        "ftp://example.com",
        20,
        None,
    )
    .expect_err("不是 http 的地址跑不了");

    assert_eq!(错误, UserToolError::BadUrl("ftp://example.com".to_string()));
}

#[test]
fn 时限不是正数不行() {
    let 错误 = UserTool::new(
        "my.api",
        "显示名",
        "说明",
        "GET",
        "https://example.com",
        0,
        None,
    )
    .expect_err("零秒的时限等于不许跑");

    assert_eq!(错误, UserToolError::BadTimeout(0));
}

#[test]
fn 时限超过上限不行() {
    let 错误 = UserTool::new(
        "my.api",
        "显示名",
        "说明",
        "GET",
        "https://example.com",
        用户工具时限上限 + 1,
        None,
    )
    .expect_err("超过上限的时限不能收");

    assert_eq!(
        错误,
        UserToolError::TimeoutTooLong(用户工具时限上限 + 1)
    );
}

#[test]
fn 密钥必须是引用不是密钥本身() {
    // **最要紧的一条**：把密钥本身填进来，就是把它写进数据库。
    let 错误 = UserTool::new(
        "my.api",
        "显示名",
        "说明",
        "GET",
        "https://example.com",
        20,
        Some("sk-真的密钥".to_string()),
    )
    .expect_err("密钥本身不能当引用收");

    assert!(matches!(错误, UserToolError::BadSecretRef(_)));
}

#[test]
fn 密钥引用只认env变量名() {
    let 工具 = UserTool::new(
        "my.api",
        "显示名",
        "说明",
        "GET",
        "https://example.com",
        20,
        Some(format!("{密钥引用前缀}MY_API_TOKEN")),
    )
    .expect("env:变量名是合法的引用");

    assert_eq!(
        工具.secret_ref,
        Some(format!("{密钥引用前缀}MY_API_TOKEN"))
    );
}

#[test]
fn 密钥引用后面没有变量名不行() {
    let 错误 = UserTool::new(
        "my.api",
        "显示名",
        "说明",
        "GET",
        "https://example.com",
        20,
        Some("env:".to_string()),
    )
    .expect_err("没有变量名的引用不是引用");

    assert!(matches!(错误, UserToolError::BadSecretRef(_)));
}

#[test]
fn 密钥引用里的变量名不合法不行() {
    let 错误 = UserTool::new(
        "my.api",
        "显示名",
        "说明",
        "GET",
        "https://example.com",
        20,
        Some("env:MY TOKEN".to_string()),
    )
    .expect_err("带空格的变量名不是环境变量名");

    assert!(matches!(错误, UserToolError::BadSecretRef(_)));
}
