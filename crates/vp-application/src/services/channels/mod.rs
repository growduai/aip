//! 通道的公共件：引擎路径、NDJSON 助手、子进程。
//!
//! **缝是文件与 CLI，不是 import**（设计的 §5.3）：这一层不 import
//! aim / aid / aiv 的任何代码，只调它们的命令行、读它们写出来的文件。
//!
//! 三条创作通道共用这里的四样东西：
//!
//! - [`引擎路径`]：三个仓在哪儿、拿哪个解释器跑——**解析出来的结果，不猜**；
//! - [`单行json`] / [`解析历史`]：步骤之间传字段的格式；
//! - [`缺档候选`] / [`缺档解释器`] / [`造命令`] / [`跑python`]：怎么把引擎的 CLI 跑起来。
//!
//! **每一步的输出必须是一行**（设计的 M17）：步骤之间靠 `{history}`
//! 按行切开传字段，多行 JSON 会被下一步切碎。

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;
use vp_executor_runtime::通道错误;

pub mod aid;
pub mod aiv;
pub mod draft;
pub mod wechat;

/// 缺省的解释器（Linux 本机那个固定路径）。
///
/// **写死路径是有理由的**：三个引擎仓的脚本要 3.7+
/// （用了 `from __future__ import annotations`），而本机 PATH 上的
/// `python3` 不是固定版本（PATH 上是 pyenv 的 3.12.3，
/// `/usr/bin/python3` 才是 3.6）。
///
/// **不许写成 `python3`**：那等于把「引擎脚本要 3.7+」这件事
/// 交给运气。换机器就设 `VP_PYTHON` 指到一个 ≥ 3.7 的解释器。
pub const 缺省解释器: &str = "/home/dys/.local/bin/python3.11";

/// 三个引擎仓的路径与跑它们脚本的解释器。
///
/// **路径从哪来由调用方定**：界面配置 → 环境变量 → 缺省三档的解析在
/// `services::engine`（`docs/kernel.md` §2.12.1）。这一层只管拿着路径干活——
/// 猜一个目录然后在别人的仓库里乱写，比停下来问一句糟得多。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 引擎路径 {
    /// aim 仓：身份契约与形象素材。
    pub aim: PathBuf,
    /// aid 仓：图文编译。
    pub aid: PathBuf,
    /// aiv 仓：出片流水线。
    pub aiv: PathBuf,
    /// 跑引擎脚本的解释器。
    ///
    /// **它是解析出来的结果**：界面配置 → 环境变量 → 缺省
    /// （`services::engine`）。通道只管拿着它跑——
    /// 自己再去读一遍 `VP_PYTHON`，就会出现「体检说通过、创作跑不起来」。
    pub 解释器: String,
}

impl 引擎路径 {
    /// 用给定的路径与解释器造一个。
    ///
    /// **解释器是必填的**：没有解释器就起不来，
    /// 与其跑到一半报「跑不起来」，不如一开始就说没配。
    pub fn new(aim: PathBuf, aid: PathBuf, aiv: PathBuf, 解释器: impl Into<String>) -> Self {
        Self {
            aim,
            aid,
            aiv,
            解释器: 解释器.into(),
        }
    }

    /// 判定一个路径配没配。空路径算没配。
    ///
    /// **空串也算没配**：环境变量被写成空串时不该当成「配了个空目录」。
    pub fn 判定(路径: Option<PathBuf>) -> Result<PathBuf, 通道错误> {
        let Some(路径) = 路径 else {
            return Err(通道错误::Failed {
                name: "引擎路径".into(),
                reason: "路径没配".into(),
            });
        };
        if 路径.as_os_str().is_empty() {
            return Err(通道错误::Failed {
                name: "引擎路径".into(),
                reason: "路径没配".into(),
            });
        }
        Ok(路径)
    }
}

/// 把值序列化成**单行** JSON。
///
/// 步骤之间靠 `{history}` 传字段，`{history}` 是 `历史.join("\n")`——
/// 所以每一步的输出必须是一行。多行 JSON 会被下一步按行切碎。
pub fn 单行json<T: Serialize>(值: &T) -> Result<String, 通道错误> {
    serde_json::to_string(值).map_err(|错| 通道错误::Failed {
        name: "序列化".into(),
        reason: 错.to_string(),
    })
}

