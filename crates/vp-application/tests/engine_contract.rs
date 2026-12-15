//! 真引擎的跨仓契约用例。
//!
//! **这里跑的是真的 aim / aid / aiv**，不是替身。
//!
//! 仓里那些假通道、假引擎仓只能证明「平台这边的编排没写错」，
//! 证不了「平台与引擎的缝还对得上」——入口挪了、退出码变了、参数改名了，
//! 替身一律照旧绿。**引擎变了，本仓要红**，红在这里。
//!
//! ## 跑不跑由环境变量决定
//!
//! `VP_AIM_DIR` / `VP_AID_DIR` / `VP_AIV_DIR` / `VP_PYTHON` 四个都齐才跑。
//! 缺了就跳过，并且**打印一句说明**——「跳过」与「跑过」在报告里要分得出来，
//! 两者都长成绿的就等于没跑。
//!
//! `VP_ENGINE_CONTRACT=必须` 时不跳过：缺了就直接失败。
//! 那是给流水线用的——流水线里这条用例必须真的跑，
//! 「引擎没配好」该让流水线红，不该让它悄悄绿。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use vp_application::services::channels::aid::{
    编译请求, 编译器脚本, 图文编译通道, 编译参数, 校验参数, 闸门脚本, 信封参数,
};
use vp_application::services::channels::aiv::{
    aiv环境, aiv流水线, 出片信封参数, 人格体检请求, 合成参数, 对齐参数, 派生请求,
    渲染参数, 期根环境变量,
};
use vp_application::services::layout::{母稿树路径, 期目录路径};
use vp_application::services::channels::draft::写母稿通道;
use vp_application::services::channels::wechat::{能力文件, 读限额};
use vp_application::services::channels::{子进程结果, 引擎路径, 跑python};
use vp_application::services::content_contract::{读上限, 规则文件};
// **aim 那条缝走运行信封**，形状是 `体检请求` / `形象信封参数`——
// aiv 的对应形状是 `派生请求` / `人格体检请求` / `出片信封参数`。
use vp_application::services::creation::identity_export::{
    形象信封参数, 体检请求, 体检脚本 as aim体检脚本, 导出错误, 身份来源, 身份导出器,
};
use vp_application::services::envelope::解信封结果;
use vp_application::services::docs_tree::{形状文件, 读形状};
use vp_application::services::engine::{核对过的仓, 读提交号};
use vp_application::services::engine_capabilities::{
    图文统一入口, 信封空转体检项, 图文在用的能力, 形象统一入口, 形象在用的能力, 按标识挑,
    探适配器, 探通用能力, 读能力目录, 读引擎能力目录, 通用目录结论, 探测结论,
};
use vp_application::services::episode_shape::{必需键 as 期目录必需键, 核档位, 读期目录形状};
use vp_application::services::model_schema::读模型形状;
use vp_application::services::skeleton_shape::{核骨架形状, 读骨架形状};
use vp_application::services::terminology::读词表;
use vp_application::services::exit_code::{aiv检查含义, aim体检含义, 契约层含义};
use vp_application::services::creation::skeleton_writer::骨架生成器;
use vp_domain::artifact::Modality;
use vp_domain::creation::episode::{第一版档位, 期路径};
use vp_domain::creation::skeleton::{骨架, 显示宽度};
use vp_domain::expression_asset::{
    AssetLicense, AssetParams, IdentityAsset, IdentityAssetKind, VoiceParams,
};
use vp_domain::persona::contract::PersonaContract;
use vp_executor_runtime::wechat::{微信文章, 按限额核};
use vp_executor_runtime::执行通道;
use vp_provider::adapter::{
    GenerationRequest, GenerationResponse, ModelAdapter, ModelDescriptor, ProviderError,
};

/// 跑引擎命令的时限。
///
/// **给足**：引擎脚本要读整棵母稿树，第一次跑还要装模块。
/// 用例里的时限比通道的短——通道是给人用的，跑几分钟正常；
/// 这里只是核一条缝，不该跑到天荒地老。
const 时限: Duration = Duration::from_secs(5 * 60);

/// 真引擎的四个路径。
struct 真引擎 {
    aim: PathBuf,
    aid: PathBuf,
    aiv: PathBuf,
    python: String,
}

/// 取真引擎的环境。
///
/// **取不到就跳过，但不许当没这回事**：打印一句「没跑」。
/// `VP_ENGINE_CONTRACT=必须` 时直接失败——流水线里必须真的跑。
fn 真引擎环境() -> Option<真引擎> {
    let 取 = |键: &str| {
        std::env::var(键)
            .ok()
            .filter(|值| !值.trim().is_empty())
    };
    let aim = 取("VP_AIM_DIR");
    let aid = 取("VP_AID_DIR");
    let aiv = 取("VP_AIV_DIR");
    let python = 取("VP_PYTHON");
    if let (Some(aim), Some(aid), Some(aiv), Some(python)) = (aim, aid, aiv, python) {
        return Some(真引擎 {
            aim: PathBuf::from(aim),
            aid: PathBuf::from(aid),
            aiv: PathBuf::from(aiv),
            python,
        });
    }
    let 必须 = std::env::var("VP_ENGINE_CONTRACT")
        .map(|值| 值.trim() == "必须")
        .unwrap_or(false);
    if 必须 {
        panic!(
            "VP_ENGINE_CONTRACT=必须：VP_AIM_DIR / VP_AID_DIR / VP_AIV_DIR / VP_PYTHON 必须都配，\
             少一个真引擎契约就没跑"
        );
    }
    eprintln!(
        "跳过：没配 VP_AIM_DIR / VP_AID_DIR / VP_AIV_DIR / VP_PYTHON，\
         真引擎契约**没跑**（不是跑过）"
    );
    None
}

/// 把一次引擎调用的结果摊开成人能看的样子。
fn 摊开(结果: &子进程结果) -> String {
    format!(
        "退出码 {}\n--- 标准输出 ---\n{}\n--- 标准错误 ---\n{}",
        结果.退出码, 结果.标准输出, 结果.标准错误
    )
}

/// 假模型：吐一段固定的 JSON。
///
/// **平台这边的模型不是契约的一部分**：这条用例核的是平台与引擎的缝，
/// 模型给什么由用例自己定，引擎那头不许被假模型带偏。
#[derive(Debug)]
struct 假模型(String);

impl ModelAdapter for 假模型 {
    fn provider_id(&self) -> &str {
        "fake"
    }

    fn models(&self) -> Vec<ModelDescriptor> {
        Vec::new()
    }

    fn supports(&self, _modality: Modality) -> bool {
        true
    }

    fn generate(&self, _请求: &GenerationRequest) -> Result<GenerationResponse, ProviderError> {
        Ok(GenerationResponse {
            content: self.0.clone(),
            model_version: None,
            usage: None,
        })
    }
}

/// 母稿的 JSON（模型给写母稿通道的那一份）。
fn 草稿json() -> String {
    serde_json::json!({
        "分类": "技术",
        "标题": "行锁是怎么回事",
        "描述": "讲清楚行锁到底锁的是什么。",
        "正文": "行锁锁的是索引记录。",
    })
    .to_string()
}

/// 骨架的 JSON（模型给骨架生成器的那一份）。
///
/// **形状照 aiv 的 `tests/test_derive_cli.py` 的那一份**：
/// `visual.kind` 用 `card`——`scene` 要带渲染器参数，那是另一层契约。
fn 骨架json() -> String {
    serde_json::json!({
        "segments": [
            {
                "id": "s01",
                "role": "hook",
                "narration": ["行锁锁的是索引记录。"],
                "subtitles": ["行锁锁的是索引记录"],
                "visual": {"kind": "card", "params": {}},
            },
            {
                "id": "s02",
                "role": "conclusion",
                "narration": ["所以别在事务里开事务。"],
                "subtitles": ["别在事务里开事务"],
                "visual": {"kind": "card", "params": {}},
            },
        ],
    })
    .to_string()
}

/// 让平台自己写一棵母稿树出来。
///
/// **走的是真的写母稿通道**：平台写出来的形状（front matter、引号、
/// 分类页的 `cascade`）要能被 aid 的闸门认，这一层不能糊弄。
fn 造母稿树(作品目录: &Path, aid仓: &Path) -> String {
    let 输出 = 写一篇(作品目录, aid仓).expect("写母稿");
    let 值: serde_json::Value = serde_json::from_str(&输出).expect("单行 JSON");
    值["doc"]
        .as_str()
        .expect("doc")
        .to_string()
}

/// 让平台写一篇稿子。
///
/// **错了就把错带回来**：有的用例要核的是「平台当场就停」，
/// 那种错不能 `expect` 掉。
fn 写一篇(作品目录: &Path, aid仓: &Path) -> Result<String, String> {
    let 通道 = 写母稿通道::new(
        Arc::new(假模型(草稿json())),
        "你是老兵".into(),
        作品目录.to_path_buf(),
        aid仓.to_path_buf(),
    );
    通道
        .执行("写一篇讲行锁的")
        .map_err(|错| 错.to_string())
}

/// 抄一份真 aid 的规则（形状 + 判据 + 上限 + 词表）到临时目录。
///
/// **底是真引擎的那几份**：改的是「引擎改了规则」这件事，
/// 不是造一份假规则——假规则核不到缝。
fn 抄真规则(引擎: &真引擎, 目录: &Path) -> PathBuf {
    let 规则目录 = 目录.join("rules");
    std::fs::create_dir_all(&规则目录).expect("建规则目录");
    for 名 in [
        "docs-tree.json",
        "tree-rules.json",
        "content-contract.json",
        "terminology.json",
    ] {
        let 源 = 引擎.aid.join("rules").join(名);
        assert!(
            源.is_file(),
            "aid 仓里没有 rules/{名}：{}",
            源.display()
        );
        std::fs::copy(&源, 规则目录.join(名)).expect("抄规则文件");
    }
    目录.to_path_buf()
}

/// 让平台写一篇标题与描述给定的稿子。
///
/// **走的是真的写母稿通道**：上限是平台在**写盘前**自己核的，
/// 手搓一遍就核不到那条缝了。
fn 写一篇带(作品目录: &Path, aid仓: &Path, 标题: &str, 描述: &str) -> Result<String, String> {
    let 模型 = Arc::new(假模型(
        serde_json::json!({
            "分类": "技术",
            "标题": 标题,
            "描述": 描述,
            "正文": "行锁锁的是索引记录。",
        })
        .to_string(),
    ));
    let 通道 = 写母稿通道::new(
        模型,
        "你是老兵".into(),
        作品目录.to_path_buf(),
        aid仓.to_path_buf(),
    );
    通道.执行("写一篇讲行锁的").map_err(|错| 错.to_string())
}

/// 让平台写一篇标题、描述与正文都给定的稿子。
///
/// **走的是真的写母稿通道**：用词是平台在**写盘前**自己核的，
/// 手搓一遍就核不到那条缝了。
fn 写一篇三样(
    作品目录: &Path,
    aid仓: &Path,
    标题: &str,
    描述: &str,
    正文: &str,
) -> Result<String, String> {
    let 模型 = Arc::new(假模型(
        serde_json::json!({
            "分类": "技术",
            "标题": 标题,
            "描述": 描述,
            "正文": 正文,
        })
        .to_string(),
    ));
    let 通道 = 写母稿通道::new(
        模型,
        "你是老兵".into(),
        作品目录.to_path_buf(),
        aid仓.to_path_buf(),
    );
    通道.执行("写一篇讲行锁的").map_err(|错| 错.to_string())
}

/// 改抄过来的规则文件里的一个字面量。
fn 改规则(仓: &Path, 文件: &str, 旧: &str, 新: &str) {
    let 路径 = 仓.join("rules").join(文件);
    let 文本 = std::fs::read_to_string(&路径).expect("读规则文件");
    assert!(
        文本.contains(旧),
        "规则文件里没有「{旧}」：{}",
        路径.display()
    );
    std::fs::write(&路径, 文本.replace(旧, 新)).expect("写规则文件");
}

/// 读一个 git 仓的远端地址（`.git/config` 里 `origin` 那一条）。
///
/// **读文件而不跑 git**：跑 git 得先装 git——
/// 而这条用例核的是「拉的是不是钉住的那个仓」，
/// 拉的产物里一定有 `.git/config`，不一定有 git 可执行文件。
fn 读远端地址(仓: &Path) -> Option<String> {
    let 配置 = std::fs::read_to_string(仓.join(".git").join("config")).ok()?;
    let mut 在origin = false;
    for 行 in 配置.lines() {
        let 行 = 行.trim();
        if 行.starts_with('[') {
            在origin = 行 == "[remote \"origin\"]";
            continue;
        }
        if 在origin {
            if let Some(值) = 行.strip_prefix("url = ") {
                return Some(值.trim().to_string());
            }
        }
    }
    None
}

/// 把远端地址归一成 https 形式。
///
/// **ssh 与 https 是同一个仓的两种写法**：本地 clone 下来的是
/// `git@github.com:growduai/aim.git`，流水线里拉的是
/// `https://github.com/growduai/aim.git`。比地址得比到同一个形状，
/// 否则同一个仓会被判成两个——地址写错与写法不同得分得清。
fn 归一地址(地址: &str) -> String {
    let 修 = 地址.trim().trim_end_matches(".git");
    match 修.strip_prefix("git@github.com:") {
        Some(后面) => format!("https://github.com/{后面}"),
        None => 修.to_string(),
    }
}

