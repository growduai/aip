//! 母稿树的形状：平台写的那棵树长什么样，只有 aid 知道。
//!
//! **只有一处**：分类页叫什么、哪些名字是保留名、分类链的键叫什么——
//! 全部读 aid 仓的 `rules/docs-tree.json`，平台不自己写死。
//!
//! **为什么不能自己写死**：撞上保留名的东西**不会被编译**。
//! aid 的编译器跳过 `images/`（图片仓库的位置）、`_` 前缀的目录（工作区）、
//! `README.md`（模块说明）——**一声不吭地跳过**。
//! 平台自己写死一份保留名，aid 那边改了规则，平台这边还在往保留名上写稿：
//! 稿子写出来了，页面上没有，**用户只会去怀疑编译器**。
//!
//! **为什么是读文件而不是 import**：跨仓零 import——
//! 下游只**读**引擎仓的文件，不 import 它的模块。
//! 接缝是**文件**（那份 JSON），不是代码。
//!
//! **规则文件坏了要立刻知道**：缺键、类型不对，一律报错。
//! 宁可不编，也不要按半张表编出一批错的产物。

use std::path::{Path, PathBuf};

/// 母稿树的形状。
///
/// **只留平台用得上的那几样**：别的键（期号、图片目录、别的生产者的目录）
/// 平台用不着——**用不着就别读进来**，读了就是第二份形状。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 母稿树形状 {
    /// 分类页的文件名（每一级目录里那个）。
    pub 分类页文件名: String,
    /// 分类链在 front matter 里的键名。
    pub 分类链键: String,
    /// 保留文件名（模块说明文档，不编译成内容单元）。
    pub 保留文件名: Vec<String>,
    /// 保留目录名（图片仓库的位置，不编译成内容单元）。
    pub 保留目录名: Vec<String>,
    /// 保留目录前缀（以它开头的目录是工作区，不编译）。
    pub 保留目录前缀: Vec<String>,
    /// 目录链每一级是不是都必须有分类页。
    pub 每层都要分类页: bool,
    /// 分类页是不是必须报出分类名。
    pub 分类页要报分类名: bool,
}

/// 规则文件里必须有的键。
///
/// **跟 aid 的读取器同一批**（aid 的 `tools/docs_tree.py` 的 `REQUIRED_KEYS`）：
/// 缺一个就是规则文件坏了。平台跟 aid 要同一批——
/// 不然平台按半张表编、aid 按整张表编，两边编出来的不一样。
const 必需键: &[&str] = &[
    "version",
    "index_file",
    "bundle_file",
    "cascade_key",
    "reserved_files",
    "reserved_dirs",
    "reserved_dir_prefixes",
    "other_producer_dirs",
    "unit_images_dir",
    "max_depth",
    "require_index_at_every_level",
    "require_cascade_categories",
    "reject_flat_dir_collision",
];

/// aid 的母稿树形状规则文件：`<aid仓>/rules/docs-tree.json`。
///
/// **入口路径是缝的一部分**（`docs/kernel.md` §2.12.6）：引擎挪了入口，
/// 平台这边什么都不会红——所以收在这里。
pub fn 形状文件(aid仓: &Path) -> PathBuf {
    aid仓.join("rules").join("docs-tree.json")
}

