//! 引擎能力目录：aiv 声明了哪些发布平台、每个平台的适配命令能不能起来。
//!
//! 依据 `docs/kernel.md` §2.12.2「体检要报什么」与设计
//! `2026-12-07-创作能力扩展-future-engine-design.md` §3：
//!
//! - 体检要用**真实探针**问引擎自己，不能只看「仓在不在」；
//! - 探针结论分 **通过 / 不通过 / 未知**，**未知不得当通过**；
//! - 引擎的 stdout/stderr 是**不可信输入**，读之前先限长、先验形状。
//!
//! **接缝是 CLI，不是 import**（跨仓零 import）：aiv 在它那边读
//! `platform/<id>/capability.toml`，用 `bin/aiv top capabilities --json`
//! 把目录交给本仓。本仓只认那份 JSON，不自己解析 TOML——不然同一份
//! 声明会有两种读法，读出来的数迟早不一样。
//!
//! **能力目录是数据，不是代码**：平台加一个、限额改一条，改的是 aiv 仓里的
//! TOML；本仓这边不改代码就能看见（上位设计
//! `2026-12-07-创作能力扩展与通用引擎框架-design.md` §4.1
//! 「能力声明是机器可检验的契约」）。

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use serde_json::{Map, Value};
use vp_executor_runtime::通道错误;

use super::channels::aid::解信封结果;
use super::channels::跑python;
use super::exit_code::契约层含义;

/// 能力探测的时限。
///
/// **短**：读目录与 `--help` 都是毫秒级的事。给 20 秒是给慢机器上
/// 第一次 import 留的余量；真的超了就是「说不准」，不是「通过」。
pub const 探测时限: Duration = Duration::from_secs(20);

/// aiv 的能力目录子命令（`top capabilities --json`）。
///
/// **入口文件要排在它前面**：跑的是 `python3 <aiv仓>/bin/aiv top capabilities
/// --json`。少给入口，`python3` 会把 `top` 当成那个要跑的文件。
const 能力目录子命令: &[&str] = &["top", "capabilities", "--json"];

/// 一个平台声明的能力（aiv `top capabilities --json` 的一条）。
///
/// 只收**本仓真要用**的那些字段：标识（探针按它找包）、名称与档位
/// （给人看的证据）、适配命令（探针跑什么）、声明文件（证据指回出处）。
/// 限额不做类型判断——那是平台自己的事，本仓只把键名报出来。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 平台能力 {
    /// 平台标识（`platform/<id>/` 的目录名）。
    pub 标识: String,
    /// 显示名。
    pub 名称: String,
    /// 内容形态（`video` / `document`）。
    pub 种类: String,
    /// 自动化停在哪一步（`api_draft` / `api_publish` / `manual`）。
    pub 自动化: String,
    /// 发布后审不审核。
    pub 审核: String,
    /// 这个平台能收哪几档。
    pub 档位: Vec<String>,
    /// 声明里写了哪些限额键（**只报键名，不猜值**）。
    pub 限额键: Vec<String>,
    /// 适配命令（`[adapter].command`）。
    pub 适配命令: Vec<String>,
    /// 能不能直接发表（`[publish].submit`）；没声明就是 None。
    pub 能直接发表: Option<bool>,
    /// 声明文件的路径（证据：这条是从哪个 TOML 读出来的）。
    pub 声明文件: String,
    /// 声明文件的**仓内相对位置**。
    ///
    /// aiv 的 `path` 是绝对路径（它按自己仓根拼出来的），体检报告里
    /// 换成相对位置——换了一台机器，绝对路径就变了，证据不该跟着漂。
    pub 相对声明: String,
}

/// 一条体检项的结论：与 `体检项.结论` 同一套词汇。
pub const 通过: &str = "通过";
/// 一条体检项的结论：与 `体检项.结论` 同一套词汇。
pub const 不通过: &str = "不通过";
/// 一条体检项的结论：与 `体检项.结论` 同一套词汇。
pub const 未知: &str = "未知";

impl 平台能力 {
    /// 平台显示名（解析时已保证非空，这里直接给）。
    pub fn 显示名(&self) -> &str {
        &self.名称
    }

    /// 这个平台能收哪几档（没有声明时说明是没声明）。
    pub fn 档位说明(&self) -> String {
        if self.档位.is_empty() {
            "（未声明）".to_string()
        } else {
            self.档位.join(" / ")
        }
    }

    /// 能不能直接发表（没有声明时说明是没声明）。
    pub fn 发表说明(&self) -> String {
        match self.能直接发表 {
            Some(true) => "能直接发表（要人点最后一下）".to_string(),
            Some(false) => "不能直接发表（只能出包，发表由人做）".to_string(),
            None => "（未声明）".to_string(),
        }
    }

    /// 适配命令原样拼起来（探针用它，界面也用它展示）。
    pub fn 命令说明(&self) -> String {
        适配命令(&self.适配命令, "python3").join(" ")
    }

    /// 适配这一项的体检详情：依据 + 这个平台声明了什么。
    ///
    /// **把声明一起报出来**：探针只说「能起来」，用户不知道这一档
    /// 还能不能收短片、能不能直接发表——那也是平台的事（§2.12.2
    /// 「体检要报出实际用的是哪一档」的同一口径）。
    fn 体检详情(&self, 探针依据: String) -> String {
        format!(
            "{}；能收 {}；{}；{}",
            探针依据,
            self.档位说明(),
            self.发表说明(),
            self.适配说明()
        )
    }

    /// 适配命令在仓内的位置（证据指回声明文件）。
    fn 适配说明(&self) -> String {
        if self.声明文件.is_empty() {
            return "（声明文件没报）".to_string();
        }
        format!("声明在 {}", self.相对声明)
    }
}

/// 把 aiv 的体检一节拼出来：目录 + 每个平台的适配命令。
pub fn 体检项(解释器: &str, aiv仓: &Path, 时限: Duration) -> Vec<crate::services::engine::体检项> {
    let mut 项: Vec<crate::services::engine::体检项> = Vec::new();
    match 读能力目录(解释器, aiv仓, 时限) {
        目录结论::读到了(平台们) => {
            项.push(crate::services::engine::体检项 {
                项: "aiv 能力目录".to_string(),
                结论: 通过.to_string(),
                详情: format!(
                    "aiv 声明了 {} 个发布平台（{}）",
                    平台们.len(),
                    平台们
                        .iter()
                        .map(平台能力::显示名)
                        .collect::<Vec<_>>()
                        .join("、")
                ),
            });
            for 平台 in 平台们 {
                // **探一次、报一次**：探适配器只跑一次子进程，
                // 它的结论与依据直接变成体检的这一项（通过 / 不通过 / 未知）。
                match 探适配器(解释器, aiv仓, &平台, 时限) {
                    探测结论::通过(依据) => 项.push(crate::services::engine::体检项 {
                        项: format!("aiv 适配 · {}", 平台.显示名()),
                        结论: 通过.to_string(),
                        详情: 平台.体检详情(依据),
                    }),
                    探测结论::不通过(依据) => 项.push(crate::services::engine::体检项 {
                        项: format!("aiv 适配 · {}", 平台.显示名()),
                        结论: 不通过.to_string(),
                        详情: 平台.体检详情(依据),
                    }),
                    探测结论::未知(依据) => 项.push(crate::services::engine::体检项 {
                        项: format!("aiv 适配 · {}", 平台.显示名()),
                        结论: 未知.to_string(),
                        详情: 平台.体检详情(依据),
                    }),
                }
            }
        }
        目录结论::不通过(依据) => 项.push(crate::services::engine::体检项 {
            项: "aiv 能力目录".to_string(),
            结论: 不通过.to_string(),
            详情: 依据,
        }),
        目录结论::未知(依据) => 项.push(crate::services::engine::体检项 {
            项: "aiv 能力目录".to_string(),
            结论: 未知.to_string(),
            详情: 依据,
        }),
    }
    项
}

/// 读能力目录的结论。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum 目录结论 {
    /// 读到了（可能是空目录：aiv 一个平台都没声明）。
    读到了(Vec<平台能力>),
    /// 命令跑了但没给出能力目录：入口不在、退出码非零、输出不是合法 JSON、
    /// 声明不合规。**这些都不能当成「没有平台」**——那是两件事。
    不通过(String),
    /// 超时或进程被信号打断：**说不准**，当不了通过。
    未知(String),
}

/// 探一个适配命令的结论。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum 探测结论 {
    /// 适配命令能起来（`--help` 退出码 0）。
    通过(String),
    /// 明确起不来：入口不在、进程起不来、退出码非零。带证据。
    不通过(String),
    /// 超时或进程被信号打断：说不准。
    未知(String),
}

/// 读 aiv 的能力目录。
///
/// **跑的是 aiv 的入口本身**（`bin/aiv`），不是 `python -m ...`：
/// 那个入口自己把仓根挂上 `sys.path`，本仓不需要知道 aiv 的内部布局。
pub fn 读能力目录(解释器: &str, aiv仓: &Path, 时限: Duration) -> 目录结论 {
    let 入口 = aiv仓.join("bin").join("aiv");
    if !入口.is_file() {
        return 目录结论::不通过(format!(
            "{} 不在——这个 aiv 还没有「能力目录」这个命令（版本不对）",
            入口.display()
        ));
    }
    let mut 参数: Vec<String> = vec![入口.to_string_lossy().into_owned()];
    参数.extend(能力目录子命令.iter().map(|项| (*项).to_string()));
    let 借用: Vec<&str> = 参数.iter().map(String::as_str).collect();
    match 跑python(解释器, aiv仓, &借用, &[], 时限) {
        Err(通道错误::Timeout { .. }) => 目录结论::未知(format!(
            "{} 秒内没跑完，能力目录没查出来——不能当作它有",
            时限.as_secs()
        )),
        Err(错) => 目录结论::不通过(format!("跑不了 aiv 的能力目录：{错}")),
        Ok(结果) if 结果.退出码 != 0 => 目录结论::不通过(format!(
            "aiv 的能力目录退出码 {}（{}）：{}",
            结果.退出码,
            契约层含义(结果.退出码),
            摘要(&结果.标准错误, 400)
        )),
        Ok(结果) => match 解析能力目录(&结果.标准输出) {
            Ok(平台们) => 目录结论::读到了(平台们),
            Err(错) => 目录结论::不通过(format!(
                "aiv 说成功，但能力目录读不出来：{错}"
            )),
        },
    }
}

/// 解析 `aiv top capabilities --json` 的输出。
///
/// **引擎输出是不可信输入**：每个字段都验形状，标识还要能安全地当目录名用
/// （它会被拼进 `platform/<id>/`——一个 `..` 就能把探测指到别处）。
pub fn 解析能力目录(文本: &str) -> Result<Vec<平台能力>, String> {
    let 值: Value = serde_json::from_str(文本)
        .map_err(|错| format!("aiv 的能力目录不是合法 JSON：{错}"))?;
    let 对象 = 值
        .as_object()
        .ok_or_else(|| "aiv 的能力目录不是一个键值映射".to_string())?;
    let Some(Value::Array(条目们)) = 对象.get("capabilities") else {
        return Err("aiv 的能力目录缺 capabilities（它得是一个数组）".to_string());
    };
    let mut 平台们: Vec<平台能力> = Vec::with_capacity(条目们.len());
    for (序, 条目) in 条目们.iter().enumerate() {
        let 哪里 = format!("能力目录第 {} 条", 序 + 1);
        let 对象 = 条目
            .as_object()
            .ok_or_else(|| format!("{哪里}不是一个键值映射"))?;
        let 标识 = 取字符串(对象, "id", &哪里)?;
        if !是平台标识(&标识) {
            return Err(format!(
                "{哪里}的 id 不能当目录名用：{标识:?}\
                 （应为小写字母开头的标识符）"
            ));
        }
        let 名称 = 取字符串(对象, "name", &哪里)?;
        let 种类 = 取字符串(对象, "kind", &哪里)?;
        let 自动化 = 取字符串(对象, "automation", &哪里)?;
        let 审核 = 取字符串(对象, "review", &哪里)?;

        let 档位 = 取字符串数组(对象, "tiers", &哪里)?;
        let 限额键 = 取对象键(对象, "limits", &哪里)?;
        let 适配命令 = 取适配命令(对象, &哪里)?;
        let 能直接发表 = 取能直接发表(对象, &哪里)?;
        let 声明文件 = 取选填字符串(对象, "path", &哪里)?.unwrap_or_default();
        let 相对声明 = 声明文件
            .strip_prefix('/')
            .map(str::to_string)
            .unwrap_or_else(|| 声明文件.clone());

        平台们.push(平台能力 {
            标识,
            名称,
            种类,
            自动化,
            审核,
            档位,
            限额键,
            适配命令,
            能直接发表,
            声明文件,
            相对声明,
        });
    }

    // **标识不许重**：重了的话探针与报错都会指向同一个目录，
    // 另一个平台的声明就静悄悄没人看。
    let mut 见过: BTreeMap<&str, usize> = BTreeMap::new();
    for (序, 平台) in 平台们.iter().enumerate() {
        if let Some(先) = 见过.insert(平台.标识.as_str(), 序) {
            return Err(format!(
                "能力目录里 {} 出现了两次（第 {} 条与第 {} 条）",
                平台.标识,
                先 + 1,
                序 + 1
            ));
        }
    }
    Ok(平台们)
}

