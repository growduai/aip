//! 成片通道：母稿 → 骨架 → 配音 → 分镜 → 渲染 → 合成。
//!
//! **这是三步流水线的第 3 步**：平台把母稿变成一条片子。
//! 中间五道活儿（派生、人格体检、配音、分镜、渲染合成）**一半在 aiv 里、
//! 一半在平台里**：配音平台自己做（音色是平台的人设资产，
//! 走的是平台的 TTS 适配器）。**派生与人格体检走运行信封**（§2.12.7），
//! 对齐与渲染合成仍直调 aiv 的 CLI——那两道有配音花钱、又是长活，
//! 保持显式命令加人工批准的形状（kernel §2.12.7 的裁定）。
//!
//! **平台与 aiv 的缝是两个环境变量**（设计的 §5.3）：
//! `AIK_DOCS` 指 `<作品目录>/docs`、`AIM_MODEL` 指 `<作品目录>/model.json`——
//! **调 aiv 的每一条命令都要带**，少一条不是「aiv 报错」，
//! 是「aiv 悄悄读错」或「aiv 连启动都做不到」。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use vp_domain::creation::episode::期路径;
use vp_domain::creation::identity::身份契约;
use vp_executor_runtime::{执行通道, 通道错误};
use vp_provider::adapter::ModelAdapter;
use vp_provider::tts::{TtsAdapter, 配音请求};

use super::{失败说明, 子进程结果, 单行json, 引擎路径, 解析历史, 跑python};
use crate::services::creation::identity_export::{
    导出结果, 导出错误, 导出错误文案, 身份来源, 身份导出器,
};
use crate::services::creation::skeleton_writer::骨架生成器;
use crate::services::envelope::{信封请求版本, 信封结果, 解信封结果};
use crate::services::episode_shape::{核档位, 读期目录形状};
use crate::services::engine::读提交号;
use crate::services::exit_code::{aiv检查含义, 契约层含义, 通用含义};
use crate::services::layout::{期目录路径, 身份契约路径, 母稿树路径};
use crate::services::skeleton_shape::{核骨架形状, 读骨架形状};

/// 成片通道的时限。
///
/// **渲染那几步是最慢的**：一条片子跑几分钟是常事。
/// 上限由人定（`docs/kernel.md` §2.9.1），通道自己不往外放宽。
const 时限: Duration = Duration::from_secs(30 * 60);

/// 平台与 aiv 的那两条缝。
///
/// 成片通道调 aiv 的**每一条**命令都要带这两条——
///
/// - **不设 `AIK_DOCS`** → aiv 读的是它自己仓旁边的 `../aik/docs`
///   （取值顺序：`AIK_DOCS` > 仓根 `aik.toml` 的 `[aik].docs` > `../aik/docs`）。
///   本机那个目录**不存在**（derive 报「母稿树指不到」）；
///   **别的机器上它存在 → 解析到另一棵树，静默读错**。
/// - **不设 `AIM_MODEL`** → `pyv/cli.py` 的 `main()` **开头就 `from pyv import bgm`**，
///   `bgm` 模块级读配置 → 找 `model.json` → 读不到就抛 `ModelError`。
///   也就是说 **`AIM_MODEL` 不设，aiv 的 CLI 连启动都做不到**。
///
/// **一条都不许少**：少一条不是「aiv 报错」，是「aiv 悄悄读错」或「aiv 起不来」。
pub fn aiv环境(作品目录: &Path) -> Vec<(&'static str, PathBuf)> {
    vec![
        ("AIK_DOCS", 母稿树路径(作品目录)),
        ("AIM_MODEL", 身份契约路径(作品目录)),
    ]
}

/// aiv 的流水线目录：`<aiv仓>/video/pipeline`。
///
/// **工作目录一律是它**：`python -m pyv.cli` 要那个 cwd
/// （`pyv` 包在那儿），而且 `pyv/__init__.py` 会自己把契约层挂进 `sys.path`。
///
/// **参数形状是缝的一部分**（`docs/kernel.md` §2.12.6）：工作目录写错、
/// 模块名改了，平台这边什么都不会红——所以收在这里，
/// 跨仓契约用例也调它。
pub fn aiv流水线(aiv仓: &Path) -> PathBuf {
    aiv仓.join("video").join("pipeline")
}

/// aiv 的 CLI 入口文件：`<aiv仓>/video/pipeline/pyv/cli.py`。
///
/// **与 `aiv流水线` 是同一处知识的两个面**：一个是工作目录，
/// 一个是那个目录里的入口文件。**不许各写一遍**——
/// 引擎挪了入口，平台这边要一起改。
pub fn aiv入口(aiv仓: &Path) -> PathBuf {
    aiv流水线(aiv仓).join("pyv").join("cli.py")
}

/// aiv 的门面入口：`<aiv仓>/bin/aiv`。
///
/// **引擎把 persona check 从 pyv.cli 挪进了顶层命令**（`aiv script
/// persona check`）：pyv.cli 那张子命令表里不再有人格体检。
/// 门面与流水线是**两个入口，各管各的子命令表**——调谁，
/// 由要跑的那一步说了算，不在这里二合一。
pub fn aiv门面(aiv仓: &Path) -> PathBuf {
    aiv仓.join("bin").join("aiv")
}

/// 跑一次出片信封的参数：aiv 统一入口 + `run` + 请求与结果两个文件。
///
/// **统一入口用门面那一个函数**（`aiv门面`）：入口挪了位置，
/// 体检探针与将来的通道迁移要一起红，不能一个知道一个不知道。
/// cwd 是 aiv 仓根（`跑python` 的目录参数）——坏请求的应答不需要
/// 期根环境变量，探针不用带账。
pub fn 出片信封参数(aiv仓: &Path, 请求文件: &Path, 结果文件: &Path) -> Vec<String> {
    vec![
        aiv门面(aiv仓).to_string_lossy().into_owned(),
        "run".to_string(),
        "--request".to_string(),
        请求文件.to_string_lossy().into_owned(),
        "--result".to_string(),
        结果文件.to_string_lossy().into_owned(),
    ]
}

/// 期根环境变量的键。
///
/// **键名是缝的一部分**：引擎的坐标模块认这个名字
/// （`script/coord.py` 的 `EPISODES_DIR` 认 `AIV_EPISODES`）——
/// 平台的期目录住自己的数据目录（`layout::期目录路径`），
/// 靠它指给引擎；引擎改了键名，平台这边什么都不会红，
/// 所以收在这里只此一处。
pub const 期根环境变量: &str = "AIV_EPISODES";

