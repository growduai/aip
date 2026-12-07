//! 骨架的形状：aiv 说母稿骨架里有哪些角色、有哪些画面种类、
//! 哪些种类要指到母稿的块，平台就按那个来。
//!
//! **只有一处**：aiv 在规则文件 `rules/skeleton-shape.json` 里声明
//! （aiv 那边是契约层 `publish/publishkit/skeleton_shape.py`
//! 与模块二 `pyv/skeleton.py` / `pyv/derive.py` 读的那一份），
//! 平台读**同一份**，不自己抄一份。
//!
//! **为什么不能自己抄**：aiv 改了角色或画面种类，平台这边还在按旧的
//! 写提示词——模型照着旧清单产出 aiv 不认的 `role`，
//! 那一段在「按 role 裁剪」的口径下从**三档里同时消失**，
//! 而页面上看不出少了东西。**静默降级**：片子看着出得来，
//! 只是少了一段。
//!
//! **为什么是读文件而不是 import**：跨仓零 import——
//! 下游只**读**引擎仓的文件，不 import 它的模块。
//! 接缝是**文件**（那份 JSON），不是代码。
//!
//! **两个事实对不上就当场停**：平台认哪几个角色是**平台的事实**
//! （领域层的 `角色::全部` / `视觉类别::全部`），
//! aiv 认哪几个是 **aiv 的事实**（那份声明）——
//! 两个事实对不上，报错要落在**平台这一头**，
//! 别等 aiv 报「role 不认识」才红。
//!
//! **规则文件坏了要立刻知道**：缺键、不是非空字符串数组、
//! 要 `ref` 的种类不在画面种类里，一律报错。
//! 宁可不写骨架，也不要按半张表写出一批 aiv 认不了的骨架。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use vp_domain::creation::skeleton::{视觉类别, 角色};

/// 骨架的形状：母稿骨架里那些词汇。
///
/// **三份词汇各是各的**：角色、画面种类、哪些种类要 `ref`。
/// 少了哪一份，平台就会拿半张表去派活。
#[derive(Debug, Clone, PartialEq)]
pub struct 骨架形状 {
    /// 角色词汇：一共有哪几个角色（`role`）。
    pub 角色: Vec<String>,
    /// 画面种类词汇：一共有哪几种画面（`visual.kind`）。
    pub 画面种类: Vec<String>,
    /// 要指到母稿块的那种画面：哪几种必须带 `ref`。
    pub 引用种类: Vec<String>,
    /// 字幕**单行**的视觉宽度上限。
    ///
    /// **这是 aiv 的事实**：字幕排不排得下由渲染那侧说了算
    /// （aiv 的 `pyv/timeline.py` 校验、`pyv/subtitle.py` 切行，
    /// 都用规则文件里这个数）。平台自己写死一份，就是第二份上限——
    /// 平台照着旧的数写提示词，模型就写出排不下的字幕，
    /// 要到渲染那一步才炸，**那时配音的钱已经花了**。
    ///
    /// 口径与 aiv 一样：`display_width`——全角算 1、半角算 0.5。
    pub 字幕宽度上限: f64,
    /// 有通用渲染器的画面种类 → 渲染器模块标识。
    ///
    /// **没有键的种类就没有通用渲染器**：那种画面得由写骨架的人
    /// 自己给渲染器标识——平台这边给不出真实存在的模块名，
    /// 提示词就不该让模型挑它（见 `skeleton_writer.rs`）。
    pub 通用渲染器: BTreeMap<String, String>,
}

/// aiv 的骨架形状规则文件：`<aiv仓>/rules/skeleton-shape.json`。
///
/// **入口路径是缝的一部分**（`docs/kernel.md` §2.12.6）：引擎挪了入口，
/// 平台这边什么都不会红——所以收在这里。
pub fn 规则文件(aiv仓: &Path) -> PathBuf {
    aiv仓.join("rules").join("skeleton-shape.json")
}

