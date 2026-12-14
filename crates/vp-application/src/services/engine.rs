//! 引擎的获取与体检。
//!
//! 三个引擎仓（aim / aid / aiv）**在平台外面**——安装包里没有它们，
//! 路径靠「界面配置 → 环境变量」两档解析（方案
//! `docs/superpowers/specs/2026-12-05-引擎分发与体检-design.md` §5.1）。
//!
//! **两档的顺序是有讲究的**：界面配置在前。用户在应用里手填的路径是
//! 他明确表达的意图，环境变量是给没有界面的人（CI、脚本）留的口子。
//! 环境变量仍然认，是为了让老用户那套 `VP_AIM_DIR` 的口径不变。
//!
//! **体检只读**：跑探针、读仓、比对版本。不装东西、不改用户的引擎目录、
//! 不写用户的引擎仓。每一项结论都要有真实依据——跑不出来就说跑不出来，
//! 不许拿「应该可以」充数（`docs/kernel.md` §9.1）。

use std::path::{Path, PathBuf};
use std::time::Duration;

use vp_domain::ports::{RepositoryError, SettingsRepository};
use vp_domain::settings::{CapabilityConfig, SettingsError};

use super::channels::aiv::aiv入口;
use super::channels::aid::闸门脚本;
use super::channels::{子进程结果, 引擎路径, 缺档解释器};
use crate::services::creation::identity_export::体检脚本;

/// 引擎配置存在哪项能力配置里。
///
/// **用能力配置而不是新开一张表**：引擎路径就是一组键值对，
/// `capability_configs.config` 本来就是干这个的
/// （`docs/kernel.md` §6.1 F 组）。
pub const 引擎能力名: &str = "engine";

/// 体检跑子进程的时间上限。
///
/// **短**：体检是给用户看的一行一行结论，不是长任务。
/// 解释器探针正常是毫秒级的，20 秒足够慢机器上跑完一次 import。
const 体检时限: Duration = Duration::from_secs(20);

/// 产品核对过的引擎仓：名字、仓库地址、提交号。
///
/// **只钉核对过的**：没核对过的仓不钉——钉一个没核对过的号，体检就会
/// 拿它当标准，那是在拿没依据的话当依据（`docs/kernel.md` §9.1）。
///
/// **这三个号是对着真引擎核过的**（`docs/kernel.md` §2.12.6）：
/// 跨仓契约用例拿真的三个仓跑过一遍，四条缝都通。
/// 换句话说：这三个号不是「听说能用」，是「核过」。
///
/// **写全 40 位**：流水线的 `git checkout` 与这里的值要逐字对得上，
/// 短号在仓库变大以后可能撞号（撞了 git 会报错，不会默默 checkout 错——
/// 但那也是一次白跑）。体检那边比的是前缀，两边对得上。
///
/// **地址与提交号是一对**：地址是「哪个仓」，提交号是「那个仓的哪一版」。
/// 换地址就是换了仓，换了仓就得重钉提交号、重跑一遍跨仓契约
/// （`docs/kernel.md` §2.12.3）。
///
/// **地址也在这儿，不在别处**：体检报「你手上是这一版、产品核对过的是那一版」
/// 时要把地址一起报出来——**用户得知道去哪儿拿那一版**。
/// 只给一个提交号，用户满世界找那个仓也不知道是哪一个。
/// 这张表的出处是 `docs/kernel.md` §2.12.3，守卫盯着代码、规范、流水线
/// 与用户手册说的都是同一个地址。
pub const 核对过的仓: &[(&str, &str, &str)] = &[
    (
        "aim",
        "https://github.com/growduai/aim.git",
        "c619dade1e6f7c53f9af60a23dddcc085fb75a7e",
    ),
    (
        "aid",
        "https://github.com/growduai/aid.git",
        "eff80a40bec1a5676034207a40d15872378682b8",
    ),
    (
        "aiv",
        "https://github.com/growduai/aiv.git",
        "691aafde93b22cd66188c778b81457c91879daa6",
    ),
];

/// 四个路径各自的环境变量名。
pub const 环境变量名: &[(&str, &str)] = &[
    ("aim", "VP_AIM_DIR"),
    ("aid", "VP_AID_DIR"),
    ("aiv", "VP_AIV_DIR"),
    ("python", "VP_PYTHON"),
];