/// 派生能力的输入名——引擎按名字认输入（aiv 运行目录的 `inputs`
/// 声明），请求与体检的目录核对按同一份常量说话。
pub const 骨架输入名: &str = "骨架";
/// 派生能力的档位参数（aiv 运行目录的 `params` 格子）。
pub const 档位参数名: &str = "tier";
/// 人格体检的期号参数（aiv 运行目录的 `params` 格子）。
pub const 期号参数名: &str = "ep";
/// 派生产物：口播稿（引擎按名字声明产物，体检按它核对缝）。
pub const 口播稿产物名: &str = "口播稿";
/// 派生产物：分镜契约。
pub const 分镜契约产物名: &str = "契约";

/// 派生口播稿与视觉契约的运行信封请求（`engine.run/1`，§2.12.7）。
///
/// **params 是这一版的格子**：aiv 的能力带坐标参数（derive 的 `tier`），
/// 引擎的适配表认这些键，多了少了都用法错。
/// **通道与跨仓契约用例都从这里造请求**——两处各写一份，
/// aiv 改了格子就只有一处红，另一处还在装跑通。
pub fn 派生请求(骨架路径: &Path, 档位: &str, 档位目录: &Path) -> serde_json::Value {
    serde_json::json!({
        "schema": 信封请求版本,
        "engine": "aiv",
        "capability": "derive",
        "inputs": [{ "name": 骨架输入名, "path": 骨架路径.to_string_lossy() }],
        "params": { "tier": 档位 },
        "output_dir": 档位目录.to_string_lossy(),
    })
}

/// 人格体检的运行信封请求：persona check **认期号不认路径**。
pub fn 人格体检请求(期号: &str) -> serde_json::Value {
    serde_json::json!({
        "schema": 信封请求版本,
        "engine": "aiv",
        "capability": "persona check",
        "params": { 期号参数名: 期号 },
    })
}

/// 对齐分镜的子命令参数：音频 + 口播稿 → 分镜。
pub fn 对齐参数(
    音频路径: &Path,
    口播稿路径: &Path,
    分镜路径: &Path,
    分镜契约路径: &Path,
) -> Vec<String> {
    vec![
        "-m".to_string(),
        "pyv.cli".to_string(),
        "align".to_string(),
        "--audio".to_string(),
        音频路径.to_string_lossy().into_owned(),
        "--script".to_string(),
        口播稿路径.to_string_lossy().into_owned(),
        "--out".to_string(),
        分镜路径.to_string_lossy().into_owned(),
        "--scenes".to_string(),
        分镜契约路径.to_string_lossy().into_owned(),
    ]
}

/// 渲染片段的子命令参数。
///
/// **有立绘才传 `--character`**：aiv 遇到不存在的素材会退出码 1，
/// 整条片子就出不来（`立绘贴片` 说了算）。
pub fn 渲染参数(分镜路径: &Path, 片段目录: &Path, 贴片: Option<&Path>) -> Vec<String> {
    let mut 参数 = vec![
        "-m".to_string(),
        "pyv.cli".to_string(),
        "render".to_string(),
        "--storyboard".to_string(),
        分镜路径.to_string_lossy().into_owned(),
        "--out".to_string(),
        片段目录.to_string_lossy().into_owned(),
    ];
    if let Some(贴片) = 贴片 {
        参数.push("--character".to_string());
        参数.push(贴片.to_string_lossy().into_owned());
    }
    参数
}

/// 合成的子命令参数：分镜 + 片段 → 片子。
pub fn 合成参数(分镜路径: &Path, 片段目录: &Path, 片子路径: &Path) -> Vec<String> {
    vec![
        "-m".to_string(),
        "pyv.cli".to_string(),
        "compose".to_string(),
        "--storyboard".to_string(),
        分镜路径.to_string_lossy().into_owned(),
        "--build".to_string(),
        片段目录.to_string_lossy().into_owned(),
        "--out".to_string(),
        片子路径.to_string_lossy().into_owned(),
    ]
}

/// 立绘贴片：素材在就传 `--character`，不在就不传。
///
/// **不能瞎传**：aiv 的 `render --character` 遇到不存在的文件会**退出码 1**，
/// 整条片子就出不来。返回 `(参数值, 有没有贴片, 说明)`。
pub fn 立绘贴片(作品目录: &Path) -> (Option<PathBuf>, bool, String) {
    let 契约 = 身份契约路径(作品目录);
    let 路径 = std::fs::read_to_string(&契约)
        .ok()
        .and_then(|文本| serde_json::from_str::<serde_json::Value>(&文本).ok())
        .and_then(|值| {
            值.get("assets")
                .and_then(|资产| 资产.get("mascot"))
                .and_then(|贴片| 贴片.as_str())
                .map(str::to_string)
        });
    let Some(相对) = 路径 else {
        return (None, false, 未含贴片说明.to_string());
    };
    let 绝对 = 作品目录.join(&相对);
    if 绝对.is_file() {
        (Some(绝对), true, String::new())
    } else {
        (None, false, 未含贴片说明.to_string())
    }
}

/// 没有立绘时的那句说明。
///
/// **说实话，不装**：素材缺失是降级，不是错误——
/// 但界面上得写清楚「这一条片子没有形象贴片」。
const 未含贴片说明: &str = "未含形象贴片（视觉身份未就位）";

/// 成片通道：把一篇母稿变成一条片子。
pub struct 成片通道 {
    /// 三个引擎仓的路径（这一条只用 aiv）。
    引擎: 引擎路径,
    /// 作品目录：母稿树、契约、期目录都在它下面。
    作品目录: PathBuf,
    /// 音色供应方。**没配就没有**——这时这一条通道是「未启用」。
    音色: Option<Box<dyn TtsAdapter>>,
    /// 出骨架的模型。
    模型: Arc<dyn ModelAdapter>,
    /// 身份来源：跑 aiv 之前要导成 `model.json` 的那两样东西。
    身份: 身份来源,
}

impl 成片通道 {
    /// 造一个成片通道。
    pub fn new(
        引擎: 引擎路径,
        作品目录: PathBuf,
        音色: Option<Box<dyn TtsAdapter>>,
        模型: Arc<dyn ModelAdapter>,
        身份: 身份来源,
    ) -> Self {
        Self {
            引擎,
            作品目录,
            音色,
            模型,
            身份,
        }
    }

