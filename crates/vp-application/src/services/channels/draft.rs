//! 写母稿通道：用户的原话 → 母稿文件。
//!
//! **这是三步流水线的第 1 步**：平台自己的 LLM 写母稿，母稿落在
//! 平台自己拥有的母稿树 `data/works/docs/` 下（设计的 §5.3）。
//!
//! **格式照 aid 的内容契约**：aid 的编译器用 PyYAML 读 front matter，
//! `date` 不带引号会被读成日期对象，然后它以为「没写日期」，
//! 去 git 里找——平台的作品目录不在 git 里，于是编译报「找不到日期」。
//! 分类页的分类链必须是**嵌套块**（不能写成一行数组），
//! 且 `title` 必须**等于**链里的第一项（aid 的 G4 就查这一条）。
//! **键名从哪来**：读 aid 的闸门判据（`rules/tree-rules.json`），
//! 不在这儿写死。
//!
//! **树的形状读 aid 的规则文件**（`services/docs_tree.rs`）：
//! 分类页叫什么、哪些名字是保留名，都不在这儿写死。
//! 撞上保留名的东西 aid **一声不吭地跳过**——稿子写出来了，
//! 页面上没有，用户只会去怀疑编译器。
//!
//! **字段的口径也读 aid 的规则文件**（`services/tree_rules.rs`）：
//! 分类页要哪些字段、文章要哪些字段、标题要等于链里的第几项，
//! 全是 aid 的闸门判据，不在这儿写死。
//! 写死一份，aid 改了判据，平台这边还在按旧的写——
//! 闸门报的是「内容不合格」，用户会去改稿子，
//! 想不到是平台按着旧规则写的。
//!
//! **字段的上限也读 aid 的规则文件**（`services/content_contract.rs`）：
//! 标题与描述各能有多长，是 aid 的内容契约，不在这儿写死。
//! 写死一份，aid 改了上限，平台这边还在按旧的写——
//! 稿子写出来了，闸门报的是「内容不合格」。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use vp_domain::artifact::Modality;
use vp_executor_runtime::{执行通道, 通道错误};
use vp_provider::adapter::{GenerationRequest, ModelAdapter};

use super::单行json;
use crate::services::content_contract::{字段上限, 读上限};
use crate::services::creation::skeleton_writer::剥围栏;
use crate::services::docs_tree::{母稿树形状, 读形状};
use crate::services::layout::母稿树路径;
use crate::services::terminology::{词表, 读词表};
use crate::services::tree_rules::{字段路径, 核对两份规则, 读判据, 闸门判据};

/// 写母稿用的模型标识。
///
/// **固定值**，不从 `模型.models()` 里挑——那个列表可以是空的。
const 模型标识: &str = "draft-writer";

/// 写母稿通道：按人格与形象契约写母稿。
pub struct 写母稿通道 {
    /// 写稿的模型。
    模型: Arc<dyn ModelAdapter>,
    /// 人格提示：调用方拼好的那一段（人格契约 + 形象契约）。
    人格提示: String,
    /// 作品目录：母稿树 `<作品目录>/docs/` 在它下面。
    作品目录: PathBuf,
    /// aid 仓：母稿树的形状规则在它那儿。
    ///
    /// **为什么写母稿也要看 aid**：平台写的树是给 aid 编译的，
    /// 树的形状（分类页叫什么、哪些名字是保留名）是 aid 的规则。
    /// 平台自己写死一份，aid 改了规则，平台这边还在往保留名上写稿——
    /// 稿子写出来了，页面上没有。
    aid仓: PathBuf,
}

impl 写母稿通道 {
    /// 造一个写母稿通道。
    pub fn new(
        模型: Arc<dyn ModelAdapter>,
        人格提示: String,
        作品目录: PathBuf,
        aid仓: PathBuf,
    ) -> Self {
        Self {
            模型,
            人格提示,
            作品目录,
            aid仓,
        }
    }

    /// 母稿树：`<作品目录>/docs/`。
    pub fn 母稿树(&self) -> PathBuf {
        母稿树路径(&self.作品目录)
    }
}

impl 执行通道 for 写母稿通道 {
    fn 名称(&self) -> &str {
        "draft.write"
    }

    fn 权限(&self) -> &[&str] {
        &["write"]
    }

    fn 需人工确认(&self) -> bool {
        false
    }

    fn 时限(&self) -> Duration {
        Duration::from_secs(5 * 60)
    }