/// 引擎服务错误。
#[derive(Debug, thiserror::Error)]
pub enum 引擎错误 {
    /// 仓储操作失败。
    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    /// 配置不合法。
    #[error("配置不合法：{0}")]
    Invalid(#[from] SettingsError),
}

/// 引擎配置：三个仓的路径与解释器的路径。
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct 引擎配置 {
    /// aim 仓：身份契约与形象素材。
    pub aim: String,
    /// aid 仓：图文编译。
    pub aid: String,
    /// aiv 仓：出片流水线。
    pub aiv: String,
    /// 跑引擎脚本的解释器。
    pub python: String,
}

impl 引擎配置 {
    /// 从能力配置里读出引擎配置。
    pub fn 从能力配置(配置: &CapabilityConfig) -> Self {
        Self {
            aim: 配置.文本("aim").unwrap_or_default().to_string(),
            aid: 配置.文本("aid").unwrap_or_default().to_string(),
            aiv: 配置.文本("aiv").unwrap_or_default().to_string(),
            python: 配置.文本("python").unwrap_or_default().to_string(),
        }
    }

    /// 把引擎配置写进能力配置。
    pub fn 写进(&self, 配置: &mut CapabilityConfig) {
        for (键, 值) in [
            ("aim", &self.aim),
            ("aid", &self.aid),
            ("aiv", &self.aiv),
            ("python", &self.python),
        ] {
            配置.设文本(键, 值);
        }
    }
}

/// 读环境变量的口子。
///
/// **做成 trait 是为了能测**：体检要验证「界面配的优先于环境变量」，
/// 而真实环境变量在并行跑的测试里改不得（会互相踩）。
pub trait 环境读取 {
    /// 读一个环境变量。没设或设成空串都当没设。
    fn 读(&self, 键: &str) -> Option<String>;
}

/// 真实环境。
pub struct 系统环境;

impl 环境读取 for 系统环境 {
    fn 读(&self, 键: &str) -> Option<String> {
        std::env::var(键)
            .ok()
            .filter(|值| !值.trim().is_empty())
    }
}

/// 一个路径从哪来、现在生效的是哪个。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct 路径来源 {
    /// 界面里配的值。
    pub 界面: String,
    /// 环境变量里的值。
    pub 环境: String,
    /// 实际生效的值。没配就是空串。
    pub 生效: String,
    /// 生效值来自哪儿：「界面配置」/「环境变量」/「缺省路径」/「未配」。
    pub 来自: String,
}

/// 引擎状态：四个路径各自的情况。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct 引擎状态 {
    pub aim: 路径来源,
    pub aid: 路径来源,
    pub aiv: 路径来源,
    pub python: 路径来源,
}

/// 体检一项的结论。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct 体检项 {
    /// 这一项查的是什么。
    pub 项: String,
    /// 结论：「通过」/「不通过」/「提醒」。
    ///
    /// **分三档而不是两档**：版本对不上不等于装坏了，
    /// 把它算成「不通过」会让人以为流水线跑不了。
    pub 结论: String,
    /// 依据：跑了什么、退出码多少、看到什么。
    pub 详情: String,
}

impl 体检项 {
    /// 一项通过的结论。
    fn 通过(项: &str, 详情: impl Into<String>) -> Self {
        Self {
            项: 项.to_string(),
            结论: "通过".to_string(),
            详情: 详情.into(),
        }
    }

    /// 一项不通过的结论。
    fn 不通过(项: &str, 详情: impl Into<String>) -> Self {
        Self {
            项: 项.to_string(),
            结论: "不通过".to_string(),
            详情: 详情.into(),
        }
    }

    /// 一条提醒。
    fn 提醒(项: &str, 详情: impl Into<String>) -> Self {
        Self {
            项: 项.to_string(),
            结论: "提醒".to_string(),
            详情: 详情.into(),
        }
    }
}

/// 体检报告。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct 体检报告 {
    /// 逐项结论。
    pub 项: Vec<体检项>,
}

impl 体检报告 {
    /// 有没有不通过的项。
    pub fn 有不通过(&self) -> bool {
        self.项.iter().any(|项| 项.结论 == "不通过")
    }
}

/// 引擎服务：配置读写与体检。
pub struct 引擎服务<'a> {
    设置: &'a dyn SettingsRepository,
}

impl<'a> 引擎服务<'a> {
    /// 绑定配置仓储。
    pub fn new(设置: &'a dyn SettingsRepository) -> Self {
        Self { 设置 }
    }

    /// 读引擎配置。没配过就是全空。
    pub fn 读配置(&self) -> Result<引擎配置, 引擎错误> {
        let 能力 = self.读能力配置()?;
        Ok(引擎配置::从能力配置(&能力))
    }

    /// 存引擎配置。
    pub fn 存配置(&self, 配置: &引擎配置) -> Result<引擎配置, 引擎错误> {
        let mut 能力 = self.读能力配置()?;
        配置.写进(&mut 能力);
        self.设置.save_capability_config(&能力)?;
        Ok(配置.clone())
    }