    /// 期目录的根：`<作品目录>/episodes/`。
    pub fn 期根(&self) -> PathBuf {
        期目录路径(&self.作品目录)
    }

    /// 跑一次 aiv 的运行信封（§2.12.7）：请求落盘 → 统一入口 → 读结果。
    ///
    /// **cwd 是仓根、环境是三条缝的并集**：derive 要 `AIK_DOCS`/`AIM_MODEL`
    /// （`aiv环境`），persona check 要 `AIV_EPISODES`（期根）——信封那条
    /// 命令在引擎内部自己派发，环境原样继承下去；三条都带，各能力各取。
    ///
    /// **`含义` 是这条能力的码口径**：derive 用契约层那份，
    /// persona check 用它自己那份——两套词汇不许混，
    /// 失败的话按调用方给的口径说人话。
    ///
    /// **引擎没交结果就是没交**：跑挂了按进程的账说，
    /// 跑成了也不许把「没交结果」当成功——结果信封是流程的唯一凭据。
    fn 跑信封(
        &self,
        请求: &serde_json::Value,
        含义: fn(i32) -> &'static str,
    ) -> Result<信封结果, 通道错误> {
        let 临时 =
            std::env::temp_dir().join(format!("vp-aiv-run-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&临时).map_err(|错| 通道错误::Failed {
            name: "成片".into(),
            reason: format!("信封的临时目录建不出来（{}）：{错}", 临时.display()),
        })?;
        let 结果 = 跑信封在(&临时, &self.引擎, &self.作品目录, 请求, 含义);
        // **错也要清**：失败路径上留一地临时文件，跑多了把临时目录堆满。
        let _ = std::fs::remove_dir_all(&临时);
        结果
    }

    /// 导出身份契约：跑 aiv 之前把 `model.json` 写出来。
    ///
    /// **aiv 的配音链路读的就是这份文件**（`AIM_MODEL` 指它）——
    /// 平台不写它，第 3 步根本起不来。
    ///
    /// **失败就当场说清缺哪几项**：硬缺项里真会缺的是 `voice.voice_id`
    /// （`schema` 与 `person` 是平台自己填的），所以文案把人指到
    /// 创作工坊页的「声音」那一栏。
    fn 导身份契约(&self) -> Result<导出结果, 通道错误> {
        let 导出器 = 身份导出器::new(self.作品目录.clone(), self.引擎.aim.clone())
            .带解释器(self.引擎.解释器.clone());
        导出器
            .导出身份(&self.身份)
            .map(|(_, 结果)| 结果)
            .map_err(|错| 通道错误::Failed {
                name: "成片".into(),
                reason: match &错 {
                    // **缺项就是「未启用（未配置音色）」**：配不了音，出不了片。
                    // 写盘失败不是这个毛病——那是别的问题，不许拿
                    // 「没配音色」去盖。
                    导出错误::契约读不了(_) => {
                        format!("未启用（未配置音色）：{}", 导出错误文案(&错))
                    }
                    _ => 导出错误文案(&错),
                },
            })
    }
}

impl 执行通道 for 成片通道 {
    fn 名称(&self) -> &str {
        "aiv.render"
    }

    fn 权限(&self) -> &[&str] {
        &["write", "execute"]
    }

    fn 需人工确认(&self) -> bool {
        false
    }

    fn 时限(&self) -> Duration {
        时限
    }

