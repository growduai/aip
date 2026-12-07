//! 母稿的字段口径：aid 的闸门认哪几个字段，平台就写哪几个字段。
//!
//! **只有一处**：分类页要哪些字段、文章要哪些字段、
//! 分类页的标题要等于哪个字段、分类链最多几级——
//! 全部读 aid 仓的 `rules/tree-rules.json`
//! （aid 那边是 `tools/validate-tree.py` 的 `load_rules` 读的那一份），
//! 平台不自己写死。
//!
//! **为什么不能自己写死**：aid 改了判据，平台这边还在按旧的写——
//! 分类页的 `title` 跟分类链对不上，aid 的闸门就报「不合格」。
//! 而那一条报的是**内容不合格**：用户会去改稿子，
//! 想不到是平台按着旧规则写的。
//!
//! **为什么是读文件而不是 import**：跨仓零 import——
//! 接缝是**文件**（那份 JSON），不是代码。
//!
//! **两份规则要对得上**：形状规则（`rules/docs-tree.json`）里的
//! `cascade_key` 与判据里字段路径的头一段**必须是同一个键**。
//! 对不上就当场报错——aid 那边也是这么做的
//! （`tools/validate-tree.py` 的 `load_rules` 抛 `ConfigError`）。
//! 平台这边也得当场停：两份规则对不上，平台不知道该写哪个键。

use std::path::{Path, PathBuf};

use super::docs_tree::母稿树形状;

/// 规则文件里必须有的键。
///
/// **跟 aid 的读取器同一批**（aid 的 `tools/validate-tree.py` 的
/// `REQUIRED_RULE_KEYS`）：缺一个就是规则文件坏了。
/// 平台跟 aid 要同一批——不然平台按半张表写、aid 按整张表查，
/// 两边对不上，报出来的错还很难懂。
const 必需键: &[&str] = &[
    "max_category_depth",
    "category_required_fields",
    "category_title_equals",
    "article_required_fields",
];

/// 母稿的闸门判据。
///
/// **只留平台用得上的那几样**：别的键平台用不着——
/// 用不着就别读进来，读了就是第二份判据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 闸门判据 {
    /// 分类链最多几级。
    pub 分类链最多几级: usize,
    /// 分类页要哪些字段。
    pub 分类页要哪些字段: Vec<字段路径>,
    /// 分类页的标题要等于哪个字段。
    pub 标题等于: 字段路径,
    /// 文章要哪些字段。
    pub 文章要哪些字段: Vec<字段路径>,
}

/// 字段路径：`title` / `cascade.categories` / `cascade.categories[0]`。
///
/// **照 aid 的 `read_field` 那套写法**：点号分段，末段可以带下标。
/// 写法不一样，两边就对不上同一件事——路径是判据的一部分。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 字段路径 {
    /// 第一段（顶层键）。
    pub 根: String,
    /// 第二段（嵌套键）。没有就是 `None`。
    pub 子: Option<String>,
    /// 下标（`[0]` 里的那个数）。没有就是 `None`。
    pub 下标: Option<usize>,
    /// 原文：报给人看的错里要引它。
    pub 原文: String,
}

impl 字段路径 {
    /// 造一条只有一段的路径（`title`）。
    pub fn 单段(键: &str) -> Self {
        Self {
            根: 键.to_string(),
            子: None,
            下标: None,
            原文: 键.to_string(),
        }
    }

    /// 造一条两段的路径（`cascade.categories`）。
    pub fn 两级(根: &str, 子: &str) -> Self {
        Self {
            根: 根.to_string(),
            子: Some(子.to_string()),
            下标: None,
            原文: format!("{根}.{子}"),
        }
    }

    /// 解析一条字段路径。
    ///
    /// **跟 aid 的 `read_field` 一个口径**：点号分段，
    /// 末段的 `[n]` 是下标。段多于两段——**平台写不出来**，
    /// 宁可报错，也不要写一个自己都解释不清的路径。
    pub fn 解析(原文: &str) -> Result<Self, String> {
        let 原文 = 原文.trim();
        if 原文.is_empty() {
            return Err("字段路径是空的".to_string());
        }
        // **下标先摘出来**：`cascade.categories[0]` 的方括号只跟末段有关。
        let (路径部分, 下标部分) = match 原文.split_once('[') {
            Some((前, 后)) => {
                let 后 = 后.strip_suffix(']').ok_or_else(|| {
                    format!("字段路径「{原文}」的下标没关上")
                })?;
                let 数: usize = 后.parse().map_err(|_| {
                    format!("字段路径「{原文}」的下标「{后}」不是个数")
                })?;
                (前, Some(数))
            }
            None => (原文, None),
        };
        let 段们: Vec<&str> = 路径部分.split('.').collect();
        let (根, 子) = match 段们.as_slice() {
            [根] => (*根, None),
            [根, 子] => (*根, Some(*子)),
            _ => {
                return Err(format!(
                    "字段路径「{原文}」有 {} 段——平台只写得出一段与两段",
                    段们.len()
                ))
            }
        };
        if 根.trim().is_empty() {
            return Err(format!("字段路径「{原文}」的头一段是空的"));
        }
        if let Some(子) = 子 {
            if 子.trim().is_empty() {
                return Err(format!("字段路径「{原文}」的第二段是空的"));
            }
        }
        Ok(Self {
            根: 根.to_string(),
            子: 子.map(|子| 子.to_string()),
            下标: 下标部分,
            原文: 原文.to_string(),
        })
    }