/// 一份够用的声音资产。
fn 声音资产() -> IdentityAsset {
    IdentityAsset {
        asset_id: "voice-1".into(),
        kind: IdentityAssetKind::Voice,
        version: 1,
        checksum: "abc".into(),
        params: AssetParams::Voice(VoiceParams {
            voice_id: "Chinese (Mandarin)_Radio_Host".into(),
            ..Default::default()
        }),
        license: AssetLicense {
            owner: "growdu".into(),
            proof_ref: "契约用例".into(),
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

/// 一份够用的人格契约。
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

#[test]
fn aid的闸门认平台的母稿树() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 目录.path().to_path_buf();
    let doc = 造母稿树(&作品目录, &引擎.aid);
    let 母稿树 = 作品目录.join("docs");
    assert!(母稿树.is_dir(), "平台要自己写出母稿树");

    // **闸门的入口得在**：通道跑的就是它。
    // 引擎挪了入口，通道会报错——但先说清楚是哪个文件没了。
    let 闸门 = 引擎.aid.join("tools").join("validate-tree.py");
    assert!(
        闸门.is_file(),
        "aid 仓里没有 tools/validate-tree.py：{}",
        闸门.display()
    );

    // **跑的是平台自己的通道**：这一条用例核的缝是
    // 「用户点开始创作」走的那条路。
    // **手搓一遍 argv 的话，通道把参数拼错了这个用例照样绿**——
    // 缝断在通道里，测不出来。
    let 通道 = 图文编译通道::new(
        引擎路径::new(
            引擎.aim.clone(),
            引擎.aid.clone(),
            引擎.aiv.clone(),
            引擎.python.clone(),
        ),
        作品目录.clone(),
    );
    let 输入 = serde_json::json!({ "doc": doc }).to_string();
    let 输出 = 通道
        .执行(&输入)
        .expect("图文编译通道跑不过 aid 的闸门");
    assert!(
        输出.contains(r#""校验":"通过""#),
        "通道没报校验通过：{输出}"
    );

    // 内容单元要真的编出来了——**跑过了却什么都没编出来**也是坏。
    let 单元目录 = 作品目录.join("units");
    assert!(单元目录.is_dir(), "内容单元目录没建出来：{}", 单元目录.display());
    let 条目数 = std::fs::read_dir(&单元目录)
        .expect("读内容单元目录")
        .count();
    assert!(条目数 > 0, "内容单元目录是空的——编译跑过了却什么都没编出来");

    // **校验没过要带着引擎的话回来**：把树弄坏（摘掉分类页），
    // 通道该报「母稿树校验没过」，并带 aid 自己的诊断——
    // 不是一句光秃秃的「退出码 2」。信封的 diagnostics 就是干这个的。
    let 分类页 = 母稿树.join("技术").join("_index.md");
    std::fs::remove_file(&分类页).expect("摘分类页");
    let 错 = 通道
        .执行(&输入)
        .expect_err("分类页没了，校验该不过");
    let 文案 = 错.to_string();
    assert!(文案.contains("母稿树校验没过"), "{文案}");
    assert!(文案.contains("_index"), "引擎的诊断要带出来：{文案}");
}

#[test]
fn aid能把母稿树编成内容单元() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    造母稿树(目录.path(), &引擎.aid);
    let 母稿树 = 目录.path().join("docs");
    let 单元目录 = 目录.path().join("units");

    // **入口由平台给**：aid 挪了脚本位置，平台这边要跟着红。
    let 脚本 = 编译器脚本(&引擎.aid);
    assert!(
        脚本.is_file(),
        "aid 仓里没有 tools/build-content-units.py：{}",
        脚本.display()
    );

    // **参数走平台自己那份**：手搓一遍 argv 的话，
    // 平台把参数拼错了这个用例照样绿——缝断在通道里，测不出来。
    let 参数 = 编译参数(&引擎.aid, &母稿树, &单元目录);
    let 引用: Vec<&str> = 参数.iter().map(String::as_str).collect();
    let 结果 = 跑python(&引擎.python, &引擎.aid, &引用, &[], 时限).expect("跑 aid 的编译器");

    assert_eq!(
        结果.退出码,
        0,
        "aid 编不出内容单元：\n{}",
        摊开(&结果)
    );
    assert!(单元目录.is_dir(), "内容单元目录没建出来：{}", 单元目录.display());
    let 条目数 = std::fs::read_dir(&单元目录)
        .expect("读内容单元目录")
        .count();
    assert!(条目数 > 0, "内容单元目录是空的——编译跑过了却什么都没编出来");
}

/// 跑一条 aiv 子命令的 `--help`：**真引擎自己说它认哪些参数**。
///
/// **为什么要问它，不问自己**：平台给的参数名对不对，
/// 只有真引擎说了算——自己那一份永远「对」。
/// 这一条把 align / render / compose 也盖住了：
/// 那几步要配音与分镜才跑得起来，参数名对不对不用真跑一遍就知道。
fn aiv子命令帮助(引擎: &真引擎, 现场: &真aiv现场, 子命令: &[&str]) -> String {
    let 流水线 = aiv流水线(&引擎.aiv);
    let 环境 = aiv环境(&现场.作品目录);
    let 借用: Vec<(&str, &Path)> = 环境.iter().map(|(键, 值)| (*键, 值.as_path())).collect();
    // **子命令可能不止一段**（`persona check` 是两段）——
    // 拼成一段的话 argparse 认不出来。
    let mut 参数: Vec<&str> = vec!["-m", "pyv.cli"];
    参数.extend_from_slice(子命令);
    参数.push("--help");
    let 结果 = 跑python(&引擎.python, &流水线, &参数, &借用, 时限).expect("跑 aiv 的 --help");
    assert_eq!(
        结果.退出码,
        0,
        "aiv 的「{} --help」跑不起来：\n{}",
        子命令.join(" "),
        摊开(&结果)
    );
    format!("{}\n{}", 结果.标准输出, 结果.标准错误)
}

/// 平台给的每个参数名，真引擎认不认。
fn 断言参数都被认(帮助: &str, 参数: &[String], 子命令: &str) {
    for 项 in 参数.iter().filter(|项| 项.starts_with("--")) {
        assert!(
            帮助.contains(项.as_str()),
            "aiv 的「{子命令}」不认平台给的参数 {项}——引擎改了参数名，平台要跟着改"
        );
    }
}

/// 平台给的参数名，真引擎认不认（aid 那边的编译器用同一个口径）。
#[test]
fn aiv的每条子命令都认平台给的参数() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 现场 = 摆真aiv现场(&引擎);
    // **占位路径**：这一步只核参数名，不核文件在不在。
    let 占位 = 现场.作品目录.join("占位");

    // **派生与人格体检不在下面那张表里**：那两条已走运行信封（§2.12.7）——
    // 平台的形状是请求 JSON（`派生请求` / `人格体检请求`），argv 由
    // 引擎的适配表拼；「平台真发的东西引擎认不认」由
    // `aiv的运行信封交得出派生与结论` 对真引擎核。
    let 各条: Vec<(&[&str], Vec<String>)> = vec![
        (
            &["align"],
            对齐参数(
                &占位.join("配音.mp3"),
                &占位.join("口播稿.md"),
                &占位.join("分镜.json"),
                &占位.join("契约.json"),
            ),
        ),
        (
            &["render"],
            渲染参数(
                &占位.join("分镜.json"),
                &占位.join("片段"),
                Some(&占位.join("立绘.png")),
            ),
        ),
        (
            &["compose"],
            合成参数(
                &占位.join("分镜.json"),
                &占位.join("片段"),
                &占位.join("片子.mp4"),
            ),
        ),
    ];
    for (子命令, 参数) in 各条 {
        let 帮助 = aiv子命令帮助(&引擎, &现场, 子命令);
        断言参数都被认(&帮助, &参数, &子命令.join(" "));
    }
}

/// 跑一个 aid 脚本的 `--help`。
fn aid脚本帮助(引擎: &真引擎, 脚本: &Path) -> String {
    let 脚本文本 = 脚本.to_string_lossy().into_owned();
    let 结果 = 跑python(
        &引擎.python,
        &引擎.aid,
        &[脚本文本.as_str(), "--help"],
        &[],
        时限,
    )
    .expect("跑 aid 脚本的 --help");
    assert_eq!(
        结果.退出码,
        0,
        "aid 的 {} --help 跑不起来：\n{}",
        脚本.display(),
        摊开(&结果)
    );
    format!("{}\n{}", 结果.标准输出, 结果.标准错误)
}

#[test]
fn aid的脚本都认平台给的参数() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 母稿树 = 目录.path().join("docs");
    let 单元目录 = 目录.path().join("units");

    // 闸门：母稿树是**位置参数**（`root`），看它的用法行认不认。
    let 闸门 = 闸门脚本(&引擎.aid);
    assert!(闸门.is_file(), "aid 仓里没有 tools/validate-tree.py：{}", 闸门.display());
    let 闸门帮助 = aid脚本帮助(&引擎, &闸门);
    let 用法行 = 闸门帮助
        .lines()
        .find(|行| 行.trim_start().starts_with("usage:"))
        .unwrap_or_else(|| panic!("aid 的闸门没给用法行：\n{闸门帮助}"));
    assert!(
        用法行.contains("root"),
        "aid 的闸门不认母稿树这个位置参数了：{用法行}"
    );
    // 平台给闸门的就是一个位置参数——**没有别的**。
    assert_eq!(
        校验参数(&引擎.aid, &母稿树).len(),
        2,
        "平台给闸门的参数不止一个：{:?}",
        校验参数(&引擎.aid, &母稿树)
    );

    // 编译器：`--docs` 与 `--units` 是它自己说的。
    let 编译器 = 编译器脚本(&引擎.aid);
    assert!(
        编译器.is_file(),
        "aid 仓里没有 tools/build-content-units.py：{}",
        编译器.display()
    );
    let 编译器帮助 = aid脚本帮助(&引擎, &编译器);
    for 参数 in 编译参数(&引擎.aid, &母稿树, &单元目录)
        .iter()
        .filter(|项| 项.starts_with("--"))
    {
        assert!(
            编译器帮助.contains(参数.as_str()),
            "aid 的编译器不认平台给的参数 {参数}——引擎改了参数名，平台要跟着改"
        );
    }
}

#[test]
fn aim的体检认平台导出的契约() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    // **走平台自己的导出器**：导出与体检是平台的两步，
    // 中间那个解释器也是平台解析出来传下去的。
    let 导出器 = 身份导出器::new(目录.path().to_path_buf(), 引擎.aim.clone())
        .带解释器(引擎.python.clone());
    let (_, 导出) = 导出器
        .导出身份(&身份来源 {
            人格: 假人格(),
            人格版本: "release-契约用例".to_string(),
            资产: vec![声音资产()],
        })
        .expect("导出身份");
    assert!(
        导出.硬缺项.is_empty(),
        "平台自己写的契约就有硬缺项：{:?}",
        导出.硬缺项
    );

    let 脚本 = 引擎.aim.join("scripts").join("doctor.py");
    assert!(
        脚本.is_file(),
        "aim 仓里没有 scripts/doctor.py：{}",
        脚本.display()
    );

    // **退出码 2 = 契约读不了**：那是缝断了（平台写的形状 aim 认不出来），
    // 平台那边会把它变成一个错误——`expect` 失败就是缝断了。
    // 退出码 1 = 缺素材——按 aim 的口径那是降级，不是缝断。
    let 报告 = 导出器
        .体检()
        .expect("aim 读不了平台写的 model.json");
    assert!(
        报告.退出码 == 0 || 报告.退出码 == 1,
        "aim 的体检退出码只有 0/1/2 有说法，别的都是坏了：{:?}",
        报告
    );
}

/// aiv 那几步要用的现场：母稿树、身份契约、骨架、期目录。
///
/// **返回 (作品目录, 档位目录)**：口播稿是 aiv 的 derive 派生出来的，
/// 这里还没有。
///
/// **参数与环境变量都走平台自己的函数**（`派生请求` / `aiv环境`）：
/// 手搓一遍的话，平台把 CLI 形状拼错了这个用例照样绿——
/// 缝断在通道里，测不出来。
struct 真aiv现场 {
    /// **临时目录得留在结构体里**：它一析构就把作品目录删了，
    /// 后面每一步都会撞上「文件不存在」。
    _目录: tempfile::TempDir,
    作品目录: PathBuf,
    档位目录: PathBuf,
    骨架路径: PathBuf,
    档位: String,
    /// 四层期号：顶层命令（`aiv script persona check --ep`）按它找期目录。
    期号: String,
}

fn 摆真aiv现场(引擎: &真引擎) -> 真aiv现场 {
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 目录.path().to_path_buf();

    // 母稿要真在树上：aiv 的 derive 会顺着 source 找母稿。
    let doc = 造母稿树(&作品目录, &引擎.aid);
    let 期 = 期路径::从母稿(&doc).expect("期路径");

    // 身份契约要真在盘上：`AIM_MODEL` 指它，aiv 读不到就起不来。
    let 导出器 = 身份导出器::new(作品目录.clone(), 引擎.aim.clone())
        .带解释器(引擎.python.clone());
    导出器
        .导出身份(&身份来源 {
            人格: 假人格(),
            人格版本: "release-契约用例".to_string(),
            资产: vec![声音资产()],
        })
        .expect("导出身份");

    // 骨架：平台生成 → 落盘 → 交给 aiv。
    let 生成器 = 骨架生成器::new(Arc::new(假模型(骨架json())));
    let 母稿 = std::fs::read_to_string(作品目录.join(&doc)).expect("读母稿");
    // 骨架的形状：aiv 声明的那一份（规则文件 `rules/skeleton-shape.json`）。
    let 骨架形状 = 读骨架形状(&引擎.aiv).expect("读 aiv 的骨架形状");
    核骨架形状(&骨架形状).expect("平台与 aiv 的骨架形状要对得上");
    let 骨架 = 生成器
        .生成(&母稿, &doc, &期, &骨架形状)
        .expect("生成骨架");
    let 文档目录 = 作品目录.join("episodes").join(期.文档目录());
    // **骨架路径由写盘那一步给**：落在哪由平台说了算，
    // 文件名由 **aiv 的规则文件**给（平台不自己写死那个名字）。
    let 形状 = 读期目录形状(&引擎.aiv).expect("读 aiv 的期目录形状");
    let 骨架路径 = 生成器.写盘(&骨架, &文档目录, &形状.骨架名).expect("写骨架");
    let 档位目录 = 作品目录.join("episodes").join(期.档位目录());

    真aiv现场 {
        _目录: 目录,
        作品目录,
        期号: 期.档位目录(),
        档位目录,
        骨架路径,
        档位: 期.档位.clone(),
    }
}

/// 跑一次 aiv 的**运行信封**（§2.12.7）。
///
/// **请求与 argv 都走平台自己那份**（`派生请求` / `人格体检请求` /
/// `出片信封参数`，环境是三条缝的并集——与成片通道的客户端同一个口径）：
/// 手搓的话，平台把请求拼错了这条用例照样绿。
fn 跑aiv信封(
    引擎: &真引擎,
    现场: &真aiv现场,
    请求: &serde_json::Value,
) -> 子进程结果 {
    let 请求文件 = 现场.作品目录.join("信封请求.json");
    let 结果文件 = 现场.作品目录.join("信封结果.json");
    std::fs::write(
        &请求文件,
        serde_json::to_string(请求).expect("请求序列化"),
    )
    .expect("写请求");
    let 期根 = 期目录路径(&现场.作品目录);
    let mut 环境 = aiv环境(&现场.作品目录);
    环境.push((期根环境变量, 期根));
    let 借用: Vec<(&str, &Path)> =
        环境.iter().map(|(键, 值)| (*键, 值.as_path())).collect();
    let 参数 = 出片信封参数(&引擎.aiv, &请求文件, &结果文件);
    let 引用: Vec<&str> = 参数.iter().map(String::as_str).collect();
    跑python(&引擎.python, &引擎.aiv, &引用, &借用, 时限).expect("跑 aiv 的运行信封")
}

/// 读信封的结果文件（路径与 [`跑aiv信封`] 写的位置一致）。
fn 读aiv信封(现场: &真aiv现场) -> serde_json::Value {
    let 文本 = std::fs::read_to_string(现场.作品目录.join("信封结果.json"))
        .expect("结果文件不在——信封保证有结果");
    serde_json::from_str(&文本).expect("结果要是一份合法 JSON")
}

#[test]
fn aiv能从骨架派生出口播稿() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 现场 = 摆真aiv现场(&引擎);

    let 结果 = 跑aiv信封(
        &引擎,
        &现场,
        &派生请求(&现场.骨架路径, &现场.档位, &现场.档位目录),
    );

    assert_eq!(
        结果.退出码,
        0,
        "aiv 派生不出口播稿：\n{}",
        摊开(&结果)
    );
    let 信封 = 读aiv信封(&现场);
    assert_eq!(信封["status"], "ok", "信封状态：{信封}");
    // **产物声明前验存在**：声明的那两份真的在，名字与位置都是引擎说的。
    let 产物们 = 信封["artifacts"].as_array().expect("artifacts 要是数组");
    assert_eq!(产物们.len(), 2, "口播稿与契约各声明一份：{产物们:?}");
    for 一件 in 产物们 {
        let 路径 = std::path::Path::new(一件["path"].as_str().expect("产物要有 path"));
        assert!(路径.is_file(), "声明的产物得真的在：{}", 路径.display());
    }
    assert!(
        现场.档位目录.join("口播稿.md").is_file(),
        "aiv 没写出口播稿：{}",
        现场.档位目录.display()
    );
    assert!(
        现场.档位目录.join("contract.json").is_file(),
        "aiv 没写出视觉契约：{}",
        现场.档位目录.display()
    );
}

#[test]
fn aiv能体检平台派生的口播稿() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 现场 = 摆真aiv现场(&引擎);

    // 先派生：人格体检读的是派生出来的口播稿（走信封）。
    let 派生 = 跑aiv信封(
        &引擎,
        &现场,
        &派生请求(&现场.骨架路径, &现场.档位, &现场.档位目录),
    );
    assert_eq!(派生.退出码, 0, "aiv 派生不出口播稿：\n{}", 摊开(&派生));

    // 再体检：这一步是平台成片通道的第 5.2 步（走信封）。
    let 口播稿 = 现场.档位目录.join("口播稿.md");
    assert!(口播稿.is_file(), "口播稿没派生出来：{}", 口播稿.display());
    let 结果 = 跑aiv信封(&引擎, &现场, &人格体检请求(&现场.期号));
    assert_eq!(
        结果.退出码,
        0,
        "aiv 体检不认平台的口播稿：\n{}",
        摊开(&结果)
    );
    assert_eq!(读aiv信封(&现场)["status"], "ok");
}