    fn 执行(&self, 输入: &str) -> Result<String, 通道错误> {
        // 一、**先查音色（不看输入）**。
        //    这一步是第一道：没配音色就不读母稿、不跑 aiv 的 derive——
        //    那几步下来是要花钱的（配音、渲染）。
        //    所以它排在解析输入之前：**连输入长什么样都不看就先拒绝**。
        let Some(音色) = self.音色.as_ref() else {
            return Err(通道错误::Failed {
                name: "成片".into(),
                reason: "未启用（未配置音色）".into(),
            });
        };
        // 二、**导出身份契约**（跑 aiv 之前）。
        //    aiv 的配音链路读的就是 `<作品目录>/model.json`（`AIM_MODEL`
        //    指它）——平台不写它，第 3 步根本起不来。
        //    **硬缺项当场说清缺哪几项**：缺的是音色，就指到
        //    创作工坊页的「声音」那一栏去配。
        let 导出 = self.导身份契约()?;
        // 三、**读回盘上那一份**：平台用的与 aiv 读的是同一个文件。
        //    落盘那份坏了就当场报错——用内存里那份蒙混过去，
        //    平台与引擎会按两套参数干活。
        let 契约 = 读身份契约(&self.作品目录).map_err(|理由| 通道错误::Failed {
            name: "成片".into(),
            reason: format!("身份契约读不出来：{理由}"),
        })?;
        let 音色id = 契约.voice.voice_id.trim().to_string();
        if 音色id.is_empty() {
            // **有供应方但契约里没有音色 id**，也是「未配置音色」。
            return Err(通道错误::Failed {
                name: "成片".into(),
                reason: "未启用（未配置音色）：身份契约里没有 voice.voice_id".into(),
            });
        }

        // 四、从上一步的输出里取母稿相对路径。
        //    **从后往前找带「doc」的那一行**：母稿是第 1 步写的，
        //    倒数第二行只是「刚好在那儿」，不是「保证在那儿」。
        let 历史 = 解析历史(输入)?;
        let doc = 历史
            .iter()
            .rev()
            .find_map(|值| 值.get("doc").and_then(|项| 项.as_str()))
            .ok_or_else(|| 通道错误::Failed {
                name: "成片".into(),
                reason: "上一步的输出里没有「doc」（母稿相对路径）这一项".into(),
            })?;

        // 五、算出期目录。
        let 期 = 期路径::从母稿(doc).map_err(|错| 通道错误::Failed {
            name: "成片".into(),
            reason: format!("母稿路径不在母稿树里：{错}"),
        })?;
        let 文档目录 = self.期根().join(期.文档目录());
        let 档位目录 = 文档目录.join(&期.档位);

        // 六、读 aiv 的期目录形状——期目录里那些文件叫什么，**aiv 说了算**
        //    （规则在 aiv 仓的 `rules/episode-shape.json`，平台不自己写死）。
        //    读不出来就当场停：按错名字找下去，用户只看到「成片失败」。
        let 形状 = 读期目录形状(&self.引擎.aiv).map_err(|理由| 通道错误::Failed {
            name: "成片".into(),
            reason: format!("aiv 的期目录形状读不出来：{理由}"),
        })?;

        // 六之二、**核档位**：平台第一版要做的那一档，aiv 认不认。
        //     档位的**词汇**是 aiv 的事实（规则文件的 `tiers`），
        //     平台要做**哪一档**是平台的事实（领域层的 `第一版档位`）——
        //     两个事实对不上，就在这里当场停。
        //     不然的话，平台把旧档位名当 `--tier` 递过去，
        //     aiv 报「档位不认识」（用法错，退出码 1），
        //     报错落在 aiv 那一头，用户只会去折腾 aiv——
        //     而真正要改的是平台这一边。
        if let Err(理由) = 核档位(&形状, &期.档位) {
            return Err(通道错误::Failed {
                name: "成片".into(),
                reason: format!("档位对不上：{理由}"),
            });
        }

        // 六之三、**核骨架形状**：aiv 认哪几个角色、哪几种画面，
        //     平台这边认的对不对得上。
        //     形状的**词汇**是 aiv 的事实（aiv 仓规则文件的
        //     `rules/skeleton-shape.json`），平台认哪几个是**平台的事实**
        //     （领域层那两份枚举）——两个事实对不上，就在这里当场停。
        //     不然的话，模型照着平台那份旧清单写出 aiv 不认的 role，
        //     那一段在「按 role 裁剪」的口径下从**三档里同时消失**，
        //     而页面上看不出少了东西——**静默降级**，没人会发现。
        let 骨架形状 = 读骨架形状(&self.引擎.aiv).map_err(|理由| 通道错误::Failed {
            name: "成片".into(),
            reason: format!("aiv 的骨架形状读不出来：{理由}"),
        })?;
        if let Err(理由) = 核骨架形状(&骨架形状) {
            return Err(通道错误::Failed {
                name: "成片".into(),
                reason: format!("骨架形状对不上：{理由}"),
            });
        }

        // 七、读母稿 → 出骨架 → 体检 → 落盘。
        let 母稿路径 = self.作品目录.join(doc);
        let 母稿 = std::fs::read_to_string(&母稿路径).map_err(|错| 通道错误::Failed {
            name: "成片".into(),
            reason: format!("母稿读不出来（{}）：{错}", 母稿路径.display()),
        })?;
        let 生成器 = 骨架生成器::new(self.模型.clone());
        let 骨架 = 生成器
            .生成(&母稿, doc, &期, &骨架形状)
            .map_err(|错| 通道错误::Failed {
                name: "成片".into(),
                reason: format!("骨架出不来：{err}", err = 错),
            })?;
        let 骨架路径 = 生成器
            .写盘(&骨架, &文档目录, &形状.骨架名)
            .map_err(|错| 通道错误::Failed {
                name: "成片".into(),
                reason: format!("骨架写不下去：{err}", err = 错),
            })?;

        // 八、跑 aiv 的子命令链。
        let 流水线 = aiv流水线(&self.引擎.aiv);
        let 环境 = aiv环境(&self.作品目录);
        let 借用: Vec<(&str, &Path)> = 环境.iter().map(|(键, 值)| (*键, 值.as_path())).collect();

        // 5.1 派生走信封（§2.12.7）：请求由 `派生请求` 造（形状只有一处），
        //     **口播稿与契约的路径从结果的 artifacts 取**——引擎声明、
        //     声明前验过存在，不再是平台按规则文件名自己拼
        //     （下面的配音/对齐/渲染用的就是这两条引擎给的路径）。
        //     失败时状态与诊断从结果里来，退出码仍按契约层那份解释。
        let 派生结果 = self.跑信封(&派生请求(&骨架路径, &期.档位, &档位目录), 契约层含义)?;
        if 派生结果.退出码 != 0 {
            // derive 的 ok 只认退出码 0（契约层一对一）——
            // 状态说 ok 码却不是 0，是引擎的信封坏了，照实说。
            return Err(通道错误::Failed {
                name: "成片".into(),
                reason: format!(
                    "信封自相矛盾：状态是 ok，退出码却是 {}（{}）",
                    派生结果.退出码,
                    契约层含义(派生结果.退出码)
                ),
            });
        }
        let 取产物 = |名字: &str| {
            派生结果.产物.iter().find(|产| 产.名字 == 名字).map(|产| 产.路径.clone()).ok_or_else(|| {
                通道错误::Failed {
                    name: "成片".into(),
                    reason: format!("派生说成了，但没声明{}——没有产物可往下走的成功不算成功", 名字),
                }
            })
        };
        let 口播稿路径 = 取产物(口播稿产物名)?;
        let 分镜契约路径 = 取产物(分镜契约产物名)?;

        // 5.2 人格体检走信封：**结论是产出不是失败**——
        //     有硬约束违规（码 1）→ 状态 ok、逐条结论在 report 里；
        //     配音要花钱，这一步没过就不许往下走（明细原样带出来，
        //     稿子要改哪几条，人得看得见）。
        let 体检结果 = self.跑信封(&人格体检请求(&期.档位目录()), aiv检查含义)?;
        if 体检结果.退出码 != 0 {
            return Err(通道错误::Failed {
                name: "成片".into(),
                reason: format!(
                    "人格体检没过（{}）：{}",
                    aiv检查含义(体检结果.退出码),
                    体检结果.报告.join("；")
                ),
            });
        }

        // 5.3 配音：**平台自己做**——音色是平台的人设资产。
        let 配音路径 = 档位目录.join(&形状.配音名);
        配音(
            &**音色,
            &契约,
            &音色id,
            &口播稿路径,
            &配音路径,
        )?;

        // 5.4 分镜：按旁白对齐。
        let 分镜路径 = 档位目录.join(&形状.分镜名);
        let 对齐 = 跑aiv(
            &self.引擎.解释器,
            &流水线,
            &对齐参数(&配音路径, &口播稿路径, &分镜路径, &分镜契约路径),
            &借用,
        )?;
        查退出码(&对齐, "对齐分镜", 通用含义)?;

        // 5.5 渲染片段。**有立绘才传 `--character`**：
        //     aiv 遇到不存在的素材会退出码 1，整条片子就出不来。
        let (贴片, 有贴片, 说明) = 立绘贴片(&self.作品目录);
        let 片段目录 = 档位目录.join("build");
        let 渲染 = 跑aiv(
            &self.引擎.解释器,
            &流水线,
            &渲染参数(&分镜路径, &片段目录, 贴片.as_deref()),
            &借用,
        )?;
        查退出码(&渲染, "渲染片段", 通用含义)?;

        // 5.6 合成。
        let 片子路径 = 档位目录.join(format!("{}.mp4", 期.文档));
        let 合成 = 跑aiv(
            &self.引擎.解释器,
            &流水线,
            &合成参数(&分镜路径, &片段目录, &片子路径),
            &借用,
        )?;
        查退出码(&合成, "合成成片", 通用含义)?;

        单行json(&serde_json::json!({
            "片子": 片子路径.to_string_lossy(),
            "口播稿": 口播稿路径.to_string_lossy(),
            "骨架": 骨架路径.to_string_lossy(),
            "配音": 配音路径.to_string_lossy(),
            "含形象贴片": 有贴片,
            "说明": 说明,
            // **软缺项如实带出来**：超范围的音调与语速被剔掉了，
            // 不说一声就没人知道这一版的声音是引擎的默认值。
            "身份软缺项": 导出.软缺项,
            // **实际跑的是哪一版引擎**：溯源要记「这次实际跑的」，
            // 不是「产品核对过的那一版」——引擎仓在平台外面，
            // 用户随时可能换版本，事后只有这个提交号说得上话。
            "引擎": "aiv",
            "引擎版本": 读提交号(&self.引擎.aiv),
        }))
    }
}

