//! 期目录的形状：aiv 说期目录里那些文件叫什么、档位叫什么，
//! 平台就按那个名字找。
//!
//! **只有一处**：口播稿、视觉契约、配音、分镜、骨架这些名字，
//! 以及**档位的词汇**（一共有哪几档），全部读 aiv 仓的
//! `rules/episode-shape.json`（aiv 那边是契约层
//! `publish/publishkit/shape.py` 与根工具层 `tools/episode_shape.py`
//! 各读的那一份），平台不自己写死。
//!
//! **为什么不能自己写死**：aiv 改了名字，平台这边还在按旧的找——
//! 片子出不来（或者更糟：找着另一个文件），而用户只看到「成片失败」，
//! 想不到是平台按着旧名字找的。档位词汇也一样：aiv 改了档位名，
//! 平台还在把旧名当 `--tier` 递过去，aiv 报「档位不认识」——
//! 报错落在 aiv 那一头，**根因却在平台这一头**。
//!
//! **为什么是读文件而不是 import**：跨仓零 import——
//! 下游只**读**引擎仓的文件，不 import 它的模块。
//! 接缝是**文件**（那份 JSON），不是代码。
//!
//! **规则文件坏了要立刻知道**：缺键、名字不是非空字符串，一律报错。
//! 宁可不写骨架，也不要按半张表写出一批找不到的文件。

use std::path::{Path, PathBuf};

/// 规则文件里必须有的产物名键。
///
/// **跟 aiv 的读取器同一批**（aiv 的 `publish/publishkit/shape.py` 的
/// `required_name_keys()`）：缺一个就是规则文件坏了。
/// 平台跟 aiv 要同一批——不然平台按半张表找、aiv 按整张表写，
/// 两边对不上，报出来的错还很难懂。
pub const 必需键: &[&str] = &[
    "script",
    "contract",
    "publish",
    "narration",
    "storyboard",
    "review",
    "frames",
    "frames_subdir",
    "skeleton",
];

/// 期目录的形状：期目录里那些文件叫什么。
///
/// **九个都读**：平台眼下只找五个（口播稿、视觉契约、配音、分镜、骨架），
/// 可它跟 aiv 要**同一批键**（aiv 的契约层少一个键就报错）——
/// aiv 改了期目录的产物集，平台这边当场就红，
/// 而不是按半张表一路找下去。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 期目录形状 {
    /// 口播稿叫什么（一期的主文件）。
    pub 口播稿名: String,
    /// 视觉分镜契约叫什么。
    pub 契约名: String,
    /// 发布元数据叫什么。
    pub 发布名: String,
    /// 配音叫什么。
    pub 配音名: String,
    /// 分镜叫什么。
    pub 分镜名: String,
    /// 成片审校报告叫什么。
    pub 审校名: String,
    /// 抽帧清单叫什么。
    pub 抽帧清单名: String,
    /// 抽出来的帧放在哪个子目录里。
    pub 抽帧子目录: String,
    /// 讲稿骨架叫什么（住在文档目录里，三档共用）。
    pub 骨架名: String,
    /// 档位词汇：一共有哪几档、叫什么。
    ///
    /// **这是 aiv 的事实**：aiv 在规则文件的 `tiers` 里声明，
    /// 平台读它，不自己抄一份。
    /// 平台第一版做**哪一档**是平台的事（领域层的 `第一版档位`）——
    /// 那一个名字要与这份词汇对得上，对不上就 `核档位` 报错。
    pub 档位集合: Vec<String>,
}

/// aiv 的期目录形状规则文件：`<aiv仓>/rules/episode-shape.json`。
///
/// **入口路径是缝的一部分**（`docs/kernel.md` §2.12.6）：引擎挪了入口，
/// 平台这边什么都不会红——所以收在这里。
pub fn 规则文件(aiv仓: &Path) -> PathBuf {
    aiv仓.join("rules").join("episode-shape.json")
}