/// aid 的闸门用**契约层那套**退出码。
///
/// **为什么核这个**：平台把退出码翻译成人话（「缺前置条件」还是
/// 「用法错」），翻译对了没有，只有引擎说了算。
/// 引擎改了码，平台这边什么都不会红——用户照着错的口径去排查。
#[test]
fn aid的闸门用契约层那套退出码() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 目录.path().to_path_buf();
    造母稿树(&作品目录, &引擎.aid);
    let 母稿树 = 作品目录.join("docs");

    // 一、好树 → 成功。
    let 参数 = 校验参数(&引擎.aid, &母稿树);
    let 引用: Vec<&str> = 参数.iter().map(String::as_str).collect();
    let 好 = 跑python(&引擎.python, &引擎.aid, &引用, &[], 时限).expect("跑 aid 的闸门");
    assert_eq!(好.退出码, 0, "好树不该报错：\n{}", 摊开(&好));

    // 二、树不在 → **缺前置条件**（2），不是「用法错」（1）。
    // 这两件事对用户的下一步完全不同：前者等一会儿就好，
    // 后者照着查命令会白查。
    let 不在 = 校验参数(&引擎.aid, &目录.path().join("不在的树"));
    let 引用: Vec<&str> = 不在.iter().map(String::as_str).collect();
    let 缺 = 跑python(&引擎.python, &引擎.aid, &引用, &[], 时限).expect("跑 aid 的闸门");
    assert_eq!(
        缺.退出码,
        2,
        "树不在该是「缺前置条件」（2）：\n{}",
        摊开(&缺)
    );
    assert_eq!(
        契约层含义(缺.退出码),
        "缺前置条件：东西还没准备好",
        "平台的说法与引擎的码对不上——引擎改了这套码，平台要跟着改"
    );

    // 三、树不合格 → 也是 2（还是「缺前置条件」那一档）。
    let 坏树 = 目录.path().join("坏树");
    std::fs::create_dir_all(坏树.join("技术")).expect("建坏树");
    std::fs::write(坏树.join("技术").join("坏稿.md"), "# 标题\n").expect("写坏稿");
    let 参数 = 校验参数(&引擎.aid, &坏树);
    let 引用: Vec<&str> = 参数.iter().map(String::as_str).collect();
    let 不合格 = 跑python(&引擎.python, &引擎.aid, &引用, &[], 时限).expect("跑 aid 的闸门");
    assert_eq!(
        不合格.退出码,
        2,
        "树不合格该是「缺前置条件」（2）：\n{}",
        摊开(&不合格)
    );
}

/// aiv 的派生用**契约层那套**退出码。
#[test]
fn aiv的派生用契约层那套退出码() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 现场 = 摆真aiv现场(&引擎);

    // 一、好骨架 → 成功（状态 ok，码 0）。
    let 好 = 跑aiv信封(
        &引擎,
        &现场,
        &派生请求(&现场.骨架路径, &现场.档位, &现场.档位目录),
    );
    assert_eq!(好.退出码, 0, "aiv 派生不出口播稿：\n{}", 摊开(&好));
    assert_eq!(读aiv信封(&现场)["status"], "ok");

    // 二、档位不认识 → **用法错**（1，状态 usage）。
    let 错档位 = 跑aiv信封(
        &引擎,
        &现场,
        &派生请求(&现场.骨架路径, "不是档位", &现场.档位目录),
    );
    assert_eq!(
        错档位.退出码,
        1,
        "档位不认识该是「用法错」（1）：\n{}",
        摊开(&错档位)
    );
    assert_eq!(
        契约层含义(错档位.退出码),
        "用法错：命令或参数写错了",
        "平台的说法与引擎的码对不上——引擎改了这套码，平台要跟着改"
    );
    assert_eq!(读aiv信封(&现场)["status"], "usage");

    // 三、骨架不在 → **做事失败**（3，状态 failed）。
    // 不是 2：骨架路径没写错，是那样一个文件真的不在。
    let 不在 = 跑aiv信封(
        &引擎,
        &现场,
        &派生请求(
            &现场.作品目录.join("不在的骨架.yaml"),
            &现场.档位,
            &现场.档位目录,
        ),
    );
    assert_eq!(
        不在.退出码,
        3,
        "骨架不在该是「做事失败」（3）：\n{}",
        摊开(&不在)
    );
    assert_eq!(读aiv信封(&现场)["status"], "failed");
}

/// aim 的体检有**它自己那套**退出码——**不跟契约层一样**。
///
/// 「1」在契约层是「用法错」，在 aim 是「缺东西」（渲染会降级）。
/// 混了就把缺素材说成命令写错了。
#[test]
fn aim的体检有它自己那套退出码() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 导出器 = 身份导出器::new(目录.path().to_path_buf(), 引擎.aim.clone())
        .带解释器(引擎.python.clone());
    let (_, 导出) = 导出器
        .导出身份(&身份来源 {
            人格: 假人格(),
            人格版本: "release-契约用例".to_string(),
            资产: vec![声音资产()],
        })
        .expect("导出身份");
    assert!(导出.硬缺项.is_empty(), "平台自己写的契约就有硬缺项");
    let 契约路径 = 目录.path().join("model.json");
    assert!(契约路径.is_file(), "平台没写出契约：{}", 契约路径.display());

    // **请求与 argv 走平台自己那份**（`体检请求` / `形象信封参数`）：
    // 手搓的话，用例核不到平台那条路。
    let 跑信封 = |契约: &std::path::Path| {
        let 请求文件 = 目录.path().join("request.json");
        let 结果文件 = 目录.path().join("result.json");
        std::fs::write(
            &请求文件,
            serde_json::to_string(&体检请求(契约)).expect("请求序列化"),
        )
        .expect("写请求");
        let 参数 = 形象信封参数(&请求文件, &结果文件);
        let 引用: Vec<&str> = 参数.iter().map(String::as_str).collect();
        let 跑 = 跑python(&引擎.python, &引擎.aim, &引用, &[], 时限).expect("跑 aim 的体检信封");
        let 文本 = std::fs::read_to_string(&结果文件).expect("信封保证有结果");
        (跑, 解信封结果(&文本).expect("结果信封可解"))
    };

    // 一、平台导出的契约读得懂 → status ok，码 0（齐了）或 1（缺东西，
    // 渲染会降级）。**两个都算缝没断**：契约的形状 aim 认得，信封把
    // 两个码都映成 ok——体检的结论是产出，不是跑挂。
    // （具体是 0 还是 1 取决于素材齐不齐，那是产品的事，不是缝的事——
    // 平台把素材补齐了，这里会从 1 变 0，那不是缝断了。）
    let (齐, 齐_信封) = 跑信封(&契约路径);
    assert_eq!(
        齐_信封.状态,
        "ok",
        "aim 读得懂平台写的契约：\n{}",
        摊开(&齐)
    );
    assert!(
        齐_信封.退出码 == 0 || 齐_信封.退出码 == 1,
        "aim 读不懂平台写的契约：\n{}",
        摊开(&齐)
    );
    assert!(
        !齐_信封.报告.is_empty(),
        "体检的产出要从结果的 report 里来：\n{}",
        摊开(&齐)
    );

    // 二、契约坏了 → **码 2 = 契约读不了**（aim 自己那一份的 2），
    // 信封把它映成 precondition。
    std::fs::write(&契约路径, "{不是 JSON").expect("写坏契约");
    let (坏, 坏_信封) = 跑信封(&契约路径);
    assert_eq!(坏_信封.退出码, 2, "契约读不了该是 2：\n{}", 摊开(&坏));
    assert_eq!(
        坏_信封.状态,
        "precondition",
        "码 2 该映成 precondition：\n{}",
        摊开(&坏)
    );
    assert_eq!(
        aim体检含义(坏_信封.退出码),
        "契约读不了",
        "平台的说法与引擎的码对不上——aim 改了码，平台要跟着改"
    );
    // **平台那条路也得把它当错**：坏了还报「齐了」就是骗人，
    // 而且要落「契约读不了」这一支——用户才知道去配音色。
    let 错 = 导出器
        .体检()
        .expect_err("契约坏了，平台的体检却没报错");
    assert!(
        matches!(错, 导出错误::契约读不了(_)),
        "码 2 该落「契约读不了」：{错}"
    );
}

/// aiv 的人格体检有**它自己那套**退出码。
///
/// 「1」在这里是「内容不合格」，不是契约层的「用法错」——
/// 稿子写坏了，不是命令写坏了。
#[test]
fn aiv的人格体检有它自己那套退出码() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 现场 = 摆真aiv现场(&引擎);

    // 一、合格的稿子 → 通过（0，状态 ok）。
    let 派生 = 跑aiv信封(
        &引擎,
        &现场,
        &派生请求(&现场.骨架路径, &现场.档位, &现场.档位目录),
    );
    assert_eq!(派生.退出码, 0, "aiv 派生不出口播稿：\n{}", 摊开(&派生));
    let 口播稿 = 现场.档位目录.join("口播稿.md");
    assert!(口播稿.is_file(), "口播稿没派生出来：{}", 口播稿.display());
    let 通过 = 跑aiv信封(&引擎, &现场, &人格体检请求(&现场.期号));
    assert_eq!(通过.退出码, 0, "aiv 体检不认平台的口播稿：\n{}", 摊开(&通过));
    assert_eq!(读aiv信封(&现场)["status"], "ok");

    // 二、稿子有硬约束违规 → **1**，但**信封说 ok**——
    // 检查的结论是产出不是失败（状态与码是两截，§2.12.7）。
    // 「震撼」在 aiv 的营销腔禁词表里（契约层 `publishkit.persona`）。
    // **体检读的是期目录里的口播稿**（按期号找）——把派生出来的那份
    // 改成违规的，再跑一遍。
    std::fs::write(&口播稿, "震撼，这个坑我踩过。\n").expect("写坏稿");
    let 违规 = 跑aiv信封(&引擎, &现场, &人格体检请求(&现场.期号));
    assert_eq!(
        违规.退出码,
        1,
        "稿子违规该是 1：\n{}",
        摊开(&违规)
    );
    assert_eq!(
        aiv检查含义(违规.退出码),
        "有硬约束违规：内容不合格",
        "平台的说法与引擎的码对不上——aiv 改了码，平台要跟着改"
    );
    let 信封 = 读aiv信封(&现场);
    assert_eq!(
        信封["status"], "ok",
        "**码 1 是检查的结论，不是这次跑挂了**：{信封}"
    );
    let 报告 = 信封["report"].as_array().expect("报告类能力要有 report");
    assert!(!报告.is_empty(), "违规的逐条结论在 report 里：{信封}");
}

/// 平台的母稿树照着 **aid 的规则文件**写：形状只有一份。
///
/// **为什么核这个**：分类页叫什么、分类链的键叫什么、哪些名字是保留名，
/// 都是 aid 的规则（`rules/docs-tree.json`）。平台自己写死一份，
/// aid 改了规则，平台这边还在按旧的写——稿子写出来了，页面上没有。
#[test]
fn 平台的母稿树照着aid的形状写() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 目录.path().to_path_buf();

    // 一、平台读的那份形状，就是 aid 仓里那一份。
    let 规则路径 = 形状文件(&引擎.aid);
    assert!(
        规则路径.is_file(),
        "aid 仓里没有 rules/docs-tree.json：{}",
        规则路径.display()
    );
    assert!(
        规则路径.starts_with(&引擎.aid),
        "平台读的不是 aid 仓里那一份规则：{}",
        规则路径.display()
    );
    let 形状 = 读形状(&引擎.aid).expect("读 aid 的母稿树形状");

    // 二、**跟 aid 自己读到的是同一份**：用 aid 的读取器再读一遍，
    // 两边对不上就是平台读错了地方（或读错了键）。
    let 脚本 = "import sys; sys.path.insert(0, 'tools'); import docs_tree; \
                print(docs_tree.index_file()); print(docs_tree.cascade_key())";
    let 结果 = 跑python(
        &引擎.python,
        &引擎.aid,
        &["-c", 脚本],
        &[],
        时限,
    )
    .expect("跑 aid 的形状读取器");
    assert_eq!(结果.退出码, 0, "aid 的形状读取器跑不起来：\n{}", 摊开(&结果));
    let 行们: Vec<&str> = 结果.标准输出.lines().filter(|行| !行.trim().is_empty()).collect();
    assert_eq!(
        行们.first().copied(),
        Some(形状.分类页文件名.as_str()),
        "平台读到的分类页文件名与 aid 自己读到的不一样"
    );
    assert_eq!(
        行们.get(1).copied(),
        Some(形状.分类链键.as_str()),
        "平台读到的分类链键与 aid 自己读到的不一样"
    );

    // 三、平台写出来的树照着这份形状。
    let doc = 造母稿树(&作品目录, &引擎.aid);
    let 分类页 = 作品目录.join("docs").join("技术").join(&形状.分类页文件名);
    assert!(
        分类页.is_file(),
        "分类页没照规则文件写出来：{}",
        分类页.display()
    );
    let 文本 = std::fs::read_to_string(&分类页).expect("读分类页");
    assert!(
        文本.contains(&format!("{}:", 形状.分类链键)),
        "分类链的键要照规则文件写：{文本}"
    );
    assert!(作品目录.join(&doc).is_file(), "母稿要真的落盘");
}

/// 平台写出来的稿子，**编得出内容单元**——稿子、描述、分类名都在。
///
/// **为什么核这个**：编译器认的字段名（`title` / `description`）与
/// 分类名从哪儿来，都是引擎说了算。平台写错了字段名，
/// 内容单元里的描述就是空的——**页面上少一句话，没人说得清是怎么少的**。
#[test]
fn 平台写出来的稿子编得出内容单元() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 目录.path().to_path_buf();
    造母稿树(&作品目录, &引擎.aid);
    let 母稿树 = 作品目录.join("docs");
    let 单元目录 = 作品目录.join("units");

    // **参数走平台自己那份**：手搓一遍 argv 的话，
    // 平台把参数拼错了这个用例照样绿——缝断在通道里，测不出来。
    let 参数 = 编译参数(&引擎.aid, &母稿树, &单元目录);
    let 引用: Vec<&str> = 参数.iter().map(String::as_str).collect();
    let 结果 = 跑python(&引擎.python, &引擎.aid, &引用, &[], 时限).expect("跑 aid 的编译器");
    assert_eq!(结果.退出码, 0, "aid 编不出内容单元：\n{}", 摊开(&结果));

    let 单元 = 单元目录.join("技术").join("行锁是怎么回事.md");
    assert!(
        单元.is_file(),
        "内容单元没编出来：{}",
        单元.display()
    );
    let 文本 = std::fs::read_to_string(&单元).expect("读内容单元");
    assert!(文本.contains("title: 行锁是怎么回事"), "{文本}");
    // **描述要进到内容单元里**：字段名是引擎定的，
    // 平台写错字段名，描述就静悄悄没了。
    assert!(文本.contains("讲清楚行锁到底锁的是什么"), "{文本}");
    // **分类名要进到内容单元里**：分类页报不出分类名，
    // 那一级的分类就静悄悄消失（稿子还在，页面少了）。
    assert!(文本.contains("categories:"), "{文本}");
    assert!(文本.contains("- 技术"), "{文本}");
}

/// 撞上保留名的稿子，**平台自己就拦住**——不写出去。
///
/// **为什么核这个**：保留名是 aid 的规则。平台往保留名上写稿，
/// 引擎会**一声不吭地跳过**：稿子写出来了，页面上没有。
/// 那是「最难查的那种问题」——人只会去怀疑编译器。
#[test]
fn 撞保留名的稿平台自己就拦住() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 形状 = 读形状(&引擎.aid).expect("读 aid 的母稿树形状");
    // **保留名从规则文件里取**：写死一个「images」，
    // aid 改了规则，这条用例核的就不是同一件事了。
    let 保留目录 = 形状
        .保留目录名
        .first()
        .cloned()
        .expect("aid 的规则里没有保留目录了——这条用例没东西可核");
    let 保留前缀 = 形状
        .保留目录前缀
        .first()
        .cloned()
        .expect("aid 的规则里没有保留前缀了——这条用例没东西可核");

    for 分类 in [保留目录.clone(), format!("{保留前缀}工作区")] {
        let 目录 = tempfile::tempdir().expect("临时目录");
        let 作品目录 = 目录.path().to_path_buf();
        let 模型 = Arc::new(假模型(
            serde_json::json!({
                "分类": 分类,
                "标题": "一篇文章",
                "描述": "讲清楚一件事。",
                "正文": "正文。",
            })
            .to_string(),
        ));
        let 通道 = 写母稿通道::new(
            模型,
            "你是老兵".into(),
            作品目录.clone(),
            引擎.aid.clone(),
        );
        let 错 = 通道
            .执行("写一篇")
            .expect_err("撞保留名的稿子不该写出去");
        let 文案 = 错.to_string();
        assert!(
            文案.contains("保留"),
            "要说清是撞了保留名：{文案}"
        );
        // **不许落盘**：写出去了就是一篇编不出内容单元的稿子。
        assert!(
            !作品目录.join("docs").join(&分类).exists(),
            "撞保留名的稿子不该落盘：{分类}"
        );
    }
}