    /// 读（或现造）那项能力配置。
    ///
    /// **没配过就现造一份空的，但先不落库**——读一下不该往库里塞东西
    /// （与设置服务 `能力配置` 同一路口径）。
    fn 读能力配置(&self) -> Result<CapabilityConfig, 引擎错误> {
        match self.设置.load_capability_config(引擎能力名)? {
            Some(配置) => Ok(配置),
            None => Ok(CapabilityConfig::new(引擎能力名, 引擎能力名)?),
        }
    }

    /// 算出生效的路径状态。
    ///
    /// **界面配置优先，环境变量兜底**（方案 §5.1）。
    /// 解释器多一档缺省路径——三个引擎仓的脚本要 3.7+，
    /// 而缺省路径**按平台给**：Linux 上是本机那一个，
    /// Windows 上从 PATH 里探一个（`channels::缺档解释器`）。
    pub fn 状态(&self, 配置: &引擎配置, 环境: &dyn 环境读取) -> 引擎状态 {
        引擎状态 {
            aim: 路径来源::算(&配置.aim, 环境, "VP_AIM_DIR", false),
            aid: 路径来源::算(&配置.aid, 环境, "VP_AID_DIR", false),
            aiv: 路径来源::算(&配置.aiv, 环境, "VP_AIV_DIR", false),
            python: 路径来源::算(&配置.python, 环境, "VP_PYTHON", true),
        }
    }


