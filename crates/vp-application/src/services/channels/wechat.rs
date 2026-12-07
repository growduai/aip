//! 微信公众号的限额：读 aid 仓声明的能力，平台不自己写死。
//!
//! 依据 `docs/kernel.md` §2.12.6（跨仓契约）里的「发到微信的限额只有一处」。
//!
//! **为什么要有这一层**：微信的编辑器有硬上限——标题、正文、摘要
//! 各有一个。aid 那边把它声明成了**数据**
//! （`platforms/wechat/capability.toml` 的 `[limits]` 段），
//! 自己的 adapter 与测试都从那儿读。
//! 平台原先在通道里把摘要上限写死，标题与正文根本没查——
//! 微信改了上限，平台这边毫无察觉，用户只会看到微信回的一个错码。
//!
//! **读不到就报错，不拿默认值顶上**：默认值就是第二份判据，
//! 而「平台按着旧上限写」这件事用户是查不出来的。
//!
//! **只读数据，不 import 也不跑 aid 的代码**：缝是文件与 CLI
//! （`docs/kernel.md` §2.9.1），这一层读的是 aid 仓里那一份声明。

use std::path::{Path, PathBuf};

use serde::Deserialize;
use vp_executor_runtime::wechat::微信限额;

/// aid 声明的微信公众号能力：`<aid仓>/platforms/wechat/capability.toml`。
pub fn 能力文件(aid仓: &Path) -> PathBuf {
    aid仓
        .join("platforms")
        .join("wechat")
        .join("capability.toml")
}

/// 能力声明的形状（只认要用的那几项）。
///
/// **其余键不认**：`automation`、`review`、`verified` 那些是给
/// aid 自己的 adapter 用的，平台这一边不消费——
/// 平台只写草稿箱（`docs/kernel.md` §2.9.1：群发不可逆，撤不回）。
#[derive(Debug, Deserialize)]
struct 能力声明 {
    /// 平台标识。得是 `wechat`——读错文件了要当场发现。
    id: String,
    /// 限额。
    limits: 限额段,
}

/// `[limits]` 段。
///
/// **三个键都必填**：少一个就报错（serde 默认如此）——
/// 「没声明上限」与「上限是多少」是两回事，
/// 拿一个猜的值顶上就是又造一份判据。
#[derive(Debug, Deserialize)]
struct 限额段 {
    /// 标题上限（字符）。
    title_chars: usize,
    /// 正文上限（字符）。
    body_chars: usize,
    /// 摘要上限（字符）。
    digest_chars: usize,
}

/// 读 aid 声明的微信限额。
///
/// **读不到就报错**：限额是判据，判据缺了平台就说不清
/// 一篇文章能不能发进草稿箱——这时宁可停下来问一句。
pub fn 读限额(aid仓: &Path) -> Result<微信限额, String> {
    let 路径 = 能力文件(aid仓);
    let 文本 = std::fs::read_to_string(&路径).map_err(|错| {
        format!(
            "读不到 aid 声明的微信能力（{}）：{错}——\
             去设置页的「引擎」那一节把 aid 仓的路径填对",
            路径.display()
        )
    })?;
    let 声明: 能力声明 = toml::from_str(&文本).map_err(|错| {
        format!(
            "aid 声明的微信能力读不懂（{}）：{错}",
            路径.display()
        )
    })?;
    if 声明.id != "wechat" {
        return Err(format!(
            "{} 声明的平台是「{}」，不是 wechat——读错文件了",
            路径.display(),
            声明.id
        ));
    }
    Ok(微信限额 {
        标题上限: 声明.limits.title_chars,
        正文上限: 声明.limits.body_chars,
        摘要上限: 声明.limits.digest_chars,
    })
}

#[cfg(test)]
pub(crate) mod 测试件 {
    //! 造一份同形的能力声明。
    //!
    //! **不依赖引擎仓**：用例要能在没有 aid 仓的机器上跑。
    //! 跨仓的真东西由 `tests/engine_contract.rs` 那条用例核。

    use super::*;

    /// 一份与 aid 仓里那份同形的声明。
    pub const 声明文本: &str = r#"
id = "wechat"
name = "微信公众号"
kind = "document"

automation = "api_draft"

[limits]
title_chars = 64
body_chars = 60000
digest_chars = 120
"#;

    /// 造一个 aid 仓（只放能力声明这一份）。
    pub fn 造aid仓(目录: &Path) -> PathBuf {
        let 路径 = 能力文件(目录);
        std::fs::create_dir_all(路径.parent().expect("能力文件有父目录")).expect("建目录");
        std::fs::write(&路径, 声明文本).expect("写能力声明");
        目录.to_path_buf()
    }

    /// 改能力声明里的一个限额（造「aid 改了限额」的现场）。
    pub fn 改限额(仓: &Path, 键: &str, 新值: usize) {
        let 路径 = 能力文件(仓);
        let 文本 = std::fs::read_to_string(&路径).expect("读能力声明");
        let 新的 = 文本
            .lines()
            .map(|行| {
                if 行.trim_start().starts_with(&format!("{键} =")) {
                    format!("{键} = {新值}")
                } else {
                    行.to_string()
                }
            })
            .collect::<Vec<String>>()
            .join("\n");
        std::fs::write(&路径, 新的).expect("写能力声明");
    }
}

#[cfg(test)]
mod 测试 {
    use super::*;

    #[test]
    fn 读得到aid声明的三个上限() {
        let 目录 = tempfile::tempdir().expect("临时目录");
        let 仓 = 测试件::造aid仓(目录.path());

        let 限额 = 读限额(&仓).expect("读限额");
        assert_eq!(限额.标题上限, 64);
        assert_eq!(限额.正文上限, 60000);
        assert_eq!(限额.摘要上限, 120);
    }

    #[test]
    fn 读不到就报错不拿默认值顶上() {
        let 目录 = tempfile::tempdir().expect("临时目录");
        let 错 = 读限额(目录.path()).expect_err("没有能力声明就该报错");
        assert!(错.contains("读不到"), "{错}");
        assert!(错.contains("capability.toml"), "{错}");
    }

    #[test]
    fn 少一个上限就报错() {
        let 目录 = tempfile::tempdir().expect("临时目录");
        let 仓 = 测试件::造aid仓(目录.path());
        let 路径 = 能力文件(&仓);
        let 文本 = std::fs::read_to_string(&路径).expect("读");
        std::fs::write(&路径, 文本.replace("digest_chars = 120", "")).expect("写");

        let 错 = 读限额(&仓).expect_err("少一个上限就该报错");
        assert!(错.contains("digest_chars"), "{错}");
    }

    #[test]
    fn 读的不是微信就报错() {
        let 目录 = tempfile::tempdir().expect("临时目录");
        let 仓 = 测试件::造aid仓(目录.path());
        let 路径 = 能力文件(&仓);
        let 文本 = std::fs::read_to_string(&路径).expect("读");
        std::fs::write(&路径, 文本.replace("id = \"wechat\"", "id = \"toutiao\"")).expect("写");

        let 错 = 读限额(&仓).expect_err("读错文件就该报错");
        assert!(错.contains("toutiao"), "{错}");
    }

    #[test]
    fn aid改了上限平台跟着改() {
        let 目录 = tempfile::tempdir().expect("临时目录");
        let 仓 = 测试件::造aid仓(目录.path());
        测试件::改限额(&仓, "title_chars", 20);

        let 限额 = 读限额(&仓).expect("读限额");
        assert_eq!(限额.标题上限, 20, "上限要跟着 aid 改");
    }
}
