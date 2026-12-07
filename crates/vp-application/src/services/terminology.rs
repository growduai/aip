//! 术语的词表：标题与正文里的用词，aid 声明了什么，平台就按什么写。
//!
//! **只有一处**：硬禁词、常见行话、判过「不合格」的命名、标题里的营销词
//! 与懒词——全部读 aid 仓的 `rules/terminology.json`，平台不自己写死一份。
//!
//! **为什么不能自己写死**：这个词表是**作者的术语纪律**
//! （「要么用有公认定义的术语，要么用通用描述，不造词」），
//! 它住在 aid 仓的规则目录里，**别的仓读规则只认这一个目录**
//! （aid 的 `rules/README.md` 就是这么说的）。
//! 平台自己抄一份，aid 改了词表，平台这边还在按旧的写——
//! 稿子写出来了、发上去了，**没人说得清是哪儿不对**。
//!
//! **判据分两档**：硬禁词、标题里的营销词、判过「不合格」的命名——
//! **当场停**（写盘前就拦住）；常见行话与标题里的懒词——**只提醒**
//! （提示词里说一声，改不改由人定）。
//! 全拦会把人逼到重跑，改了也不拦等于没有判据。
//!
//! **为什么是读文件而不是 import**：跨仓零 import——
//! 下游只**读**引擎仓的文件，不 import 它的模块。接缝是**文件**。
//!
//! **规则文件坏了要立刻知道**：缺表、值不是字符串，一律报错。
//! 宁可停，也不要按半张词表写稿。

use std::path::{Path, PathBuf};

/// 词表里必须有的五张表。
///
/// **跟 aid 的读取器同一批**（aid 的站点测试读 `banned` 与 `bad_names`，
/// 平台的读者要**整张表**）：少一个就是规则文件坏了。
/// 平台跟 aid 要同一批——不然平台按半张表写、aid 按整张表判，
/// 两边对不上，报出来的错还很难懂。
const 必需表: &[&str] = &[
    "banned",
    "soft",
    "bad_names",
    "title_words",
    "title_words_soft",
];

/// 一条词与它的替换说明。
///
/// **替换说明是给人看的**：aid 的词表里每一项都带一句怎么改，
/// 报错里要把它带出来——只说「不许用这个词」，
/// 人得自己再想一遍怎么改。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 词条 {
    /// 那个词。
    pub 词: String,
    /// 怎么改（aid 给的说明）。
    pub 替换: String,
}

/// 一处用词的问题。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 违规 {
    /// 哪个词。
    pub 词: String,
    /// 怎么改（aid 给的说明）。
    pub 替换: String,
    /// 是哪儿出的问题（标题、分类名、正文）。
    pub 类别: String,
    /// 词出自哪张表——说清它为什么被拦。
    pub 出处: String,
}

impl 违规 {
    /// 一句给用户看的话。
    pub fn 说明(&self) -> String {
        if self.替换.trim().is_empty() {
            format!("{}里有禁词「{}」（{}）", self.类别, self.词, self.出处)
        } else {
            format!(
                "{}里有禁词「{}」（{}）：{}",
                self.类别, self.词, self.出处, self.替换
            )
        }
    }
}

/// 术语的词表。
///
/// **五张表都读**：平台眼下核标题、分类名与正文，可它跟 aid 要
/// **同一批表**——aid 改了词表的形状，平台这边当场就红，
/// 而不是按半张表写下去。
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct 词表 {
    /// 硬禁词：本领域没有公认定义，一律换。
    pub 硬禁词: Vec<词条>,
    /// 常见行话：能用，但换个具体说法更好。
    pub 常见行话: Vec<词条>,
    /// 判过「不合格」的命名（对仗式抽象短语）。
    pub 不合格命名: Vec<词条>,
    /// 标题里的营销词与口水词。
    pub 标题禁词: Vec<词条>,
    /// 标题里的懒词。
    pub 标题懒词: Vec<词条>,
}