    /// 体检：解释器、依赖、三个仓、版本。
    pub fn 体检(&self, 配置: &引擎配置, 环境: &dyn 环境读取) -> 体检报告 {
        let 状态 = self.状态(配置, 环境);
        let mut 项: Vec<体检项> = Vec::new();

        // 解释器：版本够不够、能不能跑起来。
        let 解释器 = 状态.python.生效.clone();
        let 解释器可用 = if 解释器.trim().is_empty() {
            项.push(体检项::不通过("解释器", "没配解释器"));
            false
        } else {
            match 跑探针(&解释器, "import sys; print('%d.%d.%d' % sys.version_info[:3])") {
                Ok(结果) if 结果.退出码 == 0 => {
                    let 版本 = 结果.标准输出.trim().to_string();
                    if 版本.starts_with("3.") {
                        let 够 = 版本
                            .split('.')
                            .nth(1)
                            .and_then(|小版本| 小版本.parse::<u32>().ok())
                            .map(|小版本| 小版本 >= 7)
                            .unwrap_or(false);
                        if 够 {
                            项.push(体检项::通过("解释器", format!("{解释器}（Python {版本}）")));
                            true
                        } else {
                            项.push(体检项::不通过(
                                "解释器",
                                format!("{解释器} 是 Python {版本}，引擎脚本要 3.7 以上"),
                            ));
                            false
                        }
                    } else {
                        项.push(体检项::不通过(
                            "解释器",
                            format!("{解释器} 的版本看不出来是不是 3.7 以上"),
                        ));
                        false
                    }
                }
                Ok(结果) => {
                    项.push(体检项::不通过(
                        "解释器",
                        format!(
                            "{解释器} 不是 3.7 以上（{}）",
                            crate::services::channels::失败说明(&结果, crate::services::exit_code::通用含义)
                        ),
                    ));
                    false
                }
                Err(错) => {
                    项.push(体检项::不通过("解释器", format!("{解释器} 跑不起来：{错}")));
                    false
                }
            }
        };

        // 两个第三方依赖：aid 的校验脚本要 yaml，aiv 的 CLI 要 numpy。
        for (项名, 模块, 谁要) in [
            ("PyYAML", "yaml", "aid 的校验脚本要它"),
            ("numpy", "numpy", "aiv 的 CLI 要它"),
        ] {
            if !解释器可用 {
                项.push(体检项::不通过(
                    项名,
                    "解释器跑不起来，这一项没查",
                ));
                continue;
            }
            match 跑探针(&解释器, &format!("import {模块}")) {
                Ok(结果) if 结果.退出码 == 0 => {
                    项.push(体检项::通过(项名, format!("{解释器} 能 import {模块}")));
                }
                Ok(结果) => {
                    项.push(体检项::不通过(
                        项名,
                        format!(
                            "{解释器} import {模块} 失败（{}）：{谁要}",
                            crate::services::channels::失败说明(&结果, crate::services::exit_code::通用含义)
                        ),
                    ));
                }
                Err(错) => {
                    项.push(体检项::不通过(项名, format!("{解释器} 跑不起来：{错}")));
                }
            }
        }

        // 三个仓：目录在不在、关键入口在不在。
        // **入口路径从平台自己的那几处取**（`体检脚本` / `闸门脚本` /
        // `aiv入口`）——**这里再写一遍字面量，就是第二处出处**：
        // 引擎挪了入口，体检说「这个仓里没有那个入口」，
        // 而真正调它的那条路还在跑。
        for (仓名, 键) in [("aim 仓", "aim"), ("aid 仓", "aid"), ("aiv 仓", "aiv")] {
            let 路径 = 状态
                .按键(键)
                .生效
                .clone();
            if 路径.trim().is_empty() {
                项.push(体检项::不通过(仓名, "没配这个仓的路径"));
                continue;
            }
            let 目录 = Path::new(&路径);
            if !目录.is_dir() {
                项.push(体检项::不通过(仓名, format!("{路径} 不是个目录")));
                continue;
            }
            let 入口 = match 键 {
                "aim" => 体检脚本(目录),
                "aid" => 闸门脚本(目录),
                _ => aiv入口(目录),
            };
            if !入口.exists() {
                项.push(体检项::不通过(
                    仓名,
                    format!("{} 不在（不是那个仓，或版本不对）", 入口.display()),
                ));
                continue;
            }
            项.push(体检项::通过(仓名, format!("{路径}（{} 在）", 入口.display())));
        }

        // 版本：能读出提交号就报出来；钉了期望值的顺便比一比。
        for 仓名 in ["aim", "aid", "aiv"] {
            let 路径 = 状态.按键(仓名).生效.clone();
            if 路径.trim().is_empty() {
                项.push(体检项::提醒(
                    &format!("{仓名} 版本"),
                    "这个仓没配路径，版本没查",
                ));
                continue;
            }
            项.push(版本项(仓名, Path::new(&路径)));
        }

        // aiv 的能力目录与适配命令：问 aiv 自己声明了哪些平台、
        // 这些平台的适配命令能不能起来。
        //
        // **这一节按「解释器可用 + aiv 仓已配」才跑**（`docs/kernel.md`
        // §2.12.2）：解释器都起不来、仓都没配的时候，跑探针只是白跑，
        // 还会把「没配」报成「跑不出来」——两件事在界面上得分开说。
        // 解释器可用但依赖缺失时仍然要跑：`capabilities` 只读 TOML，
        // 不该依赖 numpy；真缺了也是「不通过」的真实结论。
        if 解释器可用 {
            let aiv路径 = 状态.aiv.生效.clone();
            if aiv路径.trim().is_empty() {
                项.push(体检项::提醒(
                    "aiv 能力目录",
                    "aiv 仓没配路径，能力目录没查",
                ));
            } else {
                let aiv仓 = PathBuf::from(&aiv路径);
                for 这一项 in super::engine_capabilities::体检项(
                    &解释器,
                    &aiv仓,
                    super::engine_capabilities::探测时限,
                ) {
                    项.push(这一项);
                }
                // **aiv 的信封空转探针**：与 aid / aim 同一条路——出片的
                // 只读检查（derive / persona check）已收进信封，体检先说清
                // 信封应不应答。信封收了哪些能力由适配表说，它的机器可读
                // 视图（`top runs --json`）是下面那条体检项。
                项.push(super::engine_capabilities::信封空转体检项(
                    &解释器,
                    &aiv仓,
                    super::engine_capabilities::探测时限,
                    "aiv 运行信封",
                    |请求, 结果| super::channels::aiv::出片信封参数(&aiv仓, 请求, 结果),
                ));
                // **aiv 的运行目录**（§2.12.2）：信封收哪些能力、各声明
                // 吃什么 / 收什么参数 / 交什么产物 / 审批——成片通道在用
                // 的两条得在表里、声明得对得上通道发的请求。
                for 这一项 in super::engine_capabilities::aiv运行目录体检项(
                    &解释器,
                    &aiv仓,
                    super::engine_capabilities::探测时限,
                ) {
                    项.push(这一项);
                }
            }

            // **aid 与 aim 走统一入口的能力目录**（§2.12.2）：
            // 跑 `<仓>/aid capabilities --json`（aim 同理）读引擎自己声明的目录，
            // 平台只探自己真会调的那几条——命令与运行目录都从目录取，
            // 平台不再自己维护一张「能力名 → 旧 CLI」的表。
            let aid路径 = 状态.aid.生效.clone();
            if aid路径.trim().is_empty() {
                项.push(体检项::提醒(
                    "aid 能力目录",
                    "aid 仓没配路径，能力目录没读",
                ));
            } else {
                // **图文编译通道走信封**（§2.12.7）：在用的能力得
                // 声明接受信封，说了不收（或没说）体检就不放行。
                for 这一项 in super::engine_capabilities::引擎目录体检项(
                    &解释器,
                    &PathBuf::from(&aid路径),
                    &super::engine_capabilities::图文目录缝,
                    super::engine_capabilities::探测时限,
                ) {
                    项.push(这一项);
                }
                // **信封空转探针**：递坏请求换 usage 结果——通道走的就是
                // 这条路，通道报错之前体检先说清信封应不应答。
                项.push(super::engine_capabilities::信封空转体检项(
                    &解释器,
                    &PathBuf::from(&aid路径),
                    super::engine_capabilities::探测时限,
                    "aid 运行信封",
                    super::channels::aid::信封参数,
                ));
            }
            let aim路径 = 状态.aim.生效.clone();
            if aim路径.trim().is_empty() {
                项.push(体检项::提醒(
                    "aim 能力目录",
                    "aim 仓没配路径，能力目录没读",
                ));
            } else {
                // **身份体检走信封**（§2.12.7）：在用的 doctor 得声明
                // 接受信封，说了不收（或没说）体检就不放行。
                for 这一项 in super::engine_capabilities::引擎目录体检项(
                    &解释器,
                    &PathBuf::from(&aim路径),
                    &super::engine_capabilities::形象目录缝,
                    super::engine_capabilities::探测时限,
                ) {
                    项.push(这一项);
                }
                // **aim 的信封空转探针**：与 aid 同一条路——身份体检
                // 走的就是信封，体检先说清信封应不应答。
                项.push(super::engine_capabilities::信封空转体检项(
                    &解释器,
                    &PathBuf::from(&aim路径),
                    super::engine_capabilities::探测时限,
                    "aim 运行信封",
                    super::creation::identity_export::形象信封参数,
                ));
            }
        }

        体检报告 { 项 }
    }
}