/// 读母稿树的形状。
///
/// **读不到就报错，不拿默认值顶上**：默认值就是第二份形状——
/// 平台按自己的那份编，aid 按规则文件编，两边编出来的不一样，
/// 而用户只看到「稿子不见了」。
pub fn 读形状(aid仓: &Path) -> Result<母稿树形状, String> {
    let 路径 = 形状文件(aid仓);
    let 文本 = std::fs::read_to_string(&路径).map_err(|错| {
        format!(
            "读不到 aid 的母稿树形状规则 {}：{错}（aid 仓配对了吗）",
            路径.display()
        )
    })?;
    let 值: serde_json::Value = serde_json::from_str(&文本).map_err(|错| {
        format!("{} 不是合法的 JSON：{错}", 路径.display())
    })?;
    let 对象 = 值.as_object().ok_or_else(|| {
        format!("{} 不是一个键值映射", 路径.display())
    })?;

    let 缺: Vec<&str> = 必需键
        .iter()
        .copied()
        .filter(|键| !对象.contains_key(*键))
        .collect();
    if !缺.is_empty() {
        return Err(format!(
            "{} 缺键：{}（规则文件坏了要立刻知道，不能按半张表编）",
            路径.display(),
            缺.join("、")
        ));
    }

    let 分类页文件名 = 取字符串(对象, "index_file", &路径)?;
    let 分类链键 = 取字符串(对象, "cascade_key", &路径)?;
    // **键名要能直接写进 YAML**：写成 `分类链键: [...]` 的话，
    // 引擎那边读不到那个键——分类名静悄悄消失。
    // 字母数字（含中文）与 `_`、`-` 都行；空格、冒号那些不行
    // （那会让 YAML 读不出这个键）。
    if !分类链键
        .chars()
        .all(|字| 字.is_alphanumeric() || 字 == '_' || 字 == '-')
    {
        return Err(format!(
            "{} 的 cascade_key「{分类链键}」不是合法的 YAML 键名",
            路径.display()
        ));
    }

    Ok(母稿树形状 {
        分类页文件名,
        分类链键,
        保留文件名: 取字符串列表(对象, "reserved_files", &路径)?,
        保留目录名: 取字符串列表(对象, "reserved_dirs", &路径)?,
        保留目录前缀: 取字符串列表(对象, "reserved_dir_prefixes", &路径)?,
        每层都要分类页: 取布尔(对象, "require_index_at_every_level", &路径)?,
        分类页要报分类名: 取布尔(对象, "require_cascade_categories", &路径)?,
    })
}

/// 取一个非空字符串。
fn 取字符串(
    对象: &serde_json::Map<String, serde_json::Value>,
    键: &str,
    路径: &Path,
) -> Result<String, String> {
    match 对象.get(键) {
        Some(serde_json::Value::String(文本)) if !文本.trim().is_empty() => Ok(文本.clone()),
        Some(serde_json::Value::String(_)) => Err(format!(
            "{} 的 {键} 是空字符串",
            路径.display()
        )),
        Some(_) => Err(format!("{} 的 {键} 不是字符串", 路径.display())),
        None => Err(format!("{} 缺键：{键}", 路径.display())),
    }
}

/// 取一个「非空字符串的列表」。
fn 取字符串列表(
    对象: &serde_json::Map<String, serde_json::Value>,
    键: &str,
    路径: &Path,
) -> Result<Vec<String>, String> {
    let Some(serde_json::Value::Array(项们)) = 对象.get(键) else {
        return Err(format!("{} 的 {键} 不是列表", 路径.display()));
    };
    let mut 出 = Vec::with_capacity(项们.len());
    for 项 in 项们 {
        let serde_json::Value::String(文本) = 项 else {
            return Err(format!("{} 的 {键} 里有不是字符串的项", 路径.display()));
        };
        if 文本.trim().is_empty() {
            return Err(format!("{} 的 {键} 里有空字符串", 路径.display()));
        }
        出.push(文本.clone());
    }
    Ok(出)
}

/// 取一个布尔。
fn 取布尔(
    对象: &serde_json::Map<String, serde_json::Value>,
    键: &str,
    路径: &Path,
) -> Result<bool, String> {
    match 对象.get(键) {
        Some(serde_json::Value::Bool(值)) => Ok(*值),
        Some(_) => Err(format!("{} 的 {键} 不是布尔", 路径.display())),
        None => Err(format!("{} 缺键：{键}", 路径.display())),
    }
}