/// 读 aiv 的骨架形状。
///
/// **读不到就报错，不拿默认值顶上**：默认值就是第二份词汇——
/// 平台按自己的那份派活、aiv 按声明认，两边对不上，
/// 而用户只看到「成片失败」。
pub fn 读骨架形状(aiv仓: &Path) -> Result<骨架形状, String> {
    let 路径 = 规则文件(aiv仓);
    let 文本 = std::fs::read_to_string(&路径).map_err(|错| {
        format!(
            "读不到 aiv 的骨架形状规则 {}：{错}（aiv 仓配对了吗）",
            路径.display()
        )
    })?;
    let 值: serde_json::Value =
        serde_json::from_str(&文本).map_err(|错| format!("{} 不是合法的 JSON：{错}", 路径.display()))?;
    let 对象 = 值
        .as_object()
        .ok_or_else(|| format!("{} 不是一个键值映射", 路径.display()))?;

    let 角色 = 读词表(对象, "roles", &路径)?;
    let 画面种类 = 读词表(对象, "visual_kinds", &路径)?;
    let 引用种类 = 读词表(对象, "ref_kinds", &路径)?;
    let 字幕宽度上限 = 读上限(对象, "subtitle_max_width", &路径)?;

    // **要 `ref` 的种类得是画面种类**：一个不存在的种类要 `ref` 说不通。
    // 跟 aiv 的读取器同一口径（aiv 的 `publish/publishkit/skeleton_shape.py`）。
    let 不认识: Vec<&String> = 引用种类
        .iter()
        .filter(|一种| !画面种类.contains(一种))
        .collect();
    if !不认识.is_empty() {
        return Err(format!(
            "{} 的 ref_kinds 里有不是画面种类的：{}",
            路径.display(),
            不认识
                .iter()
                .map(|一种| 一种.as_str())
                .collect::<Vec<&str>>()
                .join("、")
        ));
    }

    let Some(serde_json::Value::Object(渲染器们)) = 对象.get("renderers") else {
        return Err(format!(
            "{} 缺键：renderers（规则文件坏了要立刻知道，不能按半张表派活）",
            路径.display()
        ));
    };
    if 渲染器们.is_empty() {
        return Err(format!(
            "{} 的 renderers 是一个空映射（没有能通用渲染的画面种类）",
            路径.display()
        ));
    }
    let mut 通用渲染器 = BTreeMap::new();
    for (种类, 值) in 渲染器们 {
        if !画面种类.contains(种类) {
            return Err(format!(
                "{} 的 renderers 里有不是画面种类的：{种类}",
                路径.display()
            ));
        }
        if !是名字(值) {
            return Err(format!(
                "{} 的 renderers[{种类}] 不是一个非空字符串",
                路径.display()
            ));
        }
        通用渲染器.insert(
            种类.clone(),
            值.as_str().unwrap_or_default().to_string(),
        );
    }

    Ok(骨架形状 {
        角色,
        画面种类,
        引用种类,
        字幕宽度上限,
        通用渲染器,
    })
}

/// 读规则文件里的**一个上限**（正数）。
///
/// **跟 aiv 的读取器同一口径**（aiv 的 `publish/publishkit/skeleton_shape.py`
/// 的 `_number`）：得是一个**正数**。
/// 零与负数等于「没有这条限制」——限制没了，超宽的字幕就放过去了，
/// 要到渲染那一步才排不下。
fn 读上限(
    对象: &serde_json::Map<String, serde_json::Value>,
    键: &str,
    路径: &Path,
) -> Result<f64, String> {
    let Some(值) = 对象.get(键) else {
        return Err(format!(
            "{} 缺键：{键}（规则文件坏了要立刻知道，不能按半张表派活）",
            路径.display()
        ));
    };
    // **布尔不算数**：`true` 在 JSON 里是个值，但不是上限。
    let Some(数) = 值.as_f64() else {
        return Err(format!(
            "{} 的 {键} 不是一个数",
            路径.display()
        ));
    };
    if !数.is_finite() || 数 <= 0.0 {
        return Err(format!(
            "{} 的 {键} 不是一个正数",
            路径.display()
        ));
    }
    Ok(数)
}