/// 读 aiv 的期目录形状。
///
/// **读不到就报错，不拿默认值顶上**：默认值就是第二份形状——
/// 平台按自己的那份找、aiv 按规则文件写，两边对不上，
/// 而用户只看到「成片失败」。
pub fn 读期目录形状(aiv仓: &Path) -> Result<期目录形状, String> {
    let 路径 = 规则文件(aiv仓);
    let 文本 = std::fs::read_to_string(&路径).map_err(|错| {
        format!(
            "读不到 aiv 的期目录形状规则 {}：{错}（aiv 仓配对了吗）",
            路径.display()
        )
    })?;
    let 值: serde_json::Value =
        serde_json::from_str(&文本).map_err(|错| format!("{} 不是合法的 JSON：{错}", 路径.display()))?;
    let 对象 = 值
        .as_object()
        .ok_or_else(|| format!("{} 不是一个键值映射", 路径.display()))?;
    let Some(serde_json::Value::Object(名字们)) = 对象.get("names") else {
        return Err(format!(
            "{} 缺键：names（规则文件坏了要立刻知道，不能按半张表找）",
            路径.display()
        ));
    };

    let 缺: Vec<&str> = 必需键
        .iter()
        .copied()
        .filter(|键| !名字们.contains_key(*键))
        .collect();
    if !缺.is_empty() {
        return Err(format!(
            "{} 的 names 缺产物名：{}（规则文件坏了要立刻知道，不能按半张表找）",
            路径.display(),
            缺.join("、")
        ));
    }
    // **表里每一个名字都得是非空字符串**：不止是平台用得上的那几个——
    // 别人从这份表读到的名字也一样得站得住。
    for (键, 值) in 名字们 {
        if !是名字(值) {
            return Err(format!(
                "{} 的产物名 {键} 不是一个非空字符串",
                路径.display()
            ));
        }
    }

    Ok(期目录形状 {
        口播稿名: 取名字(名字们, "script", &路径)?,
        契约名: 取名字(名字们, "contract", &路径)?,
        发布名: 取名字(名字们, "publish", &路径)?,
        配音名: 取名字(名字们, "narration", &路径)?,
        分镜名: 取名字(名字们, "storyboard", &路径)?,
        审校名: 取名字(名字们, "review", &路径)?,
        抽帧清单名: 取名字(名字们, "frames", &路径)?,
        抽帧子目录: 取名字(名字们, "frames_subdir", &路径)?,
        骨架名: 取名字(名字们, "skeleton", &路径)?,
        档位集合: 读档位(对象, &路径)?,
    })
}

/// 读规则文件里的**档位词汇**。
///
/// **跟 aiv 的读取器同一口径**（aiv 的 `publish/publishkit/shape.py` 的
/// `load_shape`）：`tiers` 得是一个**非空**数组，元素得是**非空字符串**。
/// 平台跟 aiv 要同一批——平台按自己的宽松口径读、aiv 按严口径读，
/// 平台就会拿着一份 aiv 不认的词汇去派活。
fn 读档位(
    对象: &serde_json::Map<String, serde_json::Value>,
    路径: &Path,
) -> Result<Vec<String>, String> {
    let Some(serde_json::Value::Array(档位们)) = 对象.get("tiers") else {
        return Err(format!(
            "{} 缺键：tiers（规则文件坏了要立刻知道，不能按自己那份词汇派活）",
            路径.display()
        ));
    };
    if 档位们.is_empty() {
        return Err(format!(
            "{} 的 tiers 是一个空数组（没有档位可选，规则文件坏了）",
            路径.display()
        ));
    }
    let mut 词汇 = Vec::with_capacity(档位们.len());
    for (号, 值) in 档位们.iter().enumerate() {
        if !是名字(值) {
            return Err(format!(
                "{} 的 tiers 第 {} 个不是一个非空字符串",
                路径.display(),
                号 + 1
            ));
        }
        词汇.push(值.as_str().unwrap_or_default().to_string());
    }
    Ok(词汇)
}

