//! 期目录的形状：aiv 说期目录里那些文件叫什么，平台就按那个名字找。
//!
//! **只有一处**：口播稿、视觉契约、配音、分镜、骨架这些名字
//! 全部读 aiv 仓的 `rules/episode-shape.json`
//! （aiv 那边是契约层 `publish/publishkit/shape.py` 与根工具层
//! `tools/episode_shape.py` 各读的那一份），平台不自己写死。
//!
//! **为什么不能自己写死**：aiv 改了名字，平台这边还在按旧的找——
//! 片子出不来（或者更糟：找着另一个文件），而用户只看到「成片失败」，
//! 想不到是平台按着旧名字找的。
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
}

/// aiv 的期目录形状规则文件：`<aiv仓>/rules/episode-shape.json`。
///
/// **入口路径是缝的一部分**（`kernel.md` §2.12.6）：引擎挪了入口，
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
    })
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