impl 母稿树形状 {
    /// 这一篇会不会被引擎**悄悄跳过**。
    ///
    /// **返回 `Some` 的话，这一篇编不出内容单元**：稿子还在，页面没了。
    /// 那是「最难查的那种问题」——人只会去怀疑编译器，
    /// 想不到是稿子的名字撞了保留名。
    ///
    /// **只管引擎会跳过的那两类**：落在保留目录/保留前缀里的
    /// （`images/`、`_wip/`），以及撞上保留文件名的（`README.md`）。
    /// 分类页不算——它是引擎**要**编的（编成一个分类单元）。
    ///
    /// **相对路径是相对母稿树根的**（`技术/行锁.md`）。
    pub fn 会被跳过(&self, 相对: &Path) -> Option<String> {
        let 段们: Vec<String> = 相对
            .iter()
            .map(|段| 段.to_string_lossy().into_owned())
            .collect();
        let (文件, 目录们) = 段们.split_last()?;

        for 目录 in 目录们 {
            if self.保留目录名.iter().any(|名| 名 == 目录) {
                return Some(format!(
                    "分类『{目录}』是保留目录——那一层是图片仓库，不编译成内容单元：\
                     稿子写出来了，页面上不会有"
                ));
            }
            if let Some(前缀) = self
                .保留目录前缀
                .iter()
                .find(|前缀| 目录.starts_with(前缀.as_str()))
            {
                return Some(format!(
                    "分类『{目录}』用了保留前缀『{前缀}』——那一层是工作区，\
                     不编译成内容单元"
                ));
            }
        }

        if self.保留文件名.iter().any(|名| 名 == 文件) {
            return Some(format!(
                "标题『{文件}』撞上保留文件名——那一份是模块说明，不编译成内容单元"
            ));
        }
        None
    }

    /// 这个相对路径能不能当一篇稿子。
    ///
    /// **比 [`母稿树形状::会被跳过`] 严一档**：多挡一个「撞上分类页文件名」。
    /// 稿子叫那个名字，会把分类页顶掉——那一级的分类名就报不出来了。
    pub fn 查撞名(&self, 相对: &Path) -> Option<String> {
        if let Some(撞) = self.会被跳过(相对) {
            return Some(撞);
        }
        let 段们: Vec<String> = 相对
            .iter()
            .map(|段| 段.to_string_lossy().into_owned())
            .collect();
        let (文件, _) = 段们.split_last()?;
        if 文件 == &self.分类页文件名 {
            return Some(format!(
                "标题『{文件}』撞上分类页文件名——稿子会把分类页顶掉，\
                 那一级的分类名就报不出来了"
            ));
        }
        None
    }
}

#[cfg(test)]
pub(crate) mod 测试件 {
    //! 给别的模块用的测试夹具。
    //!
    //! **平台这边不重复实现形状**：真形状在 aid 仓的
    //! `rules/docs-tree.json`。这里放一份同形的，好让不依赖引擎仓的
    //! 用例也能跑起来。

    use std::path::{Path, PathBuf};

    /// 一份与 aid 仓同形的规则（键与值都对得上）。
    pub const 规则: &str = r#"{
      "version": 1,
      "index_file": "_index.md",
      "bundle_file": "index.md",
      "cascade_key": "cascade",
      "reserved_files": ["README.md"],
      "reserved_dirs": ["images"],
      "reserved_dir_prefixes": ["_"],
      "other_producer_dirs": ["video"],
      "unit_images_dir": "images",
      "max_depth": null,
      "require_index_at_every_level": true,
      "require_cascade_categories": true,
      "reject_flat_dir_collision": true
    }"#;

    /// 造一个「aid 仓」：里面有母稿树的形状规则。
    pub fn 造aid仓(根: &Path) -> PathBuf {
        let 仓 = 根.join("aid");
        let 规则目录 = 仓.join("rules");
        std::fs::create_dir_all(&规则目录).expect("建规则目录");
        std::fs::write(规则目录.join("docs-tree.json"), 规则).expect("写规则文件");
        仓
    }

    /// 在指定的目录下写一份规则文件（用来造坏规则）。
    pub fn 写规则(目录: &Path, 内容: &str) -> PathBuf {
        let 规则目录 = 目录.join("rules");
        std::fs::create_dir_all(&规则目录).expect("建规则目录");
        let 路径 = 规则目录.join("docs-tree.json");
        std::fs::write(&路径, 内容).expect("写规则文件");
        路径
    }
}