impl 引擎状态 {
    /// 按键取一个路径状态。
    pub fn 按键(&self, 键: &str) -> &路径来源 {
        match 键 {
            "aim" => &self.aim,
            "aid" => &self.aid,
            "aiv" => &self.aiv,
            "python" => &self.python,
            _ => &self.python,
        }
    }
}

impl 路径来源 {
    /// 算一个路径的来源与生效值。
    ///
    /// `有缺省` 为真时（只有解释器）多一档缺省路径。
    fn 算(界面: &str, 环境: &dyn 环境读取, 变量: &str, 有缺省: bool) -> Self {
        let 界面值 = 界面.trim().to_string();
        let 环境值 = 环境.读(变量).unwrap_or_default();
        let (生效, 来自) = if !界面值.is_empty() {
            (界面值.clone(), "界面配置")
        } else if !环境值.trim().is_empty() {
            (环境值.clone(), "环境变量")
        } else if 有缺省 {
            // **第三档按平台给**：Linux 上是那个固定路径，
            // Windows 上那个路径不存在——改成从 PATH 里探一个 3.7+ 的。
            // **探不到就是「没配」**：空串是「没配」，不是「配了个空的」。
            let 缺省值 = 缺档解释器();
            if 缺省值.is_empty() {
                (String::new(), "未配")
            } else {
                (缺省值, "缺省路径")
            }
        } else {
            (String::new(), "未配")
        };
        Self {
            界面: 界面值,
            环境: 环境值,
            生效,
            来自: 来自.to_string(),
        }
    }
}

/// 解析四个路径：三个仓与解释器。
///
/// **缺一个就报错，报错要指路**：只甩一个环境变量名，
/// 刚装上应用的人不知道该干什么（方案 §5.4）。
///
/// **解释器也在里头**：它跟三个仓一样是「从哪来」的问题——
/// 少了它，创作流根本起不来，报错要跟缺仓一个待遇。
pub fn 解析引擎(状态: &引擎状态) -> Result<引擎路径, String> {
    let aim = 解析单仓(状态, "aim")?;
    let aid = 解析单仓(状态, "aid")?;
    let aiv = 解析单仓(状态, "aiv")?;
    let 解释器 = {
        let 来源 = 状态.按键("python");
        if 来源.生效.trim().is_empty() {
            return Err(
                "没配解释器（去设置页的「引擎」那一节填；老用户也可以设 VP_PYTHON）".to_string(),
            );
        }
        来源.生效.clone()
    };
    Ok(引擎路径::new(aim, aid, aiv, 解释器))
}