/// aid 改了判据，**平台跟着改**——不是自己写死一份。
///
/// **为什么核这个**：分类页的字段口径（链的键叫什么、链里那一列叫什么、
/// 标题要等于链里的第几项）是 aid 的闸门判据
/// （`rules/tree-rules.json`）。平台自己写死一份，
/// aid 改了判据，平台这边还在按旧的写——闸门报的是「内容不合格」，
/// 用户会去改稿子，想不到是平台按着旧规则写的。
///
/// **底是真引擎的规则文件**：改的是「引擎改了规则」这件事，
/// 不是造一份假规则——假规则核不到缝。
#[test]
fn aid改了判据平台跟着改() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 假aid = 抄真规则(&引擎, 目录.path());
    // **两份规则一起改**：形状说分类链的键叫 chain，判据也得说 chain。
    改规则(&假aid, "docs-tree.json", "\"cascade\"", "\"chain\"");
    改规则(&假aid, "tree-rules.json", "cascade.", "chain.");

    let 作品 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 作品.path().to_path_buf();
    let doc = 造母稿树(&作品目录, &假aid);
    assert!(作品目录.join(&doc).is_file(), "母稿要真的落盘");

    let 分类页 = 作品目录.join("docs").join("技术").join("_index.md");
    assert!(
        分类页.is_file(),
        "分类页没写出来：{}",
        分类页.display()
    );
    let 文本 = std::fs::read_to_string(&分类页).expect("读分类页");
    assert!(
        文本.contains("chain:"),
        "分类链的键要照判据写（写死一份就红）：{文本}"
    );
    assert!(
        文本.contains("categories:"),
        "链里那一列要照判据写：{文本}"
    );
    assert!(
        !文本.contains("cascade:"),
        "旧的那个键不许还留着：{文本}"
    );
}

/// 两份规则对不上，**平台当场就停**——不知道该写哪个键就别写。
///
/// **为什么核这个**：形状规则（`rules/docs-tree.json`）的 `cascade_key`
/// 与闸门判据（`rules/tree-rules.json`）里字段路径的头一段
/// 必须是同一个键。对不上，平台写出去的分类页引擎读不到那个键——
/// 那一级的分类就**静悄悄消失**（稿子还在，页面少了）。
/// aid 那边也是当场就停的（`tools/validate-tree.py` 的 `load_rules`）。
#[test]
fn 两份规则对不上平台当场就停() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 假aid = 抄真规则(&引擎, 目录.path());
    // **只改判据**：形状还说着 `cascade`，判据改成了 `chain`。
    改规则(&假aid, "tree-rules.json", "cascade.", "chain.");

    let 作品 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 作品.path().to_path_buf();
    let 错 = 写一篇(&作品目录, &假aid).expect_err("两份规则对不上");
    assert!(错.contains("两份规则对不上"), "{错}");
    assert!(
        !作品目录.join("docs").exists(),
        "对不上时不该落盘：写出去的分类页引擎读不到那个键"
    );
}

/// 平台写出来的稿子，**合真 aid 声明的字段**。
///
/// **为什么核这个**：文章要哪些字段、分类页要哪些字段，
/// 是 aid 判据里写着的。aid 改了判据（多要一个字段），
/// 平台写不出来就得**当场说清**——不许闷头写一个不合规的稿子。
#[test]
fn 平台写出来的稿子合aid声明的字段() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    // **判据从真 aid 仓里读**：这条用例核的就是「平台与引擎对同一份判据」。
    let 判据路径 = 引擎.aid.join("rules").join("tree-rules.json");
    assert!(
        判据路径.is_file(),
        "aid 仓里没有 rules/tree-rules.json：{}",
        判据路径.display()
    );
    let 判据: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&判据路径).expect("读判据"))
            .expect("判据是合法 JSON");
    let 取列表 = |键: &str| -> Vec<String> {
        判据[键]
            .as_array()
            .unwrap_or_else(|| panic!("{键} 是列表"))
            .iter()
            .map(|项| 项.as_str().expect("列表里是字符串").to_string())
            .collect()
    };
    let 文章要 = 取列表("article_required_fields");
    let 分类页要 = 取列表("category_required_fields");

    let 目录 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 目录.path().to_path_buf();
    match 写一篇(&作品目录, &引擎.aid) {
        Ok(输出) => {
            // **写出来了**：那就得满足真判据要的每一个字段。
            let 值: serde_json::Value = serde_json::from_str(&输出).expect("单行 JSON");
            let doc = 值["doc"].as_str().expect("doc");
            let 稿件 = 作品目录.join(doc);
            let 稿文本 = std::fs::read_to_string(&稿件).expect("读母稿");
            for 字段 in &文章要 {
                assert!(
                    稿文本.contains(&format!("{字段}:")),
                    "母稿缺判据要的「{字段}」：{稿文本}"
                );
            }
            let 分类页 = 稿件.parent().expect("稿件在分类目录里").join("_index.md");
            let 页文本 = std::fs::read_to_string(&分类页).expect("读分类页");
            for 字段 in &分类页要 {
                // **嵌套字段拆成两段**：`cascade.categories` 说的是
                // 「链的键是 cascade、链里那一列是 categories」。
                for 段 in 字段.split('.') {
                    assert!(
                        页文本.contains(&format!("{段}:")),
                        "分类页缺判据要的「{字段}」：{页文本}"
                    );
                }
            }
        }
        Err(错) => {
            // **写不出来**：那就得说清是什么要不来，不许闷头不响。
            assert!(错.contains("判据"), "平台拒绝了却没说是判据的事：{错}");
        }
    }
}

/// 抄真 aid 仓里的微信公众号能力声明。
///
/// **抄的是那一份文件本身**：平台读限额读的就是它，
/// 平台与 aid 必须对着同一份声明。
fn 抄真能力(引擎: &真引擎, 目录: &Path) -> PathBuf {
    let 源 = 引擎
        .aid
        .join("platforms")
        .join("wechat")
        .join("capability.toml");
    assert!(
        源.is_file(),
        "aid 仓里没有 platforms/wechat/capability.toml：{}",
        源.display()
    );
    let 目标目录 = 目录.join("platforms").join("wechat");
    std::fs::create_dir_all(&目标目录).expect("建目录");
    std::fs::copy(&源, 目标目录.join("capability.toml")).expect("抄能力声明");
    目录.to_path_buf()
}

/// 微信的标题、正文、摘要各有多长：**读 aid 声明的那一份**。
///
/// 平台不自己写死这几个数——写死一份就是又造一个漂移源。
#[test]
fn 发到微信的限额照aid声明的能力来() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 能力路径 = 引擎
        .aid
        .join("platforms")
        .join("wechat")
        .join("capability.toml");
    assert!(
        能力路径.is_file(),
        "aid 仓里没有 platforms/wechat/capability.toml：{}",
        能力路径.display()
    );
    let 声明: toml::Value =
        toml::from_str(&std::fs::read_to_string(&能力路径).expect("读能力声明")).expect("能力声明是合法 TOML");
    let 限额段 = &声明["limits"];
    let 标题上限 = 限额段["title_chars"].as_integer().expect("title_chars 是整数") as usize;
    let 正文上限 = 限额段["body_chars"].as_integer().expect("body_chars 是整数") as usize;
    let 摘要上限 = 限额段["digest_chars"].as_integer().expect("digest_chars 是整数") as usize;

    // 一、平台读出来的就是那一份声明里的数。
    let 限额 = 读限额(&引擎.aid).expect("读得到 aid 声明的限额");
    assert_eq!(限额.标题上限, 标题上限, "标题上限要与 aid 声明的一样");
    assert_eq!(限额.正文上限, 正文上限, "正文上限要与 aid 声明的一样");
    assert_eq!(限额.摘要上限, 摘要上限, "摘要上限要与 aid 声明的一样");

    // 二、超一个字的标题就该被拦下来（**拦在网络之前**）。
    let 超长标题 = 微信文章 {
        title: "标".repeat(标题上限 + 1),
        content: "正文".to_string(),
        author: None,
        digest: None,
    };
    let 错 = 按限额核(&超长标题, &限额).expect_err("超限的标题该被拦住");
    assert!(错.contains("标题"), "{错}");
    assert!(错.contains(&标题上限.to_string()), "要说清上限：{错}");

    // 三、正好到上限的标题就该放过去。
    let 正好 = 微信文章 {
        title: "标".repeat(标题上限),
        content: "正文".to_string(),
        author: None,
        digest: None,
    };
    assert!(按限额核(&正好, &限额).is_ok(), "正好到上限的要放过去");

    // 四、摘要按声明的上限裁（省略号算在上限里）。
    let 长文 = 微信文章 {
        title: "标题".to_string(),
        content: "字".repeat(摘要上限 * 2),
        author: None,
        digest: None,
    };
    let 裁好的 = 按限额核(&长文, &限额).expect("正文不超限就该放过去");
    let 摘要 = 裁好的.digest.expect("摘要要有");
    assert!(
        摘要.chars().count() <= 摘要上限,
        "摘要不能超上限（省略号算在里面）：{}",
        摘要.chars().count()
    );
}

/// aid 改了限额，平台跟着改——**不是自己写死一份**。
#[test]
fn aid改了限额平台跟着改() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 仓 = 抄真能力(&引擎, 目录.path());

    // 一、先照真声明来：64 字（真 aid 仓里现在就是这个数）。
    let 原来 = 读限额(&仓).expect("读限额");
    let 中间标题 = "标".repeat(原来.标题上限 / 2 + 1);
    let 文章 = 微信文章 {
        title: 中间标题.clone(),
        content: "正文".to_string(),
        author: None,
        digest: None,
    };
    assert!(
        按限额核(&文章, &原来).is_ok(),
        "按原来的限额该放过去"
    );

    // 二、aid 把上限改成 20，平台就该按 20 拦。
    let 路径 = 能力文件(&仓);
    let 文本 = std::fs::read_to_string(&路径).expect("读能力声明");
    let 新的 = 文本.replace(
        &format!("title_chars = {}", 原来.标题上限),
        "title_chars = 20",
    );
    assert_ne!(新的, 文本, "能力声明里没改到 title_chars：{文本}");
    std::fs::write(&路径, 新的).expect("写能力声明");

    let 改后 = 读限额(&仓).expect("读限额");
    assert_eq!(改后.标题上限, 20, "上限要跟着 aid 改");
    let 错 = 按限额核(&文章, &改后).expect_err("按新上限该拦住");
    assert!(错.contains("标题"), "{错}");
    assert!(错.contains("20"), "要说清新的上限：{错}");
}

/// 母稿的字段上限，**照 aid 声明的内容契约来**。
///
/// **为什么核这个**：标题与描述各能有多长，是 aid 的内容契约
/// （`rules/content-contract.json`）。平台原先在通道里写死那两个数，
/// aid 改了上限，平台这边还在按旧的写——闸门报的是「内容不合格」，
/// 用户会去改稿子，想不到是平台按着旧上限写的。
///
/// **底是真引擎的规则文件**：核的是「平台与引擎对同一份上限」。
#[test]
fn 母稿的字段上限照aid声明的契约来() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    // **声明从真 aid 仓里读**：这条用例核的就是「平台与引擎对同一份上限」。
    let 声明路径 = 规则文件(&引擎.aid);
    assert!(
        声明路径.is_file(),
        "aid 仓里没有 rules/content-contract.json：{}",
        声明路径.display()
    );
    let 声明: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&声明路径).expect("读上限表"))
            .expect("上限表是合法 JSON");
    let 取上限 = |键: &str| -> usize {
        声明["field_max_chars"][键]
            .as_u64()
            .unwrap_or_else(|| panic!("{键} 是非负整数")) as usize
    };

    // 一、平台读出来的就是那一份声明里的数。
    let 上限 = 读上限(&引擎.aid).expect("读得到 aid 声明的上限");
    assert_eq!(上限.标题上限, 取上限("title"), "标题上限要与 aid 声明的一样");
    assert_eq!(
        上限.描述上限,
        取上限("description"),
        "描述上限要与 aid 声明的一样"
    );

    let 目录 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 目录.path().to_path_buf();

    // 二、正好到上限的标题就该放过去（**平台自己先核一遍**）。
    写一篇带(
        &作品目录,
        &引擎.aid,
        &"标".repeat(上限.标题上限),
        "讲清楚行锁。",
    )
    .expect("正好到上限的标题该放过去");

    // 三、超一个字的标题就该被拦下来（**拦在写盘之前**）。
    let 超长 = 写一篇带(
        &作品目录,
        &引擎.aid,
        &"标".repeat(上限.标题上限 + 1),
        "讲清楚行锁。",
    )
    .expect_err("超一个字的标题该被拦住");
    assert!(超长.contains("上限"), "{超长}");
    assert!(
        超长.contains(&上限.标题上限.to_string()),
        "要说清上限：{超长}"
    );

    // 四、描述同理：上限也是声明里的那个数。
    let 长描述 = 写一篇带(
        &作品目录,
        &引擎.aid,
        "行锁是怎么回事",
        &"述".repeat(上限.描述上限 + 1),
    )
    .expect_err("超长的描述该被拦住");
    assert!(长描述.contains("描述"), "{长描述}");
    assert!(
        长描述.contains(&上限.描述上限.to_string()),
        "要说清上限：{长描述}"
    );
}

/// aid 改了字段上限，平台跟着改——**不是自己写死一份**。
#[test]
fn aid改了字段上限平台跟着改() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 假aid = 抄真规则(&引擎, 目录.path());

    // 一、先照真声明来：原来的上限是多少就用多少。
    let 原来 = 读上限(&假aid).expect("读上限");
    let 中间标题 = "标".repeat(原来.标题上限 / 2 + 1);
    let 作品 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 作品.path().to_path_buf();
    写一篇带(&作品目录, &假aid, &中间标题, "讲清楚行锁。")
        .expect("按原来的上限该放过去");

    // 二、aid 把上限改成 20，平台就该按 20 拦。
    改规则(
        &假aid,
        "content-contract.json",
        &format!("\"title\": {}", 原来.标题上限),
        "\"title\": 20",
    );
    let 改后 = 读上限(&假aid).expect("读上限");
    assert_eq!(改后.标题上限, 20, "上限要跟着 aid 改");
    let 错 = 写一篇带(&作品目录, &假aid, &中间标题, "讲清楚行锁。")
        .expect_err("按新上限该拦住");
    assert!(错.contains("20"), "要说清新的上限：{错}");
}

/// 平台写出来的稿子合 aid 声明的词表——**平台不自己写死一份**。
///
/// **底是真引擎的词表**：核的是「平台与引擎对同一份用词纪律」。
/// 平台自己抄一份，aid 改了词表，平台这边还在按旧的写——
/// 稿子写出来了、发上去了，**没人说得清是哪儿不对**。
#[test]
fn 平台写出来的稿子合aid声明的词表() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    // 一、词表在真 aid 仓里。
    let 词表路径 = 引擎.aid.join("rules").join("terminology.json");
    assert!(
        词表路径.is_file(),
        "aid 仓里没有 rules/terminology.json：{}",
        词表路径.display()
    );
    let 声明: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&词表路径).expect("读词表"))
            .expect("词表是合法 JSON");

    // 二、平台读出来的就是那一份声明（**同一批词**）。
    let 词表 = 读词表(&引擎.aid).expect("读得到 aid 声明的词表");
    for (表, 平台的) in [
        ("banned", &词表.硬禁词),
        ("soft", &词表.常见行话),
        ("bad_names", &词表.不合格命名),
        ("title_words", &词表.标题禁词),
        ("title_words_soft", &词表.标题懒词),
    ] {
        let 声明那一批 = 声明[表]
            .as_object()
            .unwrap_or_else(|| panic!("{表} 是一张表"));
        assert_eq!(
            声明那一批.len(),
            平台的.len(),
            "{表} 的条数要与 aid 声明的一样"
        );
        for 词 in 声明那一批.keys() {
            assert!(
                平台的.iter().any(|条| &条.词 == 词),
                "平台没读进 {表} 里的「{词}」"
            );
        }
    }

    let 目录 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 目录.path().to_path_buf();

    // 三、标题里带营销词的稿子该被拦住（**拦在写盘之前**）。
    let 错 = 写一篇三样(
        &作品目录,
        &引擎.aid,
        "揭秘行锁的底层机制",
        "讲清楚行锁。",
        "行锁锁的是索引记录。",
    )
    .expect_err("标题带营销词该被拦住");
    assert!(错.contains("揭秘"), "要点名是哪个词：{错}");
    assert!(
        !作品目录.join("docs").join("技术").exists(),
        "带禁词的稿子不该落盘"
    );

    // 四、正文里带硬禁词的稿子该被拦住。
    let 错 = 写一篇三样(
        &作品目录,
        &引擎.aid,
        "行锁是怎么回事",
        "讲清楚行锁。",
        "这条管线的三个抓手。",
    )
    .expect_err("正文带硬禁词该被拦住");
    assert!(错.contains("管线"), "{错}");

    // 五、干干净净的稿子该放过去（**别把平台变成编辑器**）。
    写一篇三样(
        &作品目录,
        &引擎.aid,
        "行锁是怎么回事",
        "讲清楚行锁。",
        "行锁锁的是索引记录。",
    )
    .expect("干净的稿子该放过去");
}