    fn 执行(&self, 输入: &str) -> Result<String, 通道错误> {
        // **先读形状**：形状不知道，写出去的稿子可能是编不出内容单元的。
        // 这时候连模型都不必叫——叫了也是白叫。
        let 形状 = 读形状(&self.aid仓).map_err(|错| 通道错误::Failed {
            name: "写母稿".into(),
            reason: 错,
        })?;
        // **再读判据**：母稿要有哪些字段、标题要等于链里的第几项，
        // 是 aid 的闸门判据。判据不知道，写出去的稿子过不了 aid 的闸门。
        let 判据 = 读判据(&self.aid仓).map_err(|错| 通道错误::Failed {
            name: "写母稿".into(),
            reason: 错,
        })?;
        // **两份规则要对得上**：对不上，平台不知道该写哪个键——
        // 与其写一个错的，不如当场说清。
        核对两份规则(&形状, &判据).map_err(|错| 通道错误::Failed {
            name: "写母稿".into(),
            reason: 错,
        })?;
        // **再读上限**：标题与描述各能有多长，是 aid 的内容契约。
        // 上限不知道，平台就只能按自己那份写——稿子写出来了，
        // aid 的闸门报「内容不合格」，用户会去改稿子。
        let 上限 = 读上限(&self.aid仓).map_err(|错| 通道错误::Failed {
            name: "写母稿".into(),
            reason: 错,
        })?;
        // **再读词表**：标题与正文里的用词，是 aid 声明的术语纪律。
        // 词表不知道，平台就按自己那份写——稿子写出来了、发上去了，
        // **没人说得清是哪儿不对**：aid 那边只是「内容不合格」。
        let 词表 = 读词表(&self.aid仓).map_err(|错| 通道错误::Failed {
            name: "写母稿".into(),
            reason: 错,
        })?;

        let 请求 = GenerationRequest {
            provider_id: self.模型.provider_id().to_string(),
            model_id: 模型标识.to_string(),
            system_prompt: format!(
                "{}\n\n{}",
                self.人格提示,
                母稿格式提示(&形状, &上限, &词表)
            ),
            // **用户的原话进 user_prompt，一字不改**：
            // 改写用户的话是人格层的事，不是通道的事。
            user_prompt: 输入.to_string(),
            context: Vec::new(),
            modality: Modality::Text,
            parameters: Default::default(),
        };
        // 先校验再调模型：输入是空的时候请求不合法，
        // 在调模型之前就红（省一次调用）。
        请求.validate().map_err(|错| 通道错误::Failed {
            name: "写母稿".into(),
            reason: format!("请求不合法：{错}"),
        })?;
        let 响应 = self.模型.generate(&请求).map_err(|错| 通道错误::Failed {
            name: "写母稿".into(),
            reason: format!("模型这一趟没成：{错}"),
        })?;

        let 值: serde_json::Value =
            serde_json::from_str(剥围栏(&响应.content)).map_err(|错| 通道错误::Failed {
                name: "写母稿".into(),
                reason: format!("模型给的不是合法 JSON：{错}"),
            })?;
        let 分类 = 取字段(&值, "分类")?;
        let 标题 = 取字段(&值, "标题")?;
        let 描述 = 取可省字段(&值, "描述");
        let 正文 = 取可省字段(&值, "正文");

        校验名字(&分类, "分类", 上限.标题上限)?;
        校验名字(&标题, "标题", 上限.标题上限)?;
        if 描述.chars().count() > 上限.描述上限 {
            return Err(通道错误::Failed {
                name: "写母稿".into(),
                reason: format!(
                    "模型给的「描述」有 {} 个字，超过 {} 字的上限（aid 的内容契约上限）",
                    描述.chars().count(),
                    上限.描述上限
                ),
            });
        }
        // **文章要哪些字段**：aid 的判据。缺了当场停——
        // 稿子写出来，页面上少一句话，没人说得清是怎么少的。
        核文章字段(&判据, &描述)?;
        // **用词也要核**：标题、分类名与正文里的词，是 aid 的术语纪律。
        // 写了带禁词的稿子——稿子编译得出来、发得出去，
        // 可它一进文章就是「标题党」。**当场停**，人还能改。
        核用词(&词表, &分类, &标题, &描述, &正文)?;

        // **撞保留名就不写**：撞上的稿子 aid 编不出内容单元——
        // 稿子还在，页面上没有。用户只会去怀疑编译器。
        let 稿件相对 = PathBuf::from(&分类).join(format!("{标题}.md"));
        if let Some(撞) = 形状.查撞名(&稿件相对) {
            return Err(通道错误::Failed {
                name: "写母稿".into(),
                reason: 撞,
            });
        }

        let 日期 = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let 母稿树 = self.母稿树();
        let 分类目录 = 母稿树.join(&分类);
        let 稿件路径 = 分类目录.join(format!("{标题}.md"));
        std::fs::create_dir_all(&分类目录).map_err(|错| 通道错误::Failed {
            name: "写母稿".into(),
            reason: format!("{} 建不出来：{错}", 分类目录.display()),
        })?;
        std::fs::write(&稿件路径, 母稿正文(&标题, &日期, &描述, &正文)).map_err(|错| {
            通道错误::Failed {
                name: "写母稿".into(),
                reason: format!("{} 写不出去：{错}", 稿件路径.display()),
            }
        })?;
        补索引链(&母稿树, &分类, &日期, &形状, &判据)?;

        // **相对路径从真路径算出来**：作品目录下的哪一层叫什么，
        // 布局那一处说了算（`services/layout.rs`）。
        let 相对 = 稿件路径.strip_prefix(&self.作品目录).map_err(|错| {
            通道错误::Failed {
                name: "写母稿".into(),
                reason: format!("稿件路径不在作品目录底下：{错}"),
            }
        })?;
        单行json(&serde_json::json!({
            "doc": 相对.to_string_lossy(),
            "分类": 分类,
            "标题": 标题,
            "路径": 稿件路径.to_string_lossy(),
        }))
    }
}

/// 母稿的正文模板。
///
/// **`date` 必须带引号**：aid 的编译器用 PyYAML 读 front matter，
/// 不带引号会被读成日期对象，然后它以为「没写日期」，去 git 里找——
/// 平台的作品目录不在 git 里，于是编译报「找不到日期」。
fn 母稿正文(标题: &str, 日期: &str, 描述: &str, 正文: &str) -> String {
    format!(
        "---\ntitle: {}\ndate: {}\ndescription: {}\n---\n\n# {}\n\n{}\n",
        yaml引号(标题),
        yaml引号(日期),
        yaml引号(描述),
        标题,
        正文
    )
}

