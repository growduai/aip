//! 图文编译通道：母稿树 → 内容单元。
//!
//! **它只编译，不发布**（设计的 D-6 / M20）：跑的是 aid 运行信封里的
//! `tree validate` 与 `units build`，不碰 `publishkit`。
//! 叫 `publish` 会让人以为它会发出去。
//!
//! **走的是统一运行信封**（`docs/kernel.md` §2.12.7）：通道不自己拼
//! 脚本的 argv，而是写一份 `engine.run/1` 请求、跑 aid 统一入口的
//! `run`、读一份 `engine.result/1` 结果——产物路径从结果的 `artifacts`
//! 取（引擎声明、声明前验过存在），状态与诊断机器可读。
//!
//! **母稿树是平台自己的**：位置是 `<作品目录>/docs`，
//! 不在 aid 仓旁边——aid 的 `config.json` 指的那个目录是**aid 自己那棵树**。

use std::path::{Path, PathBuf};
use std::time::Duration;

use vp_executor_runtime::{执行通道, 通道错误};

use super::{失败说明, 单行json, 引擎路径, 解析历史, 跑python};
use crate::services::docs_tree::{母稿树形状, 读形状};
use crate::services::engine::读提交号;
use crate::services::engine_capabilities::图文统一入口;
use crate::services::exit_code::契约层含义;
use crate::services::layout::{内容单元路径, 母稿树路径};

/// 运行信封请求的 schema（§2.12.7）。
///
/// **由引擎的 `aidkit/run.py` 定**，平台按这份契约写请求；
/// 引擎升了信封的版本，平台的请求就得跟着改——严进是两边的。
pub const 信封请求版本: &str = "engine.run/1";

/// 运行信封结果的 schema。**读结果时也要对**：拿旧解析器读新结果，
/// 读出来的东西似是而非，比读不出来更坏。
pub const 信封结果版本: &str = "engine.result/1";

/// 信封里的校验能力。**与 `图文在用的能力` 逐字一致**（用例钉着）：
/// 那份清单是体检按 id 挑能力的出处，通道另写一份，
/// 迟早一份改了另一份不知道。
pub const 信封校验能力: &str = "tree validate";

/// 信封里的编译能力。
pub const 信封编译能力: &str = "units build";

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
/// 平台这边什么都不会红——所以收在这里，能力探针的证据与跨仓契约用例
/// 都从这里取。**通道走运行信封（§2.12.7）之后不再直接跑它**，
/// 但「aid 的闸门是哪个文件」仍然只有这一处说法。
pub fn 闸门脚本(aid仓: &Path) -> PathBuf {
    aid仓.join("tools").join("validate-tree.py")
}

/// aid 的编译器脚本：`<aid仓>/tools/build-content-units.py`。
pub fn 编译器脚本(aid仓: &Path) -> PathBuf {
    aid仓.join("tools").join("build-content-units.py")
}

/// 校验母稿树的直接调用参数。
///
/// **通道走信封之后平台不再直接跑它**；留着是因为跨仓契约用例
/// 要直接核引擎脚本自己的行为（闸门拒什么、退出码是几），
/// 参数形状仍然只有一处——aid 改了参数名，本仓就红。
pub fn 校验参数(aid仓: &Path, 母稿树: &Path) -> Vec<String> {
    vec![
        闸门脚本(aid仓).to_string_lossy().into_owned(),
        母稿树.to_string_lossy().into_owned(),
    ]
}

/// 编译内容单元的直接调用参数。
pub fn 编译参数(aid仓: &Path, 母稿树: &Path, 单元目录: &Path) -> Vec<String> {
    vec![
        编译器脚本(aid仓).to_string_lossy().into_owned(),
        "--docs".to_string(),
        母稿树.to_string_lossy().into_owned(),
        "--units".to_string(),
        单元目录.to_string_lossy().into_owned(),
    ]
}

/// 校验母稿树的运行信封请求（`engine.run/1`）。
///
/// **输入名 `母稿树` 是 aid 侧认的名字**：引擎按名字认输入，位置无关
/// （`aidkit/run.py` 的适配表）。通道与跨仓契约用例都从这里造请求——
/// 两处各写一份，aid 改了名字就只有一处红，另一处还在装跑通。
pub fn 校验请求(母稿树: &Path) -> serde_json::Value {
    serde_json::json!({
        "schema": 信封请求版本,
        "engine": "aid",
        "capability": 信封校验能力,
        "inputs": [{ "name": "母稿树", "path": 母稿树.to_string_lossy() }],
    })
}