/// aid 改了词表，平台跟着改——**不是自己写死一份**。
#[test]
fn aid改了词表平台跟着改() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 假aid = 抄真规则(&引擎, 目录.path());
    let 作品 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 作品.path().to_path_buf();

    // 一、先照真词表来：干净的稿子该放过去。
    写一篇三样(
        &作品目录,
        &假aid,
        "行锁是怎么回事",
        "讲清楚行锁。",
        "行锁锁的是索引记录。",
    )
    .expect("按真词表该放过去");

    // 二、aid 把「行锁」加进硬禁词，平台就该按新词表拦。
    改规则(
        &假aid,
        "terminology.json",
        "\"抓手\":",
        "\"行锁\": \"换个说法\",\n    \"抓手\":",
    );
    let 改后 = 读词表(&假aid).expect("读词表");
    assert!(
        改后.硬禁词.iter().any(|条| 条.词 == "行锁"),
        "词表要跟着 aid 改"
    );
    let 错 = 写一篇三样(
        &作品目录,
        &假aid,
        "行锁是怎么回事",
        "讲清楚行锁。",
        "行锁锁的是索引记录。",
    )
    .expect_err("按新词表该拦住");
    assert!(错.contains("行锁"), "要说清是哪个词：{错}");
}

/// aid 目录的契约对得上图文的缝——**输入与产物是引擎声明的**。
///
/// 图文通道发的请求带「母稿树」，取产物取「内容单元」；
/// aid 目录里声明的 `inputs` / `outputs` 得对得上它们——
/// 对不上就是缝漂了（引擎改了名字，通道拼的请求会被引擎
/// 用法错打回来，取产物取到空气）。契约字段是引擎的声明，
/// 平台不自己再抄一份。
#[test]
fn aid的目录契约对得上图文的缝() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 能力们 = match 读引擎能力目录(
        &引擎.python,
        &引擎.aid,
        图文统一入口,
        Duration::from_secs(30),
    ) {
        通用目录结论::读到了(能力们) => 能力们,
        别的 => panic!("aid 的能力目录读不出来：{别的:?}"),
    };
    for 契 in vp_application::services::engine_capabilities::图文在用的契约 {
        let 能力 = 按标识挑(&能力们, 契.标识)
            .unwrap_or_else(|| panic!("aid 目录里没有 {}", 契.标识));
        let mut 声明输入 = 能力.输入.clone();
        声明输入.sort_unstable();
        let mut 期望输入: Vec<&str> = 契.输入.to_vec();
        期望输入.sort_unstable();
        assert_eq!(
            声明输入, 期望输入,
            "{} 的输入声明与图文通道发的对不上", 契.标识
        );
        for 产物名 in 契.产物 {
            assert!(
                能力.产出.iter().any(|(名字, _)| 名字 == 产物名),
                "{} 的产物声明里没有 {产物名}——通道取产物会取到空气",
                契.标识
            );
        }
    }
}

/// aim 目录的契约对得上身份体检的缝——**「契约」这个名字是 aim 认的**。
#[test]
fn aim的目录契约对得上身份体检的缝() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 能力们 = match 读引擎能力目录(
        &引擎.python,
        &引擎.aim,
        形象统一入口,
        Duration::from_secs(30),
    ) {
        通用目录结论::读到了(能力们) => 能力们,
        别的 => panic!("aim 的能力目录读不出来：{别的:?}"),
    };
    let 契 = vp_application::services::engine_capabilities::形象在用的契约[0];
    let 能力 = 按标识挑(&能力们, 契.标识)
        .unwrap_or_else(|| panic!("aim 目录里没有 {}", 契.标识));
    assert_eq!(
        能力.输入,
        契.输入.iter().map(|名字| 名字.to_string()).collect::<Vec<_>>(),
        "doctor 的输入声明与身份体检发的对不上"
    );
}

/// aiv 的运行目录对得上成片的缝——**信封收哪些能力有账可查了**。
///
/// aiv 的 `top capabilities --json` 是发布平台目录，信封收了哪些
/// 能力由适配表说——`top runs --json` 是那份表的机器可读视图。
/// 成片通道在用的两条（derive、persona check）得在表里，声明的
/// 输入、参数与产物得对得上通道发的请求（§2.12.2 留的 `要信封`
/// 口子，从这条起接上）。
#[test]
fn aiv的运行目录对得上成片的缝() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 能力们 = match vp_application::services::engine_capabilities::读aiv运行目录(
        &引擎.python,
        &引擎.aiv,
        Duration::from_secs(30),
    ) {
        vp_application::services::engine_capabilities::运行目录结论::读到了(能力们) => 能力们,
        别的 => panic!("aiv 的运行目录读不出来：{别的:?}"),
    };
    for 契 in vp_application::services::engine_capabilities::成片在用的契约 {
        let 能力 = 能力们
            .iter()
            .find(|能力| 能力.标识 == 契.标识)
            .unwrap_or_else(|| panic!("aiv 的运行目录里没有 {}", 契.标识));
        let mut 声明输入 = 能力.输入.clone();
        声明输入.sort_unstable();
        let mut 期望输入: Vec<&str> = 契.输入.to_vec();
        期望输入.sort_unstable();
        assert_eq!(
            声明输入, 期望输入,
            "{} 的输入声明与成片通道发的对不上", 契.标识
        );
        let mut 声明参数 = 能力.参数.clone();
        声明参数.sort_unstable();
        let mut 期望参数: Vec<&str> = 契.参数.to_vec();
        期望参数.sort_unstable();
        assert_eq!(
            声明参数, 期望参数,
            "{} 的参数格子与成片通道发的对不上", 契.标识
        );
        for 产物名 in 契.产物 {
            assert!(
                能力.产出.iter().any(|(名字, _)| 名字 == 产物名),
                "{} 的产物声明里没有 {产物名}——通道取产物会取到空气",
                契.标识
            );
        }
    }
}

/// 三个引擎的**信封能力审批都是 none**——治理规则长在数据上。
///
/// 信封只收不要人批准的能力（§2.12.7）：耗额度与对外写的动作
/// 要人批准，引擎不给「一条请求就跑」的机器入口。这条话今天
/// 长在引擎目录的 `approval` 声明里——哪天有引擎给耗额度的
/// 能力开了信封，这条当场红。
#[test]
fn 三个引擎的信封能力审批都是none() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    // aid 与 aim：全表核——接受了信封的，审批必须是 none。
    for (仓名, 仓, 入口) in [
        ("aid", &引擎.aid, 图文统一入口),
        ("aim", &引擎.aim, 形象统一入口),
    ] {
        let 能力们 = match 读引擎能力目录(&引擎.python, 仓, 入口, Duration::from_secs(30)) {
            通用目录结论::读到了(能力们) => 能力们,
            别的 => panic!("{仓名} 的能力目录读不出来：{别的:?}"),
        };
        for 能力 in &能力们 {
            if 能力.接受信封 == Some(true) {
                assert_eq!(
                    能力.审批.as_deref(),
                    Some("none"),
                    "{仓名} 的 {} 接受信封，审批声明却是 {:?}——\
                     信封只收不要人批准的能力（§2.12.7）",
                    能力.标识,
                    能力.审批
                );
            }
        }
    }
    // aiv：运行目录全表核——登进适配表的，审批必须是 none。
    let 运行能力 = match vp_application::services::engine_capabilities::读aiv运行目录(
        &引擎.python,
        &引擎.aiv,
        Duration::from_secs(30),
    ) {
        vp_application::services::engine_capabilities::运行目录结论::读到了(能力们) => 能力们,
        别的 => panic!("aiv 的运行目录读不出来：{别的:?}"),
    };
    for 能力 in &运行能力 {
        assert_eq!(
            能力.审批.as_deref(),
            Some("none"),
            "aiv 的 {} 登进了信封，审批声明却是 {:?}——\
             信封只收不要人批准的能力（§2.12.7）",
            能力.标识,
            能力.审批
        );
    }
}

/// 钉住的地址就是钉住的那个仓——**拉的是钉住的那个仓的那一版**。
///
/// **为什么要核地址**：提交号对得上，不等于仓对得上。
/// 提交号是「哪个仓的哪一版」的后半截，前半截（哪个仓）也得对：
/// 地址写错了，契约跑的是另一个仓的同一段历史，
/// 看上去一切正常，其实核的根本不是产品要用的那个引擎。
///
/// **读 `.git` 不跑 git**：跑 git 得先装 git；
/// 而这条用例核的是「拉的是什么」，拉的产物里一定有 `.git`。
#[test]
fn 钉住的地址就是钉住的那个仓() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    for (仓名, 目录) in [
        ("aim", 引擎.aim.clone()),
        ("aid", 引擎.aid.clone()),
        ("aiv", 引擎.aiv.clone()),
    ] {
        let Some((_, 期望地址, 期望提交)) =
            核对过的仓.iter().find(|(仓, _, _)| 仓 == &仓名)
        else {
            panic!("本仓没有钉住 {仓名} 的地址与提交号");
        };

        // 一、远端地址就是钉住的那个地址。
        let 远端 = 读远端地址(&目录)
            .unwrap_or_else(|| panic!("{仓名} 仓里读不出远端地址：{}", 目录.display()));
        assert_eq!(
            归一地址(&远端),
            归一地址(期望地址),
            "{仓名} 拉的不是钉住的那个仓"
        );

        // 二、当前这一版就是钉住的那一版。
        let 本地 = 读提交号(&目录)
            .unwrap_or_else(|| panic!("{仓名} 仓里读不出提交号：{}", 目录.display()));
        assert_eq!(
            本地.to_ascii_lowercase(),
            期望提交.to_ascii_lowercase(),
            "{仓名} 当前这一版不是钉住的那一版"
        );
    }
}

/// 期目录的产物名照 aiv 声明的来——**平台不自己写死那五个名字**。
#[test]
fn 期目录的产物名照aiv声明的来() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    // 一、规则文件在 aiv 仓里。
    let 规则 = 引擎.aiv.join("rules").join("episode-shape.json");
    assert!(
        规则.is_file(),
        "aiv 仓里没有 rules/episode-shape.json：{}",
        规则.display()
    );

    // 二、平台要的那一批键 = aiv 声明的那一批键（**同一批**）。
    //     aiv 改了期目录的产物集，平台这边当场就红——
    //     不是按半张表一路找下去，最后报「成片失败」。
    let 形状 = 读期目录形状(&引擎.aiv).expect("读得到 aiv 的期目录形状");
    let 声明: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&规则).expect("读形状规则"))
            .expect("形状规则是合法 JSON");
    let 名字们 = 声明["names"].as_object().expect("names 是一个对象");
    let mut 声明键: Vec<&str> = 名字们.keys().map(|键| 键.as_str()).collect();
    声明键.sort_unstable();
    let mut 平台键: Vec<&str> = 期目录必需键.to_vec();
    平台键.sort_unstable();
    assert_eq!(
        平台键, 声明键,
        "平台要的产物名键要与 aiv 声明的一样（aiv 改了产物集，平台当场就红）"
    );

    // 三、名字本身也要一样：**跟 aiv 自己的契约层对拍**——
    //     平台读文件、aiv 读文件，两边读的是同一份 JSON。
    let aiv的 = 读aiv期目录形状(&引擎).expect("跑 aiv 的契约层读形状");
    for (键, 平台的) in [
        ("script", &形状.口播稿名),
        ("contract", &形状.契约名),
        ("publish", &形状.发布名),
        ("narration", &形状.配音名),
        ("storyboard", &形状.分镜名),
        ("review", &形状.审校名),
        ("frames", &形状.抽帧清单名),
        ("frames_subdir", &形状.抽帧子目录),
        ("skeleton", &形状.骨架名),
    ] {
        let 他们的 = aiv的
            .get(键)
            .and_then(|值| 值.as_str())
            .unwrap_or_else(|| panic!("aiv 的契约层没有 {键}"));
        assert_eq!(平台的, 他们的, "{键} 的名字要与 aiv 契约层的一样");
    }
}

/// aiv 改了产物名，平台跟着改——**不是自己写死一份**。
#[test]
fn aiv改了产物名平台跟着改() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 假aiv = 抄真期目录规则(&引擎, 目录.path());

    // 一、先照真声明来：原来的名字就是原来的名字。
    let 原来 = 读期目录形状(&假aiv).expect("读形状");
    assert!(!原来.口播稿名.is_empty(), "口播稿名不能是空的");

    // 二、aiv 把口播稿改名，平台就该跟着改。
    改规则(
        &假aiv,
        "episode-shape.json",
        &原来.口播稿名,
        "口播稿_v2.md",
    );
    let 改后 = 读期目录形状(&假aiv).expect("读形状");
    assert_eq!(改后.口播稿名, "口播稿_v2.md", "口播稿名要跟着 aiv 改");
    assert_ne!(改后.口播稿名, 原来.口播稿名, "平台不能还按旧名字找");

    // 三、别的名字**不许跟着乱动**（平台读的是整张表，不是一半）。
    assert_eq!(改后.骨架名, 原来.骨架名, "别的产物名不该被改坏");
}

/// 把真 aiv 仓的期目录形状规则抄到一个假仓里
///（用来造「aiv 改了规则」的现场）。
fn 抄真期目录规则(引擎: &真引擎, 目录: &Path) -> PathBuf {
    let 规则目录 = 目录.join("rules");
    std::fs::create_dir_all(&规则目录).expect("建规则目录");
    let 源 = 引擎.aiv.join("rules").join("episode-shape.json");
    assert!(
        源.is_file(),
        "aiv 仓里没有 rules/episode-shape.json：{}",
        源.display()
    );
    std::fs::copy(&源, 规则目录.join("episode-shape.json")).expect("抄规则文件");
    目录.to_path_buf()
}

/// 跑 aiv 的契约层，读出**它**那份期目录形状。
///
/// **跑的是 aiv 自己的代码**（`publishkit.shape`）——
/// 只读同一份 JSON 只能证明「平台读到了那个文件」，
/// 跟 aiv 的代码对拍才证明「两边口径一致」。
fn 读aiv期目录形状(引擎: &真引擎) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let 契约层 = 引擎.aiv.join("publish");
    let 脚本 = r#"
import json
from publishkit import shape
print(json.dumps({
    "script": shape.SCRIPT_NAME,
    "contract": shape.CONTRACT_NAME,
    "publish": shape.PUBLISH_NAME,
    "narration": shape.NARRATION_NAME,
    "storyboard": shape.STORYBOARD_NAME,
    "review": shape.REVIEW_NAME,
    "frames": shape.FRAMES_NAME,
    "frames_subdir": shape.FRAMES_SUBDIR,
    "skeleton": shape.SKELETON_NAME,
}, ensure_ascii=False))
"#;
    let 结果 = 跑python(
        &引擎.python,
        &契约层,
        &["-c", 脚本],
        &[("PYTHONPATH", 契约层.as_path())],
        时限,
    )
    .map_err(|错| format!("跑 aiv 的契约层：{错}"))?;
    if 结果.退出码 != 0 {
        return Err(format!("aiv 的契约层读形状失败：{}", 摊开(&结果)));
    }
    let 值: serde_json::Value =
        serde_json::from_str(结果.标准输出.trim()).map_err(|错| format!("aiv 的形状不是合法 JSON：{错}"))?;
    Ok(值.as_object().cloned().unwrap_or_default())
}

/// 档位词汇照 aiv 声明的来——**平台不自己抄一份档位名**。
#[test]
fn 档位词汇照aiv声明的来() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    // 一、规则文件在 aiv 仓里（规则是数据：档位词汇的唯一出处）。
    let 规则 = 引擎.aiv.join("rules").join("episode-shape.json");
    assert!(
        规则.is_file(),
        "aiv 仓里没有 rules/episode-shape.json：{}",
        规则.display()
    );

    // 二、平台读到的那份 = aiv 声明的那份（**跟 aiv 自己的契约层对拍**）。
    //     aiv 那边是 `publishkit.shape.TIERS`——两边各抄一份就会漂。
    let 形状 = 读期目录形状(&引擎.aiv).expect("读得到 aiv 的期目录形状");
    let aiv的 = 读aiv档位词汇(&引擎).expect("跑 aiv 的契约层读档位词汇");
    assert_eq!(
        形状.档位集合, aiv的,
        "平台读到的档位词汇要与 aiv 契约层的一样（两边各抄一份就会漂）"
    );

    // 三、平台第一版要做的那一档，aiv 得认——
    //     平台做**哪一档**是平台的事实，aiv 认**哪几档**是 aiv 的事实，
    //     两个事实对不上，成片通道当场就停（`核档位`）。
    assert!(
        形状.档位集合.iter().any(|一档| 一档 == 第一版档位),
        "平台第一版要做的档位 {第一版档位} 得在 aiv 认的词汇里：{:?}",
        形状.档位集合
    );
}

