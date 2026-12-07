//! 母稿的字段上限：aid 的内容契约说各字段能有多长，平台就按那个数写。
//!
//! **只有一处**：标题、短标题、提要、描述各有多长——
//! 全部读 aid 仓的 `rules/content-contract.json`
//! （aid 那边是 `publish/publishkit/contract.py` 的 `field_max_chars`
//! 读的那一份），平台不自己写死。
//!
//! **为什么不能自己写死**：aid 改了上限，平台这边还在按旧的写——
//! 稿子写出来了，aid 的闸门报的是「内容不合格」，
//! 用户会去改稿子，想不到是平台按着旧上限写的。
//!
//! **为什么是读文件而不是 import**：跨仓零 import——
//! 下游只**读**引擎仓的文件，不 import 它的模块。
//! 接缝是**文件**（那份 JSON），不是代码。
//!
//! **规则文件坏了要立刻知道**：缺键、上限不是非负整数，一律报错。
//! 宁可不写稿，也不要按半张表写出一批不合格的稿子。

use std::path::{Path, PathBuf};

/// 规则文件里必须有的上限键。
///
/// **跟 aid 的读取器同一批**（aid 的 `publish/publishkit/contract.py` 的
/// `_FIELD_MAX_CHARS_KEYS`）：缺一个就是规则文件坏了。
/// 平台跟 aid 要同一批——不然平台按半张表写、aid 按整张表判，
/// 两边对不上，报出来的错还很难懂。
const 必需键: &[&str] = &["title", "short_title", "tldr", "description"];

/// 内容契约的字段长度上限。
///
/// **四个都读**：平台眼下只写标题与描述，可它跟 aid 要**同一批键**
/// （aid 的契约层少一个键就报错）——aid 改了契约的字段集，
/// 平台这边当场就红，而不是按半张表写下去。
///
/// **别的键不读**（期号、图片目录……）：那些没有长度上限，
/// 读进来就是第二份契约。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 字段上限 {
    /// 标题能有多长（`title`）。
    pub 标题上限: usize,
    /// 短标题能有多长（`short_title`）。
    pub 短标题上限: usize,
    /// 提要能有多长（`tldr`）。
    pub 提要上限: usize,
    /// 描述能有多长（`description`）。
    pub 描述上限: usize,
}

/// aid 的内容契约规则文件：`<aid仓>/rules/content-contract.json`。
///
/// **入口路径是缝的一部分**（`docs/kernel.md` §2.12.6）：引擎挪了入口，
/// 平台这边什么都不会红——所以收在这里。
pub fn 规则文件(aid仓: &Path) -> PathBuf {
    aid仓.join("rules").join("content-contract.json")
}

/// 读内容契约的字段长度上限。
///
/// **读不到就报错，不拿默认值顶上**：默认值就是第二份上限——
/// 平台按自己的那份写、aid 按规则文件判，两边对不上，
/// 而用户只看到「稿子不合格」。
pub fn 读上限(aid仓: &Path) -> Result<字段上限, String> {
    let 路径 = 规则文件(aid仓);
    let 文本 = std::fs::read_to_string(&路径).map_err(|错| {
        format!(
            "读不到 aid 的内容契约规则 {}：{错}（aid 仓配对了吗）",
            路径.display()
        )
    })?;
    let 值: serde_json::Value =
        serde_json::from_str(&文本).map_err(|错| format!("{} 不是合法的 JSON：{错}", 路径.display()))?;
    let 对象 = 值
        .as_object()
        .ok_or_else(|| format!("{} 不是一个键值映射", 路径.display()))?;
    let Some(serde_json::Value::Object(上限们)) = 对象.get("field_max_chars") else {
        return Err(format!(
            "{} 缺键：field_max_chars（规则文件坏了要立刻知道，不能按半张表写）",
            路径.display()
        ));
    };

    let 缺: Vec<&str> = 必需键
        .iter()
        .copied()
        .filter(|键| !上限们.contains_key(*键))
        .collect();
    if !缺.is_empty() {
        return Err(format!(
            "{} 的 field_max_chars 缺上限：{}（规则文件坏了要立刻知道，不能按半张表写）",
            路径.display(),
            缺.join("、")
        ));
    }
    // **表里每一个上限都得是非负整数**：不止是平台用得上的那几个——
    // 别人从这份表读到的数也一样得站得住。
    for (键, 值) in 上限们 {
        if 取非负整数(值).is_none() {
            return Err(format!(
                "{} 的上限 {键} 不是一个非负整数",
                路径.display()
            ));
        }
    }

    Ok(字段上限 {
        标题上限: 取上限(上限们, "title", &路径)?,
        短标题上限: 取上限(上限们, "short_title", &路径)?,
        提要上限: 取上限(上限们, "tldr", &路径)?,
        描述上限: 取上限(上限们, "description", &路径)?,
    })
}