/// 读规则文件里的**一份词表**。
///
/// **跟 aiv 的读取器同一口径**（aiv 的 `publish/publishkit/skeleton_shape.py`
/// 的 `_words`）：得是一个**非空**数组，元素得是**非空字符串**。
/// 空数组等于「没有这一类」——骨架就少了一块语义；
/// 非字符串元素等于「读到了半个词」——照着它派活会派错。
fn 读词表(
    对象: &serde_json::Map<String, serde_json::Value>,
    键: &str,
    路径: &Path,
) -> Result<Vec<String>, String> {
    let Some(serde_json::Value::Array(词表)) = 对象.get(键) else {
        return Err(format!(
            "{} 缺键：{键}（规则文件坏了要立刻知道，不能按半张表派活）",
            路径.display()
        ));
    };
    if 词表.is_empty() {
        return Err(format!(
            "{} 的 {键} 是一个空数组（没有这一类可派活，规则文件坏了）",
            路径.display()
        ));
    }
    let mut 词汇 = Vec::with_capacity(词表.len());
    for (号, 值) in 词表.iter().enumerate() {
        if !是名字(值) {
            return Err(format!(
                "{} 的 {键} 第 {} 个不是一个非空字符串",
                路径.display(),
                号 + 1
            ));
        }
        词汇.push(值.as_str().unwrap_or_default().to_string());
    }
    Ok(词汇)
}