/// aid 的术语词表规则文件：`<aid仓>/rules/terminology.json`。
///
/// **入口路径是缝的一部分**（`docs/kernel.md` §2.12.6）：引擎挪了入口，
/// 平台这边什么都不会红——所以收在这里。
pub fn 词表文件(aid仓: &Path) -> PathBuf {
    aid仓.join("rules").join("terminology.json")
}

/// 读 aid 的术语词表。
///
/// **读不到就报错，不拿默认值顶上**：默认值就是第二份词表——
/// 平台按自己的那份写、aid 按规则文件判，两边对不上，
/// 而用户只看到「稿子不合格」。
pub fn 读词表(aid仓: &Path) -> Result<词表, String> {
    let 路径 = 词表文件(aid仓);
    let 文本 = std::fs::read_to_string(&路径).map_err(|错| {
        format!(
            "读不到 aid 的术语词表 {}：{错}（aid 仓配对了吗）",
            路径.display()
        )
    })?;
    let 值: serde_json::Value =
        serde_json::from_str(&文本).map_err(|错| format!("{} 不是合法的 JSON：{错}", 路径.display()))?;
    let 对象 = 值
        .as_object()
        .ok_or_else(|| format!("{} 不是一个键值映射", 路径.display()))?;

    let 缺: Vec<&str> = 必需表
        .iter()
        .copied()
        .filter(|表| !对象.contains_key(*表))
        .collect();
    if !缺.is_empty() {
        return Err(format!(
            "{} 缺表：{}（规则文件坏了要立刻知道，不能按半张词表写稿）",
            路径.display(),
            缺.join("、")
        ));
    }

    Ok(词表 {
        硬禁词: 取词表(对象, "banned", &路径)?,
        常见行话: 取词表(对象, "soft", &路径)?,
        不合格命名: 取词表(对象, "bad_names", &路径)?,
        标题禁词: 取词表(对象, "title_words", &路径)?,
        标题懒词: 取词表(对象, "title_words_soft", &路径)?,
    })
}

/// 取一张表。
///
/// **值必须是非空字符串**：空词会撞上一切，空说明会让人无从下手。
fn 取词表(
    对象: &serde_json::Map<String, serde_json::Value>,
    表: &str,
    路径: &Path,
) -> Result<Vec<词条>, String> {
    let Some(serde_json::Value::Object(项们)) = 对象.get(表) else {
        return Err(format!("{} 的 {表} 不是一张表", 路径.display()));
    };
    let mut 出 = Vec::with_capacity(项们.len());
    for (词, 说明) in 项们 {
        let serde_json::Value::String(说明) = 说明 else {
            return Err(format!(
                "{} 的 {表} 里「{词}」的说明不是字符串",
                路径.display()
            ));
        };
        if 词.trim().is_empty() {
            return Err(format!("{} 的 {表} 里有空词", 路径.display()));
        }
        出.push(词条 {
            词: 词.clone(),
            替换: 说明.clone(),
        });
    }
    Ok(出)
}

impl 词表 {
    /// 核一个**名字**（分类目录名）：硬禁词与判过「不合格」的命名。
    ///
    /// **跟 aid 自己的检查同一批词**（aid 的站点测试拿 `banned`
    /// 与 `bad_names` 核赛道名与阶段名）。
    pub fn 核命名(&self, 名字: &str) -> Vec<违规> {
        let mut 违规 = Vec::new();
        违规.extend(自找(&self.硬禁词, 名字, "命名", "硬禁词"));
        违规.extend(自找(&self.不合格命名, 名字, "命名", "不合格的命名"));
        违规
    }

    /// 核一个**标题**：硬禁词、不合格的命名与标题里的营销词。
    pub fn 核标题(&self, 标题: &str) -> Vec<违规> {
        let mut 违规 = Vec::new();
        违规.extend(自找(&self.硬禁词, 标题, "标题", "硬禁词"));
        违规.extend(自找(&self.不合格命名, 标题, "标题", "不合格的命名"));
        违规.extend(自找(&self.标题禁词, 标题, "标题", "标题禁词"));
        违规
    }