    /// 是不是同一个字段。
    ///
    /// **下标不算**：`categories[0]` 与 `categories` 是同一个字段——
    /// 「这个字段在不在」问的是键在不在，不是第几个。
    pub fn 同一字段(&self, 别的: &Self) -> bool {
        self.根 == 别的.根 && self.子 == 别的.子
    }
}

impl 闸门判据 {
    /// 分类链在 front matter 里的键名（`cascade`）。
    pub fn 分类链键(&self) -> &str {
        &self.标题等于.根
    }

    /// 分类链那一列的键名（`categories`）。
    ///
    /// **规则里没有就是没有**：规则文件坏了要立刻知道，
    /// 别拿一个空串去拼 front matter。
    pub fn 链里的名(&self) -> Option<&str> {
        self.标题等于.子.as_deref()
    }

    /// 标题要等于分类链里的第几个（`0`）。
    pub fn 标题取第几个(&self) -> usize {
        self.标题等于.下标.unwrap_or(0)
    }
}

/// aid 的闸门判据文件：`<aid仓>/rules/tree-rules.json`。
///
/// **入口路径是缝的一部分**（`docs/kernel.md` §2.12.6）：引擎挪了入口，
/// 平台这边什么都不会红——所以收在这里。
pub fn 判据文件(aid仓: &Path) -> PathBuf {
    aid仓.join("rules").join("tree-rules.json")
}

/// 读母稿的闸门判据。
///
/// **读不到就报错，不拿默认值顶上**：默认值就是第二份判据——
/// 平台按自己的那份写、aid 按规则文件查，两边对不上，
/// 而用户只看到「稿子不合格」。
pub fn 读判据(aid仓: &Path) -> Result<闸门判据, String> {
    let 路径 = 判据文件(aid仓);
    let 文本 = std::fs::read_to_string(&路径).map_err(|错| {
        format!(
            "读不到 aid 的闸门判据 {}：{错}（aid 仓配对了吗）",
            路径.display()
        )
    })?;
    let 值: serde_json::Value = serde_json::from_str(&文本)
        .map_err(|错| format!("{} 不是合法的 JSON：{错}", 路径.display()))?;
    let 对象 = 值
        .as_object()
        .ok_or_else(|| format!("{} 不是一个键值映射", 路径.display()))?;

    let 缺: Vec<&str> = 必需键
        .iter()
        .copied()
        .filter(|键| !对象.contains_key(*键))
        .collect();
    if !缺.is_empty() {
        return Err(format!(
            "{} 缺键：{}（判据文件坏了要立刻知道，不能按半张表写）",
            路径.display(),
            缺.join("、")
        ));
    }

    let 分类链最多几级 = match 对象.get("max_category_depth") {
        Some(serde_json::Value::Number(数)) => 数
            .as_u64()
            .filter(|数| *数 >= 1)
            .ok_or_else(|| {
                format!("{} 的 max_category_depth 不是正整数", 路径.display())
            })? as usize,
        Some(_) => {
            return Err(format!(
                "{} 的 max_category_depth 不是数字",
                路径.display()
            ))
        }
        None => return Err(format!("{} 缺键：max_category_depth", 路径.display())),
    };

    let 分类页要哪些字段 = 取路径列表(对象, "category_required_fields", &路径)?;
    let 文章要哪些字段 = 取路径列表(对象, "article_required_fields", &路径)?;
    let 标题等于 = match 对象.get("category_title_equals") {
        Some(serde_json::Value::String(原文)) => 字段路径::解析(原文).map_err(|错| {
            format!("{} 的 category_title_equals 不成路径：{错}", 路径.display())
        })?,
        Some(_) => {
            return Err(format!(
                "{} 的 category_title_equals 不是字符串",
                路径.display()
            ))
        }
        None => {
            return Err(format!(
                "{} 缺键：category_title_equals",
                路径.display()
            ))
        }
    };

    // **标题要等于分类链里的第几项**：那得是一条「链 + 下标」的路径。
    // `cascade.categories`（不带下标）说的是「标题等于整个列表」——
    // 标题是个标量，平台写不出来，当场报错比写个不合规的分类页强。
    if 标题等于.子.is_none() || 标题等于.下标.is_none() {
        return Err(format!(
            "{} 的 category_title_equals 是「{}」——它得指着分类链里的某一项\
             （如 cascade.categories[0]），平台才写得出来",
            路径.display(),
            标题等于.原文
        ));
    }
    // **键名要能直接写进 YAML**：写不进去的键，引擎那边读不到——
    // 那个字段就静悄悄没了（稿子还在，页面少了）。
    for (名, 键) in [
        ("头一段", 标题等于.根.as_str()),
        ("第二段", 标题等于.子.as_deref().unwrap_or_default()),
    ] {
        if !合法的yaml键(键) {
            return Err(format!(
                "{} 的 category_title_equals 的{名}「{键}」不是合法的 YAML 键名",
                路径.display()
            ));
        }
    }

    Ok(闸门判据 {
        分类链最多几级,
        分类页要哪些字段,
        标题等于,
        文章要哪些字段,
    })
}