/// 探一个平台的适配命令：它能不能被拉起来。
///
/// **探的是 `--help`**：只读、不连网、不改文件——它能起来就说明这个
/// 平台这一版的 CLI 形状还认得（子命令、参数名都在）。真发东西是下一层
/// 的事，体检不替它做。
///
/// **cwd 是 `platform/`**：`python3 -m <id>.cli` 要找到 `platform/<id>/`
/// 这个包。在 `platform/<id>/` 里跑会 `ModuleNotFoundError`（aiv 的
/// `plans/16` 实测过这一点）。
pub fn 探适配器(
    解释器: &str,
    aiv仓: &Path,
    能力: &平台能力,
    时限: Duration,
) -> 探测结论 {
    let 目录 = aiv仓.join("platform");
    if !目录.is_dir() {
        return 探测结论::不通过(format!(
            "{} 不在——适配命令跑不起来",
            目录.display()
        ));
    }
    let 包目录 = 目录.join(&能力.标识);
    if !包目录.is_dir() {
        return 探测结论::不通过(format!(
            "{} 不在——声明里的适配命令找不到它自己的包",
            包目录.display()
        ));
    }
    let 命令 = 适配命令(&能力.适配命令, 解释器);
    if 命令.is_empty() {
        return 探测结论::不通过(format!(
            "{} 的声明里没写适配命令（`[adapter].command`），探不了",
            能力.标识
        ));
    }

    让命令能跑(&命令, &目录, 时限, || {
        format!("{} 的适配命令", 能力.标识)
    })
}

/// 真把命令跑起来，看它能不能起来。
fn 让命令能跑<F>(命令: &[String], 目录: &Path, 时限: Duration, 谁: F) -> 探测结论
where
    F: Fn() -> String,
{
    let mut 全部: Vec<String> = 命令.to_vec();
    全部.push("--help".to_string());
    let 引用: Vec<&str> = 全部.iter().map(String::as_str).collect();
    let Some((程序, 余下)) = 引用.split_first() else {
        return 探测结论::不通过(format!("{} 是空的", 谁()));
    };
    match 跑python(程序, 目录, 余下, &[], 时限) {
        Err(通道错误::Timeout { .. }) => 探测结论::未知(format!(
            "{} 在 {} 秒内没起来——说不准，不能当作能跑",
            谁(),
            时限.as_secs()
        )),
        Err(错) => 探测结论::不通过(format!("{} 起不来：{错}", 谁())),
        Ok(结果) if 结果.退出码 == 0 => 探测结论::通过(format!(
            "{} 能起来（{} --help 退出码 0）",
            谁(),
            命令.join(" ")
        )),
        Ok(结果) if 结果.退出码 == -1 => 探测结论::未知(format!(
            "{} 被信号打断了，起没起来说不准（{} 的退出码是 -1）",
            谁(),
            命令.join(" ")
        )),
        Ok(结果) => 探测结论::不通过(format!(
            "{} 起不来：退出码 {}；{}",
            谁(),
            结果.退出码,
            摘要(&结果.标准错误, 400)
        )),
    }
}

/// 把声明里的适配命令变成真要跑的那条命令。
///
/// **把开头的 `python3` 换成解析出来的解释器**：声明写的是「用哪个命令
/// 跑这个包」，而本机用哪个解释器是平台解析出来的那一个
/// （§2.12.1「解析结果只有一份」）。不换的话，体检用 PATH 上的
/// `python3`、创作流用配置的解释器——又造出「体检说通过、创作跑不起来」。
///
/// 只认 `python` / `python3` 这两个占位：别的命令（真二进制、带路径的
/// 解释器）原样不动，猜不得。
pub fn 适配命令(声明: &[String], 解释器: &str) -> Vec<String> {
    let mut 命令 = 声明.to_vec();
    if let Some(首个) = 命令.first() {
        if 是解释器占位(首个) {
            命令[0] = 解释器.to_string();
        }
    }
    命令
}

/// 这是不是一个「本机解释器」的占位。
///
/// **只认光秃秃的那两个名字**：`/usr/bin/python3` 是声明里写死了路径，
/// 平台没有理由替它改——换了本机解释器，那个路径还在不在是用户的事。
fn 是解释器占位(文本: &str) -> bool {
    文本 == "python" || 文本 == "python3"
}

// ── 统一入口的能力目录（aid 与 aim）─────────────────────────────────────

/// aid 的统一入口（仓根的 `./aid`；门面自己定位仓根，cwd 给仓根就行）。
pub const 图文统一入口: &str = "aid";
/// aim 的统一入口（仓根的 `./aim`）。
pub const 形象统一入口: &str = "aim";

/// 平台真会调的 aid 能力（**引擎能力目录里的 id**）。
///
/// **目录列的是引擎的全表，平台挑自己用的探**：aid 还声明了内容契约闸门
/// 与发布调度，平台今天不调它们（§2.12.2 里这条缝就是闸门与编译器）；
/// aim 的表里生成类脚本 import 时就读模型，没指着模型连 `--help`
/// 都答不了。拿全表立靶子，探针环境缺引擎的依赖就红一片——
/// 红在环境不在缝上。要扩缝（比如接 `contract check`），改这张清单，
/// 探针与契约用例跟着目录走。
pub const 图文在用的能力: &[&str] = &["tree validate", "units build"];
/// 平台真会调的 aim 能力（体检那条缝）。
pub const 形象在用的能力: &[&str] = &["doctor"];

/// 幂等词表——引擎目录的 `idempotency` 声明（重跑会怎样）。
/// 与三个引擎的词表同批（aid/aim 的 `cli.py`、aiv 的 `run.py` 各有一份）。
pub const 幂等词表: &[&str] = &["read-only", "overwrite", "once"];
/// 审批词表——引擎目录的 `approval` 声明（跑它要不要人批准）。
/// **信封只收 `none` 的能力**（§2.12.7 的治理规则），体检核这条。
pub const 审批词表: &[&str] = &["none", "quota", "external"];
/// 产物形态词表——引擎目录 `outputs` 的 `kind`，与信封结果
/// `artifacts` 的 `kind` 同一份词汇。
pub const 产物形态词表: &[&str] = &["file", "directory"];

/// 平台对一条在用能力的**期望契约**：通道发的输入、要取的产物。
///
/// 体检拿它对着引擎目录里声明的 `inputs` / `outputs` 核对——
/// 引擎改了输入名或产物名，体检当场红，不用等通道拼的请求被
/// 引擎用法错打回来、取产物取到空气。期望与声明是两个方向的事实：
/// 期望是「平台真发什么」（通道的请求形状函数），声明是「引擎真收什么」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 能力契约 {
    /// 能力的 id（引擎目录里的那条）。
    pub 标识: &'static str,
    /// 平台发请求时带的输入名（与请求形状函数同源）。
    pub 输入: &'static [&'static str],
    /// 平台要从结果 `artifacts` 里取的产物名（空表 = 不取产物）。
    pub 产物: &'static [&'static str],
}

/// 一条引擎目录缝的描述：谁、从哪个入口读、在用的是哪几条、
/// 要不要核信封声明、期望契约是什么。
///
/// **收拢成一个参数**：体检项构造器的参数清单本来就长，
/// 缝的形状是一份事实，散在参数里就是又造一处要一起改的地方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 目录缝 {
    /// 体检项里叫什么（如 `aid`）。
    pub 引擎名: &'static str,
    /// 统一入口（仓根的那个文件）。
    pub 入口: &'static str,
    /// 平台在用的能力 id。
    pub 在用的: &'static [&'static str],
    /// 这条缝跑不跑在信封上（§2.12.7）——跑的话在用的得声明 `run: true`。
    pub 要信封: bool,
    /// 平台对在用能力的期望契约。
    pub 期望的: &'static [能力契约],
}

/// aid 的目录缝（图文编译通道走信封）。
pub const 图文目录缝: 目录缝 = 目录缝 {
    引擎名: "aid",
    入口: 图文统一入口,
    在用的: 图文在用的能力,
    要信封: true,
    期望的: 图文在用的契约,
};

/// aim 的目录缝（身份体检走信封）。
pub const 形象目录缝: 目录缝 = 目录缝 {
    引擎名: "aim",
    入口: 形象统一入口,
    在用的: 形象在用的能力,
    要信封: true,
    期望的: 形象在用的契约,
};

/// aid 图文通道在用的两条的期望契约（输入名与产物名都来自通道的常量）。
pub const 图文在用的契约: &[能力契约] = &[
    能力契约 {
        标识: "tree validate",
        输入: &[super::channels::aid::母稿树输入名],
        产物: &[],
    },
    能力契约 {
        标识: "units build",
        输入: &[super::channels::aid::母稿树输入名],
        产物: &[super::channels::aid::单元产物名],
    },
];

/// aim 身份体检那条的期望契约。
pub const 形象在用的契约: &[能力契约] = &[能力契约 {
    标识: "doctor",
    输入: &[super::creation::identity_export::身份契约输入名],
    产物: &[],
}];

/// 一条引擎统一入口声明的能力（aid/aim `capabilities --json` 的一条）。
///
/// 只收**本仓真要用**的那些字段：id（按它挑平台在用的）、名称与说明
/// （给人看的证据）、命令与运行目录（探针拼 argv 用）、声明位置
/// （证据指回引擎的哪个文件），以及**契约四格**——引擎声明的输入名、
/// 产物、幂等与审批（`engine_capabilities.rs` 顶上的三张词表是它们的词汇）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 通用能力 {
    /// 能力的 id（引擎 CLI 上的名字，如 `tree validate`）。
    pub 标识: String,
    /// 中文短名。
    pub 名称: String,
    /// 一句话说明。
    pub 说明: String,
    /// argv 模板（第一位是解释器占位，探针换成本机解析的那个）。
    pub 命令: Vec<String>,
    /// 相对**引擎仓根**的运行目录（`-m` 类能力靠它找得到包）。
    pub 目录: String,
    /// 证据：这条能力指回引擎的哪个文件（引擎报的绝对路径）。
    pub 证据: String,
    /// 接不接受运行信封（`run --request/--result`，§2.12.7）。**选填**：
    /// 没声明就是「不知道」——拿缺失当 false 等于替引擎说「不能」，
    /// 那是没依据的话。
    pub 接受信封: Option<bool>,
    /// 引擎声明必给的输入名（信封请求按名字认输入）。空表 = 没声明
    /// 或声明为空——体检对平台在用的能力区分这两种情形。
    pub 输入: Vec<String>,
    /// 引擎声明交出的产物（名字与形态）。空表同上。
    pub 产出: Vec<(String, String)>,
    /// 幂等声明（[`幂等词表`] 里的一个）。None = 没声明。
    pub 幂等: Option<String>,
    /// 审批声明（[`审批词表`] 里的一个）。None = 没声明。
    pub 审批: Option<String>,
}

/// 读引擎统一入口能力目录的结论。与 aiv 那套三档同义：
/// 读到了（可能是空目录）/ 说成功但读不出来或入口不在（不通过）/
/// 超时或被信号打断（未知——**未知不得当通过**）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum 通用目录结论 {
    /// 读到了目录。
    读到了(Vec<通用能力>),
    /// 入口不在、退出码非零、输出不是合法 JSON、声明不合规。
    /// **这些都不能当成「引擎没有能力」**——那是两件事。
    不通过(String),
    /// 超时或进程被信号打断：**说不准**。
    未知(String),
}

/// 读一个引擎的统一入口能力目录（`<仓>/<入口> capabilities --json`）。
///
/// **cwd 给引擎仓根**：门面自己从入口文件的位置推仓根，跟调用方站在哪儿
/// 无关；给仓根是与 aiv 的 `读能力目录` 同一个口径。
pub fn 读引擎能力目录(
    解释器: &str,
    仓: &Path,
    入口: &str,
    时限: Duration,
) -> 通用目录结论 {
    let 入口路径 = 仓.join(入口);
    if !入口路径.is_file() {
        return 通用目录结论::不通过(format!(
            "{} 不在——这个引擎还没有统一入口（版本不对）",
            入口路径.display()
        ));
    }
    let 入口文本 = 入口路径.to_string_lossy().into_owned();
    let 参数 = [入口文本.as_str(), "capabilities", "--json"];
    match 跑python(解释器, 仓, &参数, &[], 时限) {
        Err(通道错误::Timeout { .. }) => 通用目录结论::未知(format!(
            "{} 秒内没跑完，能力目录没查出来——不能当作它有",
            时限.as_secs()
        )),
        Err(错) => 通用目录结论::不通过(format!("跑不了引擎的能力目录：{错}")),
        Ok(结果) if 结果.退出码 != 0 => 通用目录结论::不通过(format!(
            "引擎的能力目录退出码 {}（{}）：{}",
            结果.退出码,
            契约层含义(结果.退出码),
            摘要(&结果.标准错误, 400)
        )),
        Ok(结果) => match 解析通用能力目录(&结果.标准输出) {
            Ok(能力们) => 通用目录结论::读到了(能力们),
            Err(错) => 通用目录结论::不通过(format!(
                "引擎说成功，但能力目录读不出来：{错}"
            )),
        },
    }
}