/// 编译内容单元的运行信封请求：比校验多一个 `output_dir`（产物目录）。
pub fn 编译请求(母稿树: &Path, 单元目录: &Path) -> serde_json::Value {
    serde_json::json!({
        "schema": 信封请求版本,
        "engine": "aid",
        "capability": 信封编译能力,
        "inputs": [{ "name": "母稿树", "path": 母稿树.to_string_lossy() }],
        "output_dir": 单元目录.to_string_lossy(),
    })
}

/// 跑一次信封的参数：统一入口 + `run` + 请求与结果两个文件。
///
/// **统一入口用能力目录那一个常量**（`图文统一入口`）：入口挪了名字，
/// 体检与通道要一起红，不能一个知道一个不知道。
/// cwd 是 aid 仓根——统一入口在仓根跑。
pub fn 信封参数(请求文件: &Path, 结果文件: &Path) -> Vec<String> {
    vec![
        图文统一入口.to_string(),
        "run".to_string(),
        "--request".to_string(),
        请求文件.to_string_lossy().into_owned(),
        "--result".to_string(),
        结果文件.to_string_lossy().into_owned(),
    ]
}

/// 信封声明的一件产物（`engine.result/1` 的 `artifacts` 一项）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 信封产物 {
    pub 名字: String,
    pub 路径: PathBuf,
    pub 种类: String,
}

/// 信封交回来的结果（`engine.result/1`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 信封结果 {
    /// 契约层那四个词：`ok` / `usage` / `precondition` / `failed`。
    pub 状态: String,
    /// 能力的退出码，原样。
    pub 退出码: i32,
    /// 引擎声明、声明前验过存在的产物。
    pub 产物: Vec<信封产物>,
    /// 失败时引擎自己说的话（截短过的行）。
    pub 诊断: Vec<String>,
}

