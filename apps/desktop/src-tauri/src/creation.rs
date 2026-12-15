//! 创作：组合根这一层。
//!
//! **应用层造不出仓储**（`vp-storage` 只是它的 dev-dependency），
//! 所以后台线程里的仓储在这儿造——`Owned*Repository::open(数据库路径)`。
//!
//! 线程与主线程之间只过字符串与路径：端口 trait 没有 `Send`/`Sync`，
//! 仓储借不进线程，连接也不该跨线程。
//!
//! **通道在后台线程里造**：`Box<dyn 执行通道>` 不是 `Send`
//! （`vp-executor-runtime` 的执行通道 trait 没这个约束），
//! 主线程造好的通道跨不进线程。

use std::path::PathBuf;
use std::sync::Arc;

use serde::Serialize;
use tauri::State;
use vp_application::commands::creation::创作命令;
use vp_application::services::asset::AssetService;
use vp_application::services::channels::aid::图文编译通道;
use vp_application::services::channels::aiv::成片通道;
use vp_application::services::channels::draft::写母稿通道;
use vp_application::services::channels::引擎路径;
use vp_application::services::creation::identity_export::{导出错误文案, 身份来源, 身份导出器};
use vp_application::services::layout::导出报告路径;
use vp_application::services::creation::{
    创建任务参数, 校重跑请求, 母稿人格提示, 创作仓储组, 创作服务, 起后台线程, 起后台线程跑, 通道组,
};
use vp_executor_runtime::{执行通道, 通道错误};
use vp_domain::ports::SettingsRepository;
use vp_persona_runtime::context::PersonaRuntimeContext;
use vp_persona_runtime::runtime::PersonaRuntime;
use vp_provider::tts::{TtsAdapter, 选音色供应方按, 音色配置};
use vp_storage::bootstrap::database_path;
use vp_storage::repository::{
    OwnedArtifactRepository, OwnedAuditRepository, OwnedKnowledgeRepository,
    OwnedPersonaRepository, OwnedSkillRepository, OwnedTaskRepository, OwnedToolRepository,
};

use crate::AppState;

/// 创作编排要用的仓储。
///
/// **自己开连接**：主线程的仓储锁在 `AppState` 的互斥锁里，
/// 借不进服务（`&dyn` 得活得比锁长）。
/// SQLite 是 WAL + 五秒忙等（`vp-storage` 的 `open_database`），
/// 多开一条连接写同一个库没问题。
struct 创作仓储 {
    任务: OwnedTaskRepository,
    产物: OwnedArtifactRepository,
    技能: OwnedSkillRepository,
    工具: OwnedToolRepository,
    审计: OwnedAuditRepository,
    人格: OwnedPersonaRepository,
    知识: OwnedKnowledgeRepository,
}

impl 创作仓储组 for 创作仓储 {
    fn 任务仓储(&self) -> &dyn vp_domain::ports::TaskRepository {
        &self.任务
    }
    fn 产物仓储(&self) -> &dyn vp_domain::ports::ArtifactRepository {
        &self.产物
    }
    fn 技能仓储(&self) -> &dyn vp_domain::ports::SkillRepository {
        &self.技能
    }
    fn 工具仓储(&self) -> &dyn vp_domain::ports::ToolRepository {
        &self.工具
    }
    fn 审计仓储(&self) -> &dyn vp_domain::ports::AuditRepository {
        &self.审计
    }
    fn 人格仓储(&self) -> &dyn vp_domain::ports::PersonaRepository {
        &self.人格
    }
    fn 知识仓储(&self) -> &dyn vp_domain::ports::KnowledgeRepository {
        &self.知识
    }
}

/// 造一套创作仓储。
fn 造仓储(数据库: &std::path::Path) -> Result<创作仓储, String> {
    Ok(创作仓储 {
        任务: OwnedTaskRepository::open(数据库).map_err(|错| 错.to_string())?,
        产物: OwnedArtifactRepository::open(数据库).map_err(|错| 错.to_string())?,
        技能: OwnedSkillRepository::open(数据库).map_err(|错| 错.to_string())?,
        工具: OwnedToolRepository::open(数据库).map_err(|错| 错.to_string())?,
        审计: OwnedAuditRepository::open(数据库).map_err(|错| 错.to_string())?,
        人格: OwnedPersonaRepository::open(数据库).map_err(|错| 错.to_string())?,
        知识: OwnedKnowledgeRepository::open(数据库).map_err(|错| 错.to_string())?,
    })
}