/// 解析引擎 `capabilities --json` 的输出（aid 与 aim 同一种信封）。
///
/// **引擎输出是不可信输入**：每个字段都验形状；`cwd` 要拼进探针的
/// 运行目录，`..` 与绝对路径当场拒绝；id 重了，按 id 挑能力就会挑错行。
pub fn 解析通用能力目录(文本: &str) -> Result<Vec<通用能力>, String> {
    let 值: Value = serde_json::from_str(文本)
        .map_err(|错| format!("引擎的能力目录不是合法 JSON：{错}"))?;
    let 对象 = 值
        .as_object()
        .ok_or_else(|| "引擎的能力目录不是一个键值映射".to_string())?;
    let Some(Value::Array(条目们)) = 对象.get("capabilities") else {
        return Err("引擎的能力目录缺 capabilities（它得是一个数组）".to_string());
    };
    let mut 能力们: Vec<通用能力> = Vec::with_capacity(条目们.len());
    for (序, 条目) in 条目们.iter().enumerate() {
        let 哪里 = format!("能力目录第 {} 条", 序 + 1);
        let 对象 = 条目
            .as_object()
            .ok_or_else(|| format!("{哪里}不是一个键值映射"))?;
        let 标识 = 取字符串(对象, "id", &哪里)?;
        let 名称 = 取字符串(对象, "name", &哪里)?;
        let 说明 = 取字符串(对象, "summary", &哪里)?;
        let 目录 = 取cwd(对象, &哪里)?;
        let 命令 = {
            let 命令 = 取字符串数组(对象, "command", &哪里)?;
            if 命令.is_empty() {
                return Err(format!("{哪里}的 command 是空的"));
            }
            命令
        };
        let 证据 = 取字符串(对象, "path", &哪里)?;
        let 接受信封 = match 对象.get("run") {
            None | Some(Value::Null) => None,
            Some(Value::Bool(值)) => Some(*值),
            Some(_) => return Err(format!("{哪里}的 run 要是布尔值")),
        };
        // **契约四格**：键缺了是「没声明」（旧版引擎——在用的那条
        // 体检会拦）；键在但形状或词汇不对是「声明不合规」，当场红
        // （下游按词对缝，冒出没约过的词比缺词更糟——它看着像真的）。
        let 输入 = match 对象.get("inputs") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(条们)) => {
                let mut 名单 = Vec::with_capacity(条们.len());
                for (序, 条) in 条们.iter().enumerate() {
                    let 对象 = 条.as_object().ok_or_else(|| {
                        format!("{哪里}的 inputs 第 {} 条不是一个键值映射", 序 + 1)
                    })?;
                    let 名字 = 取字符串(对象, "name", &哪里)?;
                    if 名字.trim().is_empty() {
                        return Err(format!("{哪里}的 inputs 有空名字"));
                    }
                    let 多余: Vec<&String> =
                        对象.keys().filter(|键| *键 != "name").collect();
                    if !多余.is_empty() {
                        return Err(format!(
                            "{哪里}的 inputs 每条只要 name，多了：{多余:?}"
                        ));
                    }
                    名单.push(名字);
                }
                名单
            }
            Some(_) => return Err(format!("{哪里}的 inputs 要是一个数组")),
        };
        let 产出 = match 对象.get("outputs") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(条们)) => {
                let mut 名单 = Vec::with_capacity(条们.len());
                for (序, 条) in 条们.iter().enumerate() {
                    let 对象 = 条.as_object().ok_or_else(|| {
                        format!("{哪里}的 outputs 第 {} 条不是一个键值映射", 序 + 1)
                    })?;
                    let 名字 = 取字符串(对象, "name", &哪里)?;
                    let 形态 = 取字符串(对象, "kind", &哪里)?;
                    if !产物形态词表.contains(&形态.as_str()) {
                        return Err(format!(
                            "{哪里}的产物形态不在词表里（{:?}）：{形态:?}",
                            产物形态词表
                        ));
                    }
                    let 多余: Vec<&String> = 对象
                        .keys()
                        .filter(|键| *键 != "name" && *键 != "kind")
                        .collect();
                    if !多余.is_empty() {
                        return Err(format!(
                            "{哪里}的 outputs 每条只要 name 与 kind，多了：{多余:?}"
                        ));
                    }
                    名单.push((名字, 形态));
                }
                名单
            }
            Some(_) => return Err(format!("{哪里}的 outputs 要是一个数组")),
        };
        let 取词表字段 = |键: &str, 词表: &[&str]| -> Result<Option<String>, String> {
            match 对象.get(键) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(值)) => {
                    if 词表.contains(&值.as_str()) {
                        Ok(Some(值.clone()))
                    } else {
                        Err(format!(
                            "{哪里}的 {键} 不在词表里（{词表:?}）：{值:?}"
                        ))
                    }
                }
                Some(_) => Err(format!("{哪里}的 {键} 要是字符串")),
            }
        };
        let 幂等 = 取词表字段("idempotency", 幂等词表)?;
        let 审批 = 取词表字段("approval", 审批词表)?;
        能力们.push(通用能力 {
            标识,
            名称,
            说明,
            命令,
            目录,
            证据,
            接受信封,
            输入,
            产出,
            幂等,
            审批,
        });
    }

    // **id 不许重**：平台按 id 挑自己要用的能力，重了就挑错行。
    let mut 见过: BTreeMap<&str, usize> = BTreeMap::new();
    for (序, 能力) in 能力们.iter().enumerate() {
        if let Some(先) = 见过.insert(能力.标识.as_str(), 序) {
            return Err(format!(
                "能力目录里 {} 出现了两次（第 {} 条与第 {} 条）",
                能力.标识,
                先 + 1,
                序 + 1
            ));
        }
    }
    Ok(能力们)
}

/// 取并验「相对引擎仓根的运行目录」。
///
/// **这是要拼进路径的不可信输入**：绝对路径、`..`、空串都能把探针
/// 指到引擎仓外面去，当场拒绝。
fn 取cwd(对象: &Map<String, Value>, 哪里: &str) -> Result<String, String> {
    let 目录 = 取字符串(对象, "cwd", 哪里)?;
    let 路径 = Path::new(&目录);
    if 路径.is_absolute() {
        return Err(format!("{哪里}的 cwd 要是相对引擎仓根的：{目录:?}"));
    }
    if 路径.components().any(|段| 段.as_os_str() == "..") {
        return Err(format!("{哪里}的 cwd 不许往上跳（..）：{目录:?}"));
    }
    Ok(目录)
}

/// 探一条目录里声明的能力：它能不能被拉起来。
///
/// **探的是 `--help`**：只读、不连网、不改文件——与 aiv 适配探针
/// 同一条路（`让命令能跑`）：超时是未知、退出码非零带引擎自己的话、
/// 解释器占位换成解析出来的那一个、cwd 用引擎自己声明的那个。
pub fn 探通用能力(
    解释器: &str,
    仓: &Path,
    能力: &通用能力,
    时限: Duration,
) -> 探测结论 {
    let 命令 = 适配命令(&能力.命令, 解释器);
    let 运行目录 = 仓.join(&能力.目录);
    if !运行目录.is_dir() {
        return 探测结论::不通过(format!(
            "{} 不在——引擎声明的运行目录（cwd）对不上它的仓",
            运行目录.display()
        ));
    }
    let 名字 = 能力.名称.clone();
    让命令能跑(&命令, &运行目录, 时限, move || {
        format!("{名字} 的探针")
    })
}

/// 从目录里按 id 挑一条能力。
pub fn 按标识挑<'a>(
    能力们: &'a [通用能力],
    标识: &str,
) -> Option<&'a 通用能力> {
    能力们.iter().find(|能力| 能力.标识 == 标识)
}

/// 把一个引擎的统一入口目录变成体检项：目录一行，平台在用的能力各一行。
///
/// **平台要用的 id 不在目录里，是**不通过**不是「跳过」**：缝的形状
/// 对不上，体检说绿灯就是在拿没依据的话放行（§9.1）。
///
/// **`要信封` 是「这条缝跑在不在信封上」**：图文编译通道走信封
/// （§2.12.7），aid 在用的能力得在目录里声明 `run: true`——
/// 说了不收（或没说）就是缝断了，`--help` 起得来也不放行。
///
/// **`期望的` 是平台对在用能力的期望契约**（[`能力契约`]）：通道发的
/// 输入名、要取的产物名——引擎目录里声明的 `inputs` / `outputs`
/// 得对得上它们，对不上就是缝漂了（引擎改了名字，体检当场红，
/// 不用等请求被打回来才现身）。
pub fn 引擎目录体检项(
    解释器: &str,
    仓: &Path,
    缝: &目录缝,
    时限: Duration,
) -> Vec<crate::services::engine::体检项> {
    let 目录缝 { 引擎名, 入口, 在用的, 要信封, 期望的 } = *缝;
    let mut 项: Vec<crate::services::engine::体检项> = Vec::new();
    let 目录结论 = 读引擎能力目录(解释器, 仓, 入口, 时限);
    let 能力们 = match 目录结论 {
        通用目录结论::读到了(能力们) => {
            // **治理不变量先核**（§2.12.7）：信封只收 `approval: none`
            // 的能力——耗额度与对外写的动作要人批准，引擎不给机器
            // 一键入口。哪条声明了接受信封又标了要批准的，缝的形状
            // 就与治理的规矩对不上，体检不放行。
            for 能力 in &能力们 {
                if 能力.接受信封 == Some(true) {
                    match 能力.审批.as_deref() {
                        Some("none") | None => {}
                        Some(别的) => 项.push(crate::services::engine::体检项 {
                            项: format!("{引擎名} 能力 · {}", 能力.名称),
                            结论: 不通过.to_string(),
                            详情: format!(
                                "目录声明接受运行信封，审批却是 {别的:?}——\
                                 信封只收不要人批准的能力（§2.12.7），\
                                 耗额度与对外写的动作不给机器一键入口"
                            ),
                        }),
                    }
                }
            }
            项.push(crate::services::engine::体检项 {
                项: format!("{引擎名} 能力目录"),
                结论: 通过.to_string(),
                详情: format!(
                    "{} 声明了 {} 条能力（{}）",
                    引擎名,
                    能力们.len(),
                    能力们
                        .iter()
                        .map(|能力| 能力.标识.as_str())
                        .collect::<Vec<_>>()
                        .join("、")
                ),
            });
            能力们
        }
        通用目录结论::不通过(依据) => {
            项.push(crate::services::engine::体检项 {
                项: format!("{引擎名} 能力目录"),
                结论: 不通过.to_string(),
                详情: 依据,
            });
            return 项;
        }
        通用目录结论::未知(依据) => {
            项.push(crate::services::engine::体检项 {
                项: format!("{引擎名} 能力目录"),
                结论: 未知.to_string(),
                详情: 依据,
            });
            return 项;
        }
    };

    for 标识 in 在用的 {
        let Some(能力) = 按标识挑(&能力们, 标识) else {
            项.push(crate::services::engine::体检项 {
                项: format!("{引擎名} 能力 · {标识}"),
                结论: 不通过.to_string(),
                详情: format!(
                    "平台要用的能力 {标识:?} 不在引擎的能力目录里——\
                     这一版引擎与平台的缝对不上"
                ),
            });
            continue;
        };
        // **通道走信封的引擎，声明得先过**（§2.12.7）：图文编译通道
        // 跑的就是 `aid run`——目录里说了不收（或压根没说），这条缝
        // 就是断的，探针起得来也不放行。
        if 要信封 && 能力.接受信封 != Some(true) {
            let 详情 = match 能力.接受信封 {
                Some(false) => "目录里声明了不接受运行信封（run: false）——\
                                图文编译通道走的就是信封（§2.12.7），这条能力平台用不了"
                    .to_string(),
                _ => "目录里没声明 run 字段——图文编译通道走的就是信封（§2.12.7），\
                      平台认不出这条能力接不接受信封"
                    .to_string(),
            };
            项.push(crate::services::engine::体检项 {
                项: format!("{引擎名} 能力 · {}", 能力.名称),
                结论: 不通过.to_string(),
                详情,
            });
            continue;
        }
        // **期望契约核对**：通道发的输入名、要取的产物名，引擎目录
        // 里声明的得对得上。声明的审批也得在（在用的要过治理这关）。
        let 期望 = 期望的.iter().find(|契| 契.标识 == *标识);
        if let Some(契) = 期望 {
            let mut 问题: Vec<String> = Vec::new();
            let 期望输入: Vec<&str> = 契.输入.to_vec();
            let mut 声明输入 = 能力.输入.clone();
            声明输入.sort_unstable();
            let mut 排好的期望输入 = 期望输入.clone();
            排好的期望输入.sort_unstable();
            if 声明输入 != 排好的期望输入 {
                问题.push(format!(
                    "输入对不上：平台发 {:?}，目录声明 {:?}",
                    期望输入, 能力.输入
                ));
            }
            for 产物名 in 契.产物 {
                if !能力.产出.iter().any(|(名字, _)| 名字 == 产物名) {
                    问题.push(format!(
                        "产物缺声明：平台要取 {产物名}，目录的 outputs 里没有"
                    ));
                }
            }
            match 能力.审批.as_deref() {
                Some("none") => {}
                Some(别的) => 问题.push(format!(
                    "审批声明是 {别的:?}——信封只收不要人批准的能力（§2.12.7）"
                )),
                None => 问题.push(
                    "目录没声明 approval——这条缝跑在信封上，\
                     治理规矩（只收审批 none）核不了就是没核"
                        .to_string(),
                ),
            }
            if !问题.is_empty() {
                项.push(crate::services::engine::体检项 {
                    项: format!("{引擎名} 能力 · {}", 能力.名称),
                    结论: 不通过.to_string(),
                    详情: format!("目录声明与平台的缝对不上：{}", 问题.join("；")),
                });
                continue;
            }
        }
        // **把声明一起报出来**：探针只说「能起来」，说明、运行目录、
        // 证据位置、输入与产物声明也是这条缝的形状（§2.12.2「体检要报出
        // 实际用的是哪一档」的同一口径）。
        let 信封声明 = match 能力.接受信封 {
            Some(true) => "声明接受",
            Some(false) => "声明不接受",
            None => "没声明",
        };
        let 产物说明 = if 能力.产出.is_empty() {
            "无产物".to_string()
        } else {
            能力
                .产出
                .iter()
                .map(|(名字, 形态)| format!("{名字}({形态})"))
                .collect::<Vec<_>>()
                .join("、")
        };
        let 声明 = format!(
            "{}；cwd={}；声明在 {}；信封：{}；输入 {:?}；产物 {}",
            能力.说明,
            能力.目录,
            摘要(&能力.证据, 200),
            信封声明,
            能力.输入,
            产物说明
        );
        let (结论, 依据) = match 探通用能力(解释器, 仓, 能力, 时限) {
            探测结论::通过(依据) => (通过, 依据),
            探测结论::不通过(依据) => (不通过, 依据),
            探测结论::未知(依据) => (未知, 依据),
        };
        项.push(crate::services::engine::体检项 {
            项: format!("{引擎名} 能力 · {}", 能力.名称),
            结论: 结论.to_string(),
            详情: format!("{依据}；{声明}"),
        });
    }
    项
}