    /// 核一段**正文**：硬禁词。
    ///
    /// **软词不在这里**：常见行话能用，只是换个说法更好——
    /// 拿它当硬错，平台就成了编辑器。
    pub fn 核正文(&self, 文本: &str) -> Vec<违规> {
        自找(&self.硬禁词, 文本, "正文", "硬禁词")
    }

    /// 提示词里的那几段话：叫模型别用这些词。
    ///
    /// **提示里说的词表也是读来的**：叫模型按旧的词表避让，
    /// 与平台自己按旧词表核，是同一个漂移源。
    pub fn 提示(&self) -> String {
        let 标题词 = 词串(&self.标题禁词);
        let 硬词 = 词串(&self.硬禁词);
        let 软词 = 词串(&self.常见行话);
        let 懒词 = 词串(&self.标题懒词);
        let mut 段 = Vec::new();
        if !标题词.is_empty() {
            段.push(format!("标题不许用这些词：{标题词}。"));
        }
        if !硬词.is_empty() {
            段.push(format!("正文不许用这些词：{硬词}。"));
        }
        if !软词.is_empty() {
            段.push(format!("这些词最好也换掉，换成具体的说法：{软词}。"));
        }
        if !懒词.is_empty() {
            段.push(format!("标题里最好也别用这些懒词，标题要另有「讲什么」：{懒词}。"));
        }
        段.join("\n")
    }
}

/// 在一段文本里找表里的词。
///
/// **子串匹配**：aid 自己的检查也是这么匹配的（`word in title`）——
/// 两边口径不一样的话，同一篇稿子一边说有问题一边说没问题。
/// 表里只收整词，所以子串匹配不会误伤（aid 的 `rules/README.md`
/// 与词表自己的说明都写了这一条）。
fn 自找(表: &[词条], 文本: &str, 类别: &str, 出处: &str) -> Vec<违规> {
    表.iter()
        .filter(|条| 文本.contains(&条.词))
        .map(|条| 违规 {
            词: 条.词.clone(),
            替换: 条.替换.clone(),
            类别: 类别.to_string(),
            出处: 出处.to_string(),
        })
        .collect()
}

/// 把一张表里的词列成一行。
fn 词串(表: &[词条]) -> String {
    表.iter()
        .map(|条| 条.词.clone())
        .collect::<Vec<String>>()
        .join("、")
}

#[cfg(test)]
pub(crate) mod 测试件 {
    //! 给别的模块用的测试夹具。
    //!
    //! **平台这边不重复实现词表**：真词表在 aid 仓的
    //! `rules/terminology.json`。这里放一份同形的，
    //! 好让不依赖引擎仓的用例也能跑起来。

    use std::path::{Path, PathBuf};

    /// 一份与 aid 仓同形的词表（五张表都在）。
    pub const 词表文本: &str = r#"{
      "version": 1,
      "banned": {
        "管线": "改成「流程」，并说清是什么在流转",
        "心智模型": "改成「方法论」「技术原理」",
        "抓手": "改成「办法」「做法」"
      },
      "soft": {
        "沉淀": "改成「积累」「整理成」"
      },
      "bad_names": {
        "起步与全景": "这一段回答什么问题就叫什么"
      },
      "title_words": {
        "揭秘": "直接说这一节讲什么",
        "干货": "删掉；说明是哪几样东西"
      },
      "title_words_soft": {
        "深入": "标题里最好还有「讲什么」的另一半"
      }
    }"#;

    /// 在指定的仓库目录下写一份词表（用来造坏规则）。
    pub fn 写词表(仓: &Path, 内容: &str) -> PathBuf {
        let 规则目录 = 仓.join("rules");
        std::fs::create_dir_all(&规则目录).expect("建规则目录");
        let 路径 = 规则目录.join("terminology.json");
        std::fs::write(&路径, 内容).expect("写词表");
        路径
    }
}