/// 没装上的通道：建任务那一步用不到通道。
///
/// **只在建任务时占位**：真正的通道在后台线程里造
/// （`Box<dyn 执行通道>` 跨不了线程）。
/// 万一有人真去跑它，它会响亮地失败，而不是假装成功。
struct 没装上的通道 {
    名字: &'static str,
}

impl 执行通道 for 没装上的通道 {
    fn 名称(&self) -> &str {
        self.名字
    }

    fn 权限(&self) -> &[&str] {
        &[]
    }

    fn 执行(&self, _输入: &str) -> Result<String, 通道错误> {
        Err(通道错误::Failed {
            name: self.名字.to_string(),
            reason: "这个通道没装上".to_string(),
        })
    }
}

/// 建任务时占位的三步通道。
fn 占位通道组() -> 通道组 {
    通道组 {
        母稿: Arc::new(没装上的通道 { 名字: "draft.write" }),
        图文: Arc::new(没装上的通道 { 名字: "aid.compile" }),
        成片: Arc::new(没装上的通道 { 名字: "aiv.render" }),
    }
}

/// 作品目录：`<实例根>/data/works/`。
///
/// **母稿树、身份契约、期目录都在这儿**（`docs/kernel.md` §2.9.1）。
fn 作品目录(state: &AppState) -> PathBuf {
    state.instance.root.join("data").join("works")
}

/// 起一次创作：立刻返回任务标识。
///
/// **活儿在后台跑**：跑片子的那几分钟里界面得能用。
/// 任务标识立刻回来，后台线程接着跑三步。
#[tauri::command]
pub fn start_creation_task(state: State<'_, AppState>, request: String) -> Result<String, String> {
    start_creation_task_of(&state, request)
}

/// 起一次创作：立刻返回任务标识。
pub fn start_creation_task_of(state: &AppState, 请求: String) -> Result<String, String> {
    // 引擎仓路径与音色：**在主线程上问清楚**。
    // 放到后台线程里的话，界面只会看到任务没跑起来，
    // 用户不知道该去配什么（`AGENTS.md` §9.1：说的话要有后台依据）。
    let 引擎 = 解析引擎路径(state)?;
    let 音色 = 选音色供应方按(音色配置 {
        密钥: 读音色密钥(state),
        ..Default::default()
    })
    .map_err(|错| format!("音色供应方配错了：{错}"))?;
    start_creation_task_with(state, 请求, 引擎, 音色)
}

/// 起一次创作：引擎路径与音色供应方由调用方给。
///
/// **这两个由调用方给，是为了能测**：引擎路径从环境读、
/// 音色从凭据文件读——测试要是也走那两条路，
/// 结果就跟着开发者本机的配置飘（`AGENTS.md` §5.3 的同一个道理）。
pub fn start_creation_task_with(
    state: &AppState,
    请求: String,
    引擎: 引擎路径,
    音色: Option<Box<dyn TtsAdapter>>,
) -> Result<String, String> {
    let person_id = state.instance.person_id.clone();
    let 作品 = 作品目录(state);
    let 数据库 = database_path(&state.instance.root);

    // 人格提示：没有生效人格就别建任务。
    // 写母稿是「这个人在写」——没有人格的母稿不是这个人的作品。
    let 人格上下文 = 装人格上下文(state, &person_id)?;
    let 人格提示 = 母稿人格提示(&人格上下文, &作品);
    // 身份来源：跑成片之前要把它导成 `model.json`（`docs/kernel.md` §2.9.1）。
    let 身份 = 装身份来源(state, &人格上下文)?;

    // 建任务：主线程的仓储就够（建任务只写一行任务记录）。
    let 仓储 = 造仓储(&数据库)?;
    // **再造仓储的工厂**：并行分支的每一步线程各造一套自己的仓储
    // （`docs/kernel.md` §2.6.2）——服务要能反复调的 `Fn`，
    // 不是 `FnOnce`；本机编不了壳，这个调用点漏改就是 CI 上的 E0061。
    let 再造 = {
        let 数据库 = 数据库.clone();
        move || 造仓储(&数据库).map(|仓储| Box::new(仓储) as Box<dyn 创作仓储组>)
    };
    let 服务 = 创作服务::new(
        &仓储,
        占位通道组(),
        作品.clone(),
        引擎.clone(),
        &*state.text_provider,
        &再造,
    );
    let 命令 = 创作命令::new(&服务);
    let dto = 命令
        .建任务(&person_id, &请求)
        .map_err(|错| 错.to_string())?;
    let 任务标识 = dto.task_id;

    // 后台线程：仓储与通道都在线程里造。
    let 模型 = Arc::clone(&state.text_provider);
    let 造仓储闭包 = {
        let 数据库 = 数据库.clone();
        move || 造仓储(&数据库)
    };
    // **冻结执行上下文要读三个仓的提交号**：通道的闭包把 `引擎` 拿走了，
    // 先留一份给后台线程。
    let 引擎给线程 = 引擎.clone();
    let 造通道 = {
        let 模型 = Arc::clone(&模型);
        let 作品 = 作品.clone();
        move || {
            通道组 {
                母稿: Arc::new(写母稿通道::new(
                    Arc::clone(&模型),
                    人格提示.clone(),
                    作品.clone(),
                    // **母稿树的形状在 aid 仓的规则文件里**：
                    // 分类页叫什么、哪些名字是保留名，都不在这儿写死。
                    引擎.aid.clone(),
                )),
                图文: Arc::new(图文编译通道::new(引擎.clone(), 作品.clone())),
                成片: Arc::new(成片通道::new(
                    引擎.clone(),
                    作品.clone(),
                    音色,
                    Arc::clone(&模型),
                    身份.clone(),
                )),
            }
        }
    };
    起后台线程(
        创建任务参数 {
            person_id,
            任务标识: 任务标识.clone(),
            请求,
            作品目录: 作品,
            引擎: 引擎给线程,
            模型,
        },
        造仓储闭包,
        造通道,
    );

    Ok(任务标识)
}