/// 把结果文件的内容解成 [`信封结果`]。
///
/// **schema 也要核**：引擎升了信封的版本，平台要当场红——
/// 似是而非地读下去，产物登记就建在两套版本之间。
///
/// **pub 是因为体检的探针也读它**（`engine_capabilities` 的信封空转）：
/// 两处各解一份，早晚解出两套语义。
pub fn 解信封结果(文本: &str) -> Result<信封结果, String> {
    let 值: serde_json::Value =
        serde_json::from_str(文本).map_err(|错| format!("结果不是合法 JSON：{错}"))?;
    let 实际schema = 值.get("schema").and_then(|项| 项.as_str());
    if 实际schema != Some(信封结果版本) {
        return Err(format!(
            "结果的 schema 要是 {信封结果版本}，来了 {}",
            实际schema.unwrap_or("（没有）")
        ));
    }
    let 状态 = 值
        .get("status")
        .and_then(|项| 项.as_str())
        .ok_or("结果里没有 status")?
        .to_string();
    let 退出码 = 值
        .get("exit_code")
        .and_then(|项| 项.as_i64())
        .ok_or("结果里没有 exit_code")? as i32;
    let mut 产物 = Vec::new();
    if let Some(清单) = 值.get("artifacts").and_then(|项| 项.as_array()) {
        for 一项 in 清单 {
            let 路径 = 一项
                .get("path")
                .and_then(|项| 项.as_str())
                .ok_or("artifacts 里有一项没有 path")?;
            产物.push(信封产物 {
                名字: 一项
                    .get("name")
                    .and_then(|项| 项.as_str())
                    .unwrap_or_default()
                    .to_string(),
                路径: PathBuf::from(路径),
                种类: 一项
                    .get("kind")
                    .and_then(|项| 项.as_str())
                    .unwrap_or_default()
                    .to_string(),
            });
        }
    }
    let 诊断 = 值
        .get("diagnostics")
        .and_then(|项| 项.as_array())
        .map(|清单| {
            清单
                .iter()
                .filter_map(|项| 项.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    Ok(信封结果 {
        状态,
        退出码,
        产物,
        诊断,
    })
}

/// 信封说没成时给人看的那句话。
///
/// **状态词原样带上，人话按 `契约层含义` 说**：状态词是引擎信封里
/// 那套契约词汇，中文的解释在 `services/exit_code.rs`——那份映射
/// 只有一处，通道不另造一份词汇，造了迟早两边对不上。
///
/// **名字里不带「失败说明」**：守卫按调用形状扫「口径要带上」，
/// 名字撞了它的子串扫描，就成了要另立豁免的第二处。
fn 信封没过的说法(结果: &信封结果) -> String {
    let mut 出 = format!(
        "信封说 {}（退出码 {}，{}）",
        结果.状态,
        结果.退出码,
        契约层含义(结果.退出码)
    );
    if !结果.诊断.is_empty() {
        出.push('：');
        出.push_str(&结果.诊断.join("；"));
    }
    出
}

/// 给失败带上是哪一步没过。
///
/// **超时不包**：`Timeout` 是自己的状态，恢复决策按它判
/// 能不能自动重试——把它包成 `Failed` 等于悄悄改了语义。
fn 带阶段(错: 通道错误, 阶段: &str) -> 通道错误 {
    match 错 {
        通道错误::Failed { name, reason } => 通道错误::Failed {
            name,
            reason: format!("{阶段}——{reason}"),
        },
        别的 => 别的,
    }
}

/// 跑一次运行信封：请求落盘 → 统一入口 → 读结果。
///
/// **请求与结果是临时文件**（OS 临时目录，跑完就删）：要留账的内容
/// （状态、产物、诊断）都在返回值里，会跟着步骤输出落库；
/// 留两份只在这一次调用里有意义的 JSON 在磁盘上，是垃圾。
fn 跑信封(
    解释器: &str,
    aid仓: &Path,
    请求: &serde_json::Value,
    给多久: Duration,
) -> Result<信封结果, 通道错误> {
    let 临时 = std::env::temp_dir().join(format!("vp-aid-run-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&临时).map_err(|错| 通道错误::Failed {
        name: "图文编译".into(),
        reason: format!("信封的临时目录建不出来（{}）：{错}", 临时.display()),
    })?;
    let 结果 = 跑信封在(&临时, 解释器, aid仓, 请求, 给多久);
    // **错也要清**：失败路径上留一地临时文件，跑多了把临时目录堆满。
    let _ = std::fs::remove_dir_all(&临时);
    结果
}

/// [`跑信封`] 的实体：临时目录建好之后的那段。
///
/// **引擎没交结果就是没交**（§2.12.7 的「请求坏了也交一份结果」
/// 是引擎的规矩，平台按着这份规矩核它）：跑挂了按进程的账说，
/// 跑成了也不许把「没交结果」当成功——结果信封是流程的唯一凭据。
fn 跑信封在(
    临时: &Path,
    解释器: &str,
    aid仓: &Path,
    请求: &serde_json::Value,
    给多久: Duration,
) -> Result<信封结果, 通道错误> {
    let 请求文件 = 临时.join("request.json");
    let 请求文本 = serde_json::to_string(请求).map_err(|错| 通道错误::Failed {
        name: "图文编译".into(),
        reason: format!("请求序列化不了：{错}"),
    })?;
    std::fs::write(&请求文件, 请求文本).map_err(|错| 通道错误::Failed {
        name: "图文编译".into(),
        reason: format!("请求写不进去（{}）：{错}", 请求文件.display()),
    })?;

    let 结果文件 = 临时.join("result.json");
    let 参数 = 信封参数(&请求文件, &结果文件);
    let 参数引用: Vec<&str> = 参数.iter().map(|项| 项.as_str()).collect();
    let 跑 = 跑python(解释器, aid仓, &参数引用, &[], 给多久)?;

    let 信封 = match std::fs::read_to_string(&结果文件) {
        Ok(文本) => Some(解信封结果(&文本).map_err(|原因| 通道错误::Failed {
            name: "图文编译".into(),
            reason: format!("结果信封读不了（{}）——{}", 结果文件.display(), 原因),
        })?),
        Err(_) => None,
    };
    let Some(信封) = 信封 else {
        return Err(通道错误::Failed {
            name: "图文编译".into(),
            reason: if 跑.退出码 == 0 {
                format!(
                    "退出码是 0，但结果信封没交出来（{}）——流程以 result 为准，这个成功认不了",
                    结果文件.display()
                )
            } else {
                format!(
                    "结果信封没交出来（{}）——{}",
                    结果文件.display(),
                    失败说明(&跑, 契约层含义)
                )
            },
        });
    };
    if 信封.状态 != "ok" {
        return Err(通道错误::Failed {
            name: "图文编译".into(),
            reason: 信封没过的说法(&信封),
        });
    }
    if 信封.退出码 != 0 {
        // **状态与退出码打架**：契约里它俩一一对应（状态就是按码派的），
        // 打架说明引擎的信封坏了——照实说，不挑一个信。
        return Err(通道错误::Failed {
            name: "图文编译".into(),
            reason: format!(
                "信封自相矛盾：状态是 ok，退出码却是 {}（{}）",
                信封.退出码,
                契约层含义(信封.退出码)
            ),
        });
    }
    Ok(信封)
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

        // 一、校验母稿树（信封能力 `tree validate`）。
        //
        // **走信封不手拼 argv**（`docs/kernel.md` §2.12.7）：状态与诊断
        // 都是机器可读的一份，引擎的报错（「分类页缺 cascade.categories」
        // 「这一层没有 _index.md」）从结果的 `diagnostics` 原样带出来。
        // **退出码仍按契约层那份解释**：aid 的「2」是「缺前置条件」
        // （东西还没准备好），不是「用法错」——用户照着后一种去查命令，
        // 会白查。
        // 校验的结果只分「过/没过」：过就继续，没过上面已经报错返回。
        跑信封(&self.引擎.解释器, &self.引擎.aid, &校验请求(&母稿树), 时限)
            .map_err(|错| 带阶段(错, "母稿树校验没过"))?;

        // 二、编译成内容单元（信封能力 `units build`）。
        let 单元目录 = self.单元目录();
        let 编译结果 = 跑信封(
            &self.引擎.解释器,
            &self.引擎.aid,
            &编译请求(&母稿树, &单元目录),
            时限,
        )
        .map_err(|错| 带阶段(错, "内容单元编译没过"))?;

        // **产物路径从信封的声明取**：路径是引擎报的，不再是平台自己
        // 按规则拼的——引擎声明前验过存在；登记时平台还会自己再核一遍
        // 并算摘要（§7.5.1），两层各有各的职责。
        // 说成了却一件产物都不声明，到平台这就是失败——
        // 没有产物可登记的「成功」是假成功。
        let 单元产物 = 编译结果.产物.first().ok_or_else(|| 通道错误::Failed {
            name: "图文编译".into(),
            reason: "编译说成了，但结果里一件产物都没声明——没有产物可登记的成功不算成功".into(),
        })?;

        单行json(&serde_json::json!({
            // **把母稿相对路径带上**：第 3 步（成片）是从 `{history}` 里
            // 找带「doc」的那一行——把同一份路径再带一遍，下游就不必
            // 猜「第 1 步输出的是哪一个」。
            "doc": doc,
            // **信封声明的那一份**：引擎验过存在，登记时平台再核。
            "units": 单元产物.路径.to_string_lossy(),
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
    use super::super::缺省解释器;
    use crate::services::engine_capabilities::图文在用的能力;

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

    #[test]
    fn 信封的能力与在用清单逐字一致() {
        // **体检按 `图文在用的能力` 挑能力，通道按自己的常量造请求**——
        // 两份对不上，体检探的是一条能力、通道跑的是另一条。
        assert_eq!(信封校验能力, 图文在用的能力[0]);
        assert_eq!(信封编译能力, 图文在用的能力[1]);
    }

    #[test]
    fn 校验与编译请求的形状() {
        // **输入名是 aid 侧认的那个**（引擎按名字认输入，位置无关）；
        // 校验不收产物目录，编译必收——这是引擎适配表里的分野。
        let 母稿树 = Path::new("/作品/docs");
        let 校验 = 校验请求(母稿树);
        assert_eq!(校验["schema"], 信封请求版本);
        assert_eq!(校验["engine"], "aid");
        assert_eq!(校验["capability"], 信封校验能力);
        assert_eq!(校验["inputs"][0]["name"], "母稿树");
        assert_eq!(校验["inputs"][0]["path"], "/作品/docs");
        assert!(校验.get("output_dir").is_none(), "校验不该带产物目录：{校验}");

        let 编译 = 编译请求(母稿树, Path::new("/作品/units"));
        assert_eq!(编译["capability"], 信封编译能力);
        assert_eq!(编译["output_dir"], "/作品/units");
        assert_eq!(编译["inputs"][0]["name"], "母稿树");
    }

    #[test]
    fn 信封参数从统一入口进() {
        let 参数 = 信封参数(Path::new("/t/req.json"), Path::new("/t/res.json"));
        assert_eq!(参数[0], 图文统一入口, "信封从统一入口进，不直捣脚本");
        assert_eq!(参数[1], "run");
        assert!(参数.contains(&"--request".to_string()));
        assert!(参数.contains(&"--result".to_string()));
    }

    #[test]
    fn 带阶段不动超时() {
        // **超时是自己的状态**：恢复决策按它判能不能自动重试，
        // 包成失败等于悄悄改了语义。
        let 错 = 通道错误::Timeout {
            name: "跑引擎".into(),
            limit: 5,
        };
        let 带过 = 带阶段(错, "母稿树校验没过");
        assert!(
            matches!(带过, 通道错误::Timeout { .. }),
            "超时该原样过去：{带过}"
        );
    }

    #[test]
    fn 带阶段给失败带上是哪一步() {
        let 错 = 通道错误::Failed {
            name: "图文编译".into(),
            reason: "信封说 usage".into(),
        };
        let 带过 = 带阶段(错, "母稿树校验没过");
        let 文案 = 带过.to_string();
        assert!(文案.contains("母稿树校验没过"), "要有阶段名：{文案}");
        assert!(文案.contains("信封说 usage"), "原有的原因要留着：{文案}");
    }

    // —— 信封客户端：对桩 aid 仓考「请求怎么写、结果怎么读」。
    // 引擎那头的行为（信封四规矩、argv 同源）由跨仓契约用例对真 aid 核。

    /// 找一条能跑的解释器（与 `channels::mod` 测试同一套路）。
    ///
    /// **不写死路径**：CI 上没有这台机器的固定路径；
    /// 一个都没有就跳过并说一声，比假装跑通强。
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
            let 探针 = ["-c", "import sys; sys.exit(0 if sys.version_info >= (3, 7) else 1)"];
            match 跑python(&解释器, Path::new("/tmp"), &探针, &[], Duration::from_secs(10)) {
                Ok(结果) if 结果.退出码 == 0 => return Some(解释器),
                _ => continue,
            }
        }
        None
    }

    /// 造一个桩 aid 仓：只有统一入口一个脚本，按给定的剧本行事。
    ///
    /// **桩替的是「引擎怎么交结果」，不是引擎本身**：剧本里写什么结果，
    /// 平台的客户端就得按信封的规矩读出什么——读不出、读歪了，这里就红。
    fn 造桩aid仓(目录: &Path, 剧本: &str) -> PathBuf {
        std::fs::create_dir_all(目录).expect("建桩仓");
        let 入口 = 目录.join(crate::services::engine_capabilities::图文统一入口);
        std::fs::write(
            &入口,
            format!(
                "import json, sys\n\
                 args = sys.argv[1:]\n\
                 request = args[args.index('--request') + 1]\n\
                 result = args[args.index('--result') + 1]\n\
                 {剧本}\n"
            ),
        )
        .expect("写桩入口");
        目录.to_path_buf()
    }

    fn 桩剧本交结果(状态: &str, 退出码: i32, schema: &str, 带产物: bool) -> String {
        let 产物 = if 带产物 {
            "[{\"name\": \"内容单元\", \"path\": \"/作品/units\", \"kind\": \"directory\"}]"
        } else {
            "[]"
        };
        // **诊断跟着状态走**：引擎的规矩是成功交空表、失败把话带出来。
        let 诊断 = if 状态 == "ok" {
            "[]"
        } else {
            "['引擎自己的一句话']"
        };
        format!(
            "json.dump({{'schema': '{schema}', 'engine': 'aid', \
             'capability': 'units build', 'status': '{状态}', 'exit_code': {退出码}, \
             'artifacts': {产物}, 'diagnostics': {诊断}}}, \
             open(result, 'w', encoding='utf-8'), ensure_ascii=False)\n\
             raise SystemExit({退出码})\n"
        )
    }

    #[test]
    fn 信封客户端把桩交的结果照单全收() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 目录 = tempfile::tempdir().unwrap();
        let 桩仓 = 造桩aid仓(&目录.path().join("aid仓"), &桩剧本交结果("ok", 0, 信封结果版本, true));
        let 结果 = 跑信封(
            &解释器,
            &桩仓,
            &编译请求(Path::new("/作品/docs"), Path::new("/作品/units")),
            Duration::from_secs(30),
        )
        .expect("桩交了成功结果");
        assert_eq!(结果.状态, "ok");
        assert_eq!(结果.退出码, 0);
        assert_eq!(结果.产物.len(), 1, "声明的产物要收进来：{结果:?}");
        assert_eq!(结果.产物[0].路径, PathBuf::from("/作品/units"));
        assert!(结果.诊断.is_empty(), "成功就没有诊断：{结果:?}");
        // （临时目录用完就删这件事，不在这里断言：别的用例也在并行跑
        // 信封，全盘扫「vp-aid-run-*」会看见人家正用着的目录——
        // 竞态假红。清理在 [`跑信封`] 的两条返回路径上都有，错也一样清。）
    }

    #[test]
    fn 信封说没成要把引擎的话带出来() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 目录 = tempfile::tempdir().unwrap();
        let 桩仓 = 造桩aid仓(
            &目录.path().join("aid仓"),
            &桩剧本交结果("usage", 1, 信封结果版本, false),
        );
        let 错 = 跑信封(
            &解释器,
            &桩仓,
            &校验请求(Path::new("/作品/docs")),
            Duration::from_secs(30),
        )
        .expect_err("usage 不是成功");
        let 文案 = 错.to_string();
        assert!(文案.contains("usage"), "状态词要原样带出来：{文案}");
        // **人话按契约层那份说**：那份映射只有一处，通道不另造词汇。
        assert!(文案.contains("用法错"), "{文案}");
        assert!(文案.contains("引擎自己的一句话"), "引擎的诊断要带出来：{文案}");
    }

    #[test]
    fn 结果信封的schema不对要红() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 目录 = tempfile::tempdir().unwrap();
        let 桩仓 = 造桩aid仓(
            &目录.path().join("aid仓"),
            &桩剧本交结果("ok", 0, "engine.result/9", true),
        );
        let 错 = 跑信封(
            &解释器,
            &桩仓,
            &编译请求(Path::new("/作品/docs"), Path::new("/作品/units")),
            Duration::from_secs(30),
        )
        .expect_err("schema 不对不许装没看见");
        assert!(
            错.to_string().contains("engine.result/9"),
            "要把来的 schema 说出来：{错}"
        );
    }

    #[test]
    fn 没交结果的信封不许当成功() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 目录 = tempfile::tempdir().unwrap();
        // **退 0 也不行**：结果信封是流程的唯一凭据，
        // 没有凭据的成功是假成功。
        let 桩仓 = 造桩aid仓(&目录.path().join("退0"), "raise SystemExit(0)\n");
        let 错 = 跑信封(
            &解释器,
            &桩仓,
            &校验请求(Path::new("/作品/docs")),
            Duration::from_secs(30),
        )
        .expect_err("没交结果不算成功");
        assert!(错.to_string().contains("这个成功认不了"), "{错}");

        // **退了非 0 又没交结果**：按进程的账说（退出码 + 口径）。
        let 桩仓 = 造桩aid仓(&目录.path().join("退3"), "raise SystemExit(3)\n");
        let 错 = 跑信封(
            &解释器,
            &桩仓,
            &校验请求(Path::new("/作品/docs")),
            Duration::from_secs(30),
        )
        .expect_err("没交结果不算成功");
        let 文案 = 错.to_string();
        assert!(文案.contains("结果信封没交出来"), "{文案}");
        assert!(文案.contains("退出码 3"), "进程的账要带上：{文案}");
    }
}