/// 读作品目录里的身份契约。
fn 读身份契约(作品目录: &Path) -> Result<身份契约, String> {
    let 路径 = 身份契约路径(作品目录);
    let 文本 = std::fs::read_to_string(&路径).map_err(|错| {
        format!("身份契约还没有（{}）：{错}", 路径.display())
    })?;
    身份契约::from_json(&文本).map_err(|错| format!("身份契约读不了：{err}", err = 错))
}

/// [`成片通道::跑信封`] 的实体：临时目录建好之后的那段。
fn 跑信封在(
    临时: &Path,
    引擎: &引擎路径,
    作品目录: &Path,
    请求: &serde_json::Value,
    含义: fn(i32) -> &'static str,
) -> Result<信封结果, 通道错误> {
    let 请求文件 = 临时.join("request.json");
    let 请求文本 = serde_json::to_string(请求).map_err(|错| 通道错误::Failed {
        name: "成片".into(),
        reason: format!("请求序列化不了：{错}"),
    })?;
    std::fs::write(&请求文件, 请求文本).map_err(|错| 通道错误::Failed {
        name: "成片".into(),
        reason: format!("请求写不进去（{}）：{错}", 请求文件.display()),
    })?;

    let 结果文件 = 临时.join("result.json");
    // **环境是三条缝的并集**（`aiv环境` 两条 + 期根一条）：
    // derive 读前两条，persona check 读最后一条，信封原样继承下去。
    let mut 环境 = aiv环境(作品目录);
    环境.push((期根环境变量, 期目录路径(作品目录)));
    let 环境借用: Vec<(&str, &Path)> =
        环境.iter().map(|(键, 值)| (*键, 值.as_path())).collect();
    let 参数 = 出片信封参数(&引擎.aiv, &请求文件, &结果文件);
    let 参数引用: Vec<&str> = 参数.iter().map(|项| 项.as_str()).collect();
    let 跑 = 跑python(&引擎.解释器, &引擎.aiv, &参数引用, &环境借用, 时限)?;

    let 信封 = match std::fs::read_to_string(&结果文件) {
        Ok(文本) => Some(解信封结果(&文本).map_err(|原因| 通道错误::Failed {
            name: "成片".into(),
            reason: format!("结果信封读不了（{}）——{}", 结果文件.display(), 原因),
        })?),
        Err(_) => None,
    };
    let Some(信封) = 信封 else {
        return Err(通道错误::Failed {
            name: "成片".into(),
            reason: if 跑.退出码 == 0 {
                format!(
                    "退出码是 0，但结果信封没交出来（{}）——流程以 result 为准，这个成功认不了",
                    结果文件.display()
                )
            } else {
                format!(
                    "结果信封没交出来（{}）——{}",
                    结果文件.display(),
                    失败说明(&跑, 含义)
                )
            },
        });
    };
    if 信封.状态 != "ok" {
        return Err(通道错误::Failed {
            name: "成片".into(),
            reason: 信封没过的说法(&信封, 含义),
        });
    }
    Ok(信封)
}

/// 信封说没成时给人看的那句话。
///
/// **状态词原样带上，人话按调用方给的口径说**：derive 用契约层那份，
/// persona check 用它自己那份——`含义` 由调用方按 capability 给，
/// 两套词汇不许混（那份映射在 `services/exit_code.rs`，只有一处）。
fn 信封没过的说法(结果: &信封结果, 含义: fn(i32) -> &'static str) -> String {
    let mut 出 = format!(
        "信封说 {}（退出码 {}，{}）",
        结果.状态,
        结果.退出码,
        含义(结果.退出码)
    );
    if !结果.诊断.is_empty() {
        出.push('：');
        出.push_str(&结果.诊断.join("；"));
    }
    出
}

/// 跑一条 aiv 命令（**对齐/渲染/合成这三条直调的还走它**；
/// 派生与人格体检已走信封，见 [`成片通道::跑信封`]）。
///
/// **工作目录一律是 `<aiv仓>/video/pipeline`**：`python -m pyv.cli` 要那个 cwd
/// （`pyv` 包在那儿），而且 `pyv/__init__.py` 会自己把契约层挂进 `sys.path`。
fn 跑aiv(
    解释器: &str,
    流水线: &Path,
    参数: &[String],
    环境: &[(&str, &Path)],
) -> Result<子进程结果, 通道错误> {
    let 引用: Vec<&str> = 参数.iter().map(String::as_str).collect();
    跑python(解释器, 流水线, &引用, 环境, 时限)
}