/// aiv 改了档位词汇，平台当场就红——**不是自己写死一份**。
#[test]
fn aiv改了档位词汇平台当场就红() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 假aiv = 抄真期目录规则(&引擎, 目录.path());

    // 一、先照真声明来：平台要的那一档，aiv 认。
    let 原来 = 读期目录形状(&假aiv).expect("读形状");
    assert!(
        原来.档位集合.iter().any(|一档| 一档 == 第一版档位),
        "先要成立：aiv 认平台要的那一档"
    );

    // 二、aiv 改了档位词汇（把那一档改名），平台读到的就是改后的那个。
    改规则(
        &假aiv,
        "episode-shape.json",
        &format!("\"{第一版档位}\""),
        "\"long\"",
    );
    let 改后 = 读期目录形状(&假aiv).expect("读形状");
    assert!(
        改后.档位集合.iter().any(|一档| 一档 == "long"),
        "平台读的是文件里的那个词汇"
    );
    assert!(
        !改后.档位集合.iter().any(|一档| 一档 == 第一版档位),
        "平台不能还按旧档位派活"
    );

    // 三、两个事实对不上 → **当场停**：别等 aiv 报「档位不认识」
    //     （那是用法错，退出码 1，报错落在 aiv 那一头，
    //     用户只会去折腾 aiv——而真正要改的是平台这一边）。
    let 错 = 核档位(&改后, 第一版档位).expect_err("档位对不上要当场停");
    let 文案 = 错.clone();
    assert!(文案.contains(第一版档位), "要说清平台要的是哪一档：{文案}");
    assert!(文案.contains("long"), "要说清 aiv 认的是哪几档：{文案}");
}

/// 跑 aiv 的契约层，读出**它**那份档位词汇。
///
/// **跑的是 aiv 自己的代码**（`publishkit.shape.TIERS`）——
/// 只读同一份 JSON 只能证明「平台读到了那个文件」，
/// 跟 aiv 的代码对拍才证明「两边口径一致」。
fn 读aiv档位词汇(引擎: &真引擎) -> Result<Vec<String>, String> {
    let 契约层 = 引擎.aiv.join("publish");
    let 脚本 = r#"
import json
from publishkit import shape
print(json.dumps(list(shape.TIERS), ensure_ascii=False))
"#;
    let 结果 = 跑python(
        &引擎.python,
        &契约层,
        &["-c", 脚本],
        &[("PYTHONPATH", 契约层.as_path())],
        时限,
    )
    .map_err(|错| format!("跑 aiv 的契约层：{错}"))?;
    if 结果.退出码 != 0 {
        return Err(format!("aiv 的契约层读档位词汇失败：{}", 摊开(&结果)));
    }
    let 值: serde_json::Value = serde_json::from_str(结果.标准输出.trim())
        .map_err(|错| format!("aiv 的档位词汇不是合法 JSON：{错}"))?;
    let 数组 = 值
        .as_array()
        .ok_or_else(|| "aiv 的档位词汇不是一个数组".to_string())?;
    数组
        .iter()
        .map(|项| {
            项.as_str()
                .map(|串| 串.to_string())
                .ok_or_else(|| "aiv 的档位词汇里有不是字符串的".to_string())
        })
        .collect()
}

/// 骨架的形状照 aiv 声明的来——**平台不自己抄一份角色与画面种类**。
#[test]
fn 骨架的形状照aiv声明的来() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    // 一、规则文件在 aiv 仓里（规则是数据：骨架词汇的唯一出处）。
    let 规则 = 引擎.aiv.join("rules").join("skeleton-shape.json");
    assert!(
        规则.is_file(),
        "aiv 仓里没有 rules/skeleton-shape.json：{}",
        规则.display()
    );

    // 二、平台读到的那份 = aiv 契约层认的那份（**跟 aiv 自己的代码对拍**）。
    //     aiv 那边是 `publishkit.skeleton_shape`——两边各抄一份就会漂。
    let 形状 = 读骨架形状(&引擎.aiv).expect("读得到 aiv 的骨架形状");
    let aiv的 = 读aiv骨架形状(&引擎).expect("跑 aiv 的契约层读骨架形状");
    assert_eq!(形状.角色, 取词表(&aiv的, "roles"), "平台读到的角色要与 aiv 契约层的一样");
    assert_eq!(
        形状.画面种类,
        取词表(&aiv的, "visual_kinds"),
        "平台读到的画面种类要与 aiv 契约层的一样"
    );
    assert_eq!(
        形状.引用种类,
        取词表(&aiv的, "ref_kinds"),
        "平台读到的「要 ref 的那些」要与 aiv 契约层的一样"
    );

    // 三、平台认的那份与 aiv 声明的那份要对得上（`核骨架形状`）——
    //     对不上就在成片通道里当场停，别等 aiv 报「role 不认识」
    //     （那时那一段已经从三档里同时消失了，页面上看不出少了东西）。
    核骨架形状(&形状).expect("平台与 aiv 的骨架形状要对得上");
}

/// aiv 改了骨架的形状，平台当场就红——**不是自己写死一份**。
#[test]
fn aiv改了骨架的形状平台当场就红() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 假aiv = 抄真骨架规则(&引擎, 目录.path());

    // 一、先照真声明来：平台与 aiv 对得上。
    let 原来 = 读骨架形状(&假aiv).expect("读形状");
    核骨架形状(&原来).expect("先要成立：平台与 aiv 对得上");

    // 二、aiv 加了一个角色（规则文件是数据，改它就是改声明）。
    改规则(
        &假aiv,
        "skeleton-shape.json",
        r#""roles": ["hook", "mechanism", "evidence", "conclusion", "aside"]"#,
        r#""roles": ["hook", "mechanism", "evidence", "conclusion", "aside", "case"]"#,
    );
    let 改后 = 读骨架形状(&假aiv).expect("读形状");
    assert!(
        改后.角色.iter().any(|一档| 一档 == "case"),
        "平台读的是文件里的那个词汇"
    );

    // 三、两个事实对不上 → **当场停**：模型照着平台那份旧清单写出的
    //     role，aiv 不认——那一段在按 role 裁剪的口径下从三档里同时消失，
    //     而页面上看不出少了东西。**静默降级**，没人会发现。
    let 错 = 核骨架形状(&改后).expect_err("骨架形状对不上要当场停");
    let 文案 = 错.clone();
    assert!(文案.contains("case"), "要说清 aiv 认的是哪几个角色：{文案}");
    assert!(文案.contains("aside"), "要说清平台认的是哪几个角色：{文案}");
}

/// 抄一份 aiv 的骨架形状规则文件（假的 aiv 仓用）。
fn 抄真骨架规则(引擎: &真引擎, 目录: &Path) -> PathBuf {
    let 规则目录 = 目录.join("rules");
    std::fs::create_dir_all(&规则目录).expect("建规则目录");
    let 源 = 引擎.aiv.join("rules").join("skeleton-shape.json");
    assert!(
        源.is_file(),
        "aiv 仓里没有 rules/skeleton-shape.json：{}",
        源.display()
    );
    std::fs::copy(&源, 规则目录.join("skeleton-shape.json")).expect("抄规则文件");
    目录.to_path_buf()
}

/// 跑 aiv 的契约层，读出**它**那份骨架形状。
///
/// **跑的是 aiv 自己的代码**（`publishkit.skeleton_shape`）——
/// 只读同一份 JSON 只能证明「平台读到了那个文件」，
/// 跟 aiv 的代码对拍才证明「两边口径一致」。
fn 读aiv骨架形状(引擎: &真引擎) -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let 契约层 = 引擎.aiv.join("publish");
    let 脚本 = r#"
import json
from publishkit import skeleton_shape
print(json.dumps({
    "roles": list(skeleton_shape.ROLES),
    "visual_kinds": list(skeleton_shape.VISUAL_KINDS),
    "ref_kinds": list(skeleton_shape.REF_KINDS),
}, ensure_ascii=False))
"#;
    let 结果 = 跑python(
        &引擎.python,
        &契约层,
        &["-c", 脚本],
        &[("PYTHONPATH", 契约层.as_path())],
        时限,
    )
    .map_err(|错| format!("跑 aiv 的契约层：{错}"))?;
    if 结果.退出码 != 0 {
        return Err(format!("aiv 的契约层读骨架形状失败：{}", 摊开(&结果)));
    }
    let 值: serde_json::Value = serde_json::from_str(结果.标准输出.trim())
        .map_err(|错| format!("aiv 的骨架形状不是合法 JSON：{错}"))?;
    Ok(值.as_object().cloned().unwrap_or_default())
}

/// 从 aiv 读回来的那份里取一个词表。
fn 取词表(表: &serde_json::Map<String, serde_json::Value>, 键: &str) -> Vec<String> {
    表.get(键)
        .and_then(|值| 值.as_array())
        .map(|数组| {
            数组
                .iter()
                .map(|项| 项.as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// 字幕的宽度上限照 aiv 声明的来——**平台不自己写死那个数**。
#[test]
fn 字幕的宽度上限照aiv声明的来() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    // 一、规则文件在 aiv 仓里（规则是数据：字幕行宽上限的唯一出处）。
    let 规则 = 引擎.aiv.join("rules").join("skeleton-shape.json");
    assert!(
        规则.is_file(),
        "aiv 仓里没有 rules/skeleton-shape.json：{}",
        规则.display()
    );

    // 二、平台读到的那份 == aiv **代码**认的那份。
    //     aiv 那边是 `pyv/timeline.py` 的 `MAX_SUBTITLE_LINE`——
    //     跟 aiv 的代码对拍才证明「两边口径一致」：
    //     只读同一份 JSON，只能证明平台读到了那个文件。
    let 形状 = 读骨架形状(&引擎.aiv).expect("读得到 aiv 的骨架形状");
    let aiv的 = 读aiv字幕宽度(&引擎).expect("跑 aiv 的模块二读字幕宽度");
    assert_eq!(
        形状.字幕宽度上限, aiv的,
        "平台用的字幕行宽上限要与 aiv 代码里的一样（aiv 改了上限，平台跟着改）"
    );

    // 三、**宽度口径也要一样**：全角算 1、半角算 0.5。
    //     口径不一样的话，同一行字平台算 14.0、aiv 算 15.0——
    //     平台放过去的，aiv 那边排不下。
    for 样本 in ["今天讲一个内核里的事", "行锁锁的是索引记录", "abc", "中a文b"] {
        let aiv宽 = 读aiv显示宽度(&引擎, 样本).expect("跑 aiv 的 display_width");
        assert!(
            (aiv宽 - 显示宽度(样本)).abs() < 1e-9,
            "同一行字平台算的宽与 aiv 不一样：「{样本}」平台 {}、aiv {}",
            显示宽度(样本),
            aiv宽
        );
    }
}

/// aiv 改了字幕的宽度上限，平台跟着改——**不是自己写死一份**。
#[test]
fn aiv改了字幕的宽度上限平台跟着改() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 假aiv = 抄真骨架规则(&引擎, 目录.path());

    // 一、先照真声明来：上限就是 aiv 声明的那个数。
    let 原来 = 读骨架形状(&假aiv).expect("读形状");
    let 真上限 = 读骨架形状(&引擎.aiv).expect("读真形状").字幕宽度上限;
    assert_eq!(
        原来.字幕宽度上限, 真上限,
        "平台读的上限要跟 aiv 声明的一样"
    );

    // 二、aiv 把上限改成 20（规则文件是数据，改它就是改声明）。
    改规则(
        &假aiv,
        "skeleton-shape.json",
        &format!("\"subtitle_max_width\": {}", 原来.字幕宽度上限 as i64),
        "\"subtitle_max_width\": 20",
    );
    let 改后 = 读骨架形状(&假aiv).expect("读形状");
    assert_eq!(
        改后.字幕宽度上限, 20.0,
        "平台读的是文件里的那个上限"
    );

    // 三、平台的**体检跟着走**：那行宽 15.0 的字幕，
    //     按旧上限要拦，按新上限放行。
    let 骨架 = 骨架::from_json(&宽骨架json()).expect("解析");
    assert!(
        骨架.超宽字幕(原来.字幕宽度上限).len() == 1,
        "按旧上限该挑出那一行"
    );
    assert!(
        骨架.超宽字幕(改后.字幕宽度上限).is_empty(),
        "按新上限就该放行：{:?}",
        骨架.超宽字幕(改后.字幕宽度上限)
    );
}

/// 一行宽 15.0 的字幕（比 aiv 声明的上限宽一点）。
///
/// **15 个全角字**：`显示宽度` 的口径是全角算 1、半角算 0.5，
/// 所以 15 个全角字宽 15.0。
fn 宽骨架json() -> String {
    serde_json::json!({
        "segments": [
            {
                "id": "s01",
                "role": "hook",
                "narration": ["今天讲一个内核里的事。"],
                "subtitles": ["一二三四五六七八九十甲乙丙丁戊"],
                "visual": {"kind": "card", "params": {}},
            },
        ],
    })
    .to_string()
}

/// 跑 aiv 的模块二，读出**它**认的字幕行宽上限。
///
/// **跑的是 aiv 自己的代码**（`pyv.timeline`）——
/// 只读同一份 JSON 只能证明「平台读到了那个文件」。
fn 读aiv字幕宽度(引擎: &真引擎) -> Result<f64, String> {
    let 模块二 = 引擎.aiv.join("video").join("pipeline");
    let 脚本 = r#"
from pyv.timeline import MAX_SUBTITLE_LINE
print(MAX_SUBTITLE_LINE)
"#;
    let 结果 = 跑python(
        &引擎.python,
        &模块二,
        &["-c", 脚本],
        &[("PYTHONPATH", 模块二.as_path())],
        时限,
    )
    .map_err(|错| format!("跑 aiv 的模块二：{错}"))?;
    if 结果.退出码 != 0 {
        return Err(format!("aiv 的模块二读字幕宽度失败：{}", 摊开(&结果)));
    }
    let 文本 = 结果.标准输出.trim().to_string();
    文本
        .parse::<f64>()
        .map_err(|错| format!("aiv 的字幕宽度不是一个数（{文本}）：{错}"))
}

/// 跑 aiv 的 `display_width`：它算一行字有多宽。
fn 读aiv显示宽度(引擎: &真引擎, 文本: &str) -> Result<f64, String> {
    let 模块二 = 引擎.aiv.join("video").join("pipeline");
    let 脚本 = format!(
        "from pyv.timeline import display_width\nprint(display_width({:?}))\n",
        文本
    );
    let 结果 = 跑python(
        &引擎.python,
        &模块二,
        &["-c", &脚本],
        &[("PYTHONPATH", 模块二.as_path())],
        时限,
    )
    .map_err(|错| format!("跑 aiv 的 display_width：{错}"))?;
    if 结果.退出码 != 0 {
        return Err(format!("aiv 的 display_width 跑失败：{}", 摊开(&结果)));
    }
    let 文本 = 结果.标准输出.trim().to_string();
    文本
        .parse::<f64>()
        .map_err(|错| format!("aiv 的宽度不是一个数（{文本}）：{错}"))
}

/// model.json 的形状版本照 aim 声明的来——**平台不自己写死那个号**。
#[test]
fn 契约的形状版本照aim声明的来() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    // 一、规则文件在 aim 仓里（**规则是数据**：版本号的唯一出处）。
    let 规则 = 引擎.aim.join("rules").join("model-schema.json");
    assert!(
        规则.is_file(),
        "aim 仓里没有 rules/model-schema.json：{}",
        规则.display()
    );
    let 声明: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&规则).expect("读形状规则"))
            .expect("形状规则是合法 JSON");
    let 声明版本 = 声明["version"]
        .as_i64()
        .unwrap_or_else(|| panic!("规则文件缺 version：{}", 规则.display()));

    // 二、**跟 aim 自己的代码对拍**：aim 的 `SCHEMA_VERSION` 也是从那份文件读的。
    let aim版本 = 读aim形状版本(&引擎).expect("跑 aim 的契约层读形状版本");
    assert_eq!(
        aim版本, 声明版本,
        "aim 代码里的形状版本要与规则文件一样（规则只有一份）"
    );

    // 三、平台导出写进 model.json 的那个号，要与 aim 声明的一样。
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 导出器 = 身份导出器::new(目录.path().to_path_buf(), 引擎.aim.clone());
    let (_, 导出) = 导出器
        .导出身份(&身份来源 {
            人格: 假人格(),
            人格版本: "release-契约用例".to_string(),
            资产: vec![声音资产()],
        })
        .expect("导出身份");
    let 文本 = std::fs::read_to_string(&导出.契约路径).expect("读 model.json");
    let 值: serde_json::Value = serde_json::from_str(&文本).expect("model.json 是合法 JSON");
    assert_eq!(
        值["schema"].as_i64(),
        Some(声明版本),
        "平台写进 model.json 的形状版本要与 aim 声明的一样：{文本}"
    );
}

