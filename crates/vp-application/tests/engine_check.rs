//! 引擎的获取与体检。
//!
//! 依据 `docs/kernel.md` §2.12 与
//! `docs/superpowers/specs/2026-12-05-引擎分发与体检-design.md`：
//! 路径两档解析（界面配置 → 环境变量），体检逐项给**真实**结论。
//!
//! **判据的核心是「不许说没依据的话」**：跑不起来就说跑不起来，
//! 读不出版本就说读不出版本，不许拿「应该可以」充数。

use std::fs;
use std::path::{Path, PathBuf};

use vp_application::services::engine::{
    核对过的仓, 引擎服务, 引擎配置, 引擎状态, 路径来源, 环境读取, 解析引擎, 系统环境, 体检报告,
};
use vp_storage::repository::OwnedSettingsRepository;
use vp_storage::sqlite::{apply_migrations, open_database};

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

/// 造一只空的实例库与配置仓储。
fn 造配置仓储() -> (OwnedSettingsRepository, tempfile::TempDir) {
    let 目录 = tempfile::tempdir().expect("创建临时目录");
    let 库路径 = 目录.path().join("vpeople.sqlite");
    let 连接 = open_database(&库路径).expect("打开数据库");
    apply_migrations(&连接).expect("执行迁移");
    let 仓储 = OwnedSettingsRepository::open(&库路径).expect("开配置仓储");
    (仓储, 目录)
}

/// 造一个假的引擎仓目录：入口文件齐全。
fn 造引擎仓(根: &Path, 仓名: &str, 入口: &str) -> PathBuf {
    let 目录 = 根.join(仓名);
    fs::create_dir_all(目录.join(入口).parent().expect("入口有父目录")).expect("建目录");
    fs::write(目录.join(入口), "# 假的引擎入口\n").expect("写入口文件");
    目录
}

/// 造一个带 `.git/HEAD` 的仓目录。
fn 造git仓(根: &Path, 仓名: &str, 提交: &str) -> PathBuf {
    let 目录 = 根.join(仓名);
    fs::create_dir_all(目录.join(".git/refs/heads")).expect("建 .git 目录");
    fs::write(
        目录.join(".git/HEAD"),
        "ref: refs/heads/main\n",
    )
    .expect("写 HEAD");
    fs::write(目录.join(".git/refs/heads/main"), format!("{提交}\n")).expect("写引用");
    目录
}

/// 产品钉住的某个仓的提交号。
///
/// **从表里取，不在这儿抄一份**：抄一份的话，表重钉了下面那两条用例照样绿——
/// 它们核的是「体检拿表里那个号当标准」，不是「拿某个字面量当标准」。
fn 钉住的提交(仓名: &str) -> &'static str {
    核对过的仓
        .iter()
        .find(|(名, _, _)| *名 == 仓名)
        .map(|(_, _, 提交)| *提交)
        .unwrap_or_else(|| panic!("核对过的仓里没有 {仓名}"))
}

/// 从报告里找某一项。
fn 找项<'a>(报告: &'a 体检报告, 项名: &str) -> &'a vp_application::services::engine::体检项 {
    报告
        .项
        .iter()
        .find(|项| 项.项 == 项名)
        .unwrap_or_else(|| panic!("报告里没有「{项名}」这一项"))
}

#[test]
fn 配置存得下也读得回() {
    let (仓储, _目录) = 造配置仓储();
    let 服务 = 引擎服务::new(&仓储);

    let 配置 = 引擎配置 {
        aim: "/引擎/aim".to_string(),
        aid: "/引擎/aid".to_string(),
        aiv: "/引擎/aiv".to_string(),
        python: "/引擎/python".to_string(),
    };
    服务.存配置(&配置).expect("存配置");
    assert_eq!(服务.读配置().expect("读配置"), 配置);
}

#[test]
fn 界面配置优先于环境变量() {
    let (仓储, _目录) = 造配置仓储();
    let 服务 = 引擎服务::new(&仓储);
    let 环境 = 假环境 {
        值: vec![("VP_AIV_DIR".to_string(), "/环境里的/aiv".to_string())],
    };
    let 配置 = 引擎配置 {
        aiv: "/界面里的/aiv".to_string(),
        ..Default::default()
    };
    let 状态 = 服务.状态(&配置, &环境);
    assert_eq!(状态.aiv.生效, "/界面里的/aiv");
    assert_eq!(状态.aiv.来自, "界面配置");
    // 没配界面的走环境变量。
    assert_eq!(状态.aim.生效, "");
    assert_eq!(状态.aim.来自, "未配");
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
            生效: String::new(),
            来自: "未配".to_string(),
        },
    };
    let 错 = 解析引擎(&状态).expect_err("缺仓要报错");
    assert!(错.contains("设置页"), "{错}");
    assert!(错.contains("VP_AID_DIR"), "{错}");
}

#[test]
fn 解释器跑不起来就如实说不通过() {
    let (仓储, _目录) = 造配置仓储();
    let 服务 = 引擎服务::new(&仓储);
    let 环境 = 假环境 { 值: vec![] };

    let 配置 = 引擎配置 {
        // 指一个不存在的解释器：这一项必然不通过。
        python: "/不存在的/python3".to_string(),
        ..Default::default()
    };
    let 报告 = 服务.体检(&配置, &环境);

    let 解释器 = 找项(&报告, "解释器");
    assert_eq!(解释器.结论, "不通过");
    assert!(
        解释器.详情.contains("/不存在的/python3"),
        "详情要带出用的哪个解释器：{}",
        解释器.详情
    );
    // 解释器都跑不起来，两个依赖项也没法查——要说明白，
    // 不能留两个空项让人以为查过了。
    for 项名 in ["PyYAML", "numpy"] {
        let 项 = 找项(&报告, 项名);
        assert_eq!(项.结论, "不通过");
        assert!(项.详情.contains("没查"), "{}：{}", 项名, 项.详情);
    }
}