/// 探一条缝的运行信封应不应答：递一份故意坏掉的请求，看它交不交 usage 结果。
///
/// **探的是信封最基本的那条规矩**（§2.12.7「请求坏了也交一份结果」）：
/// 请求内容全错，不碰任何真输入，几毫秒就有答案。
/// **真会走信封的那条缝**（aid 的图文编译通道、aim 的身份体检）——
/// 缝报错之前，体检先说清信封在这台机器上应不应答：统一入口在不在、
/// `run` 认不认、结果交不交。
/// 四档结论同一条路：超时或被信号打断是未知，规矩变了是不通过。
///
/// **项名与信封参数由缝给**：报告里叫「aid 运行信封」还是
/// 「aim 运行信封」、argv 从哪个统一入口拼，都是那条缝自己的账——
/// 探针只管递坏请求、看应答，不替缝记账。
pub fn 信封空转体检项(
    解释器: &str,
    仓: &Path,
    时限: Duration,
    项名: &str,
    信封的参数: impl Fn(&Path, &Path) -> Vec<String>,
) -> crate::services::engine::体检项 {
    let 临时 = std::env::temp_dir().join(format!("vp-envelope-probe-{}", uuid::Uuid::new_v4()));
    if let Err(错) = std::fs::create_dir_all(&临时) {
        return crate::services::engine::体检项 {
            项: 项名.to_string(),
            结论: 不通过.to_string(),
            详情: format!("信封探针的临时目录建不出来：{错}"),
        };
    }
    let 结论项 = 信封空转在(&临时, 解释器, 仓, 时限, 项名, &信封的参数);
    // **错也要清**：探针留下的请求与结果是一次性的。
    let _ = std::fs::remove_dir_all(&临时);
    结论项
}

/// [`信封空转体检项`] 的实体：临时目录建好之后的那段。
fn 信封空转在(
    临时: &Path,
    解释器: &str,
    仓: &Path,
    时限: Duration,
    项名: &str,
    信封的参数: &impl Fn(&Path, &Path) -> Vec<String>,
) -> crate::services::engine::体检项 {
    let 一行 = |结论: &str, 详情: String| crate::services::engine::体检项 {
        项: 项名.to_string(),
        结论: 结论.to_string(),
        详情,
    };
    let 请求文件 = 临时.join("request.json");
    // **请求内容故意全错**：拿「请求坏了也交一份 usage 结果」这条规矩
    // 探应答，不用任何真输入。
    if let Err(错) = std::fs::write(&请求文件, "这不是一份请求") {
        return 一行(不通过, format!("探针的请求写不进去：{错}"));
    }
    let 结果文件 = 临时.join("result.json");
    let 参数 = 信封的参数(&请求文件, &结果文件);
    let 参数引用: Vec<&str> = 参数.iter().map(|项| 项.as_str()).collect();
    let 跑 = match 跑python(解释器, 仓, &参数引用, &[], 时限) {
        Ok(跑) => 跑,
        Err(通道错误::Timeout { limit, .. }) => {
            return 一行(
                未知,
                format!("信封的探针超时（限 {limit} 秒）或被打断——说不准，不得当通过"),
            );
        }
        Err(错) => {
            return 一行(
                不通过,
                format!("统一入口跑不起来——图文编译走的就是这条路：{错}"),
            );
        }
    };
    let 文本 = match std::fs::read_to_string(&结果文件) {
        Ok(文本) => 文本,
        Err(_) => {
            return 一行(
                不通过,
                format!(
                    "退了 {} 也没交结果——信封的规矩是坏请求也交一份（§2.12.7）",
                    跑.退出码
                ),
            );
        }
    };
    let 信封 = match 解信封结果(&文本) {
        Ok(信封) => 信封,
        Err(原因) => return 一行(不通过, format!("结果信封读不了：{原因}")),
    };
    if 信封.状态 == "usage" && 信封.退出码 == 1 {
        一行(
            通过,
            "递了份坏请求，换回 usage 结果——信封在这台机器上应答".to_string(),
        )
    } else {
        一行(
            不通过,
            format!(
                "信封的规矩变了：退码 {}，结果说 {}——坏请求该退 1 交 usage（§2.12.7）",
                信封.退出码,
                信封.状态
            ),
        )
    }
}

// ── aiv 的运行目录（`top runs --json`）─────────────────────────────────

/// 平台真会调的 aiv 运行能力（**运行目录里的 capability id**）。
///
/// aiv 的 `top capabilities --json` 是**发布平台**目录——信封收的是
/// 哪几条能力由引擎的适配表说，`top runs --json` 是那份表的机器可读
/// 视图（§2.12.7）。体检按这张清单挑自己用的核对缝。
pub const 成片在用的运行能力: &[&str] = &["derive", "persona check"];

/// 成片通道对两条运行能力的期望契约（输入、参数、产物）。
///
/// **比 aid / aim 多一格 `参数`**：aiv 的能力带坐标参数（derive 的
/// `tier`、persona check 的 `ep`），params 键本来就是契约的一部分，
/// 体检一起核。产物名是成片通道从结果 `artifacts` 里取的那两个。
pub const 成片在用的契约: &[运行能力契约] = &[
    运行能力契约 {
        标识: "derive",
        输入: &[super::channels::aiv::骨架输入名],
        参数: &[super::channels::aiv::档位参数名],
        产物: &[
            super::channels::aiv::口播稿产物名,
            super::channels::aiv::分镜契约产物名,
        ],
    },
    运行能力契约 {
        标识: "persona check",
        输入: &[],
        参数: &[super::channels::aiv::期号参数名],
        产物: &[],
    },
];

/// 平台对一条 aiv 运行能力的期望契约（[`能力契约`] 的 aiv 版，多 `参数` 格）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 运行能力契约 {
    /// 能力的 id（运行目录里的 capability）。
    pub 标识: &'static str,
    /// 平台发请求时带的输入名。
    pub 输入: &'static [&'static str],
    /// 平台发请求时带的 params 键。
    pub 参数: &'static [&'static str],
    /// 平台要从结果 `artifacts` 里取的产物名。
    pub 产物: &'static [&'static str],
}

/// 一条 aiv 运行能力声明（`top runs --json` 的 `runs` 一条）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 运行能力 {
    /// 能力的 id（如 `derive`）。
    pub 标识: String,
    /// 引擎声明必给的输入名。
    pub 输入: Vec<String>,
    /// 引擎声明收的 params 键（多了少了都用法错的那份格子）。
    pub 参数: Vec<String>,
    /// 引擎声明交出的产物（名字与形态）。
    pub 产出: Vec<(String, String)>,
    /// 幂等声明。None = 没声明。
    pub 幂等: Option<String>,
    /// 审批声明。None = 没声明。
    pub 审批: Option<String>,
}

/// 解析 aiv `top runs --json` 的输出。
///
/// **引擎输出是不可信输入**：与 [`解析通用能力目录`] 同一条严进的路——
/// 每个字段验形状，词汇不在词表里、多了键、id 重了，都是声明不合规。
pub fn 解析aiv运行目录(文本: &str) -> Result<Vec<运行能力>, String> {
    let 值: Value = serde_json::from_str(文本)
        .map_err(|错| format!("aiv 的运行目录不是合法 JSON：{错}"))?;
    let 对象 = 值
        .as_object()
        .ok_or_else(|| "aiv 的运行目录不是一个键值映射".to_string())?;
    let Some(Value::Array(条目们)) = 对象.get("runs") else {
        return Err("aiv 的运行目录缺 runs（它得是一个数组）".to_string());
    };
    let 多余键: Vec<&String> = 对象.keys().filter(|键| *键 != "runs").collect();
    if !多余键.is_empty() {
        return Err(format!("aiv 的运行目录只要 runs，多了：{多余键:?}"));
    }
    let mut 能力们: Vec<运行能力> = Vec::with_capacity(条目们.len());
    for (序, 条目) in 条目们.iter().enumerate() {
        let 哪里 = format!("运行目录第 {} 条", 序 + 1);
        let 对象 = 条目
            .as_object()
            .ok_or_else(|| format!("{哪里}不是一个键值映射"))?;
        let 标识 = 取字符串(对象, "capability", &哪里)?;
        let 取名字单 =
            |键: &str| -> Result<Vec<String>, String> {
                match 对象.get(键) {
                    None | Some(Value::Null) => Ok(Vec::new()),
                    Some(Value::Array(条们)) => {
                        let mut 名单 = Vec::with_capacity(条们.len());
                        for (序, 条) in 条们.iter().enumerate() {
                            let 条对象 = 条.as_object().ok_or_else(|| {
                                format!("{哪里}的 {键} 第 {} 条不是一个键值映射", 序 + 1)
                            })?;
                            let 名字 = 取字符串(条对象, "name", &哪里)?;
                            let 多余: Vec<&String> = 条对象
                                .keys()
                                .filter(|候选| *候选 != "name")
                                .collect();
                            if !多余.is_empty() {
                                return Err(format!(
                                    "{哪里}的 {键} 每条只要 name，多了：{多余:?}"
                                ));
                            }
                            if 名字.trim().is_empty() {
                                return Err(format!("{哪里}的 {键} 有空名字"));
                            }
                            名单.push(名字);
                        }
                        Ok(名单)
                    }
                    Some(_) => Err(format!("{哪里}的 {键} 要是一个数组")),
                }
            };
        // inputs 是 `[{"name": …}]`，params 是裸字符串数组。
        let 输入 = 取名字单("inputs")?;
        let 参数 = match 对象.get("params") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(条们)) => {
                let mut 名单 = Vec::with_capacity(条们.len());
                for (序, 条) in 条们.iter().enumerate() {
                    let 名字 = 条.as_str().ok_or_else(|| {
                        format!("{哪里}的 params 第 {} 条要是字符串", 序 + 1)
                    })?;
                    if 名字.trim().is_empty() {
                        return Err(format!("{哪里}的 params 有空名字"));
                    }
                    名单.push(名字.to_string());
                }
                名单
            }
            Some(_) => return Err(format!("{哪里}的 params 要是一个字符串数组")),
        };
        let 产出 = match 对象.get("outputs") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(条们)) => {
                let mut 名单 = Vec::with_capacity(条们.len());
                for (序, 条) in 条们.iter().enumerate() {
                    let 条对象 = 条.as_object().ok_or_else(|| {
                        format!("{哪里}的 outputs 第 {} 条不是一个键值映射", 序 + 1)
                    })?;
                    let 名字 = 取字符串(条对象, "name", &哪里)?;
                    let 形态 = 取字符串(条对象, "kind", &哪里)?;
                    if !产物形态词表.contains(&形态.as_str()) {
                        return Err(format!(
                            "{哪里}的产物形态不在词表里（{:?}）：{形态:?}",
                            产物形态词表
                        ));
                    }
                    名单.push((名字, 形态));
                }
                名单
            }
            Some(_) => return Err(format!("{哪里}的 outputs 要是一个数组")),
        };
        let 取词表字段 = |键: &str, 词表: &[&str]| -> Result<Option<String>, String> {
            match 对象.get(键) {
                None | Some(Value::Null) => Ok(None),
                Some(Value::String(值)) => {
                    if 词表.contains(&值.as_str()) {
                        Ok(Some(值.clone()))
                    } else {
                        Err(format!(
                            "{哪里}的 {键} 不在词表里（{词表:?}）：{值:?}"
                        ))
                    }
                }
                Some(_) => Err(format!("{哪里}的 {键} 要是字符串")),
            }
        };
        let 幂等 = 取词表字段("idempotency", 幂等词表)?;
        let 审批 = 取词表字段("approval", 审批词表)?;
        let 多余: Vec<&String> = 对象
            .keys()
            .filter(|键| {
                !matches!(
                    键.as_str(),
                    "capability" | "inputs" | "params" | "outputs" | "idempotency" | "approval"
                )
            })
            .collect();
        if !多余.is_empty() {
            return Err(format!("{哪里}有这一版不认的键：{多余:?}"));
        }
        能力们.push(运行能力 {
            标识,
            输入,
            参数,
            产出,
            幂等,
            审批,
        });
    }
    // **id 不许重**：体检按 capability 挑在用的，重了就挑错行。
    let mut 见过: BTreeMap<&str, usize> = BTreeMap::new();
    for (序, 能力) in 能力们.iter().enumerate() {
        if let Some(先) = 见过.insert(能力.标识.as_str(), 序) {
            return Err(format!(
                "运行目录里 {} 出现了两次（第 {} 条与第 {} 条）",
                能力.标识,
                先 + 1,
                序 + 1
            ));
        }
    }
    Ok(能力们)
}

/// 读 aiv 运行目录的结论。与引擎目录那套三档同义：
/// 读到了（可能是空目录）/ 读不出来（不通过）/ 超时（未知）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum 运行目录结论 {
    /// 读到了目录。
    读到了(Vec<运行能力>),
    /// 入口不在、退出码非零、输出不是合法 JSON、声明不合规。
    不通过(String),
    /// 超时或进程被信号打断：**说不准**。
    未知(String),
}