/// 核骨架形状：aiv 认的形状，跟平台认的对不对得上。
///
/// **两个事实对不上就在这一层当场停**：
/// 平台认哪几个角色是平台的事实（领域层的 `角色::全部`），
/// aiv 认哪几个是 aiv 的事实（规则文件的 `roles`）——
/// 两个事实对不上，报错要落在**平台这一头**。
/// 不然的话，模型照着平台那份旧清单写出 aiv 不认的 `role`，
/// 那一段在「按 role 裁剪」的口径下从**三档里同时消失**，
/// 而页面上看不出少了东西。
pub fn 核骨架形状(形状: &骨架形状) -> Result<(), String> {
    let 平台角色: Vec<String> = 角色::全部.iter().map(|一档| 一档.as_str().to_string()).collect();
    let 平台画面: Vec<String> = 视觉类别::全部
        .iter()
        .map(|一种| 一种.as_str().to_string())
        .collect();
    let 平台引用: Vec<String> = 视觉类别::全部
        .iter()
        .filter(|一种| 一种.需要引用())
        .map(|一种| 一种.as_str().to_string())
        .collect();

    // **顺序也要对**：角色顺序就是讲法的顺序（钩子在前、题外话在后），
    // 顺序漂了，提示词里那份清单也跟着漂。
    if 形状.角色 != 平台角色 {
        return Err(format!(
            "aiv 现在只认这些角色：{}（规则文件 rules/skeleton-shape.json 的 roles）；\
             平台这边认的是：{}——两边对不上，先改平台这一边",
            形状.角色.join("、"),
            平台角色.join("、"),
        ));
    }
    if 形状.画面种类 != 平台画面 {
        return Err(format!(
            "aiv 现在只认这些画面种类：{}（规则文件 rules/skeleton-shape.json 的 visual_kinds）；\
             平台这边认的是：{}——两边对不上，先改平台这一边",
            形状.画面种类.join("、"),
            平台画面.join("、"),
        ));
    }
    if 形状.引用种类 != 平台引用 {
        return Err(format!(
            "aiv 说要指到母稿块的是这些画面种类：{}（规则文件 rules/skeleton-shape.json 的 ref_kinds）；\
             平台这边说的是：{}——两边对不上，先改平台这一边",
            形状.引用种类.join("、"),
            平台引用.join("、"),
        ));
    }
    for 种类 in 形状.通用渲染器.keys() {
        if !平台画面.contains(种类) {
            return Err(format!(
                "aiv 说 {种类} 有通用渲染器（规则文件 rules/skeleton-shape.json 的 renderers），\
                 平台这边却没这个画面种类——两边对不上，先改平台这一边"
            ));
        }
    }
    Ok(())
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
    //! `rules/skeleton-shape.json`。这里放一份同形的，
    //! 好让不依赖引擎仓的用例也能跑起来。

    use std::path::{Path, PathBuf};

    /// 一份与 aiv 仓同形的形状表（键与值都对得上）。
    pub const 形状表: &str = r#"{
      "version": 1,
      "roles": ["hook", "mechanism", "evidence", "conclusion", "aside"],
      "visual_kinds": ["scene", "mermaid", "code", "table", "card"],
      "ref_kinds": ["mermaid", "code", "table"],
      "subtitle_max_width": 14,
      "renderers": {
        "mermaid": "pyv.generic.gen_mermaid",
        "code": "pyv.generic.gen_code",
        "table": "pyv.generic.gen_table",
        "card": "pyv.generic.gen_card"
      }
    }"#;

    /// 读出一份形状值（**走真的读取器**：写一份临时文件再读）。
    ///
    /// **为什么绕这一圈**：夹具要是自己拼一个 `骨架形状`，
    /// 那就是第三份词汇——读取器读不出它，夹具却能用。
    pub fn 形状值() -> super::骨架形状 {
        let 目录 = tempfile::tempdir().expect("建临时目录");
        写形状(目录.path(), 形状表);
        super::读骨架形状(目录.path()).expect("读形状")
    }

    /// 在指定的仓库目录下写一份形状表（用来造坏规则）。
    pub fn 写形状(仓: &Path, 内容: &str) -> PathBuf {
        let 规则目录 = 仓.join("rules");
        std::fs::create_dir_all(&规则目录).expect("建规则目录");
        let 路径 = 规则目录.join("skeleton-shape.json");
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
        let 读 = 读骨架形状(目录.path()).expect("读骨架形状");
        assert_eq!(读.角色, vec!["hook", "mechanism", "evidence", "conclusion", "aside"]);
        assert_eq!(读.画面种类, vec!["scene", "mermaid", "code", "table", "card"]);
        assert_eq!(读.引用种类, vec!["mermaid", "code", "table"]);
        assert_eq!(读.通用渲染器.len(), 4, "四种有通用渲染器");
    }

    #[test]
    fn 形状缺键要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        for 坏 in [
            r#"{"version": 1}"#,
            r#"{"version": 1, "roles": ["hook"]}"#,
        ] {
            写形状(目录.path(), 坏);
            let 错 = 读骨架形状(目录.path()).expect_err("缺键要报错");
            assert!(错.contains("缺键"), "{错}");
        }
    }

    #[test]
    fn 字幕上限缺了要报错() {
        // **只缺上限那一个键**：别的键都在。
        // 否则读取器会在别处先炸掉，把这一条盖过去——
        // 那样的话「上限读不到就报错」就没人验了。
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 形状表.replace("\"subtitle_max_width\": 14,", "");
        assert_ne!(坏, 形状表, "替换没生效：夹具跟替换串对不上");
        写形状(目录.path(), &坏);
        let 错 = 读骨架形状(目录.path()).expect_err("缺上限要报错");
        assert!(错.contains("缺键"), "{错}");
    }

    #[test]
    fn 字幕上限不是正数要报错() {
        // 零与负数等于「没有这条限制」——限制没了，超宽的字幕就放过去了。
        let 目录 = tempfile::tempdir().unwrap();
        for (坏值, 该说) in [
            ("\"subtitle_max_width\": \"十四\",", "不是一个数"),
            ("\"subtitle_max_width\": 0,", "不是一个正数"),
            ("\"subtitle_max_width\": -1,", "不是一个正数"),
        ] {
            let 坏 = 形状表.replace("\"subtitle_max_width\": 14,", 坏值);
            assert_ne!(坏, 形状表, "替换没生效：夹具跟替换串对不上");
            写形状(目录.path(), &坏);
            let 错 = 读骨架形状(目录.path()).expect_err("上限不合法要报错");
            assert!(错.contains(该说), "该说「{该说}」，实际：{错}");
        }
    }

    #[test]
    fn 词表不是非空字符串数组要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        for 坏 in [
            r#""roles": []"#,
            r#""roles": "hook""#,
            r#""roles": ["hook", 3]"#,
            r#""roles": ["hook", ""]"#,
        ] {
            写形状(目录.path(), &format!("{{{} }}", 坏));
            let 错 = 读骨架形状(目录.path()).expect_err("词表不合法要报错");
            assert!(错.contains("roles"), "{错}");
        }
    }

    #[test]
    fn 要引用的种类不在画面种类里要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 形状表.replace(r#""ref_kinds": ["mermaid", "code", "table"]"#, r#""ref_kinds": ["mermaid", "nope"]"#);
        写形状(目录.path(), &坏);
        let 错 = 读骨架形状(目录.path()).expect_err("ref_kinds 不对要报错");
        assert!(错.contains("ref_kinds"), "{错}");
    }

    #[test]
    fn 渲染器的键不是画面种类要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 坏 = 形状表.replace(r#""card": "pyv.generic.gen_card""#, r#""nope": "pyv.generic.gen_card""#);
        写形状(目录.path(), &坏);
        let 错 = 读骨架形状(目录.path()).expect_err("renderers 的键不对要报错");
        assert!(错.contains("renderers"), "{错}");
    }

    #[test]
    fn 核骨架形状认得出平台那一份() {
        let 目录 = tempfile::tempdir().unwrap();
        写形状(目录.path(), 形状表);
        let 形状 = 读骨架形状(目录.path()).expect("读骨架形状");
        assert!(核骨架形状(&形状).is_ok(), "平台这份与 aiv 那份要对得上");
    }

    #[test]
    fn 核骨架形状对不上要当场停() {
        let 目录 = tempfile::tempdir().unwrap();
        // **aiv 加了一个角色**：平台这边还不认。
        let 坏 = 形状表.replace(
            r#""roles": ["hook", "mechanism", "evidence", "conclusion", "aside"]"#,
            r#""roles": ["hook", "mechanism", "evidence", "conclusion", "aside", "case"]"#,
        );
        写形状(目录.path(), &坏);
        let 形状 = 读骨架形状(目录.path()).expect("读骨架形状");
        let 错 = 核骨架形状(&形状).expect_err("对不上要当场停");
        // **报错要说清两边各是什么**：aiv 认哪几个、平台认哪几个。
        assert!(错.contains("case"), "{错}");
        assert!(错.contains("aside"), "{错}");
    }

    #[test]
    fn 要引用的种类对不上要当场停() {
        let 目录 = tempfile::tempdir().unwrap();
        // **aiv 说 card 也要指到母稿块**：平台这边还没跟上。
        let 坏 = 形状表.replace(
            r#""ref_kinds": ["mermaid", "code", "table"]"#,
            r#""ref_kinds": ["mermaid", "code", "table", "card"]"#,
        );
        写形状(目录.path(), &坏);
        let 形状 = 读骨架形状(目录.path()).expect("读骨架形状");
        let 错 = 核骨架形状(&形状).expect_err("对不上要当场停");
        assert!(错.contains("card"), "{错}");
    }

    #[test]
    fn 形状文件不在要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 错 = 读骨架形状(目录.path()).expect_err("形状文件不在");
        assert!(错.contains("读不到"), "{错}");
        // **要说清是哪个文件**：用户得知道去哪儿配。
        assert!(错.contains("skeleton-shape.json"), "{错}");
    }
}