/// aim 改了形状版本，平台当场就红——**不是自己写死一份**。
#[test]
fn aim改了形状版本平台当场就红() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 假aim = 抄真形状规则(&引擎, 目录.path());

    // 一、先照真声明来：原来的号就是原来的号。
    let 原来 = 读模型形状(&假aim).expect("读形状");
    assert!(原来.版本 >= 1, "形状版本要是正整数");

    // 二、aim 涨了形状（比平台认的版本新一版），平台就该当场停：
    //     写出去的契约 aim 读不了，而报错落在 aim 那一头
    //     （「比本仓认识的旧」），根因却在平台这一头。
    let 新版本 = 原来.版本 + 1;
    改形状规则(&假aim, 新版本);
    let 改后 = 读模型形状(&假aim).expect("读形状");
    assert_eq!(改后.版本, 新版本, "平台读的是文件里的那个号");

    let 作品 = tempfile::tempdir().expect("临时目录");
    let 导出器 = 身份导出器::new(作品.path().to_path_buf(), 假aim.clone());
    let 错 = 导出器
        .导出身份(&身份来源 {
            人格: 假人格(),
            人格版本: "release-契约用例".to_string(),
            资产: vec![声音资产()],
        })
        .expect_err("aim 涨了形状版本，平台不该还按旧的写");
    let 文案 = 错.to_string();
    assert!(
        文案.contains(&format!("第 {新版本} 版")),
        "要说清 aim 是第几版：{文案}"
    );
    assert!(
        !作品.path().join("model.json").exists(),
        "版本对不上就不该落 model.json——写出去 aim 也读不了"
    );
}

/// 把真 aim 仓的形状规则抄到一个假仓里
///（用来造「aim 改了规则」的现场）。
fn 抄真形状规则(引擎: &真引擎, 目录: &Path) -> PathBuf {
    let 规则目录 = 目录.join("rules");
    std::fs::create_dir_all(&规则目录).expect("建规则目录");
    let 源 = 引擎.aim.join("rules").join("model-schema.json");
    assert!(
        源.is_file(),
        "aim 仓里没有 rules/model-schema.json：{}",
        源.display()
    );
    std::fs::copy(&源, 规则目录.join("model-schema.json")).expect("抄规则文件");
    目录.to_path_buf()
}

/// 把假仓里的形状规则改成指定的版本号。
fn 改形状规则(仓: &Path, 版本: i64) {
    let 路径 = 仓.join("rules").join("model-schema.json");
    let 文本 = format!("{{\n  \"version\": {版本}\n}}\n");
    std::fs::write(&路径, 文本).expect("写形状规则");
}

/// 跑 aim 自己的契约层，读出**它**那份形状版本号。
///
/// **跑的是 aim 自己的代码**（`aimkit.model.SCHEMA_VERSION`）——
/// 只读同一份 JSON 只能证明「平台读到了那个文件」，
/// 跟 aim 的代码对拍才证明「两边口径一致」。
fn 读aim形状版本(引擎: &真引擎) -> Result<i64, String> {
    let 脚本 = r#"
from aimkit import model
print(model.SCHEMA_VERSION)
"#;
    let 结果 = 跑python(
        &引擎.python,
        &引擎.aim,
        &["-c", 脚本],
        &[("PYTHONPATH", 引擎.aim.as_path())],
        时限,
    )
    .map_err(|错| format!("跑 aim 的契约层：{错}"))?;
    if 结果.退出码 != 0 {
        return Err(format!("aim 的契约层读形状版本失败：{}", 摊开(&结果)));
    }
    结果
        .标准输出
        .trim()
        .parse::<i64>()
        .map_err(|错| format!("aim 的形状版本不是一个整数：{错}"))
}

/// aiv 的能力目录：**平台名单、档位、适配命令都是 aiv 自己说的**。
///
/// **为什么核这个**：平台本仓不解析 aiv 的 `capability.toml`（跨仓零 import，
/// 接缝是 `bin/aiv top capabilities --json`）。aiv 把命名的字段改了、
/// 或者哪个平台的声明没了，本仓的体检就**看不见那个平台**——
/// 用户以为三个平台都能发，其实只有一个在名单上，而且没人会去怀疑。
#[test]
fn aiv的能力目录说得出平台与适配命令() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 平台们 = match 读能力目录(&引擎.python, &引擎.aiv, 时限) {
        vp_application::services::engine_capabilities::目录结论::读到了(平台们) => 平台们,
        vp_application::services::engine_capabilities::目录结论::不通过(依据) => {
            panic!("aiv 的能力目录读不出来：{依据}")
        }
        vp_application::services::engine_capabilities::目录结论::未知(依据) => {
            panic!("aiv 的能力目录说不准（超时/被信号打断）：{依据}")
        }
    };
    assert!(!平台们.is_empty(), "aiv 一个发布平台都没声明——它自己的命令走空了");

    // 一、名单 == `platform/` 下带声明的目录（**两边是同一批平台**）。
    //     aiv 加了平台、声明文件却不在，或者声明在、目录名不对，
    //     这条都会红——体检按目录名找包，名字对不上就探不到。
    let 声明目录 = 引擎.aiv.join("platform");
    let mut 按目录读到的: Vec<String> = std::fs::read_dir(&声明目录)
        .expect("读 aiv 的 platform 目录")
        .filter_map(|项| 项.ok())
        .filter(|项| 项.path().is_dir())
        .filter(|项| 项.path().join("capability.toml").is_file())
        .filter_map(|项| 项.file_name().to_str().map(str::to_string))
        .collect();
    按目录读到的.sort();
    let mut 按目录说到的: Vec<String> = 平台们.iter().map(|平台| 平台.标识.clone()).collect();
    按目录说到的.sort();
    assert_eq!(
        按目录说到的, 按目录读到的,
        "aiv 能力目录里的平台与 platform/<id>/capability.toml 对不上"
    );

    for 平台 in &平台们 {
        // 二、每个平台都说得出名字、档位与适配命令。
        assert!(!平台.名称.trim().is_empty(), "{} 没给显示名", 平台.标识);
        assert!(!平台.档位.is_empty(), "{} 一个档位都没声明", 平台.标识);
        assert!(
            !平台.适配命令.is_empty(),
            "{} 没写适配命令——体检与创作流都派不动它",
            平台.标识
        );

        // 三、适配命令跑的是**它自己的包**（`python3 -m <id>.cli`）。
        //     指到别的平台的包上，探针绿了也是假的。
        let 命令 = 平台.适配命令.join(" ");
        assert!(
            命令.contains(&format!("-m {}.cli", 平台.标识)),
            "{} 的适配命令没指向它自己的包：{命令}",
            平台.标识
        );

        // 四、声明文件的路径真的在盘上，而且落在 aiv 仓里。
        let 声明 = std::path::PathBuf::from(&平台.声明文件);
        assert!(声明.is_file(), "{} 的声明文件不在：{}", 平台.标识, 声明.display());
        assert!(
            声明.starts_with(&引擎.aiv),
            "{} 的声明文件不在 aiv 仓里：{}",
            平台.标识,
            声明.display()
        );

        // 五、**解释器占位换成解析出来的那一个**（§2.12.1 只有一份）：
        //     声明写 `python3`，跑的时候要换成本仓解析出来的解释器。
        let 换过 = vp_application::services::engine_capabilities::适配命令(
            &平台.适配命令,
            &引擎.python,
        );
        assert_eq!(
            换过.first().map(String::as_str),
            Some(引擎.python.as_str()),
            "{} 的适配命令没有换成本仓解析出来的解释器：{换过:?}",
            平台.标识
        );
    }
}

/// 适配命令的探针：**能起来就说能起来，起不来要带依据**——不许「未知当通过」。
///
/// **为什么核这个**：体检的结论要给人看，结论背后要有真东西。
/// 探针超时、依赖缺了，都得说清是哪种——三档里「未知」与「不通过」是两件事：
/// 前者等一会儿可能就好，后者得装东西。把说不准的报成通过，
/// 用户拿着「三个平台都能发」去点发布，第一步就卡住。
#[test]
fn aiv的适配命令探针要有依据() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 平台们 = match 读能力目录(&引擎.python, &引擎.aiv, 时限) {
        vp_application::services::engine_capabilities::目录结论::读到了(平台们) => 平台们,
        vp_application::services::engine_capabilities::目录结论::不通过(依据) => {
            panic!("aiv 的能力目录读不出来：{依据}")
        }
        vp_application::services::engine_capabilities::目录结论::未知(依据) => {
            panic!("aiv 的能力目录说不准：{依据}")
        }
    };
    assert!(!平台们.is_empty(), "没有平台可探——上面的用例该先红");

    for 平台 in &平台们 {
        let 结论 = 探适配器(&引擎.python, &引擎.aiv, 平台, 时限);
        // 一、**三档都必须带依据**：空的说法等于没说，人只能猜。
        let 依据 = match &结论 {
            vp_application::services::engine_capabilities::探测结论::通过(依据) => 依据,
            vp_application::services::engine_capabilities::探测结论::不通过(依据) => 依据,
            vp_application::services::engine_capabilities::探测结论::未知(依据) => 依据,
        };
        assert!(!依据.trim().is_empty(), "{} 的探针没给依据", 平台.标识);
        // 二、依据要点名是哪个平台——矩阵式的报告里分得清是谁。
        assert!(
            依据.contains(&平台.标识),
            "{} 的探针依据没说清是谁：{依据}",
            平台.标识
        );

        match 结论 {
            // 三、通过的要说出跑的是哪条命令（`--help` 是个只读探针）。
            vp_application::services::engine_capabilities::探测结论::通过(依据) => {
                assert!(
                    依据.contains("--help"),
                    "{} 的「通过」没说是怎么探的：{依据}",
                    平台.标识
                );
            }
            // 四、不通过的要带退出码与引擎自己的话——**不许只说「起不来」**。
            vp_application::services::engine_capabilities::探测结论::不通过(依据) => {
                assert!(
                    依据.contains("退出码") || 依据.contains("起不来") || 依据.contains("不在"),
                    "{} 的「不通过」没说清是哪一种：{依据}",
                    平台.标识
                );
                assert!(
                    依据.contains(&平台.标识),
                    "{} 的「不通过」没点名平台：{依据}",
                    平台.标识
                );
            }
            // 五、未知就是未知：要么超时，要么被信号打断——**都不许退化成通过**。
            vp_application::services::engine_capabilities::探测结论::未知(依据) => {
                assert!(
                    依据.contains("说不准") || 依据.contains("没跑完"),
                    "{} 的「未知」把话说满了：{依据}",
                    平台.标识
                );
            }
        }
    }

    // 六、体检项把「目录一行 + 每个平台一行」真的报出来，
    //     而且目录那一行是**通过**（能读到就是读到了）。
    let 项 = vp_application::services::engine_capabilities::体检项(
        &引擎.python,
        &引擎.aiv,
        时限,
    );
    assert_eq!(
        项.len(),
        1 + 平台们.len(),
        "体检项要报目录一行 + 每个平台一行：{项:?}"
    );
    assert_eq!(项[0].项, "aiv 能力目录");
    assert_eq!(项[0].结论, "通过", "{}", 项[0].详情);
    for 平台 in &平台们 {
        assert!(
            项.iter().any(|一条| 一条.项 == format!("aiv 适配 · {}", 平台.名称)),
            "体检项里没有 {} 那一行：{:?}",
            平台.名称,
            项.iter().map(|一条| 一条.项.clone()).collect::<Vec<_>>()
        );
    }
}


/// `aid的能力探针认平台真调的脚本`：平台的在用清单能从 aid 统一入口的
/// 能力目录里挑出来，挑出来的证据路径与通道真跑的形状函数同源，
/// 且对真 aid 逐条跑 `--help` 都能起来。
///
/// **命令从引擎的目录取，不再由平台维护一张表**：目录里声明的证据路径
/// 要落在形状函数（`闸门脚本`/`编译器脚本`）指的同一条实现上——
/// 引擎挪了实现位置而通道没跟上（或反过来），这条当场红。
#[test]
fn aid的能力探针认平台真调的脚本() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = 读引擎能力目录(&引擎.python, &引擎.aid, 图文统一入口, 时限);
    let 通用目录结论::读到了(能力们) = 目录 else {
        panic!("aid 的能力目录读不出来：{目录:?}");
    };
    assert!(
        能力们.len() >= 图文在用的能力.len(),
        "aid 的能力目录（{} 条）得装得下平台在用的 {} 条",
        能力们.len(),
        图文在用的能力.len()
    );
    for 标识 in 图文在用的能力 {
        let 能力 = 按标识挑(&能力们, 标识)
            .unwrap_or_else(|| panic!("平台要用的 {标识:?} 不在 aid 的能力目录里"));
        // **证据与通道同源**：目录里这条能力指的实现，就是通道真跑的那条。
        let 应在 = match *标识 {
            "tree validate" => 闸门脚本(&引擎.aid),
            "units build" => 编译器脚本(&引擎.aid),
            别的 => panic!("在用清单里冒出了没对过同源的 {别的:?}"),
        };
        assert_eq!(
            std::path::Path::new(&能力.证据),
            应在,
            "目录里 {标识:?} 的证据要落在通道那条脚本上（{应在:?}）"
        );
        // **图文通道走运行信封**（§2.12.7）：在用的这两条得声明接受信封——
        // 目录里说了不收，通道那条路就是断的，这条契约就该红。
        assert_eq!(
            能力.接受信封,
            Some(true),
            "图文编译走运行信封，{标识:?} 得在目录里声明 run: true"
        );
        match 探通用能力(&引擎.python, &引擎.aid, 能力, 时限) {
            探测结论::通过(依据) => println!("  aid {}：{依据}", 能力.名称),
            探测结论::不通过(依据) => panic!("aid 的{}探不过：{依据}", 能力.名称),
            探测结论::未知(依据) => {
                panic!("aid 的{}说不准（超时/被信号打断）：{依据}", 能力.名称)
            }
        }
    }

    // **体检也得看得见信封应不应答**（§2.12.2）：图文编译通道走的就是
    // 信封——体检的空转探针（坏请求换 usage 结果）对真 aid 该说通过。
    let 探针 = 信封空转体检项(&引擎.python, &引擎.aid, 时限, "aid 运行信封", 信封参数);
    assert_eq!(
        探针.结论, "通过",
        "aid 的信封空转探针该过：{}",
        探针.详情
    );
    assert!(探针.详情.contains("usage"), "{}", 探针.详情);
}

/// `aim的能力探针探得着体检命令`：平台在用的 `doctor` 能从 aim 统一入口的
/// 能力目录里挑出来，证据与 `体检脚本` 同源，对真 aim 跑 `--help` 能起来。
#[test]
fn aim的能力探针探得着体检命令() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = 读引擎能力目录(&引擎.python, &引擎.aim, 形象统一入口, 时限);
    let 通用目录结论::读到了(能力们) = 目录 else {
        panic!("aim 的能力目录读不出来：{目录:?}");
    };
    let 能力 = 按标识挑(&能力们, "doctor")
        .unwrap_or_else(|| panic!("平台要用的 doctor 不在 aim 的能力目录里"));
    // **证据与导出器同源**：目录里 doctor 指的实现，就是体检脚本那条。
    assert_eq!(
        std::path::Path::new(&能力.证据),
        aim体检脚本(&引擎.aim),
        "目录里 doctor 的证据要落在体检脚本上（{:?}）",
        aim体检脚本(&引擎.aim)
    );
    for 标识 in 形象在用的能力 {
        assert!(
            按标识挑(&能力们, 标识).is_some(),
            "平台要用的 {标识:?} 不在 aim 的能力目录里"
        );
    }
    match 探通用能力(&引擎.python, &引擎.aim, 能力, 时限) {
        探测结论::通过(依据) => println!("  aim {}：{依据}", 能力.名称),
        探测结论::不通过(依据) => panic!("aim 的体检命令起不来：{依据}"),
        探测结论::未知(依据) => panic!("aim 的体检命令说不准：{依据}"),
    }
}

