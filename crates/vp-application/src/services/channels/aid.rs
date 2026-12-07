//! 图文编译通道：母稿树 → 内容单元。
//!
//! **它只编译，不发布**（设计的 D-6 / M20）：跑的是 aid 的
//! `validate-tree.py` 与 `build-content-units.py`，不碰 `publishkit`。
//! 叫 `publish` 会让人以为它会发出去。
//!
//! **母稿树是平台自己的**：位置是 `<作品目录>/docs`，
//! 不在 aid 仓旁边——aid 的 `config.json` 指的那个目录是**aid 自己那棵树**。

use std::path::{Path, PathBuf};
use std::time::Duration;

use vp_executor_runtime::{执行通道, 通道错误};

use super::{失败说明, 单行json, 引擎路径, 解析历史, 跑python};
use crate::services::docs_tree::{母稿树形状, 读形状};
use crate::services::engine::读提交号;
use crate::services::exit_code::契约层含义;
use crate::services::layout::{内容单元路径, 母稿树路径};

/// 图文编译通道的时限。
const 时限: Duration = Duration::from_secs(5 * 60);

/// 图文编译通道：校验母稿树并编译出内容单元。
pub struct 图文编译通道 {
    /// 三个引擎仓的路径（这一条只用 aid）。
    引擎: 引擎路径,
    /// 作品目录：母稿树与产物目录都在它下面。
    作品目录: PathBuf,
}

impl 图文编译通道 {
    /// 造一个图文编译通道。
    pub fn new(引擎: 引擎路径, 作品目录: PathBuf) -> Self {
        Self { 引擎, 作品目录 }
    }

    /// 母稿树：`<作品目录>/docs`。
    pub fn 母稿树(&self) -> PathBuf {
        母稿树路径(&self.作品目录)
    }

    /// 内容单元目录：`<作品目录>/units`。
    pub fn 单元目录(&self) -> PathBuf {
        内容单元路径(&self.作品目录)
    }
}

/// aid 的闸门脚本：`<aid仓>/tools/validate-tree.py`。
///
/// **入口路径是缝的一部分**（`docs/kernel.md` §2.12.6）：引擎挪了入口，
/// 平台这边什么都不会红——所以收在这里，跨仓契约用例也调它。
pub fn 闸门脚本(aid仓: &Path) -> PathBuf {
    aid仓.join("tools").join("validate-tree.py")
}

/// aid 的编译器脚本：`<aid仓>/tools/build-content-units.py`。
pub fn 编译器脚本(aid仓: &Path) -> PathBuf {
    aid仓.join("tools").join("build-content-units.py")
}

/// 校验母稿树的子命令参数。
///
/// **位置参数**（不是 `--docs`）：aid 的闸门「扫指定目录」就是这么调的。
///
/// **收在这里是为了只有一处形状**：平台那条路与跨仓契约用例
/// 调的是同一份参数——aid 改了参数名，本仓就红。
pub fn 校验参数(aid仓: &Path, 母稿树: &Path) -> Vec<String> {
    vec![
        闸门脚本(aid仓).to_string_lossy().into_owned(),
        母稿树.to_string_lossy().into_owned(),
    ]
}

/// 编译内容单元的子命令参数。
pub fn 编译参数(aid仓: &Path, 母稿树: &Path, 单元目录: &Path) -> Vec<String> {
    vec![
        编译器脚本(aid仓).to_string_lossy().into_owned(),
        "--docs".to_string(),
        母稿树.to_string_lossy().into_owned(),
        "--units".to_string(),
        单元目录.to_string_lossy().into_owned(),
    ]
}

impl 执行通道 for 图文编译通道 {
    fn 名称(&self) -> &str {
        "aid.compile"
    }

    fn 权限(&self) -> &[&str] {
        &["write"]
    }

    fn 需人工确认(&self) -> bool {
        false
    }

    fn 时限(&self) -> Duration {
        时限
    }

