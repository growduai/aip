//! 三步流水线的编排：任务、步骤、产物、状态。

use std::sync::Arc;

use vp_application::services::channels::引擎路径;
use vp_application::services::creation::{
    本次计划, 收尾没跑完的创作任务, 创作仓储组, 创作服务, 通道组,
};
use vp_domain::persona::{AssetKind, Identity, PersonaContract, PersonaRelease, Stance, Taste, Tone};
use vp_domain::ports::*;
use vp_domain::task::{StepStatus, Task, TaskStatus};
use vp_executor_runtime::{执行通道, 通道错误};
use vp_provider::MockProvider;
use vp_storage::repository::{
    OwnedArtifactRepository, OwnedAuditRepository, OwnedKnowledgeRepository,
    OwnedPersonRepository, OwnedPersonaRepository, OwnedSkillRepository, OwnedTaskRepository,
    OwnedToolRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

struct 仓储组 {
    任务: OwnedTaskRepository,
    产物: OwnedArtifactRepository,
    技能: OwnedSkillRepository,
    工具: OwnedToolRepository,
    审计: OwnedAuditRepository,
    人格: OwnedPersonaRepository,
    知识: OwnedKnowledgeRepository,
    /// 人格资产表有到数字人的外键：种人格之前得先有这个人。
    人: OwnedPersonRepository,
}

impl 创作仓储组 for 仓储组 {
    fn 任务仓储(&self) -> &dyn TaskRepository {
        &self.任务
    }
    fn 产物仓储(&self) -> &dyn ArtifactRepository {
        &self.产物
    }
    fn 技能仓储(&self) -> &dyn SkillRepository {
        &self.技能
    }
    fn 工具仓储(&self) -> &dyn ToolRepository {
        &self.工具
    }
    fn 审计仓储(&self) -> &dyn AuditRepository {
        &self.审计
    }
    fn 人格仓储(&self) -> &dyn PersonaRepository {
        &self.人格
    }
    fn 知识仓储(&self) -> &dyn KnowledgeRepository {
        &self.知识
    }
}

/// 三个引擎仓都指到不存在的目录。
///
/// **冻结执行上下文时会去读提交号**：读不出来就不记
/// （`docs/kernel.md` §7.3.1）——测试只验「快照写下去了、记了什么」，
/// 不真去跑引擎。
fn 假引擎() -> 引擎路径 {
    引擎路径 {
        aim: std::path::PathBuf::from("/tmp/不存在的-aim"),
        aid: std::path::PathBuf::from("/tmp/不存在的-aid"),
        aiv: std::path::PathBuf::from("/tmp/不存在的-aiv"),
        解释器: "python3".to_string(),
    }
}

/// 造一只空的实例库。
///
/// 六个仓储都是 `Owned*`（各自开一条连接，指同一个 sqlite 文件）。
fn 造仓储() -> (仓储组, tempfile::TempDir) {
    let 目录 = tempfile::tempdir().expect("创建临时目录");
    let 库路径 = 目录.path().join("vpeople.sqlite");
    let 连接 = open_database(&库路径).expect("打开数据库");
    apply_migrations(&连接).expect("执行迁移");
    let 仓储 = 仓储组 {
        任务: OwnedTaskRepository::open(&库路径).expect("开任务仓储"),
        产物: OwnedArtifactRepository::open(&库路径).expect("开产物仓储"),
        技能: OwnedSkillRepository::open(&库路径).expect("开技能仓储"),
        工具: OwnedToolRepository::open(&库路径).expect("开工具仓储"),
        审计: OwnedAuditRepository::open(&库路径).expect("开审计仓储"),
        人格: OwnedPersonaRepository::open(&库路径).expect("开人格仓储"),
        知识: OwnedKnowledgeRepository::open(&库路径).expect("开知识仓储"),
        人: OwnedPersonRepository::open(&库路径).expect("开数字人仓储"),
    };
    (仓储, 目录)
}

/// 再造一套仓储的工厂：给并行分支的每步线程用。
///
/// **指同一个库文件、各开各的连接**：SQLite 开着 WAL，
/// 多条连接写得进同一个库——这正好是并行分支每步线程的真实处境。
fn 再造仓储工厂(
    库路径: std::path::PathBuf,
) -> impl Fn() -> Result<Box<dyn 创作仓储组>, String> {
    move || {
        let 连接 = open_database(&库路径).map_err(|错| 错.to_string())?;
        apply_migrations(&连接).map_err(|错| 错.to_string())?;
        Ok(Box::new(仓储组 {
            任务: OwnedTaskRepository::open(&库路径).map_err(|错| 错.to_string())?,
            产物: OwnedArtifactRepository::open(&库路径).map_err(|错| 错.to_string())?,
            技能: OwnedSkillRepository::open(&库路径).map_err(|错| 错.to_string())?,
            工具: OwnedToolRepository::open(&库路径).map_err(|错| 错.to_string())?,
            审计: OwnedAuditRepository::open(&库路径).map_err(|错| 错.to_string())?,
            人格: OwnedPersonaRepository::open(&库路径).map_err(|错| 错.to_string())?,
            知识: OwnedKnowledgeRepository::open(&库路径).map_err(|错| 错.to_string())?,
            人: OwnedPersonRepository::open(&库路径).map_err(|错| 错.to_string())?,
        }))
    }
}

/// 假通道：跑一次返回一行 JSON。
///
/// **不声明权限**（`权限()` 返回空切片）：执行器的权限闸
/// （`crates/vp-application/src/services/executor.rs`）里，
/// 通道声明了权限才去工具注册表与调用技能里查；声明为空就直接放行。
/// 所以这个测试**不种工具注册表、也不种 `creation` 技能**。
struct 假通道 {
    名称: &'static str,
    输出: String,
    /// 前几次调用失败。`0` 是永远成功。
    ///
    /// **用次数而不是布尔**：重跑那一步要能成功——
    /// 同一个通道对象第一次失败、第二次成功，才测得出「重跑」是什么。
    失败次数: usize,
    已调用: std::sync::atomic::AtomicUsize,
}

impl 假通道 {
    fn 新(名称: &'static str, 输出: String, 失败次数: usize) -> Self {
        Self {
            名称,
            输出,
            失败次数,
            已调用: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

impl 执行通道 for 假通道 {
    fn 名称(&self) -> &str {
        self.名称
    }
    fn 权限(&self) -> &[&str] {
        &[]
    }
    fn 执行(&self, _输入: &str) -> Result<String, 通道错误> {
        let 第几次 = self
            .已调用
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if 第几次 < self.失败次数 {
            return Err(通道错误::Failed {
                name: self.名称.to_string(),
                reason: "这一步做不成".to_string(),
            });
        }
        Ok(self.输出.clone())
    }
}

/// 三步各自要产出的文件（都落在作品目录里）。
struct 三件产物 {
    母稿: std::path::PathBuf,
    单元目录: std::path::PathBuf,
    片子: std::path::PathBuf,
}

/// 把三步的产物真写出来。
///
/// **必须真写**：平台登记产物前要核文件在不在、算摘要
/// （`crates/vp-application/src/services/creation.rs` 的 `核产物`）。
/// 通道报一个不存在的路径，那一步现在会失败——这正是要的行为。
fn 造产物文件(作品目录: &std::path::Path) -> 三件产物 {
    std::fs::create_dir_all(作品目录).expect("建作品目录");
    let 母稿 = 作品目录.join("母稿.md");
    std::fs::write(&母稿, "# 行锁\n\n正文。\n").expect("写母稿");
    let 单元目录 = 作品目录.join("units");
    std::fs::create_dir_all(&单元目录).expect("建内容单元目录");
    std::fs::write(单元目录.join("unit-1.json"), r#"{"unit":1}"#).expect("写内容单元");
    let 片子 = 作品目录.join("成片.mp4");
    std::fs::write(&片子, "不是真的片子".as_bytes()).expect("写成片");
    三件产物 {
        母稿,
        单元目录,
        片子,
    }
}

/// 造一组假通道：三个字段直接构造。
///
/// **不给 `通道组` 加固有方法**：`通道组` 定义在库 crate
/// （`crates/vp-application/src/services/creation.rs`），本文件是集成测试——
/// Rust 的孤儿规则不让本文件给 `通道组` 加固有方法；
/// 而写进库里的 `#[cfg(test)] impl 通道组` 只在库自己的单元测试里编译，
/// 集成测试链接的是不带 `cfg(test)` 的库。两种写法都找不到 `通道组::假()`。
fn 假通道组(作品目录: &std::path::Path, 第二步失败: bool) -> 通道组 {
    let 产物 = 造产物文件(作品目录);
    通道组 {
        母稿: Arc::new(假通道::新(
            "draft.write",
            format!(r#"{{"doc":{:?}}}"#, 产物.母稿.to_string_lossy()),
            0,
        )),
        图文: Arc::new(假通道::新(
            "aid.compile",
            format!(
                r#"{{"units":{:?},"引擎":"aid","引擎版本":"b3a66c5"}}"#,
                产物.单元目录.to_string_lossy()
            ),
            usize::from(第二步失败),
        )),
        成片: Arc::new(假通道::新(
            "aiv.render",
            format!(
                r#"{{"片子":{:?},"引擎":"aiv","引擎版本":"6291a55"}}"#,
                产物.片子.to_string_lossy()
            ),
            0,
        )),
    }
}

/// 造一组通道：图文编译**只第一次**失败。
///
/// **用来测重跑**：第一次跑三步在第 2 步挂掉，重跑第 2 步时它就成了。
fn 假通道组_图文只失败一次(作品目录: &std::path::Path) -> 通道组 {
    let 产物 = 造产物文件(作品目录);
    通道组 {
        母稿: Arc::new(假通道::新(
            "draft.write",
            format!(r#"{{"doc":{:?}}}"#, 产物.母稿.to_string_lossy()),
            0,
        )),
        图文: Arc::new(假通道::新(
            "aid.compile",
            format!(
                r#"{{"units":{:?},"引擎":"aid","引擎版本":"b3a66c5"}}"#,
                产物.单元目录.to_string_lossy()
            ),
            1,
        )),
        成片: Arc::new(假通道::新(
            "aiv.render",
            format!(
                r#"{{"片子":{:?},"引擎":"aiv","引擎版本":"6291a55"}}"#,
                产物.片子.to_string_lossy()
            ),
            0,
        )),
    }
}

/// 造一组通道：成片**只第一次**失败。
///
/// **用来测重跑时的产物归档**：第一次跑完前两步、第三步挂掉，
/// 于是前两步都有产物；重跑第 1 步时那件母稿要进版本目录。
fn 假通道组_成片只失败一次(作品目录: &std::path::Path) -> 通道组 {
    let 产物 = 造产物文件(作品目录);
    通道组 {
        母稿: Arc::new(假通道::新(
            "draft.write",
            format!(r#"{{"doc":{:?}}}"#, 产物.母稿.to_string_lossy()),
            0,
        )),
        图文: Arc::new(假通道::新(
            "aid.compile",
            format!(
                r#"{{"units":{:?},"引擎":"aid","引擎版本":"b3a66c5"}}"#,
                产物.单元目录.to_string_lossy()
            ),
            0,
        )),
        成片: Arc::new(假通道::新(
            "aiv.render",
            format!(
                r#"{{"片子":{:?},"引擎":"aiv","引擎版本":"6291a55"}}"#,
                产物.片子.to_string_lossy()
            ),
            1,
        )),
    }
}

/// 造一组通道：成片**每次都失败**。
///
/// **用来测连着重跑**：任务每次都停在失败态，才重跑得了。
fn 假通道组_成片总失败(作品目录: &std::path::Path) -> 通道组 {
    let 产物 = 造产物文件(作品目录);
    通道组 {
        母稿: Arc::new(假通道::新(
            "draft.write",
            format!(r#"{{"doc":{:?}}}"#, 产物.母稿.to_string_lossy()),
            0,
        )),
        图文: Arc::new(假通道::新(
            "aid.compile",
            format!(
                r#"{{"units":{:?},"引擎":"aid","引擎版本":"b3a66c5"}}"#,
                产物.单元目录.to_string_lossy()
            ),
            0,
        )),
        成片: Arc::new(假通道::新(
            "aiv.render",
            format!(
                r#"{{"片子":{:?},"引擎":"aiv","引擎版本":"6291a55"}}"#,
                产物.片子.to_string_lossy()
            ),
            99,
        )),
    }
}

/// 建一个数字人。
///
/// **任务表与人格资产表都有到数字人的外键**：没有这个人，
/// 建任务与存人格资产都会当场撞外键约束。
fn 种数字人(仓储: &仓储组, person_id: &str) {
    仓储
        .人
        .upsert_person(&VPerson {
            person_id: person_id.to_string(),
            display_name: "测试数字人".into(),
            positioning: "写测试的".into(),
            instance_id: "inst-001".into(),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        })
        .expect("建数字人");
}

/// 造一份生效的人格版本。
///
/// **没生效人格就不许创作**：跑三步要
/// `load_active(person_id, "creation")`，空库里没有发布版本就取不到，
/// 任务当场落 `Failed`。所以每条跑三步的测试都得先种一条**已发布**的版本。
fn 种生效人格(仓储: &仓储组, person_id: &str) {
    种数字人(仓储, person_id);
    let 契约 = PersonaContract {
        schema_version: "1.0".into(),
        person_id: person_id.into(),
        identity: Identity {
            display_name: "测试数字人".into(),
            positioning: "写测试的".into(),
            background: None,
            audience: vec![],
            redlines: vec!["不编造事实".into()],
        },
        tone: Tone {
            language: "zh-CN".into(),
            ..Default::default()
        },
        stance: Stance {
            traits: vec!["严谨".into()],
            ..Default::default()
        },
        taste: Taste {
            topics: vec!["技术".into()],
            ..Default::default()
        },
    };
    // 资产与发布版本都要存：发布版本按类别引用资产版本，
    // 少存一样，`load_active` 解析发布版本时就报「资产缺失」。
    for kind in AssetKind::all() {
        仓储
            .人格仓储()
            .save_asset(&契约.person_id, kind, 1, &契约.asset(kind))
            .expect("存人格资产");
    }
    let mut 版本 = PersonaRelease::new_draft("rel-001", &契约).expect("造草稿");
    版本.publish("human:owner", "eval-001").expect("发布");
    仓储.人格仓储().save_release(&版本).expect("存发布版本");
}

#[test]
fn 跑三步会留下三步与产物() {
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇讲行锁的").expect("建任务");

    服务.跑三步("p1", &任务标识, "写一篇讲行锁的").expect("跑");

    let 任务 = 仓储.任务仓储().load_task(&任务标识).unwrap().unwrap();
    assert_eq!(任务.status, TaskStatus::Completed);
    assert_eq!(任务.task_type, "creation");

    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    assert_eq!(步骤.len(), 3);
    assert!(步骤.iter().all(|步| 步.status == StepStatus::Completed));
    assert_eq!(步骤[0].tool.as_deref(), Some("draft.write"));
    assert_eq!(步骤[2].tool.as_deref(), Some("aiv.render"));

    // 产物按任务查得到：登记产物时得把 `task_id` 填上——
    // 不填的话 `list_artifacts(person_id, Some(task_id))` 查出来是空的。
    let 产物 = 仓储
        .产物仓储()
        .list_artifacts("p1", Some(&任务标识))
        .unwrap();
    assert!(!产物.is_empty(), "登记的产物要挂在任务上");
    assert!(
        产物
            .iter()
            .all(|物| 物.task_id.as_deref() == Some(任务标识.as_str())),
        "每条产物都要记着任务标识：{产物:?}"
    );
}

#[test]
fn 跑三步会冻结执行上下文() {
    // **创作任务以前一条快照都没有**：事后答不出「这条任务是在什么条件下
    // 启动的」（`docs/kernel.md` §7.3.1）。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇讲行锁的").expect("建任务");
    服务.跑三步("p1", &任务标识, "写一篇讲行锁的").expect("跑");

    let 快照 = 仓储
        .任务仓储()
        .load_context(&任务标识)
        .expect("读快照")
        .expect("创作任务要有快照");
    assert_eq!(快照.persona_release_id, "rel-001");
    assert!(!快照.provider_id.is_empty(), "供应方不许是空的");
    assert!(!快照.knowledge_snapshot_id.is_empty(), "知识快照不许是空的");
    assert!(
        快照.engine_commits.is_empty(),
        "读不出提交号的仓不记：{:?}",
        快照.engine_commits
    );
    assert_eq!(快照.identity_bundle_digest, None, "没有 model.json 就留空");
    assert_eq!(快照.rewrite_reason, None, "没改写过就没有理由");
}

#[test]
fn 步骤行记着依赖() {
    // **依赖是显式的**：排在后面不等于依赖前面。库里那一行得说得清
    // 「这一步依赖谁」，「重跑一步要作废哪些」才答得上来
    // （`docs/kernel.md` §2.6.2）。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    服务.跑三步("p1", &任务标识, "写一篇").expect("跑");

    let 行们 = 仓储.任务仓储().list_steps(&任务标识).expect("读步骤");
    let 依赖of = |名字: &str| {
        行们
            .iter()
            .find(|行| 行.name == 名字)
            .map(|行| 行.depends_on.clone())
            .unwrap_or_default()
    };
    assert!(依赖of("写母稿").is_empty(), "头一步没有上游");
    assert_eq!(依赖of("图文编译"), vec!["写母稿".to_string()]);
    assert_eq!(依赖of("成片"), vec!["图文编译".to_string()]);
}

#[test]
fn 快照记着计划版本与输入摘要() {
    // **任务得说清自己跑的是哪一版计划、哪份输入**：
    // 「这些步骤从哪来」与「这次跑的是什么」事后都得答得上来
    // （`docs/kernel.md` §2.6.2、§7.3.1）。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇讲行锁的").expect("建任务");
    服务.跑三步("p1", &任务标识, "写一篇讲行锁的").expect("跑");

    let 快照 = 仓储
        .任务仓储()
        .load_context(&任务标识)
        .expect("读快照")
        .expect("创作任务要有快照");
    // **快照记的是这次跑的那一版**：不钉死数字——计划升版是产品的决定，
    // 测试钉的是「快照与这次跑的计划是同一版」这件事本身。
    assert_eq!(快照.plan_version, 本次计划().version, "快照记的是这次跑的那一版计划");
    assert!(!快照.plan_digest.is_empty(), "计划摘要不许是空的");
    assert_eq!(
        快照.input_digest,
        vp_common::文本摘要("写一篇讲行锁的"),
        "输入摘要认的是输入本身"
    );
}

#[test]
fn 引擎提交读得出来就记上() {
    // 冻结的是「启动那一刻在盘上的那一版」；每一步实际跑的是哪一版
    // 由产物溯源记（`docs/kernel.md` §7.3.1）。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 引擎 = 假引擎();
    // 把 aid 换成一个真有提交号的假 git 仓。
    let 仓 = 目录.path().join("假-aid");
    std::fs::create_dir_all(仓.join(".git/refs/heads")).expect("建 .git");
    std::fs::write(仓.join(".git/HEAD"), "ref: refs/heads/main\n").expect("写 HEAD");
    std::fs::write(仓.join(".git/refs/heads/main"), "5944a10089ad\n").expect("写提交号");
    let 引擎 = 引擎路径 {
        aid: 仓,
        ..引擎
    };
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        引擎,
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    服务.跑三步("p1", &任务标识, "写一篇").expect("跑");

    let 快照 = 仓储.任务仓储().load_context(&任务标识).unwrap().unwrap();
    assert_eq!(快照.engine_commits.len(), 1, "只记读得出来的：{:?}", 快照.engine_commits);
    assert_eq!(快照.engine_commits[0].engine_id, "aid");
    assert_eq!(快照.engine_commits[0].commit, "5944a10089ad");
}

#[test]
fn 重跑不改快照() {
    // **快照只写一次**：重跑是追加步骤行，它的输入由产物的父产物链表达，
    // 不靠改快照（`docs/kernel.md` §7.3.1）。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组_图文只失败一次(&目录.path().join("作品")),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    assert!(服务.跑三步("p1", &任务标识, "写一篇").is_err());

    let 第一次 = 仓储.任务仓储().load_context(&任务标识).unwrap().unwrap();
    服务.重跑步骤("p1", &任务标识, 1).expect("重跑第 2 步");

    let 第二次 = 仓储.任务仓储().load_context(&任务标识).unwrap().unwrap();
    assert_eq!(第二次, 第一次, "重跑不许动快照");
}

#[test]
fn 登记的产物按文件说出类型() {
    // 母稿是 Markdown 写的。不写类型的话界面分不出正文与二进制——
    // 抽屉里只剩一个下载链接，正文一个字也看不见（`docs/ui.md` §5.6）。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇讲行锁的").expect("建任务");
    服务.跑三步("p1", &任务标识, "写一篇讲行锁的").expect("跑");

    let 产物 = 仓储
        .产物仓储()
        .list_artifacts("p1", Some(&任务标识))
        .expect("查产物");

    let 母稿 = 产物
        .iter()
        .find(|物| 物.path.ends_with(".md"))
        .expect("母稿产物");
    assert_eq!(
        母稿.mime_type.as_deref(),
        Some("text/markdown"),
        "母稿是 Markdown：界面要按正文显示它"
    );

    let 片子 = 产物
        .iter()
        .find(|物| 物.path.ends_with(".mp4"))
        .expect("成片产物");
    assert_eq!(
        片子.mime_type.as_deref(),
        Some("video/mp4"),
        "片子是视频：播放器要认得出它"
    );
}

#[test]
fn 中间一步失败任务落失败并且后面的步不跑() {
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), true),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    assert!(服务.跑三步("p1", &任务标识, "写一篇").is_err());

    let 任务 = 仓储.任务仓储().load_task(&任务标识).unwrap().unwrap();
    assert_eq!(任务.status, TaskStatus::Failed);
    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    assert_eq!(步骤.len(), 3, "三步的行先一次性建好，跑失败也有第三行");
    assert_eq!(步骤[1].status, StepStatus::Failed);
    assert_eq!(步骤[2].status, StepStatus::Pending, "失败了就别跑后面的");
}

#[test]
fn 没有生效人格就不许创作() {
    // **没生效人格版本，任务当场落失败**：不许拿空人格往下跑——
    // 溯源要求 `persona_release_id` 非空，空人格的产物溯源是假的。
    let (仓储, 目录) = 造仓储();
    种数字人(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    assert!(服务.跑三步("p1", &任务标识, "写一篇").is_err());

    let 任务 = 仓储.任务仓储().load_task(&任务标识).unwrap().unwrap();
    assert_eq!(
        任务.status,
        TaskStatus::Failed,
        "装不上人格就不该让任务停在运行中"
    );
    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    assert!(步骤.is_empty(), "人格都没装上，不该建步骤");
}

#[test]
fn 前两步有幂等键第三步没有() {
    // **第 3 步不给幂等键**：它要配音，重跑会再花一次钱。
    // 恢复扫描遇到没有幂等键的「执行中」步骤会判成「要人工处理」，
    // 而不是自动重跑再付一次钱（`docs/kernel.md` §2.6.3）。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    服务.跑三步("p1", &任务标识, "写一篇").expect("跑");

    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    assert!(
        步骤[0].has_idempotency_key(),
        "写母稿重跑写的是同一个文件，可以自动重跑"
    );
    assert!(
        步骤[1].has_idempotency_key(),
        "图文编译重跑写的是同一个文件，可以自动重跑"
    );
    assert!(
        !步骤[2].has_idempotency_key(),
        "成片要配音，重跑要再花一次钱，不能给幂等键"
    );
}

#[test]
fn 重跑某一步是追加行前面跑完的步骤不重跑() {
    // **重跑是追加行，不是改旧行**：旧的那行留着（它是上一次的事实），
    // `seq` 更大的那行是这次的。前面跑完的步骤不重跑。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组_图文只失败一次(&目录.path().join("作品")),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    assert!(服务.跑三步("p1", &任务标识, "写一篇").is_err());

    // 这次图文编译就成了（它只第一次失败）。
    服务.重跑步骤("p1", &任务标识, 1).expect("重跑第 2 步");

    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    assert_eq!(步骤.len(), 5, "原来三行，重跑追加两行：{步骤:?}");
    let 写母稿行: Vec<_> = 步骤.iter().filter(|步| 步.name == "写母稿").collect();
    assert_eq!(写母稿行.len(), 1, "前面跑完的步骤不重跑");
    let 图文行: Vec<_> = 步骤.iter().filter(|步| 步.name == "图文编译").collect();
    assert_eq!(图文行.len(), 2, "重跑的第 2 步要追加一行");
    assert_eq!(图文行[0].status, StepStatus::Failed, "旧的那行是上一次的事实");
    assert_eq!(图文行[1].status, StepStatus::Completed, "新那行是这次的");
    assert!(图文行[1].seq > 图文行[0].seq, "新那行的 seq 更大");
    let 任务 = 仓储.任务仓储().load_task(&任务标识).unwrap().unwrap();
    assert_eq!(任务.status, TaskStatus::Completed, "重跑成功，任务重新完成");
}

#[test]
fn 重跑的范围是这一步加上依赖它的那些步() {
    // **范围按依赖图算**：重跑最后一步（成片），跑的就是它自己——
    // 它的上游（写母稿、图文编译）不重跑，它们的输入没变，
    // 产物还是上一次那件（`docs/kernel.md` §2.6.2）。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组_成片只失败一次(&目录.path().join("作品")),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    assert!(服务.跑三步("p1", &任务标识, "写一篇").is_err(), "成片第一次失败");

    // 重跑第 3 步：这次成片成了。
    服务.重跑步骤("p1", &任务标识, 2).expect("重跑第 3 步");

    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    let 写母稿行: Vec<_> = 步骤.iter().filter(|步| 步.name == "写母稿").collect();
    assert_eq!(写母稿行.len(), 1, "上游不重跑");
    let 图文行: Vec<_> = 步骤.iter().filter(|步| 步.name == "图文编译").collect();
    assert_eq!(图文行.len(), 1, "上游不重跑");
    assert_eq!(图文行[0].status, StepStatus::Completed, "上游那次做完了就是事实");
    let 成片行: Vec<_> = 步骤.iter().filter(|步| 步.name == "成片").collect();
    assert_eq!(成片行.len(), 2, "重跑的那一步要追加一行");
    assert_eq!(成片行[0].status, StepStatus::Failed, "旧那行是上一次的事实");
    assert_eq!(成片行[1].status, StepStatus::Completed, "新那行是这次的");
}

#[test]
fn 重跑之后后继步骤做完的那行标成已失效() {
    // **输入换过了，后面的结果就不算了**：重跑第 1 步（母稿），
    // 第 2 步那行做完了的记录说的是上一次的事，标成「已失效」。
    // 第 1 步自己不算失效——它是又试了一次，由尝试号区分。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组_成片只失败一次(&目录.path().join("作品")),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    assert!(服务.跑三步("p1", &任务标识, "写一篇").is_err());

    // 重跑第 1 步：母稿重写，图文编译与成片跟着重跑。
    服务.重跑步骤("p1", &任务标识, 0).expect("重跑第 1 步");

    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    let 母稿行: Vec<_> = 步骤.iter().filter(|步| 步.name == "写母稿").collect();
    assert_eq!(母稿行.len(), 2, "重跑的第 1 步要追加一行");
    assert_eq!(
        母稿行[0].status,
        StepStatus::Completed,
        "母稿上一次做完了，那个事实留着"
    );
    assert_eq!(
        母稿行[1].status,
        StepStatus::Completed,
        "新那行是这次的"
    );

    let 图文行: Vec<_> = 步骤.iter().filter(|步| 步.name == "图文编译").collect();
    assert_eq!(图文行.len(), 2, "重跑的第 2 步也要追加一行");
    assert_eq!(
        图文行[0].status,
        StepStatus::Invalidated,
        "输入换过了，上一版的结果不算数"
    );
    assert_eq!(图文行[1].status, StepStatus::Completed, "新那行是这次的");
}

#[test]
fn 重跑出来的行尝试号加一() {
    // **一次执行一次尝试**：同一个步骤的第 N 次执行是新的一行，
    // 尝试号是 N（`docs/kernel.md` §2.6.2）。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组_成片只失败一次(&目录.path().join("作品")),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    assert!(服务.跑三步("p1", &任务标识, "写一篇").is_err());

    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    assert!(
        步骤.iter().all(|步| 步.attempt == 1),
        "第一次跑，每一行都是第一次尝试"
    );

    服务.重跑步骤("p1", &任务标识, 0).expect("重跑第 1 步");

    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    let 母稿行: Vec<_> = 步骤.iter().filter(|步| 步.name == "写母稿").collect();
    assert_eq!(母稿行[0].attempt, 1, "旧那行是第一次尝试");
    assert_eq!(母稿行[1].attempt, 2, "新那行是第二次尝试");
}

#[test]
fn 重跑会把旧产物归档到版本目录() {
    // **重跑会把工作区里的文件改写**：不归档的话，旧产物的路径会指向
    // 新内容——记录说的是那一版，文件是另一版（`docs/kernel.md` §7.5）。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 作品目录 = 目录.path().join("作品");
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组_成片只失败一次(&作品目录),
        作品目录.clone(),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    assert!(服务.跑三步("p1", &任务标识, "写一篇").is_err());

    let 旧产物 = 仓储
        .产物仓储()
        .list_artifacts("p1", Some(&任务标识))
        .unwrap()
        .into_iter()
        .find(|产物| 产物.title.as_deref() == Some("写母稿"))
        .expect("母稿那件产物");
    assert!(!旧产物.path.contains("versions"), "第一次跑还没有版本目录");
    let 旧摘要 = 旧产物.sha256.clone();

    服务.重跑步骤("p1", &任务标识, 0).expect("重跑第 1 步");

    let 归档后 = 仓储
        .产物仓储()
        .load_artifact(&旧产物.artifact_id)
        .unwrap()
        .expect("旧产物还在");
    assert!(
        归档后.path.contains("versions"),
        "旧产物的路径要指到版本目录：{}",
        归档后.path
    );
    assert!(
        std::path::Path::new(&归档后.path).exists(),
        "归档的那份要在磁盘上：{}",
        归档后.path
    );
    assert_eq!(
        归档后.sha256, 旧摘要,
        "归档的是同一份内容，摘要不能变"
    );

    // **新那件是新的产物**：标识不同，版本号是第二次尝试。
    let 全部 = 仓储
        .产物仓储()
        .list_artifacts("p1", Some(&任务标识))
        .unwrap();
    let 母稿产物: Vec<_> = 全部
        .iter()
        .filter(|产物| 产物.title.as_deref() == Some("写母稿"))
        .collect();
    assert_eq!(母稿产物.len(), 2, "旧的那件留着，这次是新的一件");
    assert_ne!(
        母稿产物[0].artifact_id, 母稿产物[1].artifact_id,
        "两件产物得有两个标识"
    );
    let 新件 = 母稿产物
        .iter()
        .find(|产物| 产物.artifact_id != 旧产物.artifact_id)
        .expect("新那件");
    assert_eq!(新件.version, 2, "新那件是第二次尝试出来的");
}

#[test]
fn 重跑两次不会把归档搞坏() {
    // **归档是复制不是挪走**：重跑第二次时，那一件已经归档过了，
    // 再拷一遍就是「把文件拷到它自己身上」——那会报错。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 作品目录 = 目录.path().join("作品");
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组_成片总失败(&作品目录),
        作品目录.clone(),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    assert!(服务.跑三步("p1", &任务标识, "写一篇").is_err());

    // 成片那一步次次都失败，所以重跑也是失败的——**失败在归档之后**。
    assert!(服务.重跑步骤("p1", &任务标识, 0).is_err());
    assert!(服务.重跑步骤("p1", &任务标识, 0).is_err());

    let 全部 = 仓储
        .产物仓储()
        .list_artifacts("p1", Some(&任务标识))
        .unwrap();
    let 母稿产物: Vec<_> = 全部
        .iter()
        .filter(|产物| 产物.title.as_deref() == Some("写母稿"))
        .collect();
    assert_eq!(母稿产物.len(), 3, "第一次跑一件、重跑两次各一件");
    for 产物 in &母稿产物 {
        assert!(
            std::path::Path::new(&产物.path).exists(),
            "每一件的路径都得指着磁盘上真在的那份：{}",
            产物.path
        );
    }
    // 归档过的两件住在版本目录里，最新那一件还在工作区。
    let 归档着 = 母稿产物
        .iter()
        .filter(|产物| 产物.path.contains("versions"))
        .count();
    assert_eq!(归档着, 2, "前两件归档了，最新那件不归档");
}

#[test]
fn 跑完了的任务不许重跑() {
    // **状态机里 `completed` 只许去 `archived`**：跑完的任务回不到运行中。
    // 重跑只对没做完的任务有意义。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    服务.跑三步("p1", &任务标识, "写一篇").expect("跑");

    let 错 = 服务
        .重跑步骤("p1", &任务标识, 2)
        .expect_err("跑完的任务不许重跑");
    assert!(错.to_string().contains("completed"), "{err}", err = 错);
}

#[test]
fn 后台任务被杀后任务落终态() {
    // **应用被关掉，后台线程就没了**：任务却还记着「执行中」。
    // 启动时得把这些任务收尾成 `failed`，用户看得见、能单独重跑。
    let (仓储, 目录) = 造仓储();
    种数字人(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");

    // 模拟「应用被关掉」：任务停在 running，线程没了。
    let mut 任务 = 仓储.任务仓储().load_task(&任务标识).unwrap().unwrap();
    任务.status = TaskStatus::Running;
    仓储.任务仓储().save_task(&任务).unwrap();

    // 聊天任务也在 running：收尾只管创作任务，别把聊天任务也拉下水。
    let mut 聊天 = Task::new("p1", "chat-001".to_string(), "chat").expect("造聊天任务");
    聊天.status = TaskStatus::Running;
    仓储.任务仓储().save_task(&聊天).unwrap();

    let 收尾 = 收尾没跑完的创作任务(仓储.任务仓储(), "p1").expect("收尾");
    assert_eq!(收尾, 1, "只收创作任务：{收尾}");

    let 任务 = 仓储.任务仓储().load_task(&任务标识).unwrap().unwrap();
    assert_eq!(任务.status, TaskStatus::Failed);
    assert!(
        任务.error.clone().unwrap_or_default().contains("没跑完"),
        "要说清为什么没跑完：{任务:?}"
    );
    // 聊天任务不受影响。
    let 聊天 = 仓储.任务仓储().load_task("chat-001").unwrap().unwrap();
    assert_eq!(聊天.status, TaskStatus::Running, "聊天任务不许被收尾");
}

/// 造一组通道：成片**报一个磁盘上没有的路径**。
///
/// **通道说成了不等于东西出来了**：平台登记产物前要自己核文件在不在。
fn 假通道组_成片说谎(作品目录: &std::path::Path) -> 通道组 {
    let 产物 = 造产物文件(作品目录);
    通道组 {
        母稿: Arc::new(假通道::新(
            "draft.write",
            format!(r#"{{"doc":{:?}}}"#, 产物.母稿.to_string_lossy()),
            0,
        )),
        图文: Arc::new(假通道::新(
            "aid.compile",
            format!(r#"{{"units":{:?}}}"#, 产物.单元目录.to_string_lossy()),
            0,
        )),
        成片: Arc::new(假通道::新(
            "aiv.render",
            format!(
                r#"{{"片子":{:?}}}"#,
                作品目录.join("根本没这个片子.mp4").to_string_lossy()
            ),
            0,
        )),
    }
}

#[test]
fn 通道说产物在但磁盘上没有就不算成功() {
    // **不留假成功**：通道报一个路径，平台得自己看见文件。
    // 核不过这一步就落失败，产物表里也不许有那件东西。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组_成片说谎(&目录.path().join("作品")),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    assert!(服务.跑三步("p1", &任务标识, "写一篇").is_err());

    let 任务 = 仓储.任务仓储().load_task(&任务标识).unwrap().unwrap();
    assert_eq!(任务.status, TaskStatus::Failed, "核不过就不许算完成");
    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    assert_eq!(步骤[2].status, StepStatus::Failed, "成片那一步要落失败");

    let 产物 = 仓储
        .产物仓储()
        .list_artifacts("p1", Some(&任务标识))
        .expect("查产物");
    assert!(
        产物.iter().all(|物| !物.path.ends_with(".mp4")),
        "没核到的片子不许登记：{产物:?}"
    );
}

#[test]
fn 产物记着来源步骤与父产物() {
    // **只挂任务不够**：重跑之后同名的步骤有好几行，
    // 事后要答得出「这件是哪一步做的、它是从哪件来的」。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    服务.跑三步("p1", &任务标识, "写一篇").expect("跑");

    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    let 产物 = 仓储
        .产物仓储()
        .list_artifacts("p1", Some(&任务标识))
        .expect("查产物");
    let 找 = |结尾: &str| {
        产物
            .iter()
            .find(|物| 物.path.ends_with(结尾))
            .unwrap_or_else(|| panic!("没有结尾是 {结尾} 的产物：{产物:?}"))
            .clone()
    };
    let 母稿 = 找("母稿.md");
    let 单元 = 找("units");
    let 片子 = 找("成片.mp4");

    assert_eq!(母稿.source_step_id.as_deref(), Some(步骤[0].step_id.as_str()));
    assert_eq!(母稿.parent_artifact_id, None, "第一步没有父产物");
    assert_eq!(单元.source_step_id.as_deref(), Some(步骤[1].step_id.as_str()));
    assert_eq!(
        单元.parent_artifact_id.as_deref(),
        Some(母稿.artifact_id.as_str()),
        "内容单元是从母稿编译出来的"
    );
    assert_eq!(片子.source_step_id.as_deref(), Some(步骤[2].step_id.as_str()));
    assert_eq!(
        片子.parent_artifact_id.as_deref(),
        Some(单元.artifact_id.as_str()),
        "片子是从内容单元来的"
    );
}

#[test]
fn 产物记着摘要与实际引擎版本() {
    // **摘要是平台自己算的，引擎版本是通道报的实际提交号**：
    // 两样都不是「应该是」——文件可能被改过，引擎可能被换过。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组(&目录.path().join("作品"), false),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    服务.跑三步("p1", &任务标识, "写一篇").expect("跑");

    let 产物 = 仓储
        .产物仓储()
        .list_artifacts("p1", Some(&任务标识))
        .expect("查产物");
    let 母稿 = 产物
        .iter()
        .find(|物| 物.path.ends_with("母稿.md"))
        .expect("母稿产物");
    let 字节 = std::fs::read(&母稿.path).expect("读母稿");
    assert_eq!(
        母稿.sha256.as_deref(),
        Some(vp_common::内容摘要(&字节).as_str()),
        "摘要得是文件内容的摘要"
    );
    assert_eq!(母稿.size_bytes, Some(字节.len() as i64));

    // 目录也是产物（内容单元）：摘要不能是空的。
    let 单元 = 产物
        .iter()
        .find(|物| 物.path.ends_with("units"))
        .expect("内容单元产物");
    assert!(
        单元.sha256.as_deref().map(|值| !值.is_empty()).unwrap_or(false),
        "目录也要有摘要：{单元:?}"
    );

    let 溯源 = 仓储
        .产物仓储()
        .load_provenance(&单元.artifact_id)
        .expect("读溯源")
        .expect("有溯源");
    assert_eq!(溯源.engine_id.as_deref(), Some("aid"));
    assert_eq!(溯源.engine_version.as_deref(), Some("b3a66c5"));
}

#[test]
fn 重跑出来的产物父产物指向前一步那一件() {
    // **重跑只跑后面的步骤**：前面那步不重跑，它的产物还是上一次那件，
    // 新产物要挂在那一件下面，不是挂在「任务」下面了事。
    let (仓储, 目录) = 造仓储();
    种生效人格(&仓储, "p1");
    let 供应方 = MockProvider::new();
    let 再造 = 再造仓储工厂(目录.path().join("vpeople.sqlite"));
    let 服务 = 创作服务::new(
        &仓储,
        假通道组_图文只失败一次(&目录.path().join("作品")),
        目录.path().join("作品"),
        假引擎(),
        &供应方,
        &再造,
    );
    let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
    assert!(服务.跑三步("p1", &任务标识, "写一篇").is_err());
    服务.重跑步骤("p1", &任务标识, 1).expect("重跑第 2 步");

    let 步骤 = 仓储.任务仓储().list_steps(&任务标识).unwrap();
    let 写母稿行 = 步骤.iter().find(|步| 步.name == "写母稿").expect("写母稿行");
    let 产物 = 仓储
        .产物仓储()
        .list_artifacts("p1", Some(&任务标识))
        .expect("查产物");
    let 母稿 = 产物
        .iter()
        .find(|物| 物.path.ends_with("母稿.md"))
        .expect("母稿产物");
    let 新单元 = 产物
        .iter()
        .find(|物| 物.source_step_id.as_deref() != Some(写母稿行.step_id.as_str()) && 物.path.ends_with("units"))
        .expect("重跑出来的内容单元");
    assert_eq!(
        新单元.parent_artifact_id.as_deref(),
        Some(母稿.artifact_id.as_str()),
        "重跑出来的内容单元还是从那篇母稿来的"
    );
}