#[test]
fn 仓目录不在就说目录不在() {
    let (仓储, _目录) = 造配置仓储();
    let 服务 = 引擎服务::new(&仓储);
    let 环境 = 假环境 { 值: vec![] };

    let 配置 = 引擎配置 {
        aim: "/不存在的/aim".to_string(),
        aid: String::new(),
        aiv: String::new(),
        python: String::new(),
    };
    let 报告 = 服务.体检(&配置, &环境);

    let aim = 找项(&报告, "aim 仓");
    assert_eq!(aim.结论, "不通过");
    assert!(aim.详情.contains("/不存在的/aim"), "{}", aim.详情);

    // 没配路径的 aid：要说「没配」，不是「体检失败」。
    let aid = 找项(&报告, "aid 仓");
    assert_eq!(aid.结论, "不通过");
    assert!(aid.详情.contains("没配"), "{}", aid.详情);
}

#[test]
fn 入口文件不在就说不是那个仓() {
    let (仓储, _目录) = 造配置仓储();
    let 服务 = 引擎服务::new(&仓储);
    let 环境 = 假环境 { 值: vec![] };
    let 根 = tempfile::tempdir().expect("建临时目录");

    // 目录在，但里面没有那个入口文件。
    let 空仓 = 根.path().join("空的仓");
    fs::create_dir_all(&空仓).expect("建目录");

    let 配置 = 引擎配置 {
        aim: 空仓.display().to_string(),
        ..Default::default()
    };
    let 报告 = 服务.体检(&配置, &环境);
    let aim = 找项(&报告, "aim 仓");
    assert_eq!(aim.结论, "不通过");
    assert!(aim.详情.contains("scripts/doctor.py"), "{}", aim.详情);
}

#[test]
fn 不是git仓就说读不出版本() {
    let (仓储, _目录) = 造配置仓储();
    let 服务 = 引擎服务::new(&仓储);
    let 环境 = 假环境 { 值: vec![] };
    let 根 = tempfile::tempdir().expect("建临时目录");

    let 仓 = 造引擎仓(根.path(), "aim", "scripts/doctor.py");
    let 配置 = 引擎配置 {
        aim: 仓.display().to_string(),
        ..Default::default()
    };
    let 报告 = 服务.体检(&配置, &环境);

    // 目录与入口都对：这一项通过。
    assert_eq!(找项(&报告, "aim 仓").结论, "通过");
    // 但版本读不出来——要**如实**说读不出来，不能当成「一样」。
    let 版本 = 找项(&报告, "aim 版本");
    assert_eq!(版本.结论, "提醒");
    assert!(版本.详情.contains("不是 git 仓"), "{}", 版本.详情);
}

#[test]
fn git仓的提交号读得出来() {
    let (仓储, _目录) = 造配置仓储();
    let 服务 = 引擎服务::new(&仓储);
    let 环境 = 假环境 { 值: vec![] };
    let 根 = tempfile::tempdir().expect("建临时目录");

    let 提交 = 钉住的提交("aiv");
    let 仓 = 造git仓(根.path(), "aiv", 提交);
    fs::create_dir_all(仓.join("video/pipeline/pyv")).expect("建入口目录");
    fs::write(仓.join("video/pipeline/pyv/cli.py"), "# 假的\n").expect("写入口");

    let 配置 = 引擎配置 {
        aiv: 仓.display().to_string(),
        ..Default::default()
    };
    let 报告 = 服务.体检(&配置, &环境);

    assert_eq!(找项(&报告, "aiv 仓").结论, "通过");
    let 版本 = 找项(&报告, "aiv 版本");
    // aiv 是产品钉过版本的仓：提交号一样就该是通过。
    assert_eq!(版本.结论, "通过", "{}", 版本.详情);
    assert!(版本.详情.contains(&提交[..7]), "{}", 版本.详情);
}

#[test]
fn 版本对不上是提醒不是不通过() {
    let (仓储, _目录) = 造配置仓储();
    let 服务 = 引擎服务::new(&仓储);
    let 环境 = 假环境 { 值: vec![] };
    let 根 = tempfile::tempdir().expect("建临时目录");

    let 仓 = 造git仓(根.path(), "aiv", "895c0440000000000000000000000000000000cd");
    fs::create_dir_all(仓.join("video/pipeline/pyv")).expect("建入口目录");
    fs::write(仓.join("video/pipeline/pyv/cli.py"), "# 假的\n").expect("写入口");

    let 配置 = 引擎配置 {
        aiv: 仓.display().to_string(),
        ..Default::default()
    };
    let 报告 = 服务.体检(&配置, &环境);

    let 版本 = 找项(&报告, "aiv 版本");
    // **版本对不上不等于装坏了**：算成「不通过」会让人以为流水线跑不了。
    assert_eq!(版本.结论, "提醒");
    assert!(版本.详情.contains("895c044"), "{}", 版本.详情);
    assert!(
        版本.详情.contains(&钉住的提交("aiv")[..7]),
        "{}",
        版本.详情
    );
}

#[test]
fn 系统环境读不出没设的变量() {
    assert!(系统环境.读("VP_绝对不存在的变量_12345").is_none());
}