/// 核档位：平台要的那一档，aiv 认不认。
///
/// **两个事实对不上就在这一层当场停**：
/// 平台第一版做**哪一档**是平台的事实（领域层的 `第一版档位`），
/// aiv 认**哪几档**是 aiv 的事实（规则文件的 `tiers`）——
/// 两个事实对不上，报错要落在**平台这一头**。
/// 不然的话，平台把旧档位名当 `--tier` 递过去，aiv 报「档位不认识」
/// （用法错，退出码 1），用户只会去折腾 aiv，而真正要改的是平台。
pub fn 核档位(形状: &期目录形状, 档位: &str) -> Result<(), String> {
    if 形状.档位集合.iter().any(|一档| 一档 == 档位) {
        return Ok(());
    }
    Err(format!(
        "aiv 现在只认这些档位：{}（规则文件 rules/episode-shape.json 的 tiers）；\
         平台第一版要做的是 {档位}——两边对不上，先改平台这一边",
        形状.档位集合.join("、"),
    ))
}

/// 取一个名字。
fn 取名字(
    名字们: &serde_json::Map<String, serde_json::Value>,
    键: &str,
    路径: &Path,
) -> Result<String, String> {
    match 名字们.get(键) {
        Some(值) if 是名字(值) => Ok(值.as_str().unwrap_or_default().to_string()),
        Some(_) => Err(format!("{} 的产物名 {键} 不是一个非空字符串", 路径.display())),
        None => Err(format!("{} 缺产物名：{键}", 路径.display())),
    }
}

/// 是不是一个非空字符串（空名字等于没给）。
fn 是名字(值: &serde_json::Value) -> bool {
    match 值 {
        serde_json::Value::String(串) => !串.trim().is_empty(),
        _ => false,
    }
}

#[cfg(test)]
pub(crate) mod 测试件 {
    //! 给别的模块用的测试夹具。
    //!
    //! **平台这边不重复实现规则**：真形状在 aiv 仓的
    //! `rules/episode-shape.json`。这里放一份同形的，
    //! 好让不依赖引擎仓的用例也能跑起来。

    use std::path::{Path, PathBuf};

    /// 一份与 aiv 仓同形的形状表（键与值都对得上）。
    pub const 形状表: &str = r#"{
      "version": 1,
      "names": {
        "script": "口播稿.md",
        "contract": "contract.json",
        "publish": "publish.json",
        "narration": "narration.mp3",
        "storyboard": "storyboard.json",
        "review": "review.md",
        "frames": "frames.md",
        "frames_subdir": "frames",
        "skeleton": "skeleton.yaml"
      },
      "tiers": ["short", "mid", "full"]
    }"#;

    /// 在指定的仓库目录下写一份形状表（用来造坏规则）。
    pub fn 写形状(仓: &Path, 内容: &str) -> PathBuf {
        let 规则目录 = 仓.join("rules");
        std::fs::create_dir_all(&规则目录).expect("建规则目录");
        let 路径 = 规则目录.join("episode-shape.json");
        std::fs::write(&路径, 内容).expect("写形状表");
        路径
    }
}

#[cfg(test)]
mod tests {
    use super::测试件::{写形状, 形状表};
    use super::*;

    /// 一份**只有产物名**的形状表（还没有收尾的 `}`）——
    /// 用来造「缺 tiers」与「tiers 不合法」的坏规则。
    const 名字段: &str = r#"{
  "version": 1,
  "names": {
    "script": "口播稿.md",
    "contract": "contract.json",
    "publish": "publish.json",
    "narration": "narration.mp3",
    "storyboard": "storyboard.json",
    "review": "review.md",
    "frames": "frames.md",
    "frames_subdir": "frames",
    "skeleton": "skeleton.yaml"
  }
"#;

    #[test]
    fn 形状读得出来() {
        let 目录 = tempfile::tempdir().unwrap();
        写形状(目录.path(), 形状表);
        let 读 = 读期目录形状(目录.path()).expect("读期目录形状");
        assert_eq!(读.口播稿名, "口播稿.md");
        assert_eq!(读.契约名, "contract.json");
        assert_eq!(读.配音名, "narration.mp3");
        assert_eq!(读.分镜名, "storyboard.json");
        assert_eq!(读.骨架名, "skeleton.yaml");
    }