/// 分类页的正文模板。
///
/// **分类链的键名读判据**（`rules/tree-rules.json` 的
/// `category_title_equals`）：链的键、链里那一列的键、
/// 标题要等于链里的第几项——全是 aid 的规则。
/// 写死一份，aid 改了判据，平台这边还在按旧的写，
/// 闸门报的是「内容不合格」，用户会去改稿子。
///
/// **分类链必须是嵌套块**（不能写成一行数组），
/// 且 `title` 必须**等于**链里的那一项（aid 的 G4 就查这一条）。
///
/// **链里那一列的键名从判据来**（叫什么不是平台说了算）：
/// 判据里没这一列就是规则文件坏了——当场报错，
/// 别拿一个猜的键名去写 front matter。
fn 索引正文(
    分类: &str,
    日期: &str,
    形状: &母稿树形状,
    判据: &闸门判据,
) -> Result<String, 通道错误> {
    let 头 = format!(
        "---\ntitle: {}\ndate: {}\ndescription: {}\n",
        yaml引号(分类),
        yaml引号(日期),
        yaml引号(&format!("{分类}的母稿")),
    );
    // **规则说不报就不报**：写了没人读，多余的字段也是漂移源。
    if !形状.分类页要报分类名 {
        return Ok(format!("{头}---\n\n# {分类}\n"));
    }
    let 链里的名 = 判据.链里的名().ok_or_else(|| 通道错误::Failed {
        name: "写母稿".into(),
        reason: format!(
            "aid 的闸门判据里没有分类链那一列的键名（{}）——分类页写不出来",
            判据.标题等于.原文
        ),
    })?;
    // **标题要等于链里的第几项**：平台只写得出第一项。
    // 规则要第 N 项（N ≠ 0）——当场停，别写一个对不上的分类页。
    if 判据.标题取第几个() != 0 {
        return Err(通道错误::Failed {
            name: "写母稿".into(),
            reason: format!(
                "aid 的闸门判据要分类页的标题等于分类链里的第 {} 项——\
                 平台只写得出一项的链",
                判据.标题取第几个()
            ),
        });
    }
    // **分类页要哪些字段**：平台写得出来的就那几样。
    // 规则要别的字段 → 当场报错，别写一个不合规的分类页出去。
    核分类页字段(判据)?;
    Ok(format!(
        "{头}{}:\n  {}:\n    - {}\n---\n\n# {}\n",
        判据.分类链键(),
        链里的名,
        yaml引号(分类),
        分类
    ))
}

/// 按判据核一遍分类页写得对不对。
///
/// **平台写得出来的字段**：标题、日期、描述、分类链。
/// 判据要别的字段——**当场报错**：写出去的分类页不合规，
/// 而闸门报的是「内容不合格」，用户会以为稿子写坏了。
fn 核分类页字段(判据: &闸门判据) -> Result<(), 通道错误> {
    let 链里的名 = 判据.链里的名().unwrap_or_default();
    let 写了 = [
        字段路径::单段("title"),
        字段路径::单段("date"),
        字段路径::单段("description"),
        字段路径::两级(判据.分类链键(), 链里的名),
    ];
    for 路径 in &判据.分类页要哪些字段 {
        if !写了.iter().any(|写| 写.同一字段(路径)) {
            return Err(通道错误::Failed {
                name: "写母稿".into(),
                reason: format!(
                    "aid 的闸门判据要求分类页有「{}」——平台写不出来\
                     （平台写得出来的就标题、日期、描述与分类链）",
                    路径.原文
                ),
            });
        }
    }
    Ok(())
}

/// 按判据核一遍文章写得对不对。
///
/// **aid 的判据要哪些字段，平台就写得出哪些**：
/// 标题、日期、描述。判据要别的字段 → **当场报错**，
/// 别写一个不合规的稿子出去。
///
/// **描述不许是空的**：判据把它列成必填，
/// 而它是页面上那句话——空着就是「页面上少一句话」，
/// 而没人说得清是怎么少的。
fn 核文章字段(判据: &闸门判据, 描述: &str) -> Result<(), 通道错误> {
    for 路径 in &判据.文章要哪些字段 {
        if 路径.同一字段(&字段路径::单段("title")) {
            // 标题已经校验过非空。
            continue;
        }
        if 路径.同一字段(&字段路径::单段("date")) {
            // 日期平台自己写。
            continue;
        }
        if 路径.同一字段(&字段路径::单段("description")) {
            if 描述.trim().is_empty() {
                return Err(通道错误::Failed {
                    name: "写母稿".into(),
                    reason: "模型没给「描述」——aid 的判据要求文章有 description，\
                             页面上那句话就是它（重写一篇）"
                        .into(),
                });
            }
            continue;
        }
        return Err(通道错误::Failed {
            name: "写母稿".into(),
            reason: format!(
                "aid 的闸门判据要求文章有「{}」——平台写不出来\
                 （平台写得出来的就标题、日期与描述）",
                路径.原文
            ),
        });
    }
    Ok(())
}