    fn 执行(&self, 输入: &str) -> Result<String, 通道错误> {
        let 历史 = 解析历史(输入)?;
        let 最后 = 历史.last().ok_or_else(|| 通道错误::Failed {
            name: "图文编译".into(),
            reason: "输入里没有上一步的输出".into(),
        })?;
        let doc = 最后
            .get("doc")
            .and_then(|项| 项.as_str())
            .ok_or_else(|| 通道错误::Failed {
                name: "图文编译".into(),
                reason: "上一步的输出里没有「doc」（母稿相对路径）这一项".into(),
            })?;

        let 母稿树 = self.母稿树();
        if !母稿树.is_dir() {
            // **不能把退出码原样甩给用户**：得说母稿树在哪、怎么指。
            return Err(通道错误::Failed {
                name: "图文编译".into(),
                reason: format!(
                    "母稿树不在 {}（母稿树是平台自己的，产物都落在这儿）",
                    母稿树.display()
                ),
            });
        }

        // **树的形状读 aid 的规则文件**：数几篇稿子、哪些名字算稿子，
        // 都得按同一份形状算——写死一份，aid 改了规则，
        // 平台报出去的篇数就与真正编出来的对不上。
        let 形状 = 读形状(&self.引擎.aid).map_err(|错| 通道错误::Failed {
            name: "图文编译".into(),
            reason: 错,
        })?;

        // 一、校验母稿树。
        let 校验参数 = 校验参数(&self.引擎.aid, &母稿树);
        let 校验引用: Vec<&str> = 校验参数.iter().map(|项| 项.as_str()).collect();
        let 校验 = 跑python(&self.引擎.解释器, &self.引擎.aid, &校验引用, &[], 时限)?;
        if 校验.退出码 != 0 {
            // **退出码按契约层那份解释**：aid 的「2」是「缺前置条件」
            // （东西还没准备好），不是「用法错」——用户照着后一种去查命令，
            // 会白查。stderr 原样带出来：aid 的报错很有用
            // （「分类页缺 cascade.categories」「这一层没有 _index.md」）。
            return Err(通道错误::Failed {
                name: "图文编译".into(),
                reason: format!("母稿树校验没过——{}", 失败说明(&校验, 契约层含义)),
            });
        }

        // 二、编译成内容单元。
        let 单元目录 = self.单元目录();
        let 编译参数 = 编译参数(&self.引擎.aid, &母稿树, &单元目录);
        let 编译引用: Vec<&str> = 编译参数.iter().map(|项| 项.as_str()).collect();
        let 编译 = 跑python(&self.引擎.解释器, &self.引擎.aid, &编译引用, &[], 时限)?;
        if 编译.退出码 != 0 {
            return Err(通道错误::Failed {
                name: "图文编译".into(),
                reason: format!("内容单元编译没过——{}", 失败说明(&编译, 契约层含义)),
            });
        }

        单行json(&serde_json::json!({
            // **把母稿相对路径带上**：第 3 步（成片）是从 `{history}` 里
            // 找带「doc」的那一行——把同一份路径再带一遍，下游就不必
            // 猜「第 1 步输出的是哪一个」。
            "doc": doc,
            "units": 单元目录.to_string_lossy(),
            "文档数": 数母稿(&母稿树, &形状),
            "校验": "通过",
            // **实际跑的是哪一版引擎**：溯源要记「这次实际跑的」，
            // 不是「产品核对过的那一版」——引擎仓在平台外面，
            // 用户随时可能换版本，事后只有这个提交号说得上话。
            "引擎": "aid",
            "引擎版本": 读提交号(&self.引擎.aid),
        }))
    }
}