/// aiv 的退出码不对就报错。
///
/// **stdout 与 stderr 都要带**：aiv 的「人格体检」把 `ERROR` 明细打在
/// stdout 上，只带 stderr 会把真正的原因漏掉。
///
/// **`含义` 是那条子命令自己的退出码口径**（`services::exit_code`）：
/// `derive` 用契约层那一份（`3` 是「做事失败」），
/// `persona check` 用它自己那一份（`1` 是「内容不合格」）。
/// **不按同一份解释**：把内容不合格说成「用法错」，
/// 用户会去查命令，而问题在稿子。
fn 查退出码(
    结果: &子进程结果,
    做什么: &str,
    含义: fn(i32) -> &'static str,
) -> Result<(), 通道错误> {
    if 结果.退出码 == 0 {
        return Ok(());
    }
    if 结果.被信号杀掉() {
        return Err(通道错误::Failed {
            name: "成片".into(),
            reason: format!("{做什么}时进程被信号杀掉（没有退出码）"),
        });
    }
    let mut 段 = Vec::new();
    for 一段 in [结果.标准输出.trim(), 结果.标准错误.trim()] {
        if !一段.is_empty() {
            段.push(一段.to_string());
        }
    }
    let 详情 = if 段.is_empty() {
        String::new()
    } else {
        format!("：{}", 段.join("\n"))
    };
    Err(通道错误::Failed {
        name: "成片".into(),
        reason: format!(
            "{做什么}失败（退出码 {} = {}）{详情}",
            结果.退出码,
            含义(结果.退出码)
        ),
    })
}

/// 配音：读口播稿 → 合成 → 写 mp3。
///
/// **音色 id 与多音字表来自身份契约**——那是平台的人设资产，
/// 不在代码里写死。
fn 配音(
    音色: &dyn TtsAdapter,
    契约: &身份契约,
    音色id: &str,
    口播稿路径: &Path,
    配音路径: &Path,
) -> Result<(), 通道错误> {
    let 文本 = std::fs::read_to_string(口播稿路径).map_err(|错| 通道错误::Failed {
        name: "成片".into(),
        reason: format!("口播稿读不出来（{}）：{错}", 口播稿路径.display()),
    })?;
    let 句子 = 抽口播稿(&文本)?;
    // **一句一行**：行尾就是停顿。拼成一句话反而会让两句话黏在一起。
    let 稿 = 句子.join("\n");
    let mut 请求 = 配音请求::new(稿, 音色id);
    请求.pronunciation = 契约.voice.pronunciation.clone();
    请求.pitch = 契约.voice.pitch;
    请求.speed = 契约.voice.speed;
    请求.emotion = 契约.voice.emotion.clone();
    let 结果 = 音色.synthesize(&请求).map_err(|错| 通道错误::Failed {
        name: "成片".into(),
        reason: format!("配音没成：{err}", err = 错),
    })?;
    std::fs::write(配音路径, &结果.audio).map_err(|错| 通道错误::Failed {
        name: "成片".into(),
        reason: format!("{} 写不出去：{错}", 配音路径.display()),
    })?;
    Ok(())
}