/// 按 aid 的术语词表核一遍用词。
///
/// **核的是写出去的四个字段**：分类名、标题、描述、正文。
/// 分类名与标题是**名字**（aid 那边也拿它们当名字核），
/// 描述与正文是**正文**。
///
/// **软词不拦**：常见行话与标题懒词只进提示词。
/// 拿它们当硬错，平台就成了编辑器——人得自己决定改不改。
///
/// **报错要点名是哪个词**：只说「用词不合格」，
/// 人得自己回去找那句是哪儿写的。
fn 核用词(
    词表: &词表,
    分类: &str,
    标题: &str,
    描述: &str,
    正文: &str,
) -> Result<(), 通道错误> {
    let mut 违规 = Vec::new();
    违规.extend(词表.核命名(分类));
    违规.extend(词表.核标题(标题));
    违规.extend(词表.核正文(描述));
    违规.extend(词表.核正文(正文));
    if 违规.is_empty() {
        return Ok(());
    }
    let 说明: Vec<String> = 违规.iter().map(|条| 条.说明()).collect();
    Err(通道错误::Failed {
        name: "写母稿".into(),
        reason: format!(
            "用词不合 aid 的术语纪律：{}（重写一篇）",
            说明.join("；")
        ),
    })
}

/// YAML 的单引号标量：里面的单引号要写成两个。
///
/// **不转义会怎样**：标题里有一个 `'`，YAML 就读不出那个字段，
/// aid 的 G4 会报「分类页缺 title」——错在平台这边，现象在 aid 那边。
fn yaml引号(值: &str) -> String {
    format!("'{}'", 值.replace('\'', "''"))
}

/// 补齐缺失的分类页链。
///
/// **从分类目录往上补到母稿树为止，母稿树自己那一层不补**：
/// 母稿树根部的分类页不在编译器的目录链里
/// （`read_index_chain` 只看文章的上级目录），
/// 而它自己会被编译成一个内容单元——**那一级报不出分类名，编译会直接失败**。
///
/// **分类页的文件名读规则文件**（`index_file`）：写死一份，
/// aid 改了名字，平台这边补的分类页就补错了地方。
fn 补索引链(
    母稿树: &Path,
    分类: &str,
    日期: &str,
    形状: &母稿树形状,
    判据: &闸门判据,
) -> Result<(), 通道错误> {
    let mut 当前 = 母稿树.join(分类);
    while 当前 != 母稿树 {
        let 索引 = 当前.join(&形状.分类页文件名);
        if !索引.is_file() {
            let 名字 = 当前
                .file_name()
                .map(|名| 名.to_string_lossy().into_owned())
                .unwrap_or_else(|| 分类.to_string());
            let 正文 = 索引正文(&名字, 日期, 形状, 判据)?;
            std::fs::write(&索引, 正文).map_err(|错| 通道错误::Failed {
                name: "写母稿".into(),
                reason: format!("{} 写不出去：{错}", 索引.display()),
            })?;
        }
        let Some(上级) = 当前.parent() else {
            break;
        };
        当前 = 上级.to_path_buf();
    }
    Ok(())
}

/// 取一个必填的文字字段。
fn 取字段(值: &serde_json::Value, 名字: &str) -> Result<String, 通道错误> {
    值.get(名字)
        .and_then(|项| 项.as_str())
        .map(|文字| 文字.trim().to_string())
        .filter(|文字| !文字.is_empty())
        .ok_or_else(|| 通道错误::Failed {
            name: "写母稿".into(),
            reason: format!("模型给的 JSON 里没有「{名字}」这一项（要一段非空的文字）"),
        })
}

/// 取一个可以缺的文字字段。
///
/// **缺了不报错**——描述与正文缺了，稿子还是稿子；
/// 分类与标题缺了，稿子连文件名都定不下来，那才是错。
fn 取可省字段(值: &serde_json::Value, 名字: &str) -> String {
    值.get(名字)
        .and_then(|项| 项.as_str())
        .map(|文字| 文字.trim().to_string())
        .unwrap_or_default()
}

/// 校验分类与标题。
///
/// **不许含路径分隔符与 `..`**：这两个字段直接变成目录名与文件名，
/// 模型给一个 `../../etc/passwd` 出来就是往树外写文件。
///
/// **长度上限读 aid 的内容契约**（`services/content_contract.rs`）：
/// 标题有上限，分类页的标题也是同一个字段、同一个上限。
/// 平台先拦下来，别让下一道闸才报「内容不合格」。
fn 校验名字(名字: &str, 字段: &str, 上限: usize) -> Result<(), 通道错误> {
    if 名字.trim().is_empty() {
        return Err(通道错误::Failed {
            name: "写母稿".into(),
            reason: format!("模型给的「{字段}」是空的"),
        });
    }
    if 名字.contains('/') || 名字.contains('\\') {
        return Err(通道错误::Failed {
            name: "写母稿".into(),
            reason: format!(
                "模型给的「{字段}」里有路径分隔符（{名字}）：分类与标题只能是目录名与文件名"
            ),
        });
    }
    if 名字.contains("..") || 名字 == "." {
        return Err(通道错误::Failed {
            name: "写母稿".into(),
            reason: format!("模型给的「{字段}」里有上一级目录（{名字}）：不许往树外写文件"),
        });
    }
    let 宽 = 名字.chars().count();
    if 宽 > 上限 {
        return Err(通道错误::Failed {
            name: "写母稿".into(),
            reason: format!(
                "模型给的「{字段}」有 {宽} 个字，超过 {上限} 字的上限（aid 的内容契约上限）"
            ),
        });
    }
    Ok(())
}