/// 两份规则要对得上。
///
/// **跟 aid 的 `load_rules` 一个口径**：形状规则里的分类链键
/// 与判据里字段路径的头一段**必须是同一个键**。
///
/// **对不上就当场停**：aid 那边也是这么做的
/// （`tools/validate-tree.py` 抛 `ConfigError`）——
/// 形状规则改了键名而判据没改，闸门就会去查一个不存在的字段，
/// 报出来的错还很难懂。平台这边不知道该写哪个键，
/// 与其写一个错的，不如当场说清「两份规则对不上」。
pub fn 核对两份规则(形状: &母稿树形状, 判据: &闸门判据) -> Result<(), String> {
    let 链键 = 判据.分类链键();
    if 形状.分类链键 != 链键 {
        return Err(format!(
            "aid 的两份规则对不上：形状规则（rules/docs-tree.json）的分类链键是\
             「{}」，闸门判据（rules/tree-rules.json）里写的是「{}」——\
             平台不知道该写哪个键",
            形状.分类链键, 链键
        ));
    }
    // **字段路径的头一段**：要么是标题，要么是分类链的键。
    // 别的键——闸门会去查一个不存在的字段。
    for 路径 in 判据.分类页要哪些字段.iter().chain(std::iter::once(&判据.标题等于)) {
        if 路径.根 != "title" && 路径.根 != 链键 {
            return Err(format!(
                "aid 的闸门判据里「{}」用的是键「{}」——\
                 形状规则里的分类链键是「{链键}」（rules/docs-tree.json）",
                路径.原文, 路径.根
            ));
        }
    }
    Ok(())
}

/// 一个键能不能直接写进 YAML。
///
/// **写不进去的键，引擎那边读不到**——那个字段就静悄悄没了
/// （稿子还在，页面少了）。字母数字（含中文）与 `_`、`-` 都行；
/// 空格、冒号那些不行。
fn 合法的yaml键(键: &str) -> bool {
    !键.is_empty()
        && 键
            .chars()
            .all(|字| 字.is_alphanumeric() || 字 == '_' || 字 == '-')
}

/// 取一个「字段路径的列表」。
fn 取路径列表(    对象: &serde_json::Map<String, serde_json::Value>,
    键: &str,
    路径: &Path,
) -> Result<Vec<字段路径>, String> {
    let Some(serde_json::Value::Array(项们)) = 对象.get(键) else {
        return Err(format!("{} 的 {键} 不是列表", 路径.display()));
    };
    let mut 出 = Vec::with_capacity(项们.len());
    for 项 in 项们 {
        let serde_json::Value::String(原文) = 项 else {
            return Err(format!("{} 的 {键} 里有不是字符串的项", 路径.display()));
        };
        出.push(
            字段路径::解析(原文)
                .map_err(|错| format!("{} 的 {键} 里有走不通的路径：{错}", 路径.display()))?,
        );
    }
    Ok(出)
}