#[cfg(test)]
mod tests {
    use super::测试件::{写词表, 词表文本};
    use super::*;

    fn 读一份() -> 词表 {
        let 目录 = tempfile::tempdir().unwrap();
        写词表(目录.path(), 词表文本);
        读词表(目录.path()).expect("读词表")
    }

    #[test]
    fn 词表读得出来() {
        let 读 = 读一份();
        assert_eq!(读.硬禁词.len(), 3);
        assert_eq!(读.常见行话.len(), 1);
        assert_eq!(读.不合格命名.len(), 1);
        assert_eq!(读.标题禁词.len(), 2);
        assert_eq!(读.标题懒词.len(), 1);
        // **不按顺序断言**：JSON 对象的键序是读取器定的，
        // 断言顺序就是给实现加了一条它没承诺的约束。
        let 管线 = 读.硬禁词.iter().find(|条| 条.词 == "管线").expect("有「管线」");
        assert!(管线.替换.contains("流程"), "替换说明要带出来");
    }

    #[test]
    fn 词表文件不在要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 错 = 读词表(目录.path()).expect_err("词表文件不在");
        assert!(错.contains("读不到"), "{错}");
        // **要说清是哪个文件**：用户得知道去哪儿配。
        assert!(错.contains("terminology.json"), "{错}");
    }

    #[test]
    fn 词表缺一张表要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 词表文本.replace(r#""title_words_soft": {"#, r#""别的那张表": {"#);
        写词表(目录.path(), &坏);
        let 错 = 读词表(目录.path()).expect_err("缺一张表");
        assert!(错.contains("title_words_soft"), "{错}");
    }

    #[test]
    fn 词表的说明不是字符串要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 词表文本.replace(r#""管线": "改成「流程」，并说清是什么在流转""#, r#""管线": 3"#);
        写词表(目录.path(), &坏);
        let 错 = 读词表(目录.path()).expect_err("说明不是字符串");
        assert!(错.contains("管线"), "{错}");
    }

    #[test]
    fn 词表不是合法json要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        写词表(目录.path(), "{不是 JSON");
        let 错 = 读词表(目录.path()).expect_err("不是合法 JSON");
        assert!(错.contains("JSON"), "{错}");
    }

    #[test]
    fn 标题里的营销词要挑出来() {
        let 读 = 读一份();
        let 违规 = 读.核标题("揭秘行锁的底层机制");
        assert_eq!(违规.len(), 1, "{违规:?}");
        assert_eq!(违规[0].词, "揭秘");
        assert!(违规[0].说明().contains("揭秘"), "{}", 违规[0].说明());
    }

    #[test]
    fn 正文里的硬禁词要挑出来() {
        let 读 = 读一份();
        let 违规 = 读.核正文("这条管线的三个抓手");
        assert_eq!(违规.len(), 2, "{违规:?}");
        let 词们: Vec<&str> = 违规.iter().map(|条| 条.词.as_str()).collect();
        assert!(词们.contains(&"管线"), "{违规:?}");
        assert!(词们.contains(&"抓手"), "{违规:?}");
    }

    #[test]
    fn 软词不拦() {
        // **软词只提醒**：拿它当硬错，平台就成了编辑器。
        let 读 = 读一份();
        assert!(读.核正文("这一节的收获沉淀下来了").is_empty());
        assert!(读.核标题("深入行锁").is_empty(), "懒词也不拦");
    }

    #[test]
    fn 名字要核硬禁词与不合格的命名() {
        let 读 = 读一份();
        let 违规 = 读.核命名("起步与全景");
        assert_eq!(违规.len(), 1, "{违规:?}");
        assert_eq!(违规[0].词, "起步与全景");
    }

    #[test]
    fn 提示里要带上读来的词() {
        let 读 = 读一份();
        let 提示 = 读.提示();
        assert!(提示.contains("揭秘"), "{提示}");
        assert!(提示.contains("管线"), "{提示}");
        assert!(提示.contains("沉淀"), "软词也要提醒：{提示}");
    }
}