/// 母稿的输出格式提示。
///
/// **形状一次说全**：模型少给一个字段，下游就少一块。
///
/// **禁用的名字按规则文件现算**：保留名是 aid 的规则，
/// 写死一份，aid 改了规则，平台这边还在叫模型用那些名字。
///
/// **长度上限也按规则文件现算**：aid 改了上限，
/// 平台这边还在叫模型按旧上限写——模型照着旧上限写出来的稿子，
/// 闸门报的是「内容不合格」。
///
/// **用词也是按规则文件现算**：aid 的术语词表说哪些词不许用，
/// 平台这边就把那些词列给模型看。**先说给模型听**，
/// 比写完了再报错省一趟。
fn 母稿格式提示(形状: &母稿树形状, 上限: &字段上限, 词表: &词表) -> String {
    format!(
        "{母稿格式底稿}\n\n不许用的名字（撞上了那一篇编不出内容单元）：{}\n\n\
         分类与标题都不许超过 {} 个字。\n\n{}",
        禁用的名字(形状),
        上限.标题上限,
        词表.提示()
    )
}

/// 列出让模型避开的名字。
///
/// **从形状里算出来**：保留文件名、保留目录名、保留前缀、分类页文件名。
fn 禁用的名字(形状: &母稿树形状) -> String {
    let mut 项: Vec<String> = Vec::new();
    for 名 in &形状.保留文件名 {
        项.push(format!("文件名 {名}"));
    }
    for 名 in &形状.保留目录名 {
        项.push(format!("目录名 {名}"));
    }
    for 前缀 in &形状.保留目录前缀 {
        项.push(format!("以 {前缀} 开头的目录"));
    }
    项.push(format!("文件名 {}", 形状.分类页文件名));
    项.join("、")
}

/// 母稿格式提示的底稿（不含禁用的名字——那部分按规则文件现算）。
const 母稿格式底稿: &str = "\
你是这个数字创作人的作者。写一篇母稿。