/// 解析一个仓的路径（只要那一个仓）。
///
/// **为什么单列一个**：发到微信要的是 aid 仓（微信的限额声明在那儿），
/// 犯不着把 aiv 与解释器也一起要齐——那两样与发布无关。
/// **报错与 [`解析引擎`] 一样**：路径从哪来是同一件事，
/// 报错得指向同一个地方。
pub fn 解析单仓(状态: &引擎状态, 键: &str) -> Result<PathBuf, String> {
    let (仓名, 变量) = match 键 {
        "aim" => ("aim", "VP_AIM_DIR"),
        "aid" => ("aid", "VP_AID_DIR"),
        "aiv" => ("aiv", "VP_AIV_DIR"),
        _ => return Err(format!("没有这个仓：{键}")),
    };
    let 来源 = 状态.按键(键);
    if 来源.生效.trim().is_empty() {
        return Err(format!(
            "没配 {仓名} 仓的路径（去设置页的「引擎」那一节填；老用户也可以设 {变量}）"
        ));
    }
    Ok(PathBuf::from(&来源.生效))
}

/// 跑一个解释器探针。
fn 跑探针(解释器: &str, 代码: &str) -> Result<子进程结果, String> {
    let 目录 = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    crate::services::channels::跑python(解释器, &目录, &["-c", 代码], &[], 体检时限)
        .map_err(|错| 错.to_string())
}

/// 版本这一项的结论：读提交号、比一比。
///
/// **拆出来是为了能单测**：这一项要造一个「提交号对不上」的现场
/// （一个 `.git` 里写着别号的目录），不拆就得把整个引擎服务搭起来
/// 才能验一句话里有没有地址。
fn 版本项(仓名: &str, 目录: &Path) -> 体检项 {
    let 项 = format!("{仓名} 版本");
    let Some(本地) = 读提交号(目录) else {
        return 体检项::提醒(
            &项,
            format!("{} 不是 git 仓（或读不出提交号），版本没法核对", 目录.display()),
        );
    };
    let 钉的 = 核对过的仓
        .iter()
        .find(|(仓, _, _)| *仓 == 仓名)
        .map(|(_, 地址, 提交)| (*地址, *提交));
    match 钉的 {
        Some((地址, 期望)) if 提交号相同(&本地, 期望) => 体检项::通过(
            &项,
            format!("{本地}（与产品核对过的版本一致；那一版在 {地址}）"),
        ),
        Some((地址, 期望)) => 体检项::提醒(&项, 版本对不上的话(&本地, 期望, 地址)),
        None => 体检项::提醒(
            &项,
            format!("{本地}（产品没钉这个仓的版本，没法核对）"),
        ),
    }
}

/// 版本对不上时要说的话。
///
/// **把地址一起报出来**：只给一个提交号，用户不知道该去哪儿拿那一版——
/// 满世界找那个仓都不知道找的是哪一个。地址是「去哪儿拿」，
/// 提交号是「拿哪一版」，两样缺一样这句话就没法照着做。
fn 版本对不上的话(本地: &str, 期望: &str, 地址: &str) -> String {
    format!("你手上是 {本地}，产品核对过的是 {期望}（那一版在 {地址}）")
}

/// 读一个 git 仓的提交号。
///
/// **只读 `.git` 里的文件，不跑 git**：跑 git 得先装 git，
/// 而引擎仓不一定是 git 仓（用户可能直接拷了一份目录过去）。
///
/// **公开出来是为了让跨仓契约用例也用它**：读提交号这件事只有一处做法——
/// 体检与契约用例各写一遍，两边对 `.git` 的理解一旦不一样，
/// 契约就核在另一个版本上，缝断了也不红。
pub fn 读提交号(仓: &Path) -> Option<String> {
    let git = git目录(仓)?;
    let head = std::fs::read_to_string(git.join("HEAD")).ok()?;
    let head = head.trim();
    if let Some(引用) = head.strip_prefix("ref: ") {
        let 引用 = 引用.trim();
        if let Ok(内容) = std::fs::read_to_string(git.join(引用)) {
            return Some(内容.trim().to_string());
        }
        // 引用可能被打包进 packed-refs。
        let 打包 = std::fs::read_to_string(git.join("packed-refs")).ok()?;
        for 行 in 打包.lines() {
            let 行 = 行.trim();
            if 行.is_empty() || 行.starts_with('#') {
                continue;
            }
            let mut 段 = 行.split_whitespace();
            let (Some(提交), Some(名字)) = (段.next(), 段.next()) else {
                continue;
            };
            if 名字 == 引用 {
                return Some(提交.to_string());
            }
        }
        None
    } else if 看起来像提交号(head) {
        Some(head.to_string())
    } else {
        None
    }
}

/// 找 `.git` 目录。
///
/// **`.git` 可能是文件**：子模块与 worktree 里它是
/// `gitdir: ../.git/modules/xxx` 这样一个指路文件。
fn git目录(仓: &Path) -> Option<PathBuf> {
    let git = 仓.join(".git");
    if git.is_dir() {
        return Some(git);
    }
    if git.is_file() {
        let 文本 = std::fs::read_to_string(&git).ok()?;
        let 指向 = 文本.trim().strip_prefix("gitdir: ")?.trim();
        let 路径 = PathBuf::from(指向);
        return Some(if 路径.is_absolute() {
            路径
        } else {
            仓.join(路径)
        });
    }
    None
}

