//! model.json 的形状：aim 说契约是第几版，平台就写第几版。
//!
//! **只有一处**：版本号读 aim 仓的 `rules/model-schema.json`
//! （aim 那边是 `aimkit/model.py` 的 `SCHEMA_VERSION` 读的那一份），
//! 平台不自己写死一个号。
//!
//! **为什么不能自己写死**：这个号**一直在涨**——2 加了 `look_spec`
//! 与 `brand.backgrounds`，3 加了 `brand.colors`。aim 涨了，
//! 平台这边还在按旧的写：aim 读到的就是「比本仓认识的旧」，
//! **报错落在 aim 那一头，根因却在平台这一头**。
//! 两边各写死一个号，谁都不觉得自己该改。
//!
//! **为什么是读文件而不是 import**：跨仓零 import——
//! 下游只**读**引擎仓的文件，不 import 它的模块。
//! 接缝是**文件**（那份 JSON），不是代码。
//!
//! **规则文件坏了要立刻知道**：缺 `version`、版本不是正整数，一律报错。
//! 宁可不写契约，也不要写一份 aim 读不了的契约。

use std::path::{Path, PathBuf};

/// 模型形状：aim 的 `model.json` 是第几版。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 模型形状 {
    /// 形状版本号（规则文件里的 `version`）。
    pub 版本: i64,
}

/// aim 的形状规则文件：`<aim仓>/rules/model-schema.json`。
///
/// **入口路径是缝的一部分**（`docs/kernel.md` §2.12.6）：引擎挪了入口，
/// 平台这边什么都不会红——所以收在这里。
pub fn 规则文件(aim仓: &Path) -> PathBuf {
    aim仓.join("rules").join("model-schema.json")
}

/// 读 aim 的 model.json 形状版本号。
///
/// **读不到就报错，不拿默认值顶上**：默认值就是第二份版本号——
/// 平台按自己的那份写、aim 按规则文件认，两边对不上，
/// 而用户只看到一句「契约写不出去」。
pub fn 读模型形状(aim仓: &Path) -> Result<模型形状, String> {
    let 路径 = 规则文件(aim仓);
    let 文本 = std::fs::read_to_string(&路径).map_err(|错| {
        format!(
            "读不到 aim 的模型形状规则 {}：{错}（aim 仓配对了吗）",
            路径.display()
        )
    })?;
    let 值: serde_json::Value =
        serde_json::from_str(&文本).map_err(|错| format!("{} 不是合法的 JSON：{错}", 路径.display()))?;
    let 对象 = 值
        .as_object()
        .ok_or_else(|| format!("{} 不是一个键值映射", 路径.display()))?;
    let Some(版本) = 对象.get("version") else {
        return Err(format!(
            "{} 缺键：version（规则文件坏了要立刻知道，不能拿默认的号顶上）",
            路径.display()
        ));
    };
    // **版本号得是正整数**：布尔不算数——`true` 是 1，那是两回事。
    let 版本 = 版本
        .as_i64()
        .filter(|数| *数 >= 1)
        .ok_or_else(|| format!("{} 的 version 不是一个正整数", 路径.display()))?;

    Ok(模型形状 { 版本 })
}

#[cfg(test)]
pub(crate) mod 测试件 {
    //! 给别的模块用的测试夹具。
    //!
    //! **平台这边不重复实现规则**：真版本号在 aim 仓的
    //! `rules/model-schema.json`。这里放一份同形的，
    //! 好让不依赖引擎仓的用例也能跑起来。

    use std::path::{Path, PathBuf};

    /// 一份与 aim 仓同形的形状规则（版本号与 aim 现在那一份一样）。
    pub const 形状表: &str = r#"{
      "version": 3
    }"#;

    /// 在指定的仓库目录下写一份形状规则（用来造坏规则）。
    pub fn 写形状(仓: &Path, 内容: &str) -> PathBuf {
        let 规则目录 = 仓.join("rules");
        std::fs::create_dir_all(&规则目录).expect("建规则目录");
        let 路径 = 规则目录.join("model-schema.json");
        std::fs::write(&路径, 内容).expect("写形状规则");
        路径
    }
}

#[cfg(test)]
mod tests {
    use super::测试件::{写形状, 形状表};
    use super::*;

    #[test]
    fn 形状读得出来() {
        let 目录 = tempfile::tempdir().unwrap();
        写形状(目录.path(), 形状表);
        let 读 = 读模型形状(目录.path()).expect("读模型形状");
        assert_eq!(读.版本, 3);
    }

    #[test]
    fn 形状文件不在要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 错 = 读模型形状(目录.path()).expect_err("形状文件不在");
        assert!(错.contains("读不到"), "{错}");
        // **要说清是哪个文件**：用户得知道去哪儿配。
        assert!(错.contains("model-schema.json"), "{错}");
    }

    #[test]
    fn 形状缺version要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        写形状(目录.path(), r#"{"note": "没写版本号"}"#);
        let 错 = 读模型形状(目录.path()).expect_err("缺 version");
        assert!(错.contains("version"), "{错}");
    }

    #[test]
    fn 版本不是正整数要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        for 坏 in [r#"{"version": 0}"#, r#"{"version": -1}"#, r#"{"version": "三"}"#] {
            写形状(目录.path(), 坏);
            let 错 = 读模型形状(目录.path()).expect_err("版本不是正整数");
            assert!(错.contains("version"), "{错}");
        }
    }

    #[test]
    fn 形状文件不是合法json要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        写形状(目录.path(), "{不是 JSON");
        let 错 = 读模型形状(目录.path()).expect_err("不是合法 JSON");
        assert!(错.contains("JSON"), "{错}");
    }
}