#[cfg(test)]
mod tests {
    use super::测试件::{写规则, 规则};
    use super::*;

    #[test]
    fn 规则读得出来() {
        let 目录 = tempfile::tempdir().unwrap();
        写规则(目录.path(), 规则);
        let 形状 = 读形状(目录.path()).expect("读形状");
        assert_eq!(形状.分类页文件名, "_index.md");
        assert_eq!(形状.分类链键, "cascade");
        assert_eq!(形状.保留文件名, vec!["README.md".to_string()]);
        assert_eq!(形状.保留目录名, vec!["images".to_string()]);
        assert_eq!(形状.保留目录前缀, vec!["_".to_string()]);
        assert!(形状.每层都要分类页);
        assert!(形状.分类页要报分类名);
    }

    #[test]
    fn 规则文件不在要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 错 = 读形状(目录.path()).expect_err("规则文件不在");
        assert!(错.contains("读不到"), "{错}");
        // **要说清是哪个文件**：用户得知道去哪儿配。
        assert!(错.contains("docs-tree.json"), "{错}");
    }

    #[test]
    fn 规则缺键要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        写规则(目录.path(), r#"{"index_file": "_index.md"}"#);
        let 错 = 读形状(目录.path()).expect_err("缺键");
        assert!(错.contains("缺键"), "{错}");
        // **不许按半张表编**：缺了就该停。
        assert!(错.contains("cascade_key"), "{错}");
    }

    #[test]
    fn 分类链的键名不合法要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 规则.replace("\"cascade\"", "\"cas cade\"");
        写规则(目录.path(), &坏);
        let 错 = 读形状(目录.path()).expect_err("键名不合法");
        assert!(错.contains("YAML"), "{错}");
    }

    #[test]
    fn 保留目录要被认出来() {
        let 目录 = tempfile::tempdir().unwrap();
        写规则(目录.path(), 规则);
        let 形状 = 读形状(目录.path()).expect("读形状");
        let 撞 = 形状.查撞名(Path::new("images/行锁.md")).expect("images 是保留目录");
        assert!(撞.contains("保留目录"), "{撞}");
    }

    #[test]
    fn 保留前缀要被认出来() {
        let 目录 = tempfile::tempdir().unwrap();
        写规则(目录.path(), 规则);
        let 形状 = 读形状(目录.path()).expect("读形状");
        let 撞 = 形状.查撞名(Path::new("_wip/行锁.md")).expect("_ 是保留前缀");
        assert!(撞.contains("保留前缀"), "{撞}");
    }

    #[test]
    fn 保留文件名要被认出来() {
        let 目录 = tempfile::tempdir().unwrap();
        写规则(目录.path(), 规则);
        let 形状 = 读形状(目录.path()).expect("读形状");
        let 撞 = 形状.查撞名(Path::new("技术/README.md")).expect("README 是保留文件名");
        assert!(撞.contains("保留文件名"), "{撞}");
    }

    #[test]
    fn 撞分类页的文件名要被认出来() {
        let 目录 = tempfile::tempdir().unwrap();
        写规则(目录.path(), 规则);
        let 形状 = 读形状(目录.path()).expect("读形状");
        let 撞 = 形状.查撞名(Path::new("技术/_index.md")).expect("_index 是分类页");
        assert!(撞.contains("分类页"), "{撞}");
    }

    #[test]
    fn 正常的稿子不撞() {
        let 目录 = tempfile::tempdir().unwrap();
        写规则(目录.path(), 规则);
        let 形状 = 读形状(目录.path()).expect("读形状");
        assert!(形状.查撞名(Path::new("技术/行锁.md")).is_none());
    }
}