#[cfg(test)]
pub(crate) mod 测试件 {
    //! 给别的模块用的测试夹具。
    //!
    //! **平台这边不重复实现判据**：真判据在 aid 仓的
    //! `rules/tree-rules.json`。这里放一份同形的，
    //! 好让不依赖引擎仓的用例也能跑起来。

    use std::path::{Path, PathBuf};

    /// 一份与 aid 仓同形的判据（键与值都对得上）。
    pub const 判据: &str = r#"{
      "version": 1,
      "max_category_depth": 3,
      "category_required_fields": ["title", "cascade.categories"],
      "category_title_equals": "cascade.categories[0]",
      "article_required_fields": ["title", "description"]
    }"#;

    /// 造一个「aid 仓」：里面有母稿树的形状规则与闸门判据。
    pub fn 造aid仓(根: &Path) -> PathBuf {
        let 仓 = 根.join("aid");
        let 规则目录 = 仓.join("rules");
        std::fs::create_dir_all(&规则目录).expect("建规则目录");
        std::fs::write(
            规则目录.join("docs-tree.json"),
            super::super::docs_tree::测试件::规则,
        )
        .expect("写形状规则");
        std::fs::write(规则目录.join("tree-rules.json"), 判据).expect("写判据文件");
        仓
    }

    /// 在指定的目录下写一份判据文件（用来造坏判据）。
    pub fn 写判据(目录: &Path, 内容: &str) -> PathBuf {
        let 规则目录 = 目录.join("rules");
        std::fs::create_dir_all(&规则目录).expect("建规则目录");
        let 路径 = 规则目录.join("tree-rules.json");
        std::fs::write(&路径, 内容).expect("写判据文件");
        路径
    }
}

#[cfg(test)]
mod tests {
    use super::测试件::{写判据, 判据};
    use super::*;

    #[test]
    fn 判据读得出来() {
        let 目录 = tempfile::tempdir().unwrap();
        写判据(目录.path(), 判据);
        let 读 = 读判据(目录.path()).expect("读判据");
        assert_eq!(读.分类链最多几级, 3);
        assert_eq!(读.分类链键(), "cascade");
        assert_eq!(读.链里的名(), Some("categories"));
        assert_eq!(读.标题取第几个(), 0);
        assert_eq!(读.文章要哪些字段.len(), 2);
    }

    #[test]
    fn 判据文件不在要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 错 = 读判据(目录.path()).expect_err("判据文件不在");
        assert!(错.contains("读不到"), "{错}");
        // **要说清是哪个文件**：用户得知道去哪儿配。
        assert!(错.contains("tree-rules.json"), "{错}");
    }

    #[test]
    fn 判据缺键要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        写判据(目录.path(), r#"{"max_category_depth": 3}"#);
        let 错 = 读判据(目录.path()).expect_err("缺键");
        assert!(错.contains("缺键"), "{错}");
        assert!(错.contains("category_title_equals"), "{错}");
    }

    #[test]
    fn 标题口径不带下标要报错() {
        // `cascade.categories` 说的是「标题等于整个列表」——写不出来。
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 判据.replace("cascade.categories[0]", "cascade.categories");
        写判据(目录.path(), &坏);
        let 错 = 读判据(目录.path()).expect_err("标题口径写不出来");
        assert!(错.contains("category_title_equals"), "{错}");
    }

    #[test]
    fn 路径解析认得下标() {
        let 路径 = 字段路径::解析("cascade.categories[0]").expect("解析");
        assert_eq!(路径.根, "cascade");
        assert_eq!(路径.子.as_deref(), Some("categories"));
        assert_eq!(路径.下标, Some(0));
    }

    #[test]
    fn 路径解析认不得三段() {
        let 错 = 字段路径::解析("a.b.c").expect_err("三段");
        assert!(错.contains("段"), "{错}");
    }

    #[test]
    fn 两份规则对不上要报错() {
        // **形状规则说键叫 cascade，判据里说 chain**——
        // 平台不知道该写哪个键，当场停。
        let 目录 = tempfile::tempdir().unwrap();
        let 仓 = 测试件::造aid仓(目录.path());
        let 形状 = super::super::docs_tree::读形状(&仓).expect("读形状");
        let 坏 = 判据.replace("cascade", "chain");
        写判据(&仓, &坏);
        let 读 = 读判据(&仓).expect("读判据");
        let 错 = 核对两份规则(&形状, &读).expect_err("两份规则对不上");
        assert!(错.contains("两份规则对不上"), "{错}");
    }

    #[test]
    fn 两份规则对得上就没事() {
        let 目录 = tempfile::tempdir().unwrap();
        let 仓 = 测试件::造aid仓(目录.path());
        let 形状 = super::super::docs_tree::读形状(&仓).expect("读形状");
        let 读 = 读判据(&仓).expect("读判据");
        核对两份规则(&形状, &读).expect("两份规则对得上");
    }
}