/// 数一数母稿树里有几篇稿子。
///
/// **不算分类页与模块说明**：那些是树的骨架，不是稿子。
/// 用户问「写了多少篇」的时候，答案不该把分类页算进去。
///
/// **也不算引擎会跳过的**：那些稿子编不出内容单元——
/// 算进去的话，报出去的篇数与真正编出来的对不上。
///
/// **哪些算、哪些不算，按 aid 的规则文件算**：写死一份，
/// aid 改了规则，平台报出去的数就与引擎编出来的对不上。
fn 数母稿(母稿树: &Path, 形状: &母稿树形状) -> usize {
    let mut 数 = 0;
    let mut 待看 = vec![母稿树.to_path_buf()];
    while let Some(目录) = 待看.pop() {
        let Ok(条目) = std::fs::read_dir(&目录) else {
            continue;
        };
        for 一项 in 条目.flatten() {
            let 路径 = 一项.path();
            if 路径.is_dir() {
                待看.push(路径);
                continue;
            }
            // **比的是文件名，不是整条路径**——比整条路径的话，
            // 分类页与模块说明就都算成稿子了。
            let 名字 = 一项.file_name().to_string_lossy().into_owned();
            if !名字.ends_with(".md") {
                continue;
            }
            if 名字 == 形状.分类页文件名 {
                continue;
            }
            let Ok(相对) = 路径.strip_prefix(母稿树) else {
                continue;
            };
            if 形状.会被跳过(相对).is_some() {
                continue;
            }
            数 += 1;
        }
    }
    数
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 母稿树指不到时报清楚() {
        let 目录 = tempfile::tempdir().unwrap();
        let 通道 = 图文编译通道::new(
            引擎路径 {
                aim: PathBuf::from("/tmp"),
                aid: PathBuf::from("/tmp"),
                aiv: PathBuf::from("/tmp"),
                解释器: "python3".to_string(),
            },
            目录.path().to_path_buf(),
        );
        // 母稿树还没建：不能说「validate-tree 退出码 2」，得说母稿树在哪。
        let 错 = 通道
            .执行("{\"doc\":\"docs/分类/一篇文章.md\"}")
            .expect_err("母稿树不在就该报错");
        let 文案 = 错.to_string();
        assert!(文案.contains("母稿树"), "{文案}");
        assert!(文案.contains(目录.path().to_str().unwrap()), "要说母稿树的位置：{文案}");
    }

    #[test]
    fn 输入里没有doc要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 通道 = 图文编译通道::new(
            引擎路径 {
                aim: PathBuf::from("/tmp"),
                aid: PathBuf::from("/tmp"),
                aiv: PathBuf::from("/tmp"),
                解释器: "python3".to_string(),
            },
            目录.path().to_path_buf(),
        );
        let 错 = 通道.执行("{\"units\":\"/tmp/units\"}").expect_err("没有 doc 不行");
        assert!(错.to_string().contains("doc"), "{err}", err = 错);
    }

    #[test]
    fn 输入里没有上一步的输出要报错() {
        let 目录 = tempfile::tempdir().unwrap();
        let 通道 = 图文编译通道::new(
            引擎路径 {
                aim: PathBuf::from("/tmp"),
                aid: PathBuf::from("/tmp"),
                aiv: PathBuf::from("/tmp"),
                解释器: "python3".to_string(),
            },
            目录.path().to_path_buf(),
        );
        let 错 = 通道.执行("").expect_err("空输入不行");
        assert!(错.to_string().contains("上一步"), "{err}", err = 错);
    }

    #[test]
    fn 数母稿不算分类页与模块说明() {
        let 目录 = tempfile::tempdir().unwrap();
        let 引擎目录 = tempfile::tempdir().unwrap();
        let 形状 = 读形状(&crate::services::docs_tree::测试件::造aid仓(引擎目录.path()))
            .expect("读形状");
        let 分类 = 目录.path().join("技术");
        std::fs::create_dir_all(&分类).unwrap();
        std::fs::write(分类.join("_index.md"), "x").unwrap();
        std::fs::write(分类.join("一篇文章.md"), "x").unwrap();
        std::fs::write(分类.join("另一篇.md"), "x").unwrap();
        std::fs::write(分类.join("README.md"), "x").unwrap();
        std::fs::write(分类.join("图.png"), "x").unwrap();
        // **保留目录里的稿子也不算**：引擎会跳过它，算进去的话
        // 报出去的篇数与真正编出来的对不上。
        let 保留 = 目录.path().join("images");
        std::fs::create_dir_all(&保留).unwrap();
        std::fs::write(保留.join("图说.md"), "x").unwrap();
        assert_eq!(数母稿(目录.path(), &形状), 2, "只数稿子：分类页与 README 都不算");
    }

    #[test]
    fn 通道的声明要跟契约对上() {
        // `docs/kernel.md` §2.9.1 的通道清单：权限 `write`、不需人工确认、5 分钟。
        let 目录 = tempfile::tempdir().unwrap();
        let 通道 = 图文编译通道::new(
            引擎路径 {
                aim: PathBuf::from("/tmp"),
                aid: PathBuf::from("/tmp"),
                aiv: PathBuf::from("/tmp"),
                解释器: "python3".to_string(),
            },
            目录.path().to_path_buf(),
        );
        assert_eq!(通道.名称(), "aid.compile");
        assert_eq!(通道.权限(), &["write"]);
        assert!(!通道.需人工确认());
        assert_eq!(通道.时限().as_secs(), 300);
    }
}