/// 把 `{history}` 按行切开，每行解成一个 JSON 值。
///
/// **解不出来就报错，不跳过**——跳过等于悄悄丢了一步的输出，
/// 后面的步骤会拿着缺一块的输入跑完，然后报「成功」。
pub fn 解析历史(文本: &str) -> Result<Vec<serde_json::Value>, 通道错误> {
    let mut 出 = Vec::new();
    for (序号, 行) in 文本.lines().enumerate() {
        let 行 = 行.trim();
        if 行.is_empty() {
            continue;
        }
        let 值: serde_json::Value = serde_json::from_str(行).map_err(|错| 通道错误::Failed {
            name: "解析历史".into(),
            reason: format!("第 {} 行不是 JSON：{错}", 序号 + 1),
        })?;
        出.push(值);
    }
    Ok(出)
}

/// 缺档（第三档）的候选解释器：按平台的顺序排。
///
/// **Windows 上那个固定路径不存在**——所以候选表分平台给：
/// Linux 先试那个固定路径，再试 PATH 上的；Windows 只有 PATH 上的
/// （`python.exe` 是官方安装器放进 PATH 的那个）。
///
/// **候选不等于能用**：每个候选都要过 [`缺档解释器`] 的版本探针。
/// 探针就是**版本这一件事的依据**——不许拿「路径上有个 python」当版本。
pub fn 缺档候选() -> Vec<String> {
    if cfg!(target_os = "windows") {
        vec![
            "python.exe".to_string(),
            "python3.exe".to_string(),
            "python".to_string(),
        ]
    } else {
        vec![
            缺省解释器.to_string(),
            "python3.13".to_string(),
            "python3.12".to_string(),
            "python3.11".to_string(),
            "python3".to_string(),
            "python".to_string(),
        ]
    }
}

/// 缺档的解释器：候选里第一个跑得起来、且版本 ≥ 3.7 的。
///
/// **探不到就是空串**：空串是「没配」——
/// 体检报「没配解释器（去设置页的「引擎」那一节填）」，
/// 创作流报同义的错。**不许拿一个没验过版本的解释器凑数**。
///
/// **探针要真的跑**：`-c "import sys; print(...)"`，
/// 退出码 0 且版本 ≥ 3.7 才算数。
pub fn 缺档解释器() -> String {
    for 候选 in 缺档候选() {
        if 解释器够用(&候选) {
            return 候选;
        }
    }
    String::new()
}

/// 一个解释器跑不跑得起来、版本够不够。
///
/// **版本从解释器自己嘴里问出来**：PATH 上那个 `python3` 是哪个版本，
/// 猜不出来——pyenv 随时可能切一个 3.6 下来。
///
/// **暴露出来是为了能断言**：第三档探出来的那个，
/// 用例要能自己验一遍「它真的能用」。
pub fn 解释器够用(解释器: &str) -> bool {
    let 探针 = ["-c", "import sys; print('%d.%d' % sys.version_info[:2])"];
    let 目录 = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let Ok(结果) = 跑python(解释器, &目录, &探针, &[], Duration::from_secs(10)) else {
        return false;
    };
    if 结果.退出码 != 0 {
        return false;
    }
    let 版本 = 结果.标准输出.trim();
    版本.starts_with("3.")
        && 版本
            .split('.')
            .nth(1)
            .and_then(|小版本| 小版本.parse::<u32>().ok())
            .map(|小版本| 小版本 >= 7)
            .unwrap_or(false)
}

/// 一个子进程跑完之后的账。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 子进程结果 {
    /// 退出码。
    ///
    /// **约定：`-1` = 进程被信号杀掉（没有退出码）**——
    /// Rust 的 `ExitStatus::code()` 在被信号杀掉时返回 `None`，
    /// **不是** `Some(0)`。引擎自己的退出码**不会是 -1**
    /// （那几套口径见 `services::exit_code`）——
    /// 见到 -1 就知道是平台自己造的。
    pub 退出码: i32,
    pub 标准输出: String,
    pub 标准错误: String,
}

impl 子进程结果 {
    /// 进程是不是被信号杀掉了。
    pub fn 被信号杀掉(&self) -> bool {
        self.退出码 == -1
    }
}