只输出一份 JSON，不要 markdown 代码围栏，不要任何解释。形状：
{\"分类\":\"<分类>\",\"标题\":\"<标题>\",\"描述\":\"<一句话描述>\",\"正文\":\"<正文>\"}

规矩：
- 分类：这一篇归到哪个分类下。只能是一个目录名，不许带斜杠，不许带上一级目录。
- 标题：这篇的标题。只能是一个文件名，不许带斜杠，不许带上一级目录。
- 描述：一句话，说明这篇讲什么。
- 正文：正文本体，用 markdown。";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::content_contract::测试件::{写上限, 上限表};
    use crate::services::creation::test_support::{假模型, 草稿json};
    use crate::services::docs_tree::测试件::写规则;
    use crate::services::terminology::测试件::{写词表, 词表文本};
    use crate::services::tree_rules::测试件::{写判据, 造aid仓};

    /// 一套现场：作品目录与「aid 仓」（母稿树的形状规则在它那儿）。
    ///
    /// **两个目录分开**：作品目录是平台写的树，aid 仓是读规则的地方。
    fn 现场() -> (tempfile::TempDir, tempfile::TempDir, PathBuf) {
        let 作品 = tempfile::tempdir().unwrap();
        let 引擎 = tempfile::tempdir().unwrap();
        let aid = 造aid仓(引擎.path());
        // **上限表也在那儿**：写母稿通道要读它（aid 的内容契约）。
        写上限(&aid, 上限表);
        // **词表也在那儿**：写母稿通道要读它（aid 的术语纪律）。
        写词表(&aid, 词表文本);
        (作品, 引擎, aid)
    }

    #[test]
    fn 写母稿会补齐索引链() {
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(假模型(草稿json()));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 输出 = 通道.执行("写一篇讲行锁的").expect("执行");
        let 值: serde_json::Value = serde_json::from_str(&输出).expect("单行 JSON");

        let 相对 = 值["doc"].as_str().expect("doc");
        assert_eq!(相对, "docs/技术/行锁是怎么回事.md", "母稿落在分类目录里：{相对}");
        let 稿件 = 目录.path().join(相对);
        assert!(稿件.is_file(), "{稿件:?} 要真的落盘");
        let 文本 = std::fs::read_to_string(&稿件).unwrap();
        assert!(文本.contains("date: '"), "日期必须带引号：{文本}");
        let 分类页 = 稿件.parent().unwrap().join("_index.md");
        assert!(分类页.is_file(), "分类页要补上");
        let 分类文本 = std::fs::read_to_string(&分类页).unwrap();
        assert!(分类文本.contains("cascade:"), "{分类文本}");
    }

    #[test]
    fn 分类页的分类名与标题对得上() {
        // aid 的 G4 查这一条：`title` 必须**等于** `cascade.categories[0]`。
        // 分类名与标题各写各的，aid 那边才会报「对不上」。
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(假模型(草稿json()));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        通道.执行("写一篇讲行锁的").expect("执行");
        let 分类页 = 目录.path().join("docs").join("技术").join("_index.md");
        let 文本 = std::fs::read_to_string(&分类页).unwrap();
        assert!(文本.contains("title: '技术'"), "{文本}");
        assert!(文本.contains("- '技术'"), "{文本}");
    }

    #[test]
    fn 母稿树根部不补索引页() {
        // 母稿树根部的分类页 **不在编译器的目录链里**，
        // 而它自己会被编译成一个内容单元——那一级报不出分类名，
        // 编译会直接失败。所以只补到母稿树为止。
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(假模型(草稿json()));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        通道.执行("写一篇讲行锁的").expect("执行");
        assert!(
            !目录.path().join("docs").join("_index.md").exists(),
            "母稿树根部不补索引页——补了编译会失败"
        );
    }

    #[test]
    fn 输出是单行的() {
        // 步骤之间靠 `{history}` 按行切开传字段——多行会被下一步切碎。
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(假模型(草稿json()));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 输出 = 通道.执行("写一篇讲行锁的").expect("执行");
        assert!(!输出.contains('\n'), "输出里不许有换行：{输出}");
        assert_eq!(输出.lines().count(), 1, "输出必须是一行：{输出}");
    }

    #[test]
    fn 分类里有斜杠要被拦住() {
        // 分类直接变成目录名：模型给一个 `../..` 出来就是往树外写文件。
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(假模型(
            r#"{"分类":"技术/子目录","标题":"一篇文章","描述":"d","正文":"p"}"#.into(),
        ));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("分类里有斜杠不行");
        assert!(错.to_string().contains("路径分隔符"), "{err}", err = 错);
    }

    #[test]
    fn 分类里有上一级目录要被拦住() {
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(假模型(
            r#"{"分类":"..","标题":"一篇文章","描述":"d","正文":"p"}"#.into(),
        ));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("分类里有上一级目录不行");
        assert!(错.to_string().contains("上一级目录"), "{err}", err = 错);
    }

    #[test]
    fn 标题太长要被拦住() {
        // 上限是 aid 的内容契约上限——超了 aid 的校验会报不合格。
        let (目录, _引擎, aid) = 现场();
        let 上限 = 读上限(&aid).expect("读上限");
        let 长标题 = "标".repeat(上限.标题上限 + 1);
        let 模型 = Arc::new(假模型(
            serde_json::json!({"分类":"技术","标题":长标题,"描述":"d","正文":"p"}).to_string(),
        ));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("太长的标题不行");
        assert!(
            错.to_string().contains(&上限.标题上限.to_string()),
            "{err}",
            err = 错
        );
    }

    #[test]
    fn 长度上限照aid的规则文件来() {
        // **写死一份上限就是又造一个漂移源**：aid 改了上限，
        // 平台这边还在按旧的写——稿子写出来了，闸门报「内容不合格」，
        // 用户会去改稿子，想不到是平台按着旧上限写的。
        let (目录, 引擎, _aid) = 现场();
        let aid = 引擎.path().join("aid");
        // **把上限改小**：改的是「引擎改了规则」这件事。
        let 改小 = 上限表.replace(r#""title": 80"#, r#""title": 10"#);
        assert_ne!(改小, 上限表, "上限表里没改到 title");
        写上限(&aid, &改小);
        let 模型 = Arc::new(假模型(
            serde_json::json!({"分类":"技术","标题":"标".repeat(11),"描述":"d","正文":"p"}).to_string(),
        ));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("按新上限该拦住");
        let 文案 = 错.to_string();
        assert!(文案.contains("10"), "要说清上限：{文案}");
        // **不许落盘**：超限的稿子写出去就是一篇不合格的稿子。
        assert!(
            !目录.path().join("docs").join("技术").exists(),
            "超限的稿子不该落盘"
        );
    }

    #[test]
    fn 上限表不在要报错() {
        // **上限不知道就别写**：按自己那份上限写出来的东西，
        // aid 那边认不出来——闸门报的是「内容不合格」。
        let 目录 = tempfile::tempdir().unwrap();
        let 引擎 = tempfile::tempdir().unwrap();
        // 只有形状与判据，没有上限表。
        let aid = crate::services::tree_rules::测试件::造aid仓(引擎.path());
        let 模型 = Arc::new(假模型(草稿json()));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("上限表不在");
        let 文案 = 错.to_string();
        assert!(文案.contains("读不到"), "{文案}");
        assert!(
            文案.contains("content-contract.json"),
            "要说清是哪个文件：{文案}"
        );
    }

    #[test]
    fn 模型没给标题要报错并点名() {
        // serde 的英文原文（「missing field」）不许出现在报错里——
        // 用户看不懂那句话说的是哪个字段。
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(假模型(r#"{"分类":"技术","正文":"p"}"#.into()));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("缺标题不行");
        let 文案 = 错.to_string();
        assert!(文案.contains("标题"), "要点名缺的是哪个字段：{文案}");
        assert!(!文案.contains("missing field"), "{文案}");
    }

    #[test]
    fn 模型给的不是json要报错() {
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(假模型("今天天气不错。".into()));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("不是 JSON 不行");
        assert!(错.to_string().contains("JSON"), "{err}", err = 错);
    }

    #[test]
    fn 输入是空的在调模型之前就红() {
        // 空输入调一次模型是白花钱——请求先红。
        let (目录, _引擎, aid) = 现场();
        let 通道 = 写母稿通道::new(
            Arc::new(假模型(String::new())),
            "你是老兵".into(),
            目录.path().to_path_buf(),
            aid,
        );
        let 错 = 通道.执行("   ").expect_err("空输入不行");
        assert!(错.to_string().contains("请求不合法"), "{err}", err = 错);
    }

    /// 记下系统提示的假模型。
    ///
    /// **为什么要记**：提示词里的词表是**读来的**——
    /// 平台自己写死一份，叫模型避让的就是旧的词。
    #[derive(Debug)]
    struct 记提示的模型 {
        回话: String,
        提示: std::sync::Mutex<Option<String>>,
    }

    impl vp_provider::adapter::ModelAdapter for 记提示的模型 {
        fn provider_id(&self) -> &str {
            "fake"
        }
        fn models(&self) -> Vec<vp_provider::adapter::ModelDescriptor> {
            Vec::new()
        }
        fn supports(&self, _modality: Modality) -> bool {
            true
        }
        fn generate(
            &self,
            请求: &vp_provider::adapter::GenerationRequest,
        ) -> Result<vp_provider::adapter::GenerationResponse, vp_provider::adapter::ProviderError> {
            *self.提示.lock().unwrap() = Some(请求.system_prompt.clone());
            Ok(vp_provider::adapter::GenerationResponse {
                content: self.回话.clone(),
                model_version: None,
                usage: None,
            })
        }
    }

    #[test]
    fn 提示里要带上读来的词表() {
        // **先说给模型听**：叫模型按旧的词表避让，
        // 与平台按旧的词表核，是同一个漂移源。
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(记提示的模型 {
            回话: 草稿json(),
            提示: std::sync::Mutex::new(None),
        });
        let 通道 = 写母稿通道::new(模型.clone(), "你是老兵".into(), 目录.path().to_path_buf(), aid);
        通道.执行("写一篇讲行锁的").expect("执行");
        let 提示 = 模型.提示.lock().unwrap().clone().expect("记下提示");
        assert!(提示.contains("揭秘"), "标题禁词要进提示：{提示}");
        assert!(提示.contains("管线"), "硬禁词要进提示：{提示}");
        assert!(提示.contains("沉淀"), "软词也要提醒：{提示}");
    }

    #[test]
    fn 标题里有禁词要拦住并点名() {
        // **当场停**：写了带禁词的稿子——它编得出、发得出去，
        // 可它一进文章就是「标题党」。
        let (目录, _引擎, aid) = 现场();
        let 回话 = serde_json::json!({
            "分类": "技术",
            "标题": "揭秘行锁的底层机制",
            "描述": "讲清楚行锁到底锁的是什么。",
            "正文": "行锁锁的是索引记录。"
        })
        .to_string();
        let 模型 = Arc::new(假模型(回话));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇讲行锁的").expect_err("标题有禁词");
        let 文案 = 错.to_string();
        assert!(文案.contains("揭秘"), "要点名是哪个词：{文案}");
        assert!(文案.contains("直接说这一节讲什么"), "要把怎么改带出来：{文案}");
        // **不许落盘**：带禁词的稿子写出去就是一篇标题党的稿子。
        assert!(
            !目录.path().join("docs").join("技术").exists(),
            "带禁词的稿子不该落盘"
        );
    }

    #[test]
    fn 正文里有禁词要拦住并点名() {
        let (目录, _引擎, aid) = 现场();
        let 回话 = serde_json::json!({
            "分类": "技术",
            "标题": "行锁是怎么回事",
            "描述": "讲清楚行锁到底锁的是什么。",
            "正文": "这条管线的三个抓手。"
        })
        .to_string();
        let 模型 = Arc::new(假模型(回话));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇讲行锁的").expect_err("正文有禁词");
        let 文案 = 错.to_string();
        assert!(文案.contains("管线"), "要点名是哪个词：{文案}");
        assert!(!目录.path().join("docs").join("技术").exists(), "不该落盘");
    }

    #[test]
    fn 词表不在要报错() {
        // **词表不知道就别写**：按自己那份词表写出来的东西，
        // aid 那边认不出来——报的是「内容不合格」，用户会去改稿子。
        let 目录 = tempfile::tempdir().unwrap();
        let 引擎 = tempfile::tempdir().unwrap();
        let aid = 造aid仓(引擎.path());
        // 只有形状、判据与上限表，没有词表。
        写上限(&aid, 上限表);
        let 模型 = Arc::new(假模型(草稿json()));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("词表不在");
        let 文案 = 错.to_string();
        assert!(文案.contains("读不到"), "{文案}");
        assert!(文案.contains("terminology.json"), "要说清是哪个文件：{文案}");
    }

    #[test]
    fn 改了词表平台跟着改() {
        // **aid 改了词表，平台这边要跟着改**：
        // 平台自己写死一份，就是又造一个漂移源。
        let (目录, _引擎, aid) = 现场();
        let 改过的 = 词表文本.replace(r#""揭秘": "直接说这一节讲什么""#, r#""行锁": "换个说法""#);
        assert_ne!(改过的, 词表文本, "词表里没改到 揭秘");
        写词表(&aid, &改过的);
        let 回话 = serde_json::json!({
            "分类": "技术",
            "标题": "行锁是怎么回事",
            "描述": "讲清楚行锁到底锁的是什么。",
            "正文": "行锁锁的是索引记录。"
        })
        .to_string();
        let 模型 = Arc::new(假模型(回话));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇讲行锁的").expect_err("按新词表该拦住");
        assert!(错.to_string().contains("行锁"), "{err}", err = 错);
    }

    #[test]
    fn 通道的声明要跟契约对上() {
        // `docs/kernel.md` §2.9.1 的通道清单：权限 `write`、不需人工确认、5 分钟。
        let (目录, _引擎, aid) = 现场();
        let 通道 = 写母稿通道::new(
            Arc::new(假模型(String::new())),
            "你是老兵".into(),
            目录.path().to_path_buf(),
            aid,
        );
        assert_eq!(通道.名称(), "draft.write");
        assert_eq!(通道.权限(), &["write"]);
        assert!(!通道.需人工确认());
        assert_eq!(通道.时限().as_secs(), 300);
    }

    #[test]
    fn 分类撞保留名要被拦住() {
        // **`images` 是保留目录**：稿子写出来了，页面上没有——
        // 那是「最难查的那种问题」，人只会去怀疑编译器。
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(假模型(
            r#"{"分类":"images","标题":"一篇文章","描述":"d","正文":"p"}"#.into(),
        ));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("保留目录不行");
        assert!(错.to_string().contains("保留目录"), "{err}", err = 错);
        // **不许写出去**：写出去了就是一篇编不出内容单元的稿子。
        assert!(
            !目录.path().join("docs").join("images").exists(),
            "撞保留名的稿子不该落盘"
        );
    }

    #[test]
    fn 标题撞保留文件名要被拦住() {
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(假模型(
            r#"{"分类":"技术","标题":"README","描述":"d","正文":"p"}"#.into(),
        ));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("保留文件名不行");
        assert!(错.to_string().contains("保留文件名"), "{err}", err = 错);
    }

    #[test]
    fn 分类页的名字与分类链的键照规则文件来() {
        // **写死一份形状就是又造一个漂移源**：aid 改了规则文件，
        // 平台这边还在补旧的分类页——那一级的分类名就报不出来。
        let (目录, 引擎, _aid) = 现场();
        let 规则 = crate::services::docs_tree::测试件::规则
            .replace("_index.md", "_cat.md")
            .replace("\"cascade\"", "\"分类链\"");
        // **规则文件写在 aid 仓里**：通道读的是那儿那一份。
        let aid = 引擎.path().join("aid");
        写规则(&aid, &规则);
        // **两份规则要一起改**：形状说键叫「分类链」，判据也得说「分类链」——
        // 对不上平台当场就停（那是另一个用例）。
        写判据(
            &aid,
            &crate::services::tree_rules::测试件::判据.replace("cascade", "分类链"),
        );
        let 模型 = Arc::new(假模型(草稿json()));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        通道.执行("写一篇讲行锁的").expect("执行");
        let 分类页 = 目录.path().join("docs").join("技术").join("_cat.md");
        assert!(分类页.is_file(), "分类页要照规则文件的名字写");
        let 文本 = std::fs::read_to_string(&分类页).unwrap();
        assert!(文本.contains("分类链:"), "分类链的键要照规则文件写：{文本}");
    }

    #[test]
    fn 分类链里那一列的键照判据来() {
        // **判据里那一列叫什么，平台就写什么**：
        // 写死一份，aid 改了判据，平台这边还在写旧的——
        // 闸门报「分类页缺那一列」，而用户只看到「内容不合格」。
        let (目录, 引擎, _aid) = 现场();
        let aid = 引擎.path().join("aid");
        写判据(
            &aid,
            &crate::services::tree_rules::测试件::判据.replace("categories", "分类列"),
        );
        let 模型 = Arc::new(假模型(草稿json()));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        通道.执行("写一篇讲行锁的").expect("执行");
        let 分类页 = 目录.path().join("docs").join("技术").join("_index.md");
        let 文本 = std::fs::read_to_string(&分类页).unwrap();
        assert!(文本.contains("分类列:"), "链里那一列要照判据写：{文本}");
        assert!(!文本.contains("categories:"), "旧的那一列不许还留着：{文本}");
    }

    #[test]
    fn 两份规则对不上要报错() {
        // **形状规则与闸门判据对不上**：平台不知道该写哪个键——
        // 与其写一个错的，不如当场说清。
        let (目录, 引擎, _aid) = 现场();
        let aid = 引擎.path().join("aid");
        写判据(
            &aid,
            &crate::services::tree_rules::测试件::判据.replace("cascade", "chain"),
        );
        let 模型 = Arc::new(假模型(草稿json()));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("两份规则对不上");
        let 文案 = 错.to_string();
        assert!(文案.contains("两份规则对不上"), "{文案}");
        // **不许落盘**：写出去的分类页引擎读不到那个键。
        assert!(
            !目录.path().join("docs").join("技术").exists(),
            "两份规则对不上时不该落盘"
        );
    }

    #[test]
    fn 模型没给描述要报错() {
        // **aid 的判据把描述列成必填**：描述是页面上那句话，
        // 空着就是「页面上少一句话」，而没人说得清是怎么少的。
        let (目录, _引擎, aid) = 现场();
        let 模型 = Arc::new(假模型(
            serde_json::json!({
                "分类": "技术",
                "标题": "行锁是怎么回事",
                "正文": "正文。",
            })
            .to_string(),
        ));
        let 通道 = 写母稿通道::new(模型, "你是老兵".into(), 目录.path().to_path_buf(), aid);
        let 错 = 通道.执行("写一篇").expect_err("没给描述");
        let 文案 = 错.to_string();
        assert!(文案.contains("描述"), "{文案}");
        assert!(
            !目录.path().join("docs").join("技术").exists(),
            "不合规的稿子不该落盘"
        );
    }

    #[test]
    fn 规则文件不在要报错() {
        // **形状不知道就别写**：按自己那份编出来的东西，aid 那边认不出来。
        let 目录 = tempfile::tempdir().unwrap();
        let 引擎 = tempfile::tempdir().unwrap();
        let 模型 = Arc::new(假模型(草稿json()));
        let 通道 = 写母稿通道::new(
            模型,
            "你是老兵".into(),
            目录.path().to_path_buf(),
            引擎.path().join("不在的仓"),
        );
        let 错 = 通道.执行("写一篇").expect_err("规则文件不在");
        let 文案 = 错.to_string();
        assert!(文案.contains("读不到"), "{文案}");
        assert!(文案.contains("docs-tree.json"), "要说清是哪个文件：{文案}");
    }
}