/// 取一个上限。
fn 取上限(
    上限们: &serde_json::Map<String, serde_json::Value>,
    键: &str,
    路径: &Path,
) -> Result<usize, String> {
    match 上限们.get(键) {
        Some(值) => 取非负整数(值)
            .map(|数| 数 as usize)
            .ok_or_else(|| format!("{} 的上限 {键} 不是一个非负整数", 路径.display())),
        None => Err(format!("{} 缺上限：{键}", 路径.display())),
    }
}

/// 取一个非负整数（布尔不算数——`true` 是 1，那是两回事）。
fn 取非负整数(值: &serde_json::Value) -> Option<u64> {
    match 值 {
        serde_json::Value::Number(数) => 数.as_u64(),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) mod 测试件 {
    //! 给别的模块用的测试夹具。
    //!
    //! **平台这边不重复实现规则**：真上限在 aid 仓的
    //! `rules/content-contract.json`。这里放一份同形的，
    //! 好让不依赖引擎仓的用例也能跑起来。

    use std::path::{Path, PathBuf};

    /// 一份与 aid 仓同形的上限表（键与值都对得上）。
    pub const 上限表: &str = r#"{
      "version": 1,
      "field_max_chars": {
        "title": 80,
        "short_title": 32,
        "tldr": 120,
        "description": 150
      }
    }"#;

    /// 在指定的仓库目录下写一份上限表（用来造坏规则）。
    pub fn 写上限(仓: &Path, 内容: &str) -> PathBuf {
        let 规则目录 = 仓.join("rules");
        std::fs::create_dir_all(&规则目录).expect("建规则目录");
        let 路径 = 规则目录.join("content-contract.json");
        std::fs::write(&路径, 内容).expect("写上限表");
        路径
    }
}

#[cfg(test)]
mod tests {
    use super::测试件::{写上限, 上限表};
    use super::*;

    #[test]
    fn 上限读得出来() {
        let 目录 = tempfile::tempdir().unwrap();
        写上限(目录.path(), 上限表);
        let 读 = 读上限(目录.path()).expect("读上限");
        assert_eq!(读.标题上限, 80);
        assert_eq!(读.短标题上限, 32);
        assert_eq!(读.提要上限, 120);
        assert_eq!(读.描述上限, 150);
    }

    #[test]
    fn 上限文件不在要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 错 = 读上限(目录.path()).expect_err("上限文件不在");
        assert!(错.contains("读不到"), "{错}");
        // **要说清是哪个文件**：用户得知道去哪儿配。
        assert!(错.contains("content-contract.json"), "{错}");
    }

    #[test]
    fn 上限缺键要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        写上限(目录.path(), r#"{"version": 1}"#);
        let 错 = 读上限(目录.path()).expect_err("缺键");
        assert!(错.contains("field_max_chars"), "{错}");
    }

    #[test]
    fn 上限表缺一项要报错() {
        // **跟 aid 要同一批键**：少一个就是规则文件坏了。
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 上限表.replace(r#""tldr": 120,"#, "");
        写上限(目录.path(), &坏);
        let 错 = 读上限(目录.path()).expect_err("缺一项");
        assert!(错.contains("tldr"), "{错}");
    }

    #[test]
    fn 上限不是非负整数要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 上限表.replace(r#""title": 80"#, r#""title": "八十""#);
        写上限(目录.path(), &坏);
        let 错 = 读上限(目录.path()).expect_err("上限不是数");
        assert!(错.contains("title"), "{错}");
    }

    #[test]
    fn 上限是负数要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 上限表.replace(r#""title": 80"#, r#""title": -1"#);
        写上限(目录.path(), &坏);
        let 错 = 读上限(目录.path()).expect_err("上限是负数");
        assert!(错.contains("title"), "{错}");
    }

    #[test]
    fn 上限文件不是合法json要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        写上限(目录.path(), "{不是 JSON");
        let 错 = 读上限(目录.path()).expect_err("不是合法 JSON");
        assert!(错.contains("JSON"), "{错}");
    }
}