/// 子进程失败时给调用方看的那句话。
///
/// **退出码 -1 要单独说**：那是「进程被信号杀掉（没有退出码）」，
/// 不是引擎自己报的错码——把它当成一个普通的引擎退出码报出去，
/// 用户会去查引擎的错，而问题在平台这一侧。
///
/// **`含义` 是那个入口自己的退出码口径**（`services::exit_code`）：
/// 同一个「2」在 aid 与 aim 里是两件事，不给口径的话，
/// 用户只看见一个数字，既不知道是哪一种，也不知道该不该重试。
pub fn 失败说明(结果: &子进程结果, 含义: fn(i32) -> &'static str) -> String {
    if 结果.被信号杀掉() {
        return "进程被信号杀掉（没有退出码）".to_string();
    }
    let 错 = 结果.标准错误.trim();
    if 错.is_empty() {
        return format!("退出码 {}（{}）", 结果.退出码, 含义(结果.退出码));
    }
    format!("退出码 {}（{}）：{}", 结果.退出码, 含义(结果.退出码), 错)
}

/// 造一条要跑的子进程命令。
///
/// **环境变量在这里设**——`环境` 是给子进程加的那几条。
/// **空切片就一个都不加**。
///
/// [`跑python`] 与通道的测试都走它：测试用 `Command::get_envs()`
/// 看**子进程拿到的是不是那几条**（见 `aiv` 模块的判据）。
pub fn 造命令(
    解释器: &str,
    目录: &Path,
    参数: &[&str],
    环境: &[(&str, &Path)],
) -> Command {
    let mut 命令 = Command::new(解释器);
    命令.current_dir(目录).args(参数);
    // **空切片就一个都不加**：加一个空的 `.envs` 也不影响结果，
    // 但要让「没传环境」与「传了环境」在代码上一眼能分出来。
    if !环境.is_empty() {
        命令.envs(环境.iter().map(|(键, 值)| (*键, 值.as_os_str())));
    }
    命令
}