/// 看起来像提交号吗。
fn 看起来像提交号(文本: &str) -> bool {
    文本.len() >= 7 && 文本.chars().all(|字| 字.is_ascii_hexdigit())
}

/// 两个提交号是不是同一个。
///
/// **按前缀比**：产品钉的是短提交号（7 位），本地读出来的是全串。
fn 提交号相同(本地: &str, 期望: &str) -> bool {
    let 长度 = 本地.len().min(期望.len());
    本地[..长度].eq_ignore_ascii_case(&期望[..长度])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 假环境：按给的键值对回答。
    struct 假环境 {
        值: Vec<(String, String)>,
    }

    impl 环境读取 for 假环境 {
        fn 读(&self, 键: &str) -> Option<String> {
            self.值
                .iter()
                .find(|(名, _)| 名 == 键)
                .map(|(_, 值)| 值.clone())
        }
    }

    #[test]
    fn 界面配置优先于环境变量() {
        let 环境 = 假环境 {
            值: vec![("VP_AIM_DIR".to_string(), "/环境里的/aim".to_string())],
        };
        let 状态 = 引擎状态 {
            aim: 路径来源::算("/界面里的/aim", &环境, "VP_AIM_DIR", false),
            aid: 路径来源::算("", &环境, "VP_AID_DIR", false),
            aiv: 路径来源::算("", &环境, "VP_AIV_DIR", false),
            python: 路径来源::算("", &环境, "VP_PYTHON", true),
        };
        assert_eq!(状态.aim.生效, "/界面里的/aim");
        assert_eq!(状态.aim.来自, "界面配置");
        // 没配界面值的走环境变量。
        assert_eq!(状态.aid.生效, "");
        assert_eq!(状态.aid.来自, "未配");
    }

    #[test]
    fn 解释器没有界面值时用环境变量再退缺省() {
        let 环境 = 假环境 {
            值: vec![("VP_PYTHON".to_string(), "/环境里的/python".to_string())],
        };
        let 有环境 = 路径来源::算("", &环境, "VP_PYTHON", true);
        assert_eq!(有环境.生效, "/环境里的/python");
        assert_eq!(有环境.来自, "环境变量");

        let 空环境 = 假环境 { 值: vec![] };
        let 没环境 = 路径来源::算("", &空环境, "VP_PYTHON", true);
        // **第三档按平台给**：这台机器上有那个固定路径就是它，
        // 没有就探 PATH 上的；一个都探不到就是「没配」。
        //
        // **不许写死那个路径**：CI 上没有这台机器的固定路径，
        // 写死了这条用例在流水线上真红（`docs/kernel.md` §2.9.1）。
        if 没环境.生效.is_empty() {
            // 空串是「没配」，不是「配了个空的」。
            assert_eq!(没环境.来自, "未配");
            return;
        }
        assert_eq!(没环境.来自, "缺省路径");
        assert!(
            crate::services::channels::解释器够用(&没环境.生效),
            "探出来的解释器要真的能用：{}",
            没环境.生效
        );
    }

    #[test]
    fn 缺一个仓就报带指路的错() {
        let 状态 = 引擎状态 {
            aim: 路径来源 {
                界面: "/有".to_string(),
                环境: String::new(),
                生效: "/有".to_string(),
                来自: "界面配置".to_string(),
            },
            aid: 路径来源 {
                界面: String::new(),
                环境: String::new(),
                生效: String::new(),
                来自: "未配".to_string(),
            },
            aiv: 路径来源 {
                界面: String::new(),
                环境: String::new(),
                生效: String::new(),
                来自: "未配".to_string(),
            },
            python: 路径来源 {
                界面: String::new(),
                环境: String::new(),
                生效: "python3".to_string(),
                来自: "缺省路径".to_string(),
            },
        };
        let 错 = 解析引擎(&状态).expect_err("缺仓要报错");
        assert!(错.contains("设置页"), "{错}");
        assert!(错.contains("VP_AID_DIR"), "{错}");
    }

    #[test]
    fn 没配解释器也要报错并指路() {
        let 状态 = 引擎状态 {
            aim: 路径来源 {
                界面: "/有".to_string(),
                环境: String::new(),
                生效: "/有".to_string(),
                来自: "界面配置".to_string(),
            },
            aid: 路径来源 {
                界面: "/有".to_string(),
                环境: String::new(),
                生效: "/有".to_string(),
                来自: "界面配置".to_string(),
            },
            aiv: 路径来源 {
                界面: "/有".to_string(),
                环境: String::new(),
                生效: "/有".to_string(),
                来自: "界面配置".to_string(),
            },
            python: 路径来源 {
                界面: String::new(),
                环境: String::new(),
                生效: String::new(),
                来自: "未配".to_string(),
            },
        };
        let 错 = 解析引擎(&状态).expect_err("没解释器也要报错");
        assert!(错.contains("设置页"), "{错}");
        assert!(错.contains("VP_PYTHON"), "{错}");
    }

    #[test]
    fn 提交号按前缀比() {
        assert!(提交号相同("ba5e63fabc1234", "ba5e63f"));
        assert!(提交号相同("ba5e63f", "ba5e63fabc1234"));
        assert!(!提交号相同("895c044abc", "ba5e63f"));
    }

    /// 造一个提交号是 `提交号` 的假 git 仓。
    ///
    /// **手写 `.git` 而不用真 git**：体检那边**不跑 git**
    /// （引擎仓可能只是一份拷过去的目录），这里要跟体检读的是同一套文件。
    fn 假git仓(根: &Path, 提交号: &str) -> PathBuf {
        let 仓 = 根.join("仓");
        let git = 仓.join(".git");
        std::fs::create_dir_all(git.join("refs").join("heads")).expect("建 .git");
        std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").expect("写 HEAD");
        std::fs::write(git.join("refs").join("heads").join("main"), format!("{提交号}\n"))
            .expect("写提交号");
        仓
    }

    #[test]
    fn 钉住的仓都有地址和提交号() {
        assert_eq!(核对过的仓.len(), 3, "本仓只钉这三个引擎仓");
        let mut 地址们: Vec<&str> = Vec::new();
        for (仓名, 地址, 提交) in 核对过的仓 {
            assert!(
                地址.starts_with("https://github.com/"),
                "{仓名} 的地址要能直接 clone：{地址}"
            );
            assert!(
                地址.ends_with(".git"),
                "{仓名} 的地址要写全（含 .git）：{地址}"
            );
            assert_eq!(提交.len(), 40, "{仓名} 的提交号要写全 40 位");
            assert!(
                提交.chars().all(|字| 字.is_ascii_hexdigit()),
                "{仓名} 的提交号不是十六进制：{提交}"
            );
            地址们.push(地址);
        }
        地址们.sort_unstable();
        let 头 = 地址们.len();
        地址们.dedup();
        assert_eq!(地址们.len(), 头, "三个仓的地址不能重——重了就是抄错了一个");
    }

    #[test]
    fn 版本对不上要报出该去哪儿拿那一版() {
        let 目录 = tempfile::tempdir().expect("临时目录");
        let 别的号 = "0123456789abcdef0123456789abcdef01234567";
        let 仓 = 假git仓(目录.path(), 别的号);

        let 项 = 版本项("aim", &仓);
        // **版本对不上是提醒不是不通过**：算成不通过会让人以为流水线跑不了。
        assert_eq!(项.结论, "提醒", "版本对不上不该是不通过");
        assert!(项.详情.contains(别的号), "要报出手上这一版：{}", 项.详情);
        // **钉住的值从表里取，不在这儿抄一份**：抄一份的话，表重钉了这条用例
        // 还绿着——它核的是「报的是不是表里那个」，不是「报的是不是某个字面量」。
        let (_, 地址, 提交) = 核对过的仓[0];
        assert!(
            项.详情.contains(提交),
            "要报出核对过的那一版：{}",
            项.详情
        );
        // **地址是这句里最要紧的一段**：用户得知道去哪儿拿那一版。
        assert!(项.详情.contains(地址), "要报出该去哪儿拿那一版：{}", 项.详情);
    }

    #[test]
    fn 版本对上了也报出那一版的地址() {
        let 目录 = tempfile::tempdir().expect("临时目录");
        let (_, 地址, 提交) = 核对过的仓[0];
        let 仓 = 假git仓(目录.path(), 提交);

        let 项 = 版本项("aim", &仓);
        assert_eq!(项.结论, "通过", "提交号一样就该通过");
        assert!(
            项.详情.contains(地址),
            "通过也要说清这一版在哪儿：{}",
            项.详情
        );
    }

    #[test]
    fn 不是git仓就说读不出版本() {
        let 目录 = tempfile::tempdir().expect("临时目录");
        let 仓 = 目录.path().join("不是仓");
        std::fs::create_dir_all(&仓).expect("建目录");

        let 项 = 版本项("aim", &仓);
        assert_eq!(项.结论, "提醒", "读不出提交号是提醒不是不通过");
        assert!(
            项.详情.contains("不是 git 仓"),
            "要说清是读不出提交号：{}",
            项.详情
        );
    }
}
