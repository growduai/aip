//! 用户手册命令。
//!
//! 手册**随应用走**：`tauri.conf.json` 的 `bundle.resources` 把
//! `docs/user-guide.md` 放进资源目录——macOS 打包后在
//! `Contents/Resources/` 里，开发模式在可执行文件旁边。
//!
//! 资源目录里那份优先读；读不到就用编译期内嵌的副本——
//! 开发与测试环境里资源不一定被拷过去，但手册不能因此打不开。

use std::fs;
use std::path::Path;

use serde::Serialize;

/// 手册正文：编译期内嵌的一份。
///
/// **为什么还要内嵌一份**：资源目录在开发与测试环境里不一定有这份文件
/// （测试跑在 `target/debug/deps/` 下，而资源拷到了 `target/debug/`）。
/// 内嵌的那份与仓库里的 `docs/user-guide.md` 是同一个文件，
/// 编译期就绑死了，改了手册必须重新编译，不会出现两份不一致。
const 用户手册正文: &str = include_str!("../../../../docs/user-guide.md");

/// 打包后的手册文件名。
const 手册文件名: &str = "user-guide.md";

/// 用户手册。
#[derive(Debug, Clone, Serialize)]
pub struct UserGuideDto {
    /// 手册标题（取自正文首行的一级标题）。
    pub title: String,
    /// 手册正文（Markdown）。
    pub markdown: String,
    /// 正文来自哪儿：资源目录里的文件，还是内嵌副本。
    pub source: String,
}

/// 读用户手册。
///
/// `resource_dir` 是打包后的资源目录；是 `None` 或文件不在，
/// 就用编译期内嵌的副本。
pub fn 读用户手册(resource_dir: Option<&Path>) -> Result<UserGuideDto, String> {
    if let Some(目录) = resource_dir {
        let 路径 = 目录.join(手册文件名);
        if let Ok(正文) = fs::read_to_string(&路径) {
            return Ok(UserGuideDto {
                title: 标题(&正文),
                markdown: 正文,
                source: format!("应用资源：{}", 路径.display()),
            });
        }
    }

    Ok(UserGuideDto {
        title: 标题(用户手册正文),
        markdown: 用户手册正文.to_string(),
        source: "应用内嵌副本（资源目录里没有手册文件）".to_string(),
    })
}

/// 取正文首行的一级标题当手册标题。
fn 标题(正文: &str) -> String {
    for 行 in 正文.lines() {
        let 文本 = 行.trim();
        if 文本.is_empty() {
            continue;
        }
        if let Some(余下) = 文本.strip_prefix("# ") {
            return 余下.trim().to_string();
        }
        break;
    }
    "用户手册".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 内嵌副本有标题() {
        let 手册 = 读用户手册(None).expect("应当读得到内嵌副本");
        assert!(
            !手册.title.is_empty(),
            "手册要有标题：界面上顶栏写着它"
        );
        assert!(手册.markdown.contains("# "), "正文里有标题行");
    }

    #[test]
    fn 资源目录里的优先() {
        let 目录 = tempfile::tempdir().expect("创建临时目录");
        std::fs::write(目录.path().join(手册文件名), "# 自定义手册\n\n正文")
            .expect("写手册文件");

        let 手册 = 读用户手册(Some(目录.path())).expect("应当读得到资源目录里的那份");
        assert_eq!(手册.title, "自定义手册");
        assert!(手册.source.starts_with("应用资源："));
    }

    #[test]
    fn 资源目录里没有就退回内嵌副本() {
        let 目录 = tempfile::tempdir().expect("创建临时目录");
        let 手册 = 读用户手册(Some(目录.path())).expect("应当退回内嵌副本");
        assert!(手册.source.contains("内嵌副本"));
    }
}