/// 跑一个子进程，拿退出码与输出。
///
/// **时限是通道自己的责任**（设计的 M21）：`docs/kernel.md` §2.9.1 的时限闸
/// 只校验「声明 ≤ 上限」，**不中断执行**。真要超时中断，得在这里做。
///
/// **`环境` 是给子进程加的环境变量**：平台与 aiv 的缝就走这儿
/// （`AIK_DOCS` / `AIM_MODEL`）。**空切片就一个都不加**——
/// 只有**调 aiv** 的命令才带这两个；写母稿与图文编译调的是 aim / aid 的脚本，
/// 那两条缝对它们不适用，传空切片。
///
/// 两条管道各起一个读线程——不这样做，管道写满了子进程会卡住，
/// 下面的 `try_wait` 循环就永远等不到退出。
pub fn 跑python(
    解释器: &str,
    目录: &Path,
    参数: &[&str],
    环境: &[(&str, &Path)],
    时限: Duration,
) -> Result<子进程结果, 通道错误> {
    let mut 命令 = 造命令(解释器, 目录, 参数, 环境);
    命令.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut 子进程 = 命令.spawn().map_err(|错| 通道错误::Failed {
        name: "跑引擎".into(),
        reason: format!("{解释器} 跑不起来（解释器在不在？）：{错}"),
    })?;

    let Some(mut 输出管道) = 子进程.stdout.take() else {
        return Err(通道错误::Failed {
            name: "跑引擎".into(),
            reason: "子进程的 stdout 没接上管道".into(),
        });
    };
    let Some(mut 错误管道) = 子进程.stderr.take() else {
        return Err(通道错误::Failed {
            name: "跑引擎".into(),
            reason: "子进程的 stderr 没接上管道".into(),
        });
    };
    let 输出句柄 = std::thread::spawn(move || {
        let mut 缓冲 = Vec::new();
        let _ = 输出管道.read_to_end(&mut 缓冲);
        缓冲
    });
    let 错误句柄 = std::thread::spawn(move || {
        let mut 缓冲 = Vec::new();
        let _ = 错误管道.read_to_end(&mut 缓冲);
        缓冲
    });

    let 起点 = Instant::now();
    let 状态 = loop {
        match 子进程.try_wait() {
            Ok(Some(状态)) => break 状态,
            Ok(None) => {}
            Err(错) => {
                let _ = 子进程.kill();
                let _ = 子进程.wait();
                let _ = 输出句柄.join();
                let _ = 错误句柄.join();
                return Err(通道错误::Failed {
                    name: "跑引擎".into(),
                    reason: format!("等子进程出结果时出错：{错}"),
                });
            }
        }
        if 起点.elapsed() >= 时限 {
            let _ = 子进程.kill();
            let _ = 子进程.wait();
            let _ = 输出句柄.join();
            let _ = 错误句柄.join();
            return Err(通道错误::Timeout {
                name: "跑引擎".into(),
                limit: 时限.as_secs(),
            });
        }
        std::thread::sleep(Duration::from_millis(20));
    };

    let 输出 = 输出句柄.join().unwrap_or_default();
    let 错误 = 错误句柄.join().unwrap_or_default();
    Ok(子进程结果 {
        退出码: 状态.code().unwrap_or(-1),
        标准输出: String::from_utf8_lossy(&输出).into_owned(),
        标准错误: String::from_utf8_lossy(&错误).into_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 没配仓的路径就报错不猜() {
        // 三个变量缺一个都不许拿默认值兜底——
        // 猜一个目录然后在别人的仓库里乱写，比停下来问一句糟得多。
        assert!(引擎路径::判定(None).is_err());
        assert!(引擎路径::判定(Some(PathBuf::from("/tmp"))).is_ok());
        // 空串也算没配：环境变量被写成空串时不该当成「配了个空目录」。
        assert!(引擎路径::判定(Some(PathBuf::new())).is_err());
    }

    #[test]
    fn 单行json不许内嵌换行() {
        // 步骤之间靠 `{history}` 按行切开传字段，所以每一步的输出必须是一行。
        // 三件事一起钉住：用 `to_string` 而不是 `to_string_pretty`、
        // 值里的换行要转义成两个字符、转义可逆（解析回来还是原来那个值）。
        let 文本 = 单行json(&serde_json::json!({"a": "第一行\n第二行"})).expect("序列化");
        assert!(!文本.contains('\n'), "输出里不许有换行：{文本}");
        assert_eq!(文本.lines().count(), 1, "输出必须是一行：{文本}");
        assert!(文本.contains("\\n"), "值里的换行要转义成两个字符：{文本}");
        let 读回: serde_json::Value = serde_json::from_str(&文本).expect("输出要能解析回来");
        assert_eq!(读回["a"], "第一行\n第二行", "转义要可逆：{文本}");
    }

    #[test]
    fn 解析历史按行切开() {
        let 历史 = "{\"x\":1}\n{\"y\":2}\n";
        let 解析 = 解析历史(历史).expect("解析");
        assert_eq!(解析.len(), 2);
        assert_eq!(解析[1]["y"], 2);
    }

    #[test]
    fn 解析历史遇到坏行要报错不跳过() {
        let 历史 = "{\"x\":1}\n这不是 JSON\n";
        let 错 = 解析历史(历史).expect_err("坏行不能跳过");
        assert!(错.to_string().contains("第 2 行"), "{err}", err = 错);
    }

    #[test]
    fn 没传环境就一个都不加() {
        // 「没传环境」与「传了环境」在代码上一眼要能分出来——
        // 空切片不许塞一个空的 `.envs` 进去。
        let 命令 = 造命令("假解释器", Path::new("/tmp"), &[], &[]);
        let 实有: Vec<String> = 命令
            .get_envs()
            .filter_map(|(键, 值)| 值.map(|_| 键.to_string_lossy().into_owned()))
            .collect();
        assert!(实有.is_empty(), "空切片不许加任何环境变量：{实有:?}");
    }

    #[test]
    fn 传了环境子进程就真拿得到() {
        let 命令 = 造命令(
            "假解释器",
            Path::new("/tmp"),
            &[],
            &[("AIK_DOCS", Path::new("/tmp/作品/docs"))],
        );
        let 实有: Vec<(String, String)> = 命令
            .get_envs()
            .filter_map(|(键, 值)| {
                值.map(|值| {
                    (
                        键.to_string_lossy().into_owned(),
                        值.to_string_lossy().into_owned(),
                    )
                })
            })
            .collect();
        assert_eq!(
            实有,
            vec![(
                "AIK_DOCS".to_string(),
                "/tmp/作品/docs".to_string()
            )],
            "子进程要真的拿到那一条：{实有:?}"
        );
    }

    #[test]
    fn 缺档候选按平台给() {
        // **Windows 上那个 Linux 路径不存在**：候选表分平台给，
        // 不然体检会报「解释器 /home/dys/... 跑不起来」——那话在 Windows 上没意义。
        let 候选 = 缺档候选();
        let 固定 = 缺省解释器;
        if cfg!(target_os = "windows") {
            assert!(
                !候选.contains(&固定.to_string()),
                "Windows 上不该拿那个 Linux 路径当候选：{候选:?}"
            );
            assert!(
                候选.iter().any(|项| 项.contains("python")),
                "Windows 的候选得有 PATH 上的解释器：{候选:?}"
            );
        } else {
            assert_eq!(候选.first().map(String::as_str), Some(固定));
        }
    }

    #[test]
    fn 缺档解释器要么探到一个够用的要么就是空串() {
        // **空串是「没配」，不是错**：这台机器一个 3.7+ 的都没有时，
        // 报「没配解释器」比塞一个跑不起来的解释器强。
        let 解释器 = 缺档解释器();
        if 解释器.is_empty() {
            return;
        }
        assert!(解释器够用(&解释器), "探出来的解释器要真的能用：{解释器}");
    }

    #[test]
    fn 跑不起来的解释器要报跑不了() {
        let 错 = 跑python(
            "/nonexistent/interpreter",
            Path::new("/tmp"),
            &[],
            &[],
            Duration::from_secs(5),
        )
        .expect_err("解释器不存在就不该跑成");
        let 文案 = 错.to_string();
        assert!(文案.contains("/nonexistent/interpreter"), "要带出路径：{文案}");
        assert!(文案.contains("跑不起来"), "{文案}");
    }

    /// 找一条真能跑的解释器。
    ///
    /// **用例里不写死路径**：CI 上没有这台机器的 `/home/dys/...`，
    /// 写死了那条用例就红（真红过一次——流水线上一片 FAILED）。
    /// 取法跟生产代码不一样——生产不许退回 `python3`
    /// （引擎脚本要 3.7+，PATH 上的版本不固定），
    /// **用例里跑的只是 `print`、`sleep` 这类小脚本**，
    /// 找得到哪个就用哪个。
    ///
    /// 一个都没有就返回 `None`：那台机器没有 Python 时，
    /// 跳过并说一声，比假装跑通强（跟 `VP_AIM_DIR` 那条用例一个路子）。
    fn 测试解释器() -> Option<String> {
        let mut 候选: Vec<String> = Vec::new();
        if let Ok(路径) = std::env::var("VP_PYTHON") {
            if !路径.trim().is_empty() {
                候选.push(路径);
            }
        }
        候选.push(缺省解释器.to_string());
        候选.push("python3".to_string());
        for 解释器 in 候选 {
            // **版本要够**：引擎脚本要 3.7+，拿 3.6 跑等于测了个寂寞。
            let 探针 = [
                "-c",
                "import sys; sys.exit(0 if sys.version_info >= (3, 7) else 1)",
            ];
            match 跑python(
                &解释器,
                Path::new("/tmp"),
                &探针,
                &[],
                Duration::from_secs(10),
            ) {
                Ok(结果) if 结果.退出码 == 0 => return Some(解释器),
                _ => continue,
            }
        }
        None
    }

    #[test]
    fn 跑一个真解释器能拿到退出码与输出() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 结果 = 跑python(
            &解释器,
            Path::new("/tmp"),
            &["-c", "print('中文输出')"],
            &[],
            Duration::from_secs(30),
        )
        .expect("跑");
        assert_eq!(结果.退出码, 0, "{}", 结果.标准错误);
        assert!(结果.标准输出.contains("中文输出"), "{}", 结果.标准输出);
        assert!(!结果.被信号杀掉(), "跑完了不是被杀");
    }

    #[test]
    fn 超时要中断子进程() {
        // 时限闸只校验「声明 ≤ 上限」，**不中断执行**——
        // 真正的中断是通道自己的责任，就在这儿。
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 错 = 跑python(
            &解释器,
            Path::new("/tmp"),
            &["-c", "import time; time.sleep(30)"],
            &[],
            Duration::from_millis(300),
        )
        .expect_err("超时要报错");
        assert!(
            matches!(错, 通道错误::Timeout { .. }),
            "超时该报 Timeout：{错}"
        );
    }

    #[test]
    fn 被信号杀掉的退出码是负一() {
        // Rust 的 `ExitStatus::code()` 在被信号杀掉时返回 `None`——
        // **不是** `Some(0)`。平台把它约定成 -1，
        // 这样「被信号杀了」与「引擎报了 0」分得开。
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 结果 = 跑python(
            &解释器,
            Path::new("/tmp"),
            &["-c", "import os, signal; os.kill(os.getpid(), signal.SIGKILL)"],
            &[],
            Duration::from_secs(30),
        )
        .expect("跑");
        assert_eq!(结果.退出码, -1, "被信号杀掉没有退出码");
        assert!(结果.被信号杀掉());
        assert!(
            失败说明(&结果, crate::services::exit_code::通用含义).contains("被信号杀掉"),
            "{}",
            失败说明(&结果, crate::services::exit_code::通用含义)
        );
    }
}