    #[test]
    fn 档位词汇读得出来() {
        let 目录 = tempfile::tempdir().unwrap();
        写形状(目录.path(), 形状表);
        let 读 = 读期目录形状(目录.path()).expect("读期目录形状");
        assert_eq!(读.档位集合, vec!["short", "mid", "full"]);
    }

    #[test]
    fn 形状缺tiers要报错() {
        // **档位词汇也得读**：缺了它，平台就没有「aiv 认哪几档」这份事实，
        // 只能按自己那份写死的那一个名字派活——那正是要防的事。
        let 目录 = tempfile::tempdir().unwrap();
        写形状(目录.path(), &format!("{名字段}}}"));
        let 错 = 读期目录形状(目录.path()).expect_err("缺 tiers");
        assert!(错.contains("tiers"), "{错}");
    }

    #[test]
    fn 档位不是非空字符串数组要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        for 坏 in [
            r#", "tiers": [] }"#,
            r#", "tiers": "full" }"#,
            r#", "tiers": ["short", 3] }"#,
            r#", "tiers": ["short", ""] }"#,
        ] {
            写形状(目录.path(), &format!("{名字段}{坏}"));
            let 错 = 读期目录形状(目录.path()).expect_err("tiers 不合法");
            assert!(错.contains("tiers"), "{错}");
        }
    }

    #[test]
    fn 核档位认得出平台要的那一档() {
        let 目录 = tempfile::tempdir().unwrap();
        写形状(目录.path(), 形状表);
        let 形状 = 读期目录形状(目录.path()).expect("读期目录形状");
        assert!(核档位(&形状, "full").is_ok(), "full 是 aiv 认的档位");
        assert!(核档位(&形状, "short").is_ok(), "short 是 aiv 认的档位");
    }

    #[test]
    fn 核档位对不上要当场停() {
        let 目录 = tempfile::tempdir().unwrap();
        写形状(目录.path(), 形状表);
        let 形状 = 读期目录形状(目录.path()).expect("读期目录形状");
        let 错 = 核档位(&形状, "不是档位").expect_err("对不上要报错");
        // **报错要说清两边各是什么**：平台要的是哪一档、aiv 认的是哪几档。
        assert!(错.contains("不是档位"), "{错}");
        assert!(错.contains("short"), "{错}");
        assert!(错.contains("full"), "{错}");
    }

    #[test]
    fn 形状文件不在要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 错 = 读期目录形状(目录.path()).expect_err("形状文件不在");
        assert!(错.contains("读不到"), "{错}");
        // **要说清是哪个文件**：用户得知道去哪儿配。
        assert!(错.contains("episode-shape.json"), "{错}");
    }

    #[test]
    fn 形状缺names要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        写形状(目录.path(), r#"{"version": 1}"#);
        let 错 = 读期目录形状(目录.path()).expect_err("缺 names");
        assert!(错.contains("names"), "{错}");
    }

    #[test]
    fn 形状表缺一项要报错() {
        // **跟 aiv 要同一批键**：少一个就是规则文件坏了。
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 形状表.replace(r#""storyboard": "storyboard.json","#, "");
        写形状(目录.path(), &坏);
        let 错 = 读期目录形状(目录.path()).expect_err("缺一项");
        assert!(错.contains("storyboard"), "{错}");
    }

    #[test]
    fn 名字不是非空字符串要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 形状表.replace(r#""script": "口播稿.md""#, r#""script": """#);
        写形状(目录.path(), &坏);
        let 错 = 读期目录形状(目录.path()).expect_err("名字不是字符串");
        assert!(错.contains("script"), "{错}");
    }

    #[test]
    fn 形状文件不是合法json要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        写形状(目录.path(), "{不是 JSON");
        let 错 = 读期目录形状(目录.path()).expect_err("不是合法 JSON");
        assert!(错.contains("JSON"), "{错}");
    }
}