/// 重跑某一步。
///
/// **也是后台跑**：第 3 步（成片）要配音，几分钟起步。
#[tauri::command]
pub fn rerun_creation_step(
    state: State<'_, AppState>,
    task_id: String,
    seq: i64,
) -> Result<(), String> {
    rerun_creation_step_of(&state, task_id, seq)
}

/// 重跑某一步。
pub fn rerun_creation_step_of(state: &AppState, 任务标识: String, 步序: i64) -> Result<(), String> {
    let 引擎 = 解析引擎路径(state)?;
    let 音色 = 选音色供应方按(音色配置 {
        密钥: 读音色密钥(state),
        ..Default::default()
    })
    .map_err(|错| format!("音色供应方配错了：{错}"))?;
    rerun_creation_step_with(state, 任务标识, 步序, 引擎, 音色)
}

/// 重跑某一步：引擎路径与音色供应方由调用方给。
///
/// **这两个由调用方给，是为了能测**（同 [`start_creation_task_with`]）。
pub fn rerun_creation_step_with(
    state: &AppState,
    任务标识: String,
    步序: i64,
    引擎: 引擎路径,
    音色: Option<Box<dyn TtsAdapter>>,
) -> Result<(), String> {
    // **先校再起线程**：规矩在应用层（`校重跑请求`），
    // 但要在主线程上问一遍——线程里的错界面只能从任务里看，
    // 按钮点了没反应是最糟的一种。
    校重跑请求(&任务标识, 步序)?;
    let person_id = state.instance.person_id.clone();
    let 作品 = 作品目录(state);
    let 数据库 = database_path(&state.instance.root);

    let 人格上下文 = 装人格上下文(state, &person_id)?;
    let 人格提示 = 母稿人格提示(&人格上下文, &作品);
    let 身份 = 装身份来源(state, &人格上下文)?;

    let 模型 = Arc::clone(&state.text_provider);
    let 造仓储闭包 = {
        let 数据库 = 数据库.clone();
        move || 造仓储(&数据库)
    };
    // 同上：冻结执行上下文要读提交号，通道的闭包会把 `引擎` 拿走。
    let 引擎给线程 = 引擎.clone();
    let 造通道 = {
        let 模型 = Arc::clone(&模型);
        let 作品 = 作品.clone();
        move || {
            通道组 {
                母稿: Arc::new(写母稿通道::new(
                    Arc::clone(&模型),
                    人格提示.clone(),
                    作品.clone(),
                    // **母稿树的形状在 aid 仓的规则文件里**：
                    // 分类页叫什么、哪些名字是保留名，都不在这儿写死。
                    引擎.aid.clone(),
                )),
                图文: Arc::new(图文编译通道::new(引擎.clone(), 作品.clone())),
                成片: Arc::new(成片通道::new(
                    引擎.clone(),
                    作品.clone(),
                    音色,
                    Arc::clone(&模型),
                    身份.clone(),
                )),
            }
        }
    };
    起后台线程跑(
        作品,
        引擎给线程,
        模型,
        造仓储闭包,
        造通道,
        move |服务| 服务.重跑步骤(&person_id, &任务标识, 步序),
    );
    Ok(())
}