/// `aid的运行信封交得出状态与产物`：aid 的 `run`（§2.12.7）——
/// **平台自己造的那份请求**（`编译请求` / `信封参数`）从真引擎换回来
/// 状态 ok 与**真实存在**的产物目录；请求坏了也交一份 `usage` 结果；
/// `schedule`（副作用）不走信封。
///
/// **跑的是真 aid 的统一入口**，不是替身：信封的四条规矩
/// （坏请求交结果、产物先验存在、严进、副作用不走）断了一条，
/// 平台的产物登记与步骤状态就建在沙子上。**请求与 argv 都走平台的
/// 那两个形状函数**：平台把请求拼错了，这条照样绿的话，
/// 它核的就不是平台要发出去的东西。
#[test]
fn aid的运行信封交得出状态与产物() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");
    let 作品目录 = 目录.path().to_path_buf();
    造母稿树(&作品目录, &引擎.aid);
    let 母稿树 = 母稿树路径(&作品目录);
    let 单元目录 = 作品目录.join("units");

    let 跑信封 = |请求: &std::path::Path, 结果: &std::path::Path| {
        let 参数 = 信封参数(请求, 结果);
        let 引用: Vec<&str> = 参数.iter().map(|项| 项.as_str()).collect();
        跑python(&引擎.python, &引擎.aid, &引用, &[], 时限).expect("跑 aid 的运行信封")
    };
    let 读结果 = |结果: &std::path::Path| -> serde_json::Value {
        let 文本 = std::fs::read_to_string(结果)
            .unwrap_or_else(|错| panic!("结果文件不在：{错}——信封保证有结果"));
        serde_json::from_str(&文本).expect("结果要是一份合法 JSON")
    };

    // 一、编译：平台造的请求，换回状态 ok 与**真实存在**的产物目录。
    let 请求 = 目录.path().join("request.json");
    std::fs::write(
        &请求,
        serde_json::to_string(&编译请求(&母稿树, &单元目录)).expect("请求序列化"),
    )
    .expect("写请求");
    let 结果路径 = 目录.path().join("result.json");
    let 结果 = 跑信封(&请求, &结果路径);
    assert_eq!(结果.退出码, 0, "信封该跑通：{}", 摊开(&结果));
    let 信封 = 读结果(&结果路径);
    assert_eq!(信封["status"], "ok", "信封状态：{信封}");
    assert_eq!(信封["exit_code"], 0);
    let 产物们 = 信封["artifacts"]
        .as_array()
        .expect("artifacts 要是数组");
    assert_eq!(产物们.len(), 1, "编译声明一条产物：{产物们:?}");
    let 声明路径 = std::path::Path::new(
        产物们[0]["path"].as_str().expect("产物要有 path"),
    );
    assert_eq!(声明路径, 单元目录, "声明的就是编译的产物目录");
    assert!(
        声明路径.is_dir(),
        "**产物声明前先验存在**——声明的目录得真的在：{}",
        声明路径.display()
    );

    // 二、请求全错也交一份 usage 结果——不许让调用方对着空文件猜。
    let 坏请求 = 目录.path().join("坏.json");
    std::fs::write(&坏请求, "不是 JSON").expect("写坏请求");
    let 坏结果 = 目录.path().join("坏-result.json");
    let 结果 = 跑信封(&坏请求, &坏结果);
    assert_eq!(结果.退出码, 1, "坏请求该退 1（用法错）");
    let 信封 = 读结果(&坏结果);
    assert_eq!(信封["status"], "usage");
    assert!(
        信封["diagnostics"].as_array().is_some_and(|行| !行.is_empty()),
        "坏了要说清坏在哪儿：{信封}"
    );

    // 三、副作用能力不走信封：schedule 不给「一条请求就发出去」的入口。
    let 发布请求 = 目录.path().join("发布.json");
    std::fs::write(
        &发布请求,
        serde_json::to_string(&serde_json::json!({
            "schema": "engine.run/1",
            "engine": "aid",
            "capability": "schedule",
            "inputs": [],
        }))
        .expect("请求序列化"),
    )
    .expect("写请求");
    let 发布结果 = 目录.path().join("发布-result.json");
    let 结果 = 跑信封(&发布请求, &发布结果);
    assert_eq!(结果.退出码, 1, "副作用能力不走信封：该退 1");
    let 信封 = 读结果(&发布结果);
    assert_eq!(信封["status"], "usage");
    let 诊断 = 信封["diagnostics"]
        .as_array()
        .map(|行| 行.iter().map(|v| v.as_str().unwrap_or("")).collect::<Vec<_>>())
        .unwrap_or_default();
    assert!(
        诊断.iter().any(|行| 行.contains("不接受运行信封")),
        "诊断要说不接受：{诊断:?}"
    );
}

/// `aim的运行信封交得出体检报告`：aim 的 `run`（§2.12.7）——
/// **目录里声明接受信封的能力，对真 aim 跑得出机器可读的结果**：
/// doctor 的体检结论是产出不是失败（码 1 缺素材 → status ok、
/// 结论在 `report`）；请求坏了也交 `usage` 结果；
/// 生成类（耗额度）不走信封。
///
/// **跑的是真 aim 的统一入口**：信封的规矩断一条，
/// 平台将来迁体检通道时接的就是沙子。
#[test]
fn aim的运行信封交得出体检报告() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 目录 = tempfile::tempdir().expect("临时目录");

    // **目录先答话**：doctor 得在 aim 的目录里声明接受信封——
    // 平台按目录发现能力，不靠口头约定。
    let 目录结论 = 读引擎能力目录(&引擎.python, &引擎.aim, 形象统一入口, 时限);
    let 通用目录结论::读到了(能力们) = 目录结论 else {
        panic!("aim 的能力目录读不出来：{目录结论:?}");
    };
    let doctor = 按标识挑(&能力们, "doctor")
        .unwrap_or_else(|| panic!("平台要用的 doctor 不在 aim 的能力目录里"));
    assert_eq!(
        doctor.接受信封,
        Some(true),
        "体检那条缝要迁信封，doctor 得在目录里声明 run: true"
    );

    let 跑信封 = |请求: &std::path::Path, 结果: &std::path::Path| {
        // **argv 由平台的 `形象信封参数` 拼**：手拼一份的话，
        // 这条核的就不是平台真发出去的东西。
        let 参数 = 形象信封参数(请求, 结果);
        let 引用: Vec<&str> = 参数.iter().map(String::as_str).collect();
        跑python(&引擎.python, &引擎.aim, &引用, &[], 时限).expect("跑 aim 的运行信封")
    };
    let 读结果 = |结果: &std::path::Path| -> serde_json::Value {
        let 文本 = std::fs::read_to_string(结果)
            .unwrap_or_else(|错| panic!("结果文件不在：{错}——信封保证有结果"));
        serde_json::from_str(&文本).expect("结果要是一份合法 JSON")
    };

    // 一、doctor 走信封：**走平台自己的导出器**写出契约——
    // 信封的输入（契约）就是平台将来真会递的那份。
    let 导出器 = 身份导出器::new(目录.path().to_path_buf(), 引擎.aim.clone())
        .带解释器(引擎.python.clone());
    导出器
        .导出身份(&身份来源 {
            人格: 假人格(),
            人格版本: "release-契约用例".to_string(),
            资产: vec![声音资产()],
        })
        .expect("导出身份");
    let 契约路径 = 目录.path().join("model.json");
    let 请求 = 目录.path().join("request.json");
    // **请求由平台的 `体检请求` 造**：平台把请求拼错了，这条照样绿的话，
    // 它核的就不是平台要发出去的东西。
    std::fs::write(
        &请求,
        serde_json::to_string(&体检请求(&契约路径)).expect("请求序列化"),
    )
    .expect("写请求");
    let 结果路径 = 目录.path().join("result.json");
    let 结果 = 跑信封(&请求, &结果路径);
    assert_eq!(结果.退出码, 1, "素材不在，doctor 该退 1：{}", 摊开(&结果));
    let 信封 = 读结果(&结果路径);
    assert_eq!(信封["status"], "ok", "**码 1 是体检结论（缺素材），不是跑挂了**：{信封}");
    assert_eq!(信封["exit_code"], 1, "码要原样——调用方按 aim 自己那份口径读它");
    assert_eq!(信封["artifacts"].as_array().map(Vec::len), Some(0), "体检只读不写");
    assert_eq!(信封["diagnostics"].as_array().map(Vec::len), Some(0), "跑完了就没有诊断");
    let 报告 = 信封["report"].as_array().expect("报告类能力要有 report");
    assert!(!报告.is_empty(), "体检的产出不许是空的：{信封}");

    // 二、请求全错也交一份 usage 结果——不许让调用方对着空文件猜。
    let 坏请求 = 目录.path().join("坏.json");
    std::fs::write(&坏请求, "不是 JSON").expect("写坏请求");
    let 坏结果 = 目录.path().join("坏-result.json");
    let 结果 = 跑信封(&坏请求, &坏结果);
    assert_eq!(结果.退出码, 1, "坏请求该退 1（用法错）");
    let 信封 = 读结果(&坏结果);
    assert_eq!(信封["status"], "usage");
    assert!(
        信封["diagnostics"].as_array().is_some_and(|行| !行.is_empty()),
        "坏了要说清坏在哪儿：{信封}"
    );

    // 三、生成类不走信封：耗额度的动作不给「一条请求就跑」的入口。
    let 生成请求 = 目录.path().join("生成.json");
    std::fs::write(
        &生成请求,
        serde_json::to_string(&serde_json::json!({
            "schema": "engine.run/1",
            "engine": "aim",
            "capability": "character generate",
            "inputs": [{"name": "契约", "path": 契约路径}],
        }))
        .expect("请求序列化"),
    )
    .expect("写请求");
    let 生成结果 = 目录.path().join("生成-result.json");
    let 结果 = 跑信封(&生成请求, &生成结果);
    assert_eq!(结果.退出码, 1, "生成类不走信封：该退 1");
    let 信封 = 读结果(&生成结果);
    assert_eq!(信封["status"], "usage");
    let 诊断 = 信封["diagnostics"]
        .as_array()
        .map(|行| 行.iter().map(|v| v.as_str().unwrap_or("")).collect::<Vec<_>>())
        .unwrap_or_default();
    assert!(
        诊断.iter().any(|行| 行.contains("不接受运行信封")),
        "诊断要说不接受：{诊断:?}"
    );
}

/// `aiv的运行信封交得出派生与结论`：aiv 的 `run`（§2.12.7）——
/// derive 走信封派生出口播稿与契约（**产物声明前验存在**）；
/// persona check 的**结论是产出不是失败**（0/1 → ok，缺口播稿的
/// 2 → precondition）；render / compose（耗额度、长活）不走信封；
/// 请求坏了也交一份 `usage` 结果。
///
/// **跑的是真 aiv 的统一入口**（cwd 与期根环境都走平台自己的
/// `跑aiv顶层`——手搓的话，平台把形状拼错了这条照样绿）。
#[test]
fn aiv的运行信封交得出派生与结论() {
    let Some(引擎) = 真引擎环境() else {
        return;
    };
    let 现场 = 摆真aiv现场(&引擎);

    // 一、derive 走信封：状态 ok、口播稿与契约**声明前验存在**。
    // **请求由平台自己的 `派生请求` 造**——核的就是平台真发的东西。
    let 结果 = 跑aiv信封(
        &引擎,
        &现场,
        &派生请求(&现场.骨架路径, &现场.档位, &现场.档位目录),
    );
    assert_eq!(结果.退出码, 0, "派生该过：{}", 摊开(&结果));
    let 信封 = 读aiv信封(&现场);
    assert_eq!(信封["status"], "ok", "信封状态：{信封}");
    assert_eq!(信封["exit_code"], 0);
    let 产物们 = 信封["artifacts"].as_array().expect("artifacts 要是数组");
    assert_eq!(产物们.len(), 2, "口播稿与契约各声明一份：{产物们:?}");
    for 一件 in 产物们 {
        let 路径 = std::path::Path::new(一件["path"].as_str().expect("产物要有 path"));
        assert!(
            路径.is_file(),
            "**产物声明前先验存在**——声明的文件得真的在：{}",
            路径.display()
        );
    }

    // 二、persona check 的**结论是产出不是失败**：派生出的口播稿在，
    // 检查跑得动——0（通过）或 1（有硬约束违规）都映成 ok，码原样。
    let 结果 = 跑aiv信封(&引擎, &现场, &人格体检请求(&现场.期号));
    assert!(
        结果.退出码 == 0 || 结果.退出码 == 1,
        "人格体检只有 0/1/2 有说法：{}",
        摊开(&结果)
    );
    let 信封 = 读aiv信封(&现场);
    assert_eq!(
        信封["status"], "ok",
        "**码 1 是检查的结论（有硬约束违规），不是这次跑挂了**：{信封}"
    );
    assert_eq!(信封["exit_code"], 结果.退出码, "码要原样——调用方按 aiv 自己那份口径读它");
    assert_eq!(信封["artifacts"].as_array().map(Vec::len), Some(0), "体检只读不写");
    let 报告 = 信封["report"].as_array().expect("报告类能力要有 report");
    assert!(!报告.is_empty(), "体检的逐条结论在 report 里：{信封}");

    // 三、缺口播稿（码 2）→ precondition：换一档没派生过的期号。
    let 别档 = if 现场.档位 == "short" { "mid" } else { "short" };
    let 各层: Vec<&str> = 现场.期号.split('/').collect();
    let (_末层, 前几层) = 各层.split_last().expect("期号是四层");
    let 前三层 = 前几层.join("/");
    let 结果 = 跑aiv信封(
        &引擎,
        &现场,
        &人格体检请求(&format!("{前三层}/{别档}")),
    );
    assert_eq!(结果.退出码, 2, "缺口播稿该退 2：{}", 摊开(&结果));
    let 信封 = 读aiv信封(&现场);
    assert_eq!(信封["status"], "precondition");
    assert!(信封["diagnostics"].as_array().is_some_and(|行| !行.is_empty()));

    // 四、严进：persona check 不收输入；render / compose 不走信封。
    // **故意手搓一份坏请求**（给了不收的 inputs）——严进考的就是它。
    let 结果 = 跑aiv信封(
        &引擎,
        &现场,
        &serde_json::json!({
            "schema": "engine.run/1",
            "engine": "aiv",
            "capability": "persona check",
            "inputs": [{"name": "口播稿", "path": 现场.档位目录}],
            "params": {"ep": 现场.期号},
        }),
    );
    assert_eq!(结果.退出码, 1, "给了不收的输入该退 1");
    let 信封 = 读aiv信封(&现场);
    assert_eq!(信封["status"], "usage");

    for 能力 in ["video render", "video compose", "platform submit"] {
        // **故意手搓**：耗额度与对外写的能力，请求给全了也该被拒。
        let 结果 = 跑aiv信封(
            &引擎,
            &现场,
            &serde_json::json!({
                "schema": "engine.run/1",
                "engine": "aiv",
                "capability": 能力,
                "params": {},
            }),
        );
        assert_eq!(结果.退出码, 1, "{能力} 不走信封：该退 1");
        let 信封 = 读aiv信封(&现场);
        assert_eq!(信封["status"], "usage");
        let 诊断 = 信封["diagnostics"]
            .as_array()
            .map(|行| 行.iter().map(|v| v.as_str().unwrap_or("")).collect::<Vec<_>>())
            .unwrap_or_default();
        assert!(
            诊断.iter().any(|行| 行.contains("不接受运行信封")),
            "{能力} 的拒绝要说清：{诊断:?}"
        );
    }

    // 五、**空转探针**：体检对 aiv 信封应答的核——坏请求换 usage，
    // 与 aid / aim 同一条路（`信封空转体检项`，探针的 argv 由平台的
    // `出片信封参数` 拼）。
    let 探针 = 信封空转体检项(
        &引擎.python,
        &引擎.aiv,
        时限,
        "aiv 运行信封",
        |请求, 结果| 出片信封参数(&引擎.aiv, 请求, 结果),
    );
    assert_eq!(探针.结论, "通过", "信封应不应答：{}", 探针.详情);
    assert_eq!(探针.项, "aiv 运行信封");
}