/// 读 aiv 的运行目录（`<aiv仓>/bin/aiv top runs --json`）。
///
/// **cwd 给 aiv 仓根**：与 [`读能力目录`] 同一个口径——入口自己定位仓根，
/// 跟调用方站在哪儿无关。
pub fn 读aiv运行目录(解释器: &str, aiv仓: &Path, 时限: Duration) -> 运行目录结论 {
    // **`top runs` 是门面的命令**（`bin/aiv`）——流水线的 pyv.cli
    // 没有这张子命令表，入口用错就问错了门。
    let 入口 = super::channels::aiv::aiv门面(aiv仓);
    if !入口.is_file() {
        return 运行目录结论::不通过(format!(
            "{} 不在——这个引擎还没有统一入口（版本不对）",
            入口.display()
        ));
    }
    let 入口文本 = 入口.to_string_lossy().into_owned();
    let 参数 = [入口文本.as_str(), "top", "runs", "--json"];
    match 跑python(解释器, aiv仓, &参数, &[], 时限) {
        Err(通道错误::Timeout { .. }) => 运行目录结论::未知(format!(
            "{} 秒内没跑完，运行目录没查出来——不能当作它有",
            时限.as_secs()
        )),
        Err(错) => 运行目录结论::不通过(format!("跑不了 aiv 的运行目录：{错}")),
        Ok(结果) if 结果.退出码 != 0 => 运行目录结论::不通过(format!(
            "aiv 的运行目录退出码 {}（{}）：{}",
            结果.退出码,
            契约层含义(结果.退出码),
            摘要(&结果.标准错误, 400)
        )),
        Ok(结果) => match 解析aiv运行目录(&结果.标准输出) {
            Ok(能力们) => 运行目录结论::读到了(能力们),
            Err(错) => 运行目录结论::不通过(format!(
                "aiv 说成功，但运行目录读不出来：{错}"
            )),
        },
    }
}

/// 把 aiv 的运行目录变成体检项：目录一行，平台在用的能力各一行。
///
/// **这也是 aiv 的 `要信封` 升级**（§2.12.2 留的口子）：信封收了哪些
/// 能力由适配表说（`top runs --json` 是它的机器可读视图），在用的两条
/// 得在目录里、声明的输入参数产物得对得上成片通道发的请求、
/// 审批都得是 `none`——治理规则跟着数据可核。
pub fn aiv运行目录体检项(
    解释器: &str,
    aiv仓: &Path,
    时限: Duration,
) -> Vec<crate::services::engine::体检项> {
    let mut 项: Vec<crate::services::engine::体检项> = Vec::new();
    let 目录结论 = 读aiv运行目录(解释器, aiv仓, 时限);
    let 能力们 = match 目录结论 {
        运行目录结论::读到了(能力们) => {
            // **治理不变量**：信封只收审批 none 的能力。
            for 能力 in &能力们 {
                match 能力.审批.as_deref() {
                    Some("none") | None => {}
                    Some(别的) => 项.push(crate::services::engine::体检项 {
                        项: format!("aiv 运行 · {}", 能力.标识),
                        结论: 不通过.to_string(),
                        详情: format!(
                            "运行目录里 {别的:?} 被登进了信封——\
                             信封只收不要人批准的能力（§2.12.7），\
                             耗额度与对外写的动作不给机器一键入口"
                        ),
                    }),
                }
            }
            项.push(crate::services::engine::体检项 {
                项: "aiv 运行目录".to_string(),
                结论: 通过.to_string(),
                详情: format!(
                    "aiv 的信封收 {} 条能力（{}）",
                    能力们.len(),
                    能力们
                        .iter()
                        .map(|能力| 能力.标识.as_str())
                        .collect::<Vec<_>>()
                        .join("、")
                ),
            });
            能力们
        }
        运行目录结论::不通过(依据) => {
            项.push(crate::services::engine::体检项 {
                项: "aiv 运行目录".to_string(),
                结论: 不通过.to_string(),
                详情: 依据,
            });
            return 项;
        }
        运行目录结论::未知(依据) => {
            项.push(crate::services::engine::体检项 {
                项: "aiv 运行目录".to_string(),
                结论: 未知.to_string(),
                详情: 依据,
            });
            return 项;
        }
    };

    for 标识 in 成片在用的运行能力 {
        let Some(能力) = 能力们.iter().find(|能力| 能力.标识 == *标识) else {
            项.push(crate::services::engine::体检项 {
                项: format!("aiv 运行 · {标识}"),
                结论: 不通过.to_string(),
                详情: format!(
                    "平台要用的运行能力 {标识:?} 不在 aiv 的运行目录里——\
                     这一版引擎与平台的缝对不上"
                ),
            });
            continue;
        };
        let 契 = 成片在用的契约
            .iter()
            .find(|契| 契.标识 == *标识)
            .expect("成片在用的契约与成片在用的运行能力一一对应");
        let mut 问题: Vec<String> = Vec::new();
        let mut 声明输入 = 能力.输入.clone();
        声明输入.sort_unstable();
        let mut 期望输入: Vec<&str> = 契.输入.to_vec();
        期望输入.sort_unstable();
        if 声明输入 != 期望输入 {
            问题.push(format!(
                "输入对不上：平台发 {:?}，目录声明 {:?}",
                契.输入, 能力.输入
            ));
        }
        let mut 声明参数 = 能力.参数.clone();
        声明参数.sort_unstable();
        let mut 期望参数: Vec<&str> = 契.参数.to_vec();
        期望参数.sort_unstable();
        if 声明参数 != 期望参数 {
            问题.push(format!(
                "参数对不上：平台发 {:?}，目录声明 {:?}",
                契.参数, 能力.参数
            ));
        }
        for 产物名 in 契.产物 {
            if !能力.产出.iter().any(|(名字, _)| 名字 == 产物名) {
                问题.push(format!(
                    "产物缺声明：平台要取 {产物名}，目录的 outputs 里没有"
                ));
            }
        }
        match 能力.审批.as_deref() {
            Some("none") => {}
            Some(别的) => 问题.push(format!(
                "审批声明是 {别的:?}——信封只收不要人批准的能力（§2.12.7）"
            )),
            None => 问题.push(
                "运行目录没声明 approval——治理规矩（只收审批 none）\
                 核不了就是没核"
                    .to_string(),
            ),
        }
        if !问题.is_empty() {
            项.push(crate::services::engine::体检项 {
                项: format!("aiv 运行 · {标识}"),
                结论: 不通过.to_string(),
                详情: format!("运行目录的声明与成片通道对不上：{}", 问题.join("；")),
            });
            continue;
        }
        let 产物说明 = if 能力.产出.is_empty() {
            "无产物（结论在 report）".to_string()
        } else {
            能力
                .产出
                .iter()
                .map(|(名字, 形态)| format!("{名字}({形态})"))
                .collect::<Vec<_>>()
                .join("、")
        };
        项.push(crate::services::engine::体检项 {
            项: format!("aiv 运行 · {标识}"),
            结论: 通过.to_string(),
            详情: format!(
                "目录声明对得上成片通道；输入 {:?}；参数 {:?}；产物 {}；审批 none",
                能力.输入, 能力.参数, 产物说明
            ),
        });
    }
    项
}

// ── 解析小件 ───────────────────────────────────────────────────────────

fn 取字符串(对象: &Map<String, Value>, 键: &str, 哪里: &str) -> Result<String, String> {
    match 对象.get(键) {
        Some(Value::String(值)) if !值.trim().is_empty() => Ok(值.clone()),
        Some(Value::String(_)) => Err(format!("{哪里}的 {键} 是空的")),
        Some(_) => Err(format!("{哪里}的 {键} 不是字符串")),
        None => Err(format!("{哪里}缺 {键}")),
    }
}

fn 取选填字符串(
    对象: &Map<String, Value>,
    键: &str,
    哪里: &str,
) -> Result<Option<String>, String> {
    match 对象.get(键) {
        None => Ok(None),
        Some(Value::String(值)) => Ok(Some(值.clone())),
        Some(_) => Err(format!("{哪里}的 {键} 不是字符串")),
    }
}

fn 取字符串数组(
    对象: &Map<String, Value>,
    键: &str,
    哪里: &str,
) -> Result<Vec<String>, String> {
    let Some(值) = 对象.get(键) else {
        return Ok(Vec::new());
    };
    let Some(数组) = 值.as_array() else {
        return Err(format!("{哪里}的 {键} 不是数组"));
    };
    let mut 结果 = Vec::with_capacity(数组.len());
    for 项 in 数组 {
        match 项 {
            Value::String(文本) => 结果.push(文本.clone()),
            _ => return Err(format!("{哪里}的 {键} 里有不是字符串的项")),
        }
    }
    Ok(结果)
}

fn 取对象键(对象: &Map<String, Value>, 键: &str, 哪里: &str) -> Result<Vec<String>, String> {
    let Some(值) = 对象.get(键) else {
        return Ok(Vec::new());
    };
    let Some(表) = 值.as_object() else {
        return Err(format!("{哪里}的 {键} 不是键值映射"));
    };
    Ok(表.keys().cloned().collect())
}

fn 取适配命令(对象: &Map<String, Value>, 哪里: &str) -> Result<Vec<String>, String> {
    let Some(适配) = 对象.get("adapter") else {
        return Ok(Vec::new());
    };
    let Some(适配) = 适配.as_object() else {
        return Err(format!("{哪里}的 adapter 不是键值映射"));
    };
    let 命令 = 取字符串数组(适配, "command", &format!("{哪里}的 adapter"))?;
    if 命令.iter().any(|项| 项.trim().is_empty()) {
        return Err(format!("{哪里}的 adapter.command 里有空项"));
    }
    Ok(命令)
}

fn 取能直接发表(对象: &Map<String, Value>, 哪里: &str) -> Result<Option<bool>, String> {
    let Some(发表) = 对象.get("publish") else {
        return Ok(None);
    };
    let Some(发表) = 发表.as_object() else {
        return Err(format!("{哪里}的 publish 不是键值映射"));
    };
    match 发表.get("submit") {
        None => Ok(None),
        Some(Value::Bool(值)) => Ok(Some(*值)),
        Some(_) => Err(format!("{哪里}的 publish.submit 不是布尔值")),
    }
}

/// 平台标识：小写字母开头，后面是字母、数字或下划线。
///
/// **与 aiv 契约层的 `PLATFORM_ID_RE` 同一口径**（`platform/<id>/` 的目录名
/// 就是注册表里的名字）。这里再验一遍是因为它来自子进程的输出——
/// 不可信输入进了路径拼接，`..` 与 `/` 都必须当场拒绝。
fn 是平台标识(文本: &str) -> bool {
    let mut 字 = 文本.chars();
    matches!(字.next(), Some(首) if 首.is_ascii_lowercase())
        && 字.all(|字| 字.is_ascii_lowercase() || 字.is_ascii_digit() || 字 == '_')
}