/// 身份体检：契约齐不齐。
#[tauri::command]
pub fn creation_identity_doctor(state: State<'_, AppState>) -> Result<身份体检Dto, String> {
    creation_identity_doctor_of(&state)
}

/// 身份体检：契约齐不齐。
pub fn creation_identity_doctor_of(state: &AppState) -> Result<身份体检Dto, String> {
    let 引擎 = 解析引擎路径(state)?;
    creation_identity_doctor_with(state, 引擎.aim, 引擎.解释器)
}

/// 身份体检：aim 仓的路径由调用方给。
///
/// **路径由调用方给，是为了能测**：测试里指一个不存在的目录，
/// 就能验「体检跑不起来时要报错，而不是假装齐了」。
pub fn creation_identity_doctor_with(
    state: &AppState,
    aim仓: PathBuf,
    解释器: String,
) -> Result<身份体检Dto, String> {
    let 作品目录 = 作品目录(state);
    let 人格 = 装人格上下文(state, &state.instance.person_id)?;
    let 身份 = 装身份来源(state, &人格)?;
    // **同一个解释器**：体检用的与创作流用的是同一个
    // （解析只有一处，`docs/kernel.md` §2.12.1）。
    let 导出器 = 身份导出器::new(作品目录.clone(), aim仓).带解释器(解释器);
    // **体检前先导出**：体检的是**当前身份该有的样子**，
    // 不是上一次跑创作时留下的旧文件——那份文件可能早就过期了。
    // （导出结果不在这儿用：硬缺项走的是错误分支；报告从盘上读——
    // 体检跑完才把 doctor 的结论补进去，盘上那份是最全的。）
    导出器
        .导出身份(&身份)
        .map_err(|错| 导出错误文案(&错))?;
    let 报告 = 导出器.体检().map_err(|错| 错.to_string())?;
    // **同步的报告一起带出去**（`docs/kernel.md` §2.9.1）：
    // 「体检齐不齐」与「同步了什么」是一份账的两面——
    // 报告从盘上读回来（体检刚把 doctor 结论补进去）。
    let 包报告 = std::fs::read_to_string(导出报告路径(&作品目录))
        .ok()
        .and_then(|文本| serde_json::from_str::<serde_json::Value>(&文本).ok());
    Ok(身份体检Dto {
        exit_code: 报告.退出码,
        lines: 报告.行,
        ready: 报告.齐了,
        bundle: 包报告,
    })
}

/// 身份体检的返回。
///
/// **字段名用英文**：这是前后端之间的词汇，前端那边全是英文
/// （`contract/*.json` 与 `services/*.ts`）。
#[derive(Debug, Clone, Serialize)]
pub struct 身份体检Dto {
    /// 退出码：`0` 齐了、`1` 缺东西。
    pub exit_code: i32,
    /// doctor 的输出行。
    pub lines: Vec<String>,
    /// 齐了没有。
    pub ready: bool,
    /// 导出报告（`identity.bundle/1`）：同步了哪一版人、哪些字段、
    /// 省略了什么、用了哪些资产。体检没写成报告时是 `null`。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundle: Option<serde_json::Value>,
}

/// 装生效的人格上下文。
///
/// **没有生效人格就报错**：写母稿是「这个人在写」，
/// 没有人格的母稿不是这个人的作品。
fn 装人格上下文(state: &AppState, person_id: &str) -> Result<PersonaRuntimeContext, String> {
    let 人格仓储 = state.persona.lock().map_err(|_| "人格仓储不可用".to_string())?;
    let 运行时 = PersonaRuntime::new(&*人格仓储);
    运行时.load_active(person_id, "creation").map_err(|错| {
        format!("这个人还没有生效的人格版本（person_id={person_id}），先在人格页发布一版再创作：{错}")
    })
}