/// 抽口播稿的句子。
///
/// **口径抄 `pyv/align.py` 的 `parse_script`**（`aiv/video/pipeline/pyv/align.py:313`）：
/// 找**第一个**标题里含「口播稿」的 `## ` 标题，
/// 取到**下一个 `## ` 标题之前**为止，
/// 再取其中**围栏代码块里的非空行**（一句一行）。
///
/// **不许用 `pyv/motherdoc.py`**：那是**母稿**解析器，
/// 只认母稿里的那三种块（图、代码、表格），
/// **它压根没有「口播稿」这个概念，也没有「二级标题」这个概念**。
/// 抄错了**不会报错**，只会分出来的句子数跟 aiv 对不上，
/// 配音与画面就错位。
///
/// **平台不能 import `pyv.align`**（跨仓零 import，缝是文件与 CLI），
/// 所以这里是**照着那个口径自己实现一遍**。
fn 抽口播稿(文本: &str) -> Result<Vec<String>, 通道错误> {
    let 行: Vec<&str> = 文本.lines().collect();
    let 起点 = 行
        .iter()
        .position(|一行| 一行.starts_with("## ") && 一行.contains("口播稿"));
    let Some(起点) = 起点 else {
        return Err(通道错误::Failed {
            name: "成片".into(),
            reason: "口播稿里没有含「口播稿」的二级标题（aiv 的口径：第一个标题里含「口播稿」的 `## `）"
                .into(),
        });
    };
    let mut 句子 = Vec::new();
    let mut 在块里 = false;
    for 一行 in &行[起点 + 1..] {
        if 一行.starts_with("## ") {
            break;
        }
        let 干净 = 一行.trim();
        if 干净.starts_with("```") {
            在块里 = !在块里;
            continue;
        }
        if !在块里 {
            continue;
        }
        if !干净.is_empty() {
            句子.push(干净.to_string());
        }
    }
    if 句子.is_empty() {
        return Err(通道错误::Failed {
            name: "成片".into(),
            reason: "口播稿小节里没有找到代码块".into(),
        });
    }
    Ok(句子)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::channels::造命令;
    use crate::services::creation::test_support::假模型;
    use crate::services::episode_shape::测试件::{
        写形状 as 写期目录形状, 形状表 as 期目录形状表,
    };
    use crate::services::model_schema::测试件::{
        写形状 as 写模型形状, 形状表 as 模型形状表,
    };
    use vp_domain::expression_asset::{AssetLicense, AssetParams, IdentityAsset, IdentityAssetKind};
    use vp_domain::expression_asset::VoiceParams;
    use vp_domain::persona::contract::PersonaContract;
    use vp_provider::adapter::ProviderError;
    use vp_provider::tts::配音结果;

    /// 一份人格契约：只要有 `person_id` 与显示名。
    fn 假人格() -> PersonaContract {
        PersonaContract {
            person_id: "growdu".into(),
            identity: vp_domain::persona::contract::Identity {
                display_name: "Growdu".into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// 一份声音资产。
    fn 声音资产(音色标识: &str) -> IdentityAsset {
        IdentityAsset {
            asset_id: "voice-growdu".into(),
            kind: IdentityAssetKind::Voice,
            version: 1,
            checksum: "abc".into(),
            params: AssetParams::Voice(VoiceParams {
                voice_id: 音色标识.into(),
                ..Default::default()
            }),
            license: AssetLicense {
                owner: "growdu".into(),
                proof_ref: "本机创建".into(),
                valid_from: None,
                valid_until: None,
                // 与真实路径同一份授权（`自建授权`）：声音资产默认音频与视频。
                allowed_modalities: vec![
                    vp_domain::artifact::Modality::Audio,
                    vp_domain::artifact::Modality::Video,
                ],
                forbidden_scopes: Vec::new(),
            },
            created_at: chrono::Utc::now(),
        }
    }

    /// 身份来源：人格 + 一份声音资产。
    fn 身份来源带音色(音色标识: &str) -> 身份来源 {
        身份来源 {
            人格: 假人格(),
            人格版本: "release-测试-1".to_string(),
            资产: vec![声音资产(音色标识)],
        }
    }

    /// 一份假引擎仓：**两份规则都在这儿**——
    /// aim 的模型形状规则（`rules/model-schema.json`）与
    /// aiv 的期目录形状规则（`rules/episode-shape.json`）。
    ///
    /// **为什么要有它**：这两个号/这些名字都是**引擎的事实**，
    /// 平台读引擎仓里那一份——假仓也得有那一份，
    /// 不然「读不到」会盖住别的断言。
    fn 造引擎() -> tempfile::TempDir {
        let 目录 = tempfile::tempdir().unwrap();
        写模型形状(目录.path(), 模型形状表);
        写期目录形状(目录.path(), 期目录形状表);
        目录
    }

    /// 造一条成片通道。
    fn 造通道(
        引擎: &std::path::Path,
        目录: &std::path::Path,
        音色: Option<Box<dyn TtsAdapter>>,
        身份: 身份来源,
    ) -> 成片通道 {
        成片通道::new(
            引擎路径 {
                aim: 引擎.to_path_buf(),
                aid: 引擎.to_path_buf(),
                aiv: 引擎.to_path_buf(),
                解释器: "python3".to_string(),
            },
            目录.to_path_buf(),
            音色,
            Arc::new(假模型(String::new())),
            身份,
        )
    }

    #[test]
    fn 没有音色供应方时第3步不编造产物() {
        let 目录 = tempfile::tempdir().unwrap();
        let 引擎 = 造引擎();
        let 通道 = 造通道(
            引擎.path(),
            目录.path(),
            None, // 没配音色
            身份来源带音色("v1"),
        );
        let 错 = 通道
            .执行("{\"doc\":\"docs/分类/一篇文章.md\"}")
            .expect_err("没音色就不该出片");
        assert!(错.to_string().contains("未配置音色"), "{err}", err = 错);
        // 音色是**第一道**：没配音色就不该往下走——
        // 连期目录都不该建，更不该有配音文件。
        assert!(
            !目录.path().join("episodes").exists(),
            "没配音色就不该建期目录：{:?}",
            目录.path()
        );
        assert!(!目录.path().join("narration.mp3").exists(), "没配音色就不该写配音");
        // **没启用就不该落盘**：通道都不跑，凭什么留下身份契约。
        assert!(
            !目录.path().join("model.json").exists(),
            "没配音色就不该导身份契约"
        );
    }

    #[test]
    fn 导不出身份契约时报错要说清缺哪几项并指路() {
        // 声音资产里没有音色标识 → 导出时是硬缺项 `voice.voice_id`。
        // **报错要说出缺哪几项，还要指到能改的地方**——
        // 只丢一句「契约读不了」，用户会去反复配已经配过的东西。
        let 目录 = tempfile::tempdir().unwrap();
        let 引擎 = 造引擎();
        let 通道 = 造通道(
            引擎.path(),
            目录.path(),
            Some(Box::new(假音色)),
            身份来源带音色(""),
        );
        let 错 = 通道
            .执行("{\"doc\":\"docs/分类/一篇文章.md\"}")
            .expect_err("导不出契约就不该出片");
        let 文案 = 错.to_string();
        assert!(文案.contains("未配置音色"), "{文案}");
        assert!(文案.contains("voice.voice_id"), "要说清缺哪一项：{文案}");
        assert!(文案.contains("声音"), "要指到能改的地方：{文案}");
        assert!(
            !目录.path().join("episodes").exists(),
            "导不出契约就不该建期目录"
        );
        // **导不出去就不该留下半份契约**：硬缺项时压根不落盘。
        assert!(
            !目录.path().join("model.json").exists(),
            "硬缺项时不该落 model.json"
        );
    }

    #[test]
    fn 跑成片之前把身份契约写出来() {
        // aiv 的配音链路读的就是 `<作品目录>/model.json`（`AIM_MODEL`）——
        // 平台不写它，第 3 步根本起不来。
        let 目录 = tempfile::tempdir().unwrap();
        let 引擎 = 造引擎();
        let 通道 = 造通道(
            引擎.path(),
            目录.path(),
            Some(Box::new(假音色)),
            身份来源带音色("Chinese (Mandarin)_Radio_Host"),
        );
        // 母稿不在，后面的步骤跑不成——但**契约已经写出去了**。
        let _ = 通道.执行("{\"doc\":\"docs/分类/一篇文章.md\"}");

        let 契约路径 = 目录.path().join("model.json");
        assert!(契约路径.is_file(), "跑成片之前要导出身份契约");
        let 文本 = std::fs::read_to_string(&契约路径).unwrap();
        let 值: serde_json::Value = serde_json::from_str(&文本).expect("合法 JSON");
        assert_eq!(
            值["voice"]["voice_id"], "Chinese (Mandarin)_Radio_Host",
            "契约里的音色要是声音资产里那个：{文本}"
        );
        assert_eq!(值["person"], "growdu", "{文本}");
    }

    #[test]
    fn 契约读不出来要报错而不是蒙混过去() {
        // 平台用的与 aiv 读的是同一个文件——读不了就报错。
        let 目录 = tempfile::tempdir().unwrap();
        let 错 = 读身份契约(目录.path()).expect_err("没有契约就该报错");
        assert!(错.contains("身份契约还没有"), "{错}");
        std::fs::write(目录.path().join("model.json"), "{不是 JSON").unwrap();
        let 错 = 读身份契约(目录.path()).expect_err("坏契约就该报错");
        assert!(错.contains("身份契约读不了"), "{错}");
    }

    #[test]
    fn 没有立绘时第3步照常出片并说明降级() {
        let 目录 = tempfile::tempdir().unwrap();
        let (参数, 有贴片, 说明) = 立绘贴片(目录.path());
        assert!(参数.is_none(), "没有立绘就不该传 --character");
        assert!(!有贴片, "{说明}");
        assert!(说明.contains("未含形象贴片"), "{说明}");
    }

    #[test]
    fn 有立绘时传参数且贴片为真() {
        let 目录 = tempfile::tempdir().unwrap();
        std::fs::write(目录.path().join("mascot.png"), b"x").unwrap();
        std::fs::write(
            目录.path().join("model.json"),
            r#"{"schema":3,"person":"老兵","voice":{"voice_id":"v1"},"assets":{"mascot":"mascot.png"}}"#,
        )
        .unwrap();
        let (参数, 有贴片, _) = 立绘贴片(目录.path());
        assert!(有贴片);
        assert_eq!(
            参数.map(|p| p.file_name().unwrap().to_str().unwrap().to_string()),
            Some("mascot.png".to_string())
        );
    }

    #[test]
    fn 契约指了不存在的立绘就不算有贴片() {
        // 契约说了有立绘，文件却不在——那还是没有。
        // 瞎传 `--character` 会让 aiv 退出码 1，整条片子出不来。
        let 目录 = tempfile::tempdir().unwrap();
        std::fs::write(
            目录.path().join("model.json"),
            r#"{"schema":3,"person":"老兵","voice":{"voice_id":"v1"},"assets":{"mascot":"没有了.png"}}"#,
        )
        .unwrap();
        let (参数, 有贴片, 说明) = 立绘贴片(目录.path());
        assert!(参数.is_none());
        assert!(!有贴片);
        assert!(说明.contains("未含形象贴片"), "{说明}");
    }

    #[test]
    fn 调aiv时带上那两条缝() {
        let 目录 = tempfile::tempdir().unwrap();
        let 作品目录 = 目录.path().join("作品");

        // 一、缝指对了地方：两条，一条都不多一条都不少。
        let 环境 = aiv环境(&作品目录);
        assert_eq!(环境.len(), 2, "两条缝一条都不能少：{环境:?}");
        assert!(环境.contains(&("AIK_DOCS", 作品目录.join("docs"))), "{环境:?}");
        assert!(
            环境.contains(&("AIM_MODEL", 作品目录.join("model.json"))),
            "{环境:?}"
        );

        // 二、子进程真的拿到了这两条——
        //    不是「通道记得传」，是**命令里真的有**。
        let 借用: Vec<(&str, &Path)> = 环境.iter().map(|(k, v)| (*k, v.as_path())).collect();
        let 命令 = 造命令("假解释器", &作品目录, &[], &借用);
        let 实有: Vec<(String, String)> = 命令
            .get_envs()
            .filter_map(|(k, v)| {
                v.map(|v| (k.to_string_lossy().into_owned(), v.to_string_lossy().into_owned()))
            })
            .collect();
        assert!(
            实有.contains(&(
                "AIK_DOCS".to_string(),
                作品目录.join("docs").to_string_lossy().into_owned()
            )),
            "子进程没拿到 AIK_DOCS：{实有:?}"
        );
        assert!(
            实有.contains(&(
                "AIM_MODEL".to_string(),
                作品目录.join("model.json").to_string_lossy().into_owned()
            )),
            "子进程没拿到 AIM_MODEL：{实有:?}"
        );
    }

    #[test]
    fn 抽口播稿按aiv的口径取代码块里的句子() {
        // 口径照 `pyv/align.py` 的 `parse_script`：
        // 第一个含「口播稿」的 `## ` 标题，到下一个 `## ` 为止，
        // 再取围栏代码块里的非空行。
        //
        // **这一份稿子照 aiv 真的派生出来的形状抄**（`pyv.cli derive` 的产物）：
        // 标题带括号说明，后面还有一张字幕表。
        let 稿 = "\
---
title: \"一篇文章\"
episode: 数字创作人/技术/一篇文章
tier: full
---

## 口播稿（2 句，每行一句）

```
第一句。
第二句。
```

## 字幕文本

| # | 字幕 |
| --- | --- |
| 1 | 第一句 |
| 2 | 第二句 |";
        let 句子 = 抽口播稿(稿).expect("抽");
        assert_eq!(句子, vec!["第一句。", "第二句。"], "{句子:?}");
    }

    #[test]
    fn 抽口播稿不收下一个小节的内容() {
        // 边界就在「下一个 `## ` 标题」——收多了配音就多念一段。
        let 稿 = "\
## 口播稿

```
第一句。
```

## 别的

```
不该收这句。
```";
        let 句子 = 抽口播稿(稿).expect("抽");
        assert_eq!(句子, vec!["第一句。"], "{句子:?}");
    }

    #[test]
    fn 抽口播稿找不到小节要报错() {
        let 错 = 抽口播稿("# 契约\n\n## 别的\n\n```\n一句。\n```").expect_err("没有口播稿小节");
        assert!(错.to_string().contains("口播稿"), "{err}", err = 错);
    }

    #[test]
    fn 抽口播稿小节里没有代码块要报错() {
        let 错 = 抽口播稿("## 口播稿\n\n没有代码块。\n").expect_err("没有代码块");
        assert!(错.to_string().contains("代码块"), "{err}", err = 错);
    }

    #[test]
    fn 通道的声明要跟契约对上() {
        // `docs/kernel.md` §2.9.1 的通道清单：权限 `write` + `execute`、
        // 不需人工确认、30 分钟。
        let 目录 = tempfile::tempdir().unwrap();
        let 引擎 = 造引擎();
        let 通道 = 造通道(引擎.path(), 目录.path(), None, 身份来源带音色("v1"));
        assert_eq!(通道.名称(), "aiv.render");
        assert_eq!(通道.权限(), &["write", "execute"]);
        assert!(!通道.需人工确认());
        assert_eq!(通道.时限().as_secs(), 1800);
    }

    /// 一个**假装**能配音的音色。
    ///
    /// 只用来验「有没有音色 id」那一条路——真配音要走网络，
    /// 单元测试里不该碰它。
    #[derive(Debug)]
    struct 假音色;

    impl TtsAdapter for 假音色 {
        fn provider_id(&self) -> &str {
            "fake"
        }
        fn model_id(&self) -> &str {
            "fake"
        }
        fn synthesize(&self, _请求: &配音请求) -> Result<配音结果, ProviderError> {
            Err(ProviderError::Failed("假音色不真的配音".into()))
        }
    }
}