/// 把子进程的输出截短：它是不可信输入，别把整段日志塞进体检报告。
fn 摘要(文本: &str, 上限: usize) -> String {
    let 文本 = 文本.trim();
    if 文本.chars().count() <= 上限 {
        return 文本.to_string();
    }
    let 头: String = 文本.chars().take(上限).collect();
    format!("{头}…")
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::channels::aid::{编译器脚本, 信封参数, 闸门脚本};

    /// 一份照 aiv 真输出抄的目录（三平台、一条坏不了）。
    ///
    /// **照抄而不是随手编**：字段名与嵌套层级都是 aiv
    /// `publishkit.capability.Capability.to_dict()` 的真实形状——
    /// 编一份「差不多」的，解析器对了、真输出对不上也不知道。
    const 样例目录: &str = r#"{
      "capabilities": [
        {
          "id": "bilibili",
          "name": "哔哩哔哩",
          "kind": "video",
          "automation": "manual",
          "review": "platform",
          "limits": {"title_chars": 79, "description_chars": 249},
          "tiers": ["short", "mid", "full"],
          "adapter": {"command": ["python3", "-m", "bilibili.cli"]},
          "publish": {"submit": false},
          "path": "/aiv/platform/bilibili/capability.toml"
        },
        {
          "id": "channels",
          "name": "微信视频号",
          "kind": "video",
          "automation": "manual",
          "review": "platform",
          "limits": {"title_chars": 16},
          "tiers": ["short"],
          "adapter": {"command": ["python3", "-m", "channels.cli"]},
          "publish": {"submit": true},
          "path": "/aiv/platform/channels/capability.toml"
        }
      ]
    }"#;

    #[test]
    fn 解析出平台的关键字段() {
        let 平台们 = 解析能力目录(样例目录).expect("样例目录要能读");
        assert_eq!(平台们.len(), 2);
        let 哔哩 = &平台们[0];
        assert_eq!(哔哩.标识, "bilibili");
        assert_eq!(哔哩.显示名(), "哔哩哔哩");
        assert_eq!(哔哩.档位说明(), "short / mid / full");
        assert_eq!(哔哩.能直接发表, Some(false));
        assert_eq!(哔哩.命令说明(), "python3 -m bilibili.cli");
        assert_eq!(哔哩.声明文件, "/aiv/platform/bilibili/capability.toml");
        assert_eq!(哔哩.相对声明, "aiv/platform/bilibili/capability.toml");
        // 限额只报键名，不自己猜值的含义。
        let mut 限额键 = 哔哩.限额键.clone();
        限额键.sort();
        assert_eq!(限额键, vec!["description_chars", "title_chars"]);
    }

    #[test]
    fn 缺capabilities就报错() {
        let 错 = 解析能力目录(r#"{"platforms": []}"#).expect_err("缺字段要报错");
        assert!(错.contains("capabilities"), "{错}");
        let 错 = 解析能力目录("不是 JSON").expect_err("坏 JSON 要报错");
        assert!(错.contains("不是合法 JSON"), "{错}");
    }

    #[test]
    fn 标识不能当目录名用就当场拒绝() {
        // **这是不可信输入进了路径拼接**：`..` 能把探针指到 aiv 仓外面去。
        for 坏标识 in ["..", "../etc", "Bilibili", "a b", ""] {
            let 目录 = 样例目录.replace("\"bilibili\"", &format!("\"{坏标识}\""));
            let 错 = 解析能力目录(&目录)
                .expect_err(&format!("标识 {坏标识:?} 不该收"));
            assert!(!错.is_empty());
        }
    }

    #[test]
    fn 重复的平台标识要报错() {
        let 目录 = 样例目录.replace("\"channels\"", "\"bilibili\"");
        let 错 = 解析能力目录(&目录).expect_err("重名要报错");
        assert!(错.contains("出现了两次"), "{错}");
    }

    /// 一份照 aid 真输出抄的目录（两条 CLI 能力 + 一条 `-m` 能力）。
    ///
    /// **照抄而不是随手编**：字段名都是 aid 门面 `aidkit/cli.py`
    /// `_capabilities()` 的真实形状——编一份「差不多」的，
    /// 解析器对了、真输出对不上也不知道。
    const 样例通用目录: &str = r#"{
      "capabilities": [
        {
          "id": "tree validate",
          "name": "母稿树闸门",
          "summary": "校验母稿树的层级结构与文档格式",
          "command": ["python3", "tools/validate-tree.py"],
          "cwd": ".",
          "path": "/某/aid/tools/validate-tree.py",
          "run": true
        },
        {
          "id": "units build",
          "name": "图文编译",
          "summary": "把母稿树编译成内容单元",
          "command": ["python3", "tools/build-content-units.py"],
          "cwd": ".",
          "path": "/某/aid/tools/build-content-units.py"
        },
        {
          "id": "schedule",
          "name": "发布调度",
          "summary": "调度层的命令行",
          "command": ["python3", "-m", "publishkit.cli"],
          "cwd": "publish",
          "path": "/某/aid/publish/publishkit",
          "run": false
        }
      ]
    }"#;

    #[test]
    fn 解析出通用能力的关键字段() {
        let 能力们 = 解析通用能力目录(样例通用目录).expect("样例目录要能读");
        assert_eq!(能力们.len(), 3);
        let 闸门 = &能力们[0];
        assert_eq!(闸门.标识, "tree validate");
        assert_eq!(闸门.名称, "母稿树闸门");
        assert_eq!(闸门.命令, vec!["python3", "tools/validate-tree.py"]);
        assert_eq!(闸门.目录, ".");
        assert_eq!(闸门.证据, "/某/aid/tools/validate-tree.py");
        // `-m` 类能力：cwd 是它自己的包目录，探针照它切运行目录。
        let 调度 = &能力们[2];
        assert_eq!(调度.目录, "publish");
        assert_eq!(调度.命令, vec!["python3", "-m", "publishkit.cli"]);
        // run 标志：闸门接受信封，发布调度（副作用）不接受。
        assert_eq!(闸门.接受信封, Some(true));
        assert_eq!(调度.接受信封, Some(false));
    }

    #[test]
    fn 目录里没有run字段就是不知道() {
        // **选填**：aim/aiv 的目录还没这个字段——缺失是「不知道」，
        // 拿缺失当 false 等于替引擎说「不能」，那是没依据的话。
        let 能力们 = 解析通用能力目录(样例通用目录).expect("样例目录要能读");
        let 编译 = 按标识挑(&能力们, "units build").expect("样例里有编译");
        assert_eq!(编译.接受信封, None);
    }

    #[test]
    fn 通用目录缺capabilities就报错() {
        let 错 = 解析通用能力目录(r#"{"tools": []}"#).expect_err("缺字段要报错");
        assert!(错.contains("capabilities"), "{错}");
        let 错 = 解析通用能力目录("不是 JSON").expect_err("坏 JSON 要报错");
        assert!(错.contains("不是合法 JSON"), "{错}");
    }

    #[test]
    fn 通用目录缺任一契约字段就报错() {
        // 平台按这些字段拼探针：缺一个，能力就从目录里"消失"了。
        for 缺 in ["id", "name", "summary", "command", "cwd", "path"] {
            let 目录 = 样例通用目录.replace(&format!("\"{缺}\":"), "\"没了\":");
            let 错 = 解析通用能力目录(&目录)
                .expect_err(&format!("缺 {缺} 要报错"));
            assert!(错.contains(缺), "报错要点名缺的字段（{缺}）：{错}");
        }
    }

    #[test]
    fn 通用目录的cwd不能把探针指到仓外() {
        // **这是不可信输入进了路径拼接**：绝对路径与 `..` 都能指出去。
        for 坏cwd in ["/etc", "../外面", "a/../../外面"] {
            let 目录 = 样例通用目录.replace("\"cwd\": \".\"", &format!("\"cwd\": \"{坏cwd}\""));
            let 错 = 解析通用能力目录(&目录)
                .expect_err(&format!("cwd {坏cwd:?} 不该收"));
            assert!(错.contains("cwd"), "{错}");
        }
    }

    #[test]
    fn 重复的能力标识要报错() {
        let 目录 = 样例通用目录.replace("\"units build\"", "\"tree validate\"");
        let 错 = 解析通用能力目录(&目录).expect_err("重名要报错");
        assert!(错.contains("出现了两次"), "{错}");
    }

    #[test]
    fn 平台在用的清单里没有引擎环境撑不起的靶子() {
        // **探了必红的是环境不是缝**：aid 的发布调度与内容契约闸门
        // 平台今天不调，aim 的生成类脚本没指着模型连 --help 都答不了——
        // 拿全表立靶子，探针环境缺引擎的依赖就红一片。
        // 要扩缝，改清单并对着真引擎核，不许顺手把全表塞进来。
        assert_eq!(图文在用的能力, &["tree validate", "units build"]);
        assert_eq!(形象在用的能力, &["doctor"]);
    }

    #[test]
    fn 平台在用的id在真形状函数指的同一批实现上() {
        // **缝的形状只有一处**：目录里的证据路径（引擎自己声明的）
        // 必须落在平台形状函数算出的同一条上——引擎挪了实现位置，
        // 目录跟着变，探针跟着目录走；通道那边的形状函数变了没同步，
        // 这条当场红。（用假的仓根构造形状函数的输出，只核对「同源」逻辑。）
        let 能力们 = 解析通用能力目录(样例通用目录).expect("样例目录要能读");
        let 仓 = Path::new("/某/aid");
        let 闸门 = 按标识挑(&能力们, "tree validate").expect("样例里有闸门");
        assert_eq!(
            Path::new(&闸门.证据),
            闸门脚本(仓),
            "目录里的闸门证据要落在通道那条脚本上"
        );
        let 编译 = 按标识挑(&能力们, "units build").expect("样例里有编译");
        assert_eq!(
            Path::new(&编译.证据),
            编译器脚本(仓),
            "目录里的编译证据要落在通道那条脚本上"
        );
    }

    #[test]
    fn 适配命令只换掉解释器占位() {
        // `python3` 换成解析出来的那个解释器——体检与创作流用同一个。
        assert_eq!(
            适配命令(&["python3".into(), "-m".into(), "channels.cli".into()], "/本机/python3.11"),
            vec!["/本机/python3.11", "-m", "channels.cli"]
        );
        // 写死了路径的解释器原样不动（声明说用哪个，就用哪个）。
        assert_eq!(
            适配命令(&["/usr/bin/python3".into(), "-m".into(), "x".into()], "/本机/python"),
            vec!["/usr/bin/python3", "-m", "x"]
        );
        // 真二进制也不动。
        assert_eq!(
            适配命令(&["uv".into(), "run".into()], "/本机/python"),
            vec!["uv", "run"]
        );
    }

    #[test]
    fn 入口不在就不通过() {
        let 目录 = tempfile::tempdir().expect("临时目录");
        match 读能力目录("python3", 目录.path(), Duration::from_secs(1)) {
            crate::services::engine_capabilities::目录结论::不通过(依据) => {
                assert!(依据.contains("bin/aiv"), "{依据}");
            }
            别的 => panic!("入口不在不该是 {别的:?}"),
        }
    }

    #[test]
    fn 解释器跑不起来也不通过() {
        let 目录 = tempfile::tempdir().expect("临时目录");
        std::fs::create_dir_all(目录.path().join("bin")).expect("建 bin");
        std::fs::write(目录.path().join("bin").join("aiv"), "# 假入口\n").expect("写入口");
        match 读能力目录("/不存在的/python3", 目录.path(), Duration::from_secs(1)) {
            crate::services::engine_capabilities::目录结论::不通过(依据) => {
                assert!(依据.contains("跑不了"), "{依据}");
            }
            别的 => panic!("解释器不在不该是 {别的:?}"),
        }
    }

    /// 造一个假 aiv 仓：`bin/aiv` 在、`platform/<id>/` 在。
    fn 假仓(平台们: &[&str]) -> tempfile::TempDir {
        let 目录 = tempfile::tempdir().expect("临时目录");
        std::fs::create_dir_all(目录.path().join("bin")).expect("建 bin");
        std::fs::write(目录.path().join("bin").join("aiv"), "# 假入口\n").expect("写入口");
        for 标识 in 平台们 {
            std::fs::create_dir_all(目录.path().join("platform").join(标识))
                .expect("建平台目录");
        }
        目录
    }

    #[cfg(unix)]
    mod unix {
        use super::*;
        use std::os::unix::fs::PermissionsExt;
        use std::path::PathBuf;

        /// 写一个假解释器：照 `内容` 跑 shell。
        fn 假解释器(根: &Path, 内容: &str) -> PathBuf {
            let 路径 = 根.join("假解释器");
            std::fs::write(&路径, format!("#!/bin/sh\n{内容}\n")).expect("写假解释器");
            let mut 权限 = std::fs::metadata(&路径).expect("读权限").permissions();
            权限.set_mode(0o755);
            std::fs::set_permissions(&路径, 权限).expect("加执行权限");
            路径
        }

        #[test]
        fn 读能力目录跑起来就报读到() {
            let 仓 = 假仓(&["bilibili"]);
            let 解释器 = 假解释器(
                仓.path(),
                &format!("printf '%s' '{}'", 样例目录.replace('\n', " ")),
            );
            match 读能力目录(
                解释器.to_str().unwrap(),
                仓.path(),
                Duration::from_secs(5),
            ) {
                目录结论::读到了(平台们) => assert_eq!(平台们.len(), 2),
                别的 => panic!("该读到目录，实际是 {别的:?}"),
            }
        }

        #[test]
        fn 退出码非零就说清码与含义() {
            let 仓 = 假仓(&["bilibili"]);
            let 解释器 = 假解释器(仓.path(), "echo '声明坏了' >&2; exit 3");
            match 读能力目录(
                解释器.to_str().unwrap(),
                仓.path(),
                Duration::from_secs(5),
            ) {
                目录结论::不通过(依据) => {
                    assert!(依据.contains("退出码 3"), "{依据}");
                    // 3 在契约层是「做事失败」，不是「用法错」。
                    assert!(依据.contains("做事失败"), "{依据}");
                    assert!(依据.contains("声明坏了"), "要把引擎的话带出来：{依据}");
                }
                别的 => panic!("退出码非零不该是 {别的:?}"),
            }
        }

        #[test]
        fn 说成功但输出读不出来也不通过() {
            let 仓 = 假仓(&["bilibili"]);
            let 解释器 = 假解释器(仓.path(), "echo '不是 JSON'; exit 0");
            match 读能力目录(
                解释器.to_str().unwrap(),
                仓.path(),
                Duration::from_secs(5),
            ) {
                目录结论::不通过(依据) => {
                    assert!(依据.contains("能力目录读不出来"), "{依据}");
                }
                别的 => panic!("坏输出不该是 {别的:?}"),
            }
        }

        #[test]
        fn 探适配器在platform目录下跑而且cwd对() {
            let 仓 = 假仓(&["channels"]);
            // 脚本只在 `platform/channels/` 这一层能跑通——
            // 这正好钉住「cwd 是 platform/，不是 platform/<id>/」。
            let 解释器 = 假解释器(
                仓.path(),
                "test -d channels && exit 0 || { echo 'cwd 不对' >&2; exit 1; }",
            );
            let 能力 = 平台能力 {
                标识: "channels".into(),
                名称: "微信视频号".into(),
                种类: "video".into(),
                自动化: "manual".into(),
                审核: "platform".into(),
                档位: vec!["short".into()],
                限额键: Vec::new(),
                适配命令: vec!["python3".into(), "-m".into(), "channels.cli".into()],
                能直接发表: Some(true),
                声明文件: String::new(),
                相对声明: String::new(),
            };
            match 探适配器(
                解释器.to_str().unwrap(),
                仓.path(),
                &能力,
                Duration::from_secs(5),
            ) {
                探测结论::通过(依据) => assert!(依据.contains("channels.cli"), "{依据}"),
                别的 => panic!("cwd 对了该通过，实际是 {别的:?}"),
            }
        }

        #[test]
        fn 适配命令起不来就是有证据的不通过() {
            let 仓 = 假仓(&["channels"]);
            let 解释器 = 假解释器(仓.path(), "echo 'No module named PIL' >&2; exit 1");
            let 能力 = 平台能力 {
                标识: "channels".into(),
                名称: "微信视频号".into(),
                种类: "video".into(),
                自动化: "manual".into(),
                审核: "platform".into(),
                档位: vec![],
                限额键: Vec::new(),
                适配命令: vec!["python3".into(), "-m".into(), "channels.cli".into()],
                能直接发表: None,
                声明文件: String::new(),
                相对声明: String::new(),
            };
            match 探适配器(
                解释器.to_str().unwrap(),
                仓.path(),
                &能力,
                Duration::from_secs(5),
            ) {
                探测结论::不通过(依据) => {
                    assert!(依据.contains("退出码 1"), "{依据}");
                    assert!(依据.contains("No module named PIL"), "{依据}");
                }
                别的 => panic!("起不来不该是 {别的:?}"),
            }
        }

        #[test]
        fn 包目录不在与没写命令都不通过() {
            // `platform/` 在、但里面没有本平台这一包——两种「探不了」要分开说。
            let 仓 = 假仓(&["别的平台"]);
            let 解释器 = 假解释器(仓.path(), "exit 0");
            let mut 能力 = 平台能力 {
                标识: "channels".into(),
                名称: "微信视频号".into(),
                种类: "video".into(),
                自动化: "manual".into(),
                审核: "platform".into(),
                档位: vec![],
                限额键: Vec::new(),
                适配命令: vec!["python3".into(), "-m".into(), "channels.cli".into()],
                能直接发表: None,
                声明文件: String::new(),
                相对声明: String::new(),
            };
            match 探适配器(
                解释器.to_str().unwrap(),
                仓.path(),
                &能力,
                Duration::from_secs(5),
            ) {
                探测结论::不通过(依据) => assert!(依据.contains("找不到它自己的包"), "{依据}"),
                别的 => panic!("包目录不在不该是 {别的:?}"),
            }

            std::fs::create_dir_all(仓.path().join("platform").join("channels"))
                .expect("建平台目录");
            能力.适配命令.clear();
            match 探适配器(
                解释器.to_str().unwrap(),
                仓.path(),
                &能力,
                Duration::from_secs(5),
            ) {
                探测结论::不通过(依据) => assert!(依据.contains("没写适配命令"), "{依据}"),
                别的 => panic!("没写命令不该是 {别的:?}"),
            }
        }

        #[test]
        fn 探通用能力跑通了就通过() {
            let 仓 = tempfile::tempdir().expect("临时目录");
            let 解释器 = 假解释器(仓.path(), "exit 0");
            let 能力 = 通用能力 {
                标识: "tree validate".into(),
                名称: "母稿树闸门".into(),
                说明: "校验母稿树".into(),
                命令: vec!["python3".into(), "tools/闸门.py".into()],
                目录: ".".into(),
                证据: "/某/aid/tools/闸门.py".into(),
                接受信封: Some(true),
                输入: vec!["母稿树".into()],
                产出: Vec::new(),
                幂等: None,
                审批: None,
            };
            match 探通用能力(解释器.to_str().unwrap(), 仓.path(), &能力, Duration::from_secs(5)) {
                探测结论::通过(依据) => {
                    assert!(依据.contains("母稿树闸门"), "{依据}");
                    assert!(依据.contains("--help 退出码 0"), "{依据}");
                }
                别的 => panic!("探针跑通了该通过，实际是 {别的:?}"),
            }
        }

        #[test]
        fn 探通用能力按声明的cwd切运行目录() {
            // `-m` 类能力的实现住在子目录里：探针要按引擎声明的 cwd 跑，
            // 在仓根跑 `-m publishkit.cli` 只会 ModuleNotFoundError。
            // 假解释器查的是**相对 cwd** 的一个标记文件——cwd 没切过来就找不到。
            let 仓 = tempfile::tempdir().expect("临时目录");
            std::fs::create_dir_all(仓.path().join("publish")).expect("建 publish");
            std::fs::write(仓.path().join("publish").join("包在"), "").expect("写标记");
            let 解释器 = 假解释器(
                仓.path(),
                "test -f 包在 && exit 0 || { echo 'cwd 不对' >&2; exit 1; }",
            );
            let 能力 = 通用能力 {
                标识: "schedule".into(),
                名称: "发布调度".into(),
                说明: "调度层的命令行".into(),
                命令: vec!["python3".into(), "-m".into(), "publishkit.cli".into()],
                目录: "publish".into(),
                证据: "/某/aid/publish/publishkit".into(),
                接受信封: Some(false),
                输入: Vec::new(),
                产出: Vec::new(),
                幂等: None,
                审批: None,
            };
            match 探通用能力(解释器.to_str().unwrap(), 仓.path(), &能力, Duration::from_secs(5)) {
                探测结论::通过(_) => {}
                别的 => panic!("cwd 对了该通过，实际是 {别的:?}"),
            }
        }

        #[test]
        fn 运行目录不在就不通过() {
            // 引擎声明的 cwd 与它的仓对不上：这一版引擎坏了，不是探针环境坏了。
            let 仓 = tempfile::tempdir().expect("临时目录");
            let 解释器 = 假解释器(仓.path(), "exit 0");
            let 能力 = 通用能力 {
                标识: "schedule".into(),
                名称: "发布调度".into(),
                说明: "调度层的命令行".into(),
                命令: vec!["python3".into(), "-m".into(), "publishkit.cli".into()],
                目录: "publish".into(),
                证据: "/某/aid/publish/publishkit".into(),
                接受信封: Some(false),
                输入: Vec::new(),
                产出: Vec::new(),
                幂等: None,
                审批: None,
            };
            match 探通用能力(解释器.to_str().unwrap(), 仓.path(), &能力, Duration::from_secs(5)) {
                探测结论::不通过(依据) => {
                    assert!(依据.contains("运行目录"), "{依据}");
                }
                别的 => panic!("运行目录不在不该是 {别的:?}"),
            }
        }

        /// 造一条测试用的缝：谁、在用的哪几条、要不要信封、期望什么。
        ///
        /// **参数收进 [`目录缝`] 之后**测试里也走同一个构造——
        /// 用例与生产代码拼法不同的话，签名改了用例还绿着，是假覆盖。
        fn 测试缝(
            引擎名: &'static str,
            在用的: &'static [&'static str],
            要信封: bool,
            期望的: &'static [能力契约],
        ) -> 目录缝 {
            目录缝 {
                引擎名,
                入口: 引擎名, // 假引擎仓的入口文件就叫仓名
                在用的,
                要信封,
                期望的,
            }
        }

        /// 造一个假引擎仓：统一入口文件在、假解释器答目录与探针。
        fn 假引擎仓(json: &str) -> (tempfile::TempDir, String) {
            let 仓 = tempfile::tempdir().expect("临时目录");
            std::fs::write(仓.path().join("aid"), "# 假入口\n").expect("写入口");
            // 目录请求给 JSON，能力探针（--help）成功退出——两种请求一个脚本分不开，
            // 靠参数里的 capabilities --json 区分。
            let 解释器 = 假解释器(
                仓.path(),
                &format!(
                    "case \"$*\" in *capabilities*--json*) printf '%s' '{}' ;; *) exit 0 ;; esac",
                    json.replace('\n', " ")
                ),
            );
            (仓, 解释器.to_str().unwrap().to_string())
        }

        #[test]
        fn 引擎目录体检项目录一行在用的各一行() {
            let (仓, 解释器) = 假引擎仓(样例通用目录);
            // **要信封传 false**（这条用例考的是「形状」：目录一行、
            // 在用的各一行）；run 声明的核有专门的用例。
            let 项 = 引擎目录体检项(
                &解释器,
                仓.path(),
                &测试缝("aid", 图文在用的能力, false, &[]),
                Duration::from_secs(5),
            );
            assert_eq!(项.len(), 3, "目录一行 + 两条在用的能力：{项:?}");
            assert_eq!(项[0].项, "aid 能力目录");
            assert_eq!(项[0].结论, "通过");
            assert!(项[0].详情.contains("3 条能力"), "{}", 项[0].详情);
            assert!(项[0].详情.contains("tree validate"), "{}", 项[0].详情);
            assert_eq!(项[1].项, "aid 能力 · 母稿树闸门");
            assert_eq!(项[1].结论, "通过");
            // 能力那一项把声明一起报出来（说明、cwd、证据位置、信封声明）。
            assert!(项[1].详情.contains("cwd=."), "{}", 项[1].详情);
            assert!(项[1].详情.contains("信封：声明接受"), "{}", 项[1].详情);
            assert_eq!(项[2].项, "aid 能力 · 图文编译");
            // 样例里 units build 没写 run 字段——不核声明（false）时
            // 照常探，但声明那一栏得如实说「没声明」。
            assert!(项[2].详情.contains("信封：没声明"), "{}", 项[2].详情);
        }

        #[test]
        fn 要信封的引擎没声明run体检就不放行() {
            // **图文编译通道走信封**（§2.12.7）：目录里没说接不接受，
            // 通道那条路就没人担保——`--help` 起得来也不放行。
            let (仓, 解释器) = 假引擎仓(样例通用目录);
            let 项 = 引擎目录体检项(
                &解释器,
                仓.path(),
                &测试缝("aid", 图文在用的能力, true, &[]),
                Duration::from_secs(5),
            );
            assert_eq!(项.len(), 3, "{项:?}");
            assert_eq!(项[1].结论, "通过", "tree validate 声明了 run: true：{项:?}");
            assert_eq!(项[2].项, "aid 能力 · 图文编译");
            assert_eq!(项[2].结论, "不通过", "{项:?}");
            assert!(项[2].详情.contains("没声明 run 字段"), "{}", 项[2].详情);
            assert!(项[2].详情.contains("§2.12.7"), "{}", 项[2].详情);
        }

        #[test]
        fn 要信封的引擎声明不收体检也不放行() {
            // **说了不收就是缝断了**：报「不通过」，不是「提醒」。
            let 目录 = 样例通用目录.replace("\"run\": true", "\"run\": false");
            let (仓, 解释器) = 假引擎仓(&目录);
            let 项 = 引擎目录体检项(
                &解释器,
                仓.path(),
                &测试缝("aid", 图文在用的能力, true, &[]),
                Duration::from_secs(5),
            );
            assert_eq!(项[1].结论, "不通过", "{项:?}");
            assert!(
                项[1].详情.contains("不接受运行信封"),
                "{}",
                项[1].详情
            );
        }

        #[test]
        fn 平台要用的id不在目录里就是不通过() {
            // **缝对不上不是「跳过」**：体检说绿灯就是在拿没依据的话放行。
            let (仓, 解释器) = 假引擎仓(样例通用目录);
            let 项 = 引擎目录体检项(
                &解释器,
                仓.path(),
                &测试缝("aid", &["tree validate", "没有这能力"], false, &[]),
                Duration::from_secs(5),
            );
            assert_eq!(项.len(), 3, "{项:?}");
            assert_eq!(项[2].项, "aid 能力 · 没有这能力");
            assert_eq!(项[2].结论, "不通过");
            assert!(项[2].详情.contains("不在引擎的能力目录里"), "{}", 项[2].详情);
        }

        #[test]
        fn 目录读不出来就只有一行不通过() {
            let (仓, 解释器) = 假引擎仓("不是 JSON");
            let 项 = 引擎目录体检项(
                &解释器,
                仓.path(),
                &测试缝("aid", 图文在用的能力, true, &[]),
                Duration::from_secs(5),
            );
            assert_eq!(项.len(), 1, "目录坏了就没有「逐条能力」可报：{项:?}");
            assert_eq!(项[0].结论, "不通过");
            assert!(项[0].详情.contains("读不出来"), "{}", 项[0].详情);
        }

        #[test]
        fn 入口不在的引擎目录体检项只有一行不通过() {
            let 仓 = tempfile::tempdir().expect("临时目录");
            let 项 = 引擎目录体检项(
                "python3",
                仓.path(),
                &测试缝("aid", 图文在用的能力, true, &[]),
                Duration::from_secs(5),
            );
            assert_eq!(项.len(), 1, "{项:?}");
            assert_eq!(项[0].结论, "不通过");
            assert!(项[0].详情.contains("统一入口"), "{}", 项[0].详情);
        }

        /// 带契约四格的样例目录（在用的两条声明了输入与产物）。
        const 样例带契约目录: &str = r#"{
          "capabilities": [
            {
              "id": "tree validate",
              "name": "母稿树闸门",
              "summary": "校验母稿树的层级结构与文档格式",
              "command": ["python3", "tools/validate-tree.py"],
              "cwd": ".",
              "path": "/某/aid/tools/validate-tree.py",
              "run": true,
              "inputs": [{"name": "母稿树"}],
              "outputs": [],
              "idempotency": "read-only",
              "approval": "none"
            },
            {
              "id": "units build",
              "name": "图文编译",
              "summary": "把母稿树编译成内容单元",
              "command": ["python3", "tools/build-content-units.py"],
              "cwd": ".",
              "path": "/某/aid/tools/build-content-units.py",
              "run": true,
              "inputs": [{"name": "母稿树"}],
              "outputs": [{"name": "内容单元", "kind": "directory"}],
              "idempotency": "overwrite",
              "approval": "none"
            },
            {
              "id": "schedule",
              "name": "发布调度",
              "summary": "调度层的命令行",
              "command": ["python3", "-m", "publishkit.cli"],
              "cwd": "publish",
              "path": "/某/aid/publish/publishkit",
              "run": false,
              "inputs": [],
              "outputs": [],
              "idempotency": "once",
              "approval": "external"
            }
          ]
        }"#;

        #[test]
        fn 目录声明对得上期望体检通过() {
            let (仓, 解释器) = 假引擎仓(样例带契约目录);
            let 项 = 引擎目录体检项(
                &解释器,
                仓.path(),
                &测试缝("aid", 图文在用的能力, true, 图文在用的契约),
                Duration::from_secs(5),
            );
            assert_eq!(项[1].结论, "通过", "{项:?}");
            assert_eq!(项[2].结论, "通过", "{项:?}");
            // 声明一起报出来：输入与产物是这条缝的形状。
            assert!(项[2].详情.contains("内容单元"), "{}", 项[2].详情);
        }

        #[test]
        fn 在用的输入对不上期望体检就不放行() {
            // 引擎改了输入名：通道拼的请求会被引擎用法错打回来——
            // 体检先红，别等跑到那儿才现身。
            let 目录 = 样例带契约目录.replace(
                "[{\"name\": \"母稿树\"}]",
                "[{\"name\": \"别的名\"}]",
            );
            let (仓, 解释器) = 假引擎仓(&目录);
            let 项 = 引擎目录体检项(
                &解释器,
                仓.path(),
                &测试缝("aid", 图文在用的能力, true, 图文在用的契约),
                Duration::from_secs(5),
            );
            assert_eq!(项[1].结论, "不通过", "{项:?}");
            assert!(项[1].详情.contains("输入对不上"), "{}", 项[1].详情);
            assert!(项[1].详情.contains("母稿树"), "{}", 项[1].详情);
        }

        #[test]
        fn 在用的产物缺声明体检就不放行() {
            // 引擎哪天不声明「内容单元」了：通道取产物取到空气——
            // 体检先红。
            let 目录 =
                样例带契约目录.replace("\"outputs\": [{\"name\": \"内容单元\", \"kind\": \"directory\"}]", "\"outputs\": []");
            let (仓, 解释器) = 假引擎仓(&目录);
            let 项 = 引擎目录体检项(
                &解释器,
                仓.path(),
                &测试缝("aid", 图文在用的能力, true, 图文在用的契约),
                Duration::from_secs(5),
            );
            assert_eq!(项[2].结论, "不通过", "{项:?}");
            assert!(项[2].详情.contains("产物缺声明"), "{}", 项[2].详情);
        }

        #[test]
        fn 在用的没声明审批体检就不放行() {
            // 治理规矩（信封只收审批 none）核不了就是没核——
            // 在用的能力连审批都没声明，等于旧版引擎，缝对不上。
            let 目录 = 样例带契约目录
                .replace("\"idempotency\": \"read-only\",\n              \"approval\": \"none\"", "\"idempotency\": \"read-only\"");
            let (仓, 解释器) = 假引擎仓(&目录);
            let 项 = 引擎目录体检项(
                &解释器,
                仓.path(),
                &测试缝("aid", 图文在用的能力, true, 图文在用的契约),
                Duration::from_secs(5),
            );
            assert_eq!(项[1].结论, "不通过", "{项:?}");
            assert!(项[1].详情.contains("没声明 approval"), "{}", 项[1].详情);
        }

        #[test]
        fn 信封能力标了要批准体检就不放行() {
            // **治理不变量长在数据上**（§2.12.7）：哪条能力标了接受信封
            // 又标了要人批准，引擎给机器留了「一条请求就发出去」的口子。
            // 这条不依赖「在用」——全表都要核。
            let 目录 = 样例带契约目录.replace(
                "\"run\": false,\n              \"inputs\": [],\n              \"outputs\": [],\n              \"idempotency\": \"once\",\n              \"approval\": \"external\"",
                "\"run\": true,\n              \"inputs\": [],\n              \"outputs\": [],\n              \"idempotency\": \"once\",\n              \"approval\": \"external\"",
            );
            let (仓, 解释器) = 假引擎仓(&目录);
            let 项 = 引擎目录体检项(
                &解释器,
                仓.path(),
                // 在用的传空：这条考的是全表不变量，不是逐条核对。
                &测试缝("aid", &[], false, &[]),
                Duration::from_secs(5),
            );
            assert_eq!(项.len(), 2, "目录一行 + schedule 一行不变量：{项:?}");
            assert_eq!(项[0].项, "aid 能力 · 发布调度", "{项:?}");
            assert_eq!(项[0].结论, "不通过", "{项:?}");
            assert!(项[0].详情.contains("信封只收"), "{}", 项[0].详情);
        }

        /// 造一个假 aiv 仓：入口在 `bin/aiv`、假解释器答 `top runs --json`。
        fn 假aiv仓(json: &str) -> (tempfile::TempDir, String) {
            let 仓 = tempfile::tempdir().expect("临时目录");
            std::fs::create_dir_all(仓.path().join("bin")).expect("建 bin");
            std::fs::write(仓.path().join("bin").join("aiv"), "# 假入口\n").expect("写入口");
            let 解释器 = 假解释器(
                仓.path(),
                &format!(
                    "case \"$*\" in *top*runs*--json*) printf '%s' '{}' ;; *) exit 0 ;; esac",
                    json.replace('\n', " ")
                ),
            );
            (仓, 解释器.to_str().unwrap().to_string())
        }

        /// aiv 运行目录的样例（derive 与 persona check 各一条）。
        const 样例运行目录: &str = r#"{
          "runs": [
            {
              "capability": "derive",
              "inputs": [{"name": "骨架"}],
              "params": ["tier"],
              "outputs": [
                {"name": "口播稿", "kind": "file"},
                {"name": "契约", "kind": "file"}
              ],
              "idempotency": "overwrite",
              "approval": "none"
            },
            {
              "capability": "persona check",
              "inputs": [],
              "params": ["ep"],
              "outputs": [],
              "idempotency": "read-only",
              "approval": "none"
            }
          ]
        }"#;

        #[test]
        fn aiv运行目录解析与体检对得上() {
            let (仓, 解释器) = 假aiv仓(样例运行目录);
            let 能力们 = 解析aiv运行目录(样例运行目录).expect("样例要能读");
            assert_eq!(能力们.len(), 2);
            let derive = &能力们[0];
            assert_eq!(derive.输入, vec!["骨架"]);
            assert_eq!(derive.参数, vec!["tier"]);
            assert_eq!(derive.产出.len(), 2);
            assert_eq!(derive.审批.as_deref(), Some("none"));

            let 项 = aiv运行目录体检项(解释器.as_str(), 仓.path(), Duration::from_secs(5));
            assert_eq!(项.len(), 3, "目录一行 + 两条在用的：{项:?}");
            assert_eq!(项[0].项, "aiv 运行目录");
            assert_eq!(项[0].结论, "通过");
            assert_eq!(项[1].项, "aiv 运行 · derive");
            assert_eq!(项[1].结论, "通过", "{项:?}");
            assert!(项[1].详情.contains("口播稿"), "{}", 项[1].详情);
            assert_eq!(项[2].项, "aiv 运行 · persona check");
            assert_eq!(项[2].结论, "通过", "{项:?}");
        }

        #[test]
        fn aiv运行目录的声明漂了体检就红() {
            // **aiv 的「要信封」升级**（§2.12.2 留的口子）：引擎改了
            // 输入名 / 参数格 / 产物名 / 审批，体检当场红——不用等
            // 成片通道跑到那儿。
            let 目录 = 样例运行目录.replace("[{\"name\": \"骨架\"}]", "[{\"name\": \"别的\"}]");
            let (仓, 解释器) = 假aiv仓(&目录);
            let 项 = aiv运行目录体检项(解释器.as_str(), 仓.path(), Duration::from_secs(5));
            let derive = 项.iter().find(|项| 项.项 == "aiv 运行 · derive").expect("有 derive");
            assert_eq!(derive.结论, "不通过", "{}", derive.详情);
            assert!(derive.详情.contains("输入对不上"), "{}", derive.详情);
        }

        #[test]
        fn aiv运行目录解析严进() {
            // 词汇不在词表里、缺 runs、重名——都是声明不合规。
            for (坏, 那句) in [
                (
                    样例运行目录.replace("\"read-only\"", "\"随便写的\""),
                    "不在词表里",
                ),
                ("{\"别的\": []}".to_string(), "缺 runs"),
                (
                    样例运行目录
                        .replace("persona check", "derive")
                        .replace("ep", "tier"),
                    "出现了两次",
                ),
                (
                    样例运行目录.replace("[{\"name\": \"骨架\"}]", "[{\"别的\": 1}]"),
                    "缺 name",
                ),
            ] {
                let 错 = 解析aiv运行目录(&坏).expect_err("坏的样例要红");
                assert!(错.contains(那句), "{那句}：{错}");
            }
        }

        #[test]
        fn aiv运行目录没在表里体检就红() {
            let 目录 = 样例运行目录.replace("\"capability\": \"derive\"", "\"capability\": \"别的\"");
            let (仓, 解释器) = 假aiv仓(&目录);
            let 项 = aiv运行目录体检项(解释器.as_str(), 仓.path(), Duration::from_secs(5));
            let derive = 项.iter().find(|项| 项.项 == "aiv 运行 · derive").expect("有 derive");
            assert_eq!(derive.结论, "不通过", "{}", derive.详情);
            assert!(derive.详情.contains("不在 aiv 的运行目录里"), "{}", derive.详情);
        }

        /// 造一个会应答信封的假解释器：看到 `--result` 就把给定的
        /// 结果 JSON 写过去，最后按给定码退出。
        fn 假信封解释器(根: &Path, 结果json: &str, 退出码: i32) -> PathBuf {
            假解释器(
                根,
                &format!(
                    "prev=\"\"\n\
                     for a in \"$@\"; do\n\
                     \x20 if [ \"$prev\" = \"--result\" ]; then printf '%s' '{结果json}' > \"$a\"; fi\n\
                     \x20 prev=\"$a\"\n\
                     done\n\
                     exit {退出码}",
                    结果json = 结果json,
                    退出码 = 退出码
                ),
            )
        }

        #[test]
        fn 信封空转应答了就通过() {
            let 仓 = tempfile::tempdir().expect("临时目录");
            let 解释器 = 假信封解释器(
                仓.path(),
                r#"{"schema":"engine.result/1","engine":"aid","capability":"units build","status":"usage","exit_code":1,"artifacts":[],"diagnostics":["不认这份请求"]}"#,
                1,
            );
            let 项 = 信封空转体检项(
                解释器.to_str().unwrap(),
                仓.path(),
                Duration::from_secs(5),
                "aid 运行信封",
                信封参数,
            );
            assert_eq!(项.项, "aid 运行信封");
            assert_eq!(项.结论, "通过", "{}", 项.详情);
            assert!(项.详情.contains("usage"), "{}", 项.详情);
        }

        #[test]
        fn 信封空转没交结果就不通过() {
            // **退了非 0 也没交结果**：规矩是「坏请求也交一份」，
            // 没交就是规矩没了。
            let 仓 = tempfile::tempdir().expect("临时目录");
            let 解释器 = 假解释器(仓.path(), "exit 1");
            let 项 = 信封空转体检项(
                解释器.to_str().unwrap(),
                仓.path(),
                Duration::from_secs(5),
                "aid 运行信封",
                信封参数,
            );
            assert_eq!(项.结论, "不通过", "{}", 项.详情);
            assert!(项.详情.contains("没交结果"), "{}", 项.详情);
        }

        #[test]
        fn 信封空转的规矩变了就不通过() {
            // 退 0 交 ok——那是真跑通的样子，不是坏请求该得的答案。
            let 仓 = tempfile::tempdir().expect("临时目录");
            let 解释器 = 假信封解释器(
                仓.path(),
                r#"{"schema":"engine.result/1","engine":"aid","capability":"units build","status":"ok","exit_code":0,"artifacts":[],"diagnostics":[]}"#,
                0,
            );
            let 项 = 信封空转体检项(
                解释器.to_str().unwrap(),
                仓.path(),
                Duration::from_secs(5),
                "aid 运行信封",
                信封参数,
            );
            assert_eq!(项.结论, "不通过", "{}", 项.详情);
            assert!(项.详情.contains("规矩变了"), "{}", 项.详情);
        }

        #[test]
        fn 信封空转超时是未知() {
            // **说不准不得当通过**：探针挂住了是未知，不是不通过。
            let 仓 = tempfile::tempdir().expect("临时目录");
            let 解释器 = 假解释器(仓.path(), "sleep 5");
            let 项 = 信封空转体检项(
                解释器.to_str().unwrap(),
                仓.path(),
                Duration::from_millis(400),
                "aid 运行信封",
                信封参数,
            );
            assert_eq!(项.结论, "未知", "{}", 项.详情);
        }

        #[test]
        fn 体检项把目录与每个平台的结论都报出来() {
            let 仓 = 假仓(&["bilibili", "channels"]);
            let 解释器 = 假解释器(
                仓.path(),
                &format!(
                    "case \"$*\" in *--json*) printf '%s' '{}' ;; *) exit 0 ;; esac",
                    样例目录.replace('\n', " ")
                ),
            );
            let 项 = 体检项(解释器.to_str().unwrap(), 仓.path(), Duration::from_secs(5));
            assert_eq!(项.len(), 3, "目录一项 + 两个平台各一项：{项:?}");
            assert_eq!(项[0].项, "aiv 能力目录");
            assert_eq!(项[0].结论, "通过");
            assert!(项[0].详情.contains("哔哩哔哩"), "{}", 项[0].详情);
            assert_eq!(项[1].项, "aiv 适配 · 哔哩哔哩");
            assert_eq!(项[1].结论, "通过");
            // 适配那一项要把声明一起报出来（档位、发布、声明文件）。
            assert!(项[1].详情.contains("short / mid / full"), "{}", 项[1].详情);
            assert!(项[1].详情.contains("不能直接发表"), "{}", 项[1].详情);
            assert!(
                项[1].详情.contains("aiv/platform/bilibili/capability.toml"),
                "{}",
                项[1].详情
            );
        }
    }
}