/// 装身份来源：生效的人格契约、它的发布版本与当前生效的身份资产。
///
/// **在主线程上问清楚**：端口 trait 一个 `Send`/`Sync` 都没有，
/// 仓储借不进后台线程。组合根把数据取出来，搬进通道里——
/// 后台线程要什么，组合根就给什么。
///
/// **人格版本一起拿**：导出报告的第一行是「同步的是哪一版人」——
/// 版本标识在运行时上下文里，出了这一层就只剩字段值了。
fn 装身份来源(state: &AppState, 人格: &PersonaRuntimeContext) -> Result<身份来源, String> {
    let 资产仓储 = state
        .identity_assets
        .lock()
        .map_err(|_| "身份资产仓储不可用".to_string())?;
    let 资产 = AssetService::new(&*资产仓储, &state.instance.person_id)
        .生效资产()
        .map_err(|错| 错.to_string())?;
    Ok(身份来源 {
        人格: 人格.contract.clone(),
        人格版本: 人格.persona_release_id.clone(),
        资产,
    })
}

/// 解析三个引擎仓的路径。
///
/// **界面配置优先，环境变量兜底**（`docs/kernel.md` §2.12）：用户在设置页
/// 手填的路径是他明确表达的意图；环境变量是给没有界面的人
/// （CI、脚本）留的口子。
///
/// **缺一个就报错，报错要指路到设置页**：只甩一个环境变量名，
/// 刚装上应用的人不知道该干什么。
fn 解析引擎路径(state: &AppState) -> Result<引擎路径, String> {
    let 仓储 = state
        .settings
        .lock()
        .map_err(|_| "配置仓储不可用".to_string())?;
    let 命令 = vp_application::commands::engine::引擎命令::new(
        &*仓储,
        &vp_application::services::engine::系统环境,
    );
    let 状态 = 命令.状态()?;
    // **四个路径一起解析**：三个仓与解释器。
    // 解释器少了就起不来——它跟仓一样是「从哪来」的问题
    // （`docs/kernel.md` §2.12.1）。
    vp_application::services::engine::解析引擎(&状态)
}

/// 读音色密钥。
///
/// **三处来源，按优先级**：
/// 1. 设置页里启用的 TTS 供应方的**密钥引用**（`env:VAR` /
///    `keychain:服务[:账号]`）——**桌面用户配的是引用，不是密钥本身**
///    （`AGENTS.md` §5.4、`docs/kernel.md` §6.1）；
/// 2. 环境变量 `MINIMAX_API_KEY`；
/// 3. 凭据文件里的 `[minimax] api_key`。
///
/// **适配器不读环境变量、不读钥匙串**（`docs/kernel.md` §2.5.4）——
/// 「密钥从哪来」是组合根的事，这里就是那个组合根。
///
/// **读不到就是没配**：没配不是错，第 3 步会自己说「未配置音色」。
fn 读音色密钥(state: &AppState) -> Option<String> {
    // 设置页配的供应方优先：用户在那里填的引用才是他的意思。
    if let Some(密钥) = 读设置里的音色密钥(state) {
        return Some(密钥);
    }
    // 环境变量。
    if let Some(值) = crate::provider::环境取值::读当前()
        .读(crate::provider::密钥变量)
        .map(str::to_string)
        .filter(|值| !值.trim().is_empty())
    {
        return Some(值);
    }
    // 凭据文件。
    let 路径 = crate::credentials::默认路径()?;
    let (凭据, _) = crate::credentials::读凭据(&路径);
    凭据.minimax.api_key.clone()
}

/// 从设置页的供应方配置里解出音色密钥。
fn 读设置里的音色密钥(state: &AppState) -> Option<String> {
    let 设置仓储 = state.settings.lock().ok()?;
    let 供应方们 = 设置仓储.list_providers().ok()?;
    let 环境 = crate::provider::环境取值::读当前();
    选音色密钥(&供应方们, &环境)
}

/// 从供应方配置里选音色密钥。
///
/// **只认启用的 TTS 供应方**：别的种类没有音色密钥这回事。
///
/// **密钥引用解不出来就当没配**：解不出来的是「配错了」，
/// 但那是设置页该说的话，创作这儿不该拿它卡住整条流水线。
///
/// **取第一个**：一个设置里配几个 TTS 供应方时，取列表里第一个
/// （列表按显示名排序）——挑一个说得清，不挑就乱。
pub fn 选音色密钥(
    供应方们: &[vp_domain::settings::ProviderConfig],
    环境: &crate::provider::环境取值,
) -> Option<String> {
    供应方们
        .iter()
        .find(|供应方| 供应方.kind == vp_domain::settings::ProviderKind::Tts && 供应方.enabled)
        .and_then(|供应方| {
            let 引用 = 供应方.api_key_ref.as_deref()?;
            crate::provider::解析密钥(引用, 环境)
        })
}
