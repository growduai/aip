//! 创作：身份导出、骨架生成与三步编排。
//!
//! 这一层是「平台自己的创作能力」——它不 import 任何引擎仓的代码，
//! 只调它们的 CLI、读它们的文件（设计的 §5.3）。

pub mod identity_export;
pub mod skeleton_writer;

#[cfg(test)]
pub(crate) mod test_support;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use vp_agent_runtime::runtime::ExecutionRequest;
use vp_agent_runtime::system_prompt;
use vp_agent_runtime::tools::{Tool, ToolContext};
use vp_domain::artifact::{Artifact, Modality, Provenance};
use vp_domain::creation::identity::身份契约;
use vp_domain::knowledge::{KnowledgeFilter, KnowledgeSnapshot};
use vp_domain::ports::{
    ArtifactRepository, AuditRepository, KnowledgeRepository, PersonaRepository, RepositoryError,
    SkillRepository, TaskRepository, ToolRepository,
};
use vp_domain::task::{
    EngineCommitRef, SkillVersionRef, StepStatus, Task, TaskContextSnapshot, TaskStatus, TaskStep,
    上游闭包, 依赖表, 后继闭包, 就绪步骤, 计划, 计划步骤, 验证依赖,
};
use vp_executor_runtime::执行通道;
use vp_persona_runtime::context::PersonaRuntimeContext;
use vp_persona_runtime::runtime::PersonaRuntime;
use vp_provider::adapter::ModelAdapter;

use super::channels::引擎路径;
use super::engine::读提交号;
use super::executor::执行器工具;
use super::layout::{版本目录, 身份契约路径};
use super::plan::计划闸;

/// 三条通道跑完的产物。
///
/// **三个字段都是 pub**：集成测试直接构造得出来。
/// **不给它加固有方法**（`通道组::假()` 那种写法在集成测试里编译不过：
/// Rust 的孤儿规则不让集成测试给库里的类型加固有方法，
/// 而写进库里的 `#[cfg(test)] impl` 只在库自己的单元测试里编译）。
///
/// **字段是 `Arc` 不是 `Box`**：并行分支的每一步在自己的线程里调通道，
/// `Arc` 才能一份声明、几处共享（`docs/kernel.md` §2.6.2——
/// 没有依赖的两步可以并行）。
pub struct 通道组 {
    /// 第 1 步：写母稿。
    pub 母稿: Arc<dyn 执行通道>,
    /// 第 2 步：图文编译。
    pub 图文: Arc<dyn 执行通道>,
    /// 第 3 步：成片。
    pub 成片: Arc<dyn 执行通道>,
}

/// 创作编排要用的仓储。
///
/// **合成一个 trait 而不是收七个参数**：编排要同时用到七个仓储，
/// 收七个参数的话每个调用点都得摆七个 `&dyn`，
/// 漏一个编译器也不报错，只是那一处拿不到仓储。
///
/// **`Send` 是给并行分支用的**：每一步线程拿一整套自己的仓储
/// （SQLite 是 WAL，多条连接写得进同一个库），整套仓储要能搬进线程。
pub trait 创作仓储组: Send {
    /// 任务仓储：任务与步骤落在这儿。
    fn 任务仓储(&self) -> &dyn TaskRepository;
    /// 产物仓储：产物与溯源落在这儿。
    fn 产物仓储(&self) -> &dyn ArtifactRepository;
    /// 技能仓储：权限闸查调用方技能的权限。
    fn 技能仓储(&self) -> &dyn SkillRepository;
    /// 工具仓储：权限闸查通道在注册表里登记的权限。
    fn 工具仓储(&self) -> &dyn ToolRepository;
    /// 审计仓储：五道闸的留痕落在这儿。
    fn 审计仓储(&self) -> &dyn AuditRepository;
    /// 人格仓储：装生效人格。
    fn 人格仓储(&self) -> &dyn PersonaRepository;
    /// 知识仓储：冻结执行上下文时要记下启动那一刻知识库里有哪些条目。
    fn 知识仓储(&self) -> &dyn KnowledgeRepository;
}

/// 创作编排的错误。
///
/// **文案定死**：界面要把这条 `error` 显示出来，不许含糊。
#[derive(Debug, thiserror::Error)]
pub enum 创作错误 {
    /// 任务本身建不起来或状态不对。
    #[error("任务建不起来：{0}")]
    任务(String),
    /// 某一步没做成。
    #[error("第 {步序} 步没做成：{原因}")]
    步骤 { 步序: i64, 原因: String },
    /// 计划审批没过闸：没批，或者批的不是眼下这一版。
    #[error("计划审批没过闸：{0}")]
    计划(String),
    /// 仓储读写出错。
    #[error("仓储出错：{0}")]
    仓储(String),
}

impl From<RepositoryError> for 创作错误 {
    fn from(错: RepositoryError) -> Self {
        创作错误::仓储(错.to_string())
    }
}

impl From<super::plan::计划错误> for 创作错误 {
    fn from(错: super::plan::计划错误) -> Self {
        创作错误::计划(错.to_string())
    }
}

/// 重跑时上游已经有的成果：输出与产物都按步骤名对号。
///
/// **按名不按位**：重跑范围按依赖图算，上游是哪几步、各拿哪件产物，
/// 名字说得清，位置说不清（`docs/kernel.md` §2.6.2）。
/// 互不依赖的分支不在这张表里——它们的输出不进这次重跑的输入。
#[derive(Debug, Clone, Default)]
struct 上游成果 {
    /// 步骤名 → 上一次跑出来的输出文本。
    输出: BTreeMap<String, String>,
    /// 步骤名 → 上一次登记的产物标识。
    产物: BTreeMap<String, String>,
}

/// 一步是什么。
///
/// **写死在代码里，不查技能仓储**：这条流水线的三步是固定的
/// （`docs/kernel.md` §4.2 的 creation 技能表），
/// 查仓储的话测试就得先种技能，而那不是这条流水线要考的东西。
struct 步子 {
    /// 步骤名。与技能工作流里的名字逐字一致（`docs/kernel.md` §4.2）。
    名字: &'static str,
    /// 这一步调哪个通道。
    通道: &'static str,
    /// 输入模板：`{request}` 是用户原话，`{history}` 是前面几步的输出。
    输入模板: &'static str,
    /// 通道输出里哪个键是这一步的产物路径。
    产物键: &'static str,
    /// 产物的模态。
    模态: Modality,
    /// 这一步依赖哪几步（上游步骤名）。
    ///
    /// **依赖是显式的**：排在后面不等于依赖前面。没有依赖的两步可以并行，
    /// 也不该因为「碰巧排得靠后」就被作废（`docs/kernel.md` §2.6.2）。
    依赖: &'static [&'static str],
    /// 给不给幂等键。
    ///
    /// **第 3 步不给**：它要配音，重跑会再花一次钱。
    /// 恢复扫描遇到没有幂等键的「执行中」步骤会判成「要人工处理」，
    /// 而不是自动重跑再付一次钱（`docs/kernel.md` §2.6.3）。
    有幂等键: bool,
    /// 时限上限：通道声明的时限不能超过它。
    时限上限: Duration,
}

/// 三步流水线。
///
/// **名字与工具与 `docs/kernel.md` §4.2 的 creation 技能表逐字一致**——
/// 前端画时间线按名字认步骤，名字对不上就画错。
const 三步: [步子; 3] = [
    步子 {
        名字: "写母稿",
        通道: "draft.write",
        输入模板: "{request}",
        产物键: "路径",
        模态: Modality::Text,
        依赖: &[],
        有幂等键: true,
        时限上限: Duration::from_secs(5 * 60),
    },
    步子 {
        名字: "图文编译",
        通道: "aid.compile",
        输入模板: "{history}",
        产物键: "units",
        模态: Modality::Text,
        依赖: &["写母稿"],
        有幂等键: true,
        时限上限: Duration::from_secs(5 * 60),
    },
    步子 {
        名字: "成片",
        通道: "aiv.render",
        输入模板: "{history}",
        产物键: "片子",
        模态: Modality::Video,
        依赖: &["图文编译"],
        有幂等键: false,
        时限上限: Duration::from_secs(30 * 60),
    },
];

/// 计划版本：这套步骤与依赖是第几版。
///
/// **改步骤或改依赖就是新一版**：版本号往上涨，摘要也跟着变
/// （`docs/kernel.md` §2.6.2）。
///
/// **版本号是人写的**：摘要按内容算，步骤或依赖一改摘要就变；
/// 版本号不会自己涨——改了计划要把这里加一，摘要由用例钉着，
/// 改的时候得想清楚「这算不算新一版」。
///
/// **这一版涨到 2**：计划摘要认的不再只是步骤与依赖，
/// 还认通道、产物与对外标记——摘要要能说清「跑的是哪一套步骤」。
const 计划版本: i64 = 2;

/// 按策略自动批计划时，留下的批准人。
///
/// **写「产品策略」而不是「系统」**：批的是策略，不是哪台机器。
pub const 策略批准人: &str = "产品策略";

/// 按策略自动批计划时，留下的理由。
///
/// **理由要写全**：事后翻到这条记录，得知道当初为什么没人点头
/// （`docs/kernel.md` §2.6.4）。
pub const 策略批准理由: &str = "计划里的步骤都在本地做，没有对外副作用，按产品策略直接执行";

/// 这次要跑的计划：目标、三步、依赖、产物。
///
/// **计划是值对象，不落库**：它每次都从这三步重算一遍——
/// 计划是短期、可重算的东西，任务才是有恢复语义的那个
/// （`docs/kernel.md` §2.6.4）。落库的是「批的是哪一版」。
pub fn 本次计划() -> 计划 {
    计划::new(
        "写母稿 → 图文编译 → 成片",
        三步
            .iter()
            .map(|步| 计划步骤 {
                name: 步.名字.to_string(),
                depends_on: 步.依赖.iter().map(|名| 名.to_string()).collect(),
                channel: 步.通道.to_string(),
                artifact_key: 步.产物键.to_string(),
                // **三步都在本地做**：写母稿落文件、图文编译落目录、
                // 成片落片子，都没有发到外面去——不用人点头，
                // 按产品策略直接跑（`docs/kernel.md` §2.6.4）。
                external: false,
            })
            .collect(),
        计划版本,
    )
}

/// 这套计划的依赖表：步骤名 → 它依赖的上游。
fn 依赖表() -> 依赖表 {
    本次计划().依赖表()
}

/// 这套计划有哪几步（按执行的先后）。
fn 计划步骤名() -> Vec<&'static str> {
    三步.iter().map(|步| 步.名字).collect()
}

/// 创作编排：把三步跑起来，把状态与产物落库。
pub struct 创作服务<'a> {
    /// 仓储。
    仓储: &'a dyn 创作仓储组,
    /// 三条通道。
    通道: 通道组,
    /// 作品目录：`<实例根>/data/works/`。
    ///
    /// **从这儿读 `model.json` 算身份契约版本**——溯源要记它。
    作品目录: PathBuf,
    /// 三个引擎仓在哪儿：冻结执行上下文时要记下启动那一刻的提交号。
    引擎: 引擎路径,
    /// 模型适配器：溯源里的 `provider_id` / `model_id` 从它那儿取。
    模型: &'a dyn ModelAdapter,
    /// 再造一套仓储的工厂：并行分支的每一步线程各用自己那套。
    ///
    /// **线程借不走主服务的仓储**：端口 trait 没有 `Sync`，
    /// `&dyn` 借不进 `std::thread::scope`。所以仓储给一个**能反复调**的
    /// 工厂——每步线程现造一套（每套独占一条连接，SQLite 开着 WAL，
    /// 多条连接写得进同一个库）。
    再造仓储: &'a (dyn Fn() -> Result<Box<dyn 创作仓储组>, String> + Send + Sync),
}

impl<'a> 创作服务<'a> {
    /// 造一个创作服务。
    pub fn new(
        仓储: &'a dyn 创作仓储组,
        通道: 通道组,
        作品目录: PathBuf,
        引擎: 引擎路径,
        模型: &'a dyn ModelAdapter,
        再造仓储: &'a (dyn Fn() -> Result<Box<dyn 创作仓储组>, String> + Send + Sync),
    ) -> Self {
        Self {
            仓储,
            通道,
            作品目录,
            引擎,
            模型,
            再造仓储,
        }
    }

    /// 建一个创作任务，返回任务标识。
    ///
    /// **只建任务，不跑**：活儿在后台跑（后台线程由组合根起）。
    ///
    /// **建完就按策略批计划**：全在本地做的计划不用人点头，
    /// 平台自己批一笔（有对外步骤的计划才等人点头）
    /// （`docs/kernel.md` §2.6.4）。
    pub fn 建任务(&self, person_id: &str, 请求: &str) -> Result<String, 创作错误> {
        if person_id.trim().is_empty() {
            return Err(创作错误::任务("没说要给谁创作".to_string()));
        }
        if 请求.trim().is_empty() {
            return Err(创作错误::任务("创作请求是空的".to_string()));
        }
        let 任务标识 = format!("creation-{}", uuid::Uuid::new_v4());
        let mut 任务 = Task::new(person_id, 任务标识.clone(), "creation")
            .map_err(|错| 创作错误::任务(错.to_string()))?;
        任务.set_input(请求);
        self.仓储.任务仓储().save_task(&任务)?;

        // **按策略批**：计划里没有对外副作用的步骤，就不用人点头。
        // 批的那一笔要留痕——事后得说清当初为什么没人点头。
        let 计划 = 本次计划();
        if !计划.要人点头() {
            计划闸::new(self.仓储.任务仓储()).批准(
                &任务标识,
                &计划,
                策略批准人,
                策略批准理由,
            )?;
        }
        Ok(任务标识)
    }

    /// 批准这份计划：记一笔批准。
    ///
    /// **批的是眼下这一版**：摘要与版本号记在审批里，
    /// 计划改了对不上，得重新批（`docs/kernel.md` §2.6.4）。
    pub fn 批准计划(&self, 任务标识: &str, 谁: &str) -> Result<(), 创作错误> {
        let 计划 = 本次计划();
        计划闸::new(self.仓储.任务仓储()).批准(
            任务标识,
            &计划,
            谁,
            "人看过这份计划，点了头",
        )?;
        Ok(())
    }

    /// 驳回这份计划：记一笔驳回，任务落 `rejected`。
    ///
    /// **理由必填**：驳回不写理由，事后没人说得清为什么不做。
    pub fn 驳回计划(&self, 任务标识: &str, 谁: &str, 理由: &str) -> Result<(), 创作错误> {
        let 计划 = 本次计划();
        计划闸::new(self.仓储.任务仓储()).驳回(任务标识, &计划, 谁, 理由)?;
        Ok(())
    }

    /// 过闸门：跑之前核一遍批没批、还对不对得上。
    ///
    /// **按策略自动批的计划，计划改了就重新批一笔**：
    /// 策略说的就是「这类计划可以直接跑」——计划改了仍然是这类，
    /// 那就照策略再批一次，但得留痕，理由写明是重新批的。
    ///
    /// **要人点头的计划没有这条路**：核不过就是没批或者对不上，
    /// 原样把错抛出去，等人点头（`docs/kernel.md` §2.6.4）。
    fn 过闸门(&self, 任务标识: &str, 计划: &计划) -> Result<(), 创作错误> {
        let 闸 = 计划闸::new(self.仓储.任务仓储());
        match 闸.核批准(任务标识, 计划) {
            Ok(()) => Ok(()),
            Err(错) => {
                // **要人点头的计划没有自动批这条路**：原样把错抛出去，
                // 等人点头（`docs/kernel.md` §2.6.4）。
                if 计划.要人点头() {
                    return Err(错.into());
                }
                闸.批准(
                    任务标识,
                    计划,
                    策略批准人,
                    "计划改过了，按产品策略重新批",
                )?;
                Ok(())
            }
        }
    }

    /// 跑三步。
    ///
    /// 每一步都过 `docs/kernel.md` §2.9.1 的五道闸（权限、配额、确认、超时、审计）。
    /// 中间一步失败，任务落 `Failed`，后面的步骤不再跑。
    ///
    /// **接收者借到 `'a`**：通道在服务自己手里，步骤要从里面借出来用。
    /// 借多久就跟着服务多久——服务活着，通道就活着。
    pub fn 跑三步(
        &'a self,
        person_id: &str,
        任务标识: &str,
        请求: &str,
    ) -> Result<(), 创作错误> {
        // **闸门先过**：没批、或批的不是眼下这一版，就不跑
        // （`docs/kernel.md` §2.6.4）。
        // **不落失败**：任务没坏，它只是还没获准——
        // 停在「处理中」等人点头，失败是另一回事。
        self.过闸门(任务标识, &本次计划())?;

        let mut 任务 = self.载任务(任务标识)?;
        推到运行中(&mut 任务)?;
        self.仓储.任务仓储().save_task(&任务)?;

        // **装不上人格就把任务落失败**：不许让任务停在「运行中」，
        // 界面上看着像还在跑，其实早就没戏了。
        let 人格 = match self.装人格(person_id) {
            Ok(人格) => 人格,
            Err(错) => {
                self.落失败(任务标识, &错.to_string())?;
                return Err(错);
            }
        };
        let 上下文 = match self.造执行上下文(person_id, 任务标识, 请求, &人格) {
            Ok(上下文) => 上下文,
            Err(错) => {
                self.落失败(任务标识, &错.to_string())?;
                return Err(错);
            }
        };
        if let Err(错) = self.冻快照(person_id, 任务标识, &上下文, &人格) {
            self.落失败(任务标识, &错.to_string())?;
            return Err(错);
        }

        // **依赖写错的计划连第一步都不起**：上游不在、依赖成环，
        // 跑到一半才会卡住的计划，上来就验出来（`docs/kernel.md` §2.6.2）。
        验证依赖(&依赖表()).map_err(|错| 创作错误::任务(错.to_string()))?;

        // **三步的行先一次性建好**：失败路径上，后面的那一步还是
        // `pending`——跑到才建的话，没跑的那一步压根没有行可看。
        let 行 = self.建步骤行(任务标识, &计划步骤名(), 0, &上下文, &[])?;

        self.跑步骤段(任务标识, &人格, &上下文, &行, &上游成果::default())
    }

    /// 重跑某一步，以及**依赖它**的那些步。
    ///
    /// **范围按依赖图算，不按位置**：跑的是这一步加上往下走到底的那些步；
    /// 它的上游不重跑——上游的产物还是上一次那件，拿来做这次的输入
    /// （`docs/kernel.md` §2.6.2）。
    ///
    /// **追加行，不改旧行**：重跑第 3 步，`task_steps` 里就有两行「成片」
    /// ——旧的那行留着（它是上一次的事实），`seq` 更大的那行是这次的，
    /// 尝试号也大一号（`docs/kernel.md` §2.6.2）。
    ///
    /// **三件事一起做**（缺一件就有一处说假话）：
    ///
    /// 1. **旧版先归档**：重跑会把同一路径上的文件改写，
    ///    不归档的话旧产物的路径会指向新内容。
    /// 2. **后继的行标成已失效**：它们的输入换过了，那几版的结果不算数。
    /// 3. **新行按尝试号排**：同一个步骤的第 N 次是新的一行。
    pub fn 重跑步骤(
        &'a self,
        person_id: &str,
        任务标识: &str,
        步序: i64,
    ) -> Result<(), 创作错误> {
        校重跑请求(任务标识, 步序).map_err(创作错误::任务)?;
        let 步序 = 步序 as usize;

        // **闸门先过**：重跑跑的还是这份计划，
        // 计划改过了旧的那笔批就不算数（`docs/kernel.md` §2.6.4）。
        self.过闸门(任务标识, &本次计划())?;

        let mut 任务 = self.载任务(任务标识)?;
        推到运行中(&mut 任务)?;
        self.仓储.任务仓储().save_task(&任务)?;

        let 请求 = 任务.input.clone().unwrap_or_default();
        let 人格 = match self.装人格(person_id) {
            Ok(人格) => 人格,
            Err(错) => {
                self.落失败(任务标识, &错.to_string())?;
                return Err(错);
            }
        };
        let 上下文 = match self.造执行上下文(person_id, 任务标识, &请求, &人格) {
            Ok(上下文) => 上下文,
            Err(错) => {
                self.落失败(任务标识, &错.to_string())?;
                return Err(错);
            }
        };
        // **重跑不改快照**：库里已有就什么都不做（`docs/kernel.md` §7.3.1）。
        // 这次的输入是哪几件产物，由产物的父产物链表达。
        if let Err(错) = self.冻快照(person_id, 任务标识, &上下文, &人格) {
            self.落失败(任务标识, &错.to_string())?;
            return Err(错);
        }

        // 前面的步骤不重跑：拿它们上一次跑出来的输出当这次的输入。
        let 旧行 = self.仓储.任务仓储().list_steps(任务标识)?;

        // **这次要重跑哪几步，按依赖图算**：这一步，加上**依赖它**的那些步
        // （往下走到底）。排在后面但跟这一步没有依赖关系的，
        // 它的输入没换，不该跟着重跑（`docs/kernel.md` §2.6.2）。
        let 起点名 = 三步
            .get(步序)
            .map(|步| 步.名字)
            .ok_or_else(|| 创作错误::任务(format!("没有第 {} 步", 步序 + 1)))?;
        let 要重跑 = 要重跑的步骤(步序);
        let 上游 = 要重跑步骤的上游(步序);

        // **旧版先归档**：这次要跑的那几步，上一次留下的文件会被改写。
        // 归档之后旧产物指向的还是它自己的内容。
        self.归档旧版产物(person_id, 任务标识, &要重跑, &旧行)?;

        // **输入换过了，后继的结果就不算了**：依赖这一步的那几步的
        // 既有行标成「已失效」——它们说的是上一次的事。
        self.失效后继行(起点名, &旧行)?;

        // **上游的成果按步骤名对号**：重跑范围按依赖图算，上游是哪几步、
        // 各拿哪件产物，名字说得清，位置说不清（`docs/kernel.md` §2.6.2）。
        // 互不依赖的分支不在这张表里——它们的输出不进这次重跑的输入。
        let mut 成果 = 上游成果::default();
        for 名 in 上游 {
            let 序号 = 三步
                .iter()
                .position(|步| 步.名字 == 名)
                .ok_or_else(|| 创作错误::任务(format!("不知道这一步是什么：{名}")))?;
            let 前一步 = &三步[序号];
            let Some(前一行) = 最近一次完成的行(&旧行, 前一步.名字) else {
                return Err(创作错误::任务(format!(
                    "第 {} 步（{}）没有跑完的记录，重跑它得先把它跑完",
                    序号 + 1,
                    前一步.名字
                )));
            };
            成果
                .输出
                .insert(前一步.名字.to_string(), 前一行.output.clone().unwrap_or_default());
            // **产物要指到那一步真正登记的那一件**：重跑的是后面的步骤，
            // 前面那步不重跑——它的产物还是上一次那件。
            if let Some(产物) = self.查步骤产物(person_id, 任务标识, &前一行.step_id) {
                成果.产物.insert(前一步.名字.to_string(), 产物);
            }
        }

        // 这次的行接着往下排。
        let 起始seq = 旧行.iter().map(|行| 行.seq).max().unwrap_or(-1) + 1;
        let 行 = self.建步骤行(任务标识, &要重跑, 起始seq, &上下文, &旧行)?;
        self.跑步骤段(任务标识, &人格, &上下文, &行, &成果)
    }

    /// 把后继步骤的既有行标成「已失效」。
    ///
    /// **后继按依赖图算，不按位置**：重跑换掉的是**依赖它**那几步的输入，
    /// 那些结果说的是上一次的事，不该再被当成这次的事实
    /// （`docs/kernel.md` §2.6.2）。排在后面但没有依赖关系的步骤不受影响——
    /// 它的输入没换。
    ///
    /// 被重跑的那一步自己不算失效——它是**又试了一次**，
    /// 旧行是上一次尝试的事实，由尝试号区分（`docs/kernel.md` §2.6.2）。
    ///
    /// **只作废做完了的那几行**：失败与待执行的行本来就没有结果，
    /// 没什么可作废的——它们留着「上次没做成」这个事实。
    fn 失效后继行(&self, 起点: &str, 旧行: &[TaskStep]) -> Result<(), 创作错误> {
        // **起点自己不算失效**：后继是「依赖它」的那些步。
        let 后继 = 后继闭包(&依赖表(), 起点);
        for 行 in 旧行 {
            if !后继.iter().any(|名字| 名字 == &行.name) {
                continue;
            }
            if 行.status != StepStatus::Completed {
                continue;
            }
            let mut 行 = 行.clone();
            行.invalidate().map_err(|错| 创作错误::任务(错.to_string()))?;
            self.仓储.任务仓储().save_step(&行)?;
        }
        Ok(())
    }

    /// 归档这次要重跑的那几步的旧产物。
    ///
    /// **为什么必须归档**：重跑把同一路径上的文件改写了。不归档的话，
    /// 旧产物记录里的路径指向的是新内容——记录说的是那一版，
    /// 文件是另一版，溯源就成了假话（`docs/kernel.md` §7.5）。
    ///
    /// 归档是**复制**，不是挪走：工作区里那份还得给这次的运行用
    /// （第 2 步读的是母稿树，第 3 步读的是内容单元目录）。
    fn 归档旧版产物(
        &self,
        person_id: &str,
        任务标识: &str,
        要重跑: &[&str],
        旧行: &[TaskStep],
    ) -> Result<(), 创作错误> {
        for 名 in 要重跑 {
            let Some(行) = 当前行(旧行, 名) else {
                continue;
            };
            let Some(产物) = self.查步骤产物对象(person_id, 任务标识, &行.step_id) else {
                continue;
            };
            self.归档产物文件(&产物)?;
        }
        Ok(())
    }

    /// 把一件产物的文件复制进版本目录，并把产物记录指过去。
    ///
    /// **文件不在就没什么可留存的**：产物登记时核过文件在不在，
    /// 不在了说明工作区被清过，这时记一条「留过档」的假账更糟。
    fn 归档产物文件(&self, 产物: &Artifact) -> Result<(), 创作错误> {
        let 原路径 = PathBuf::from(&产物.path);
        if !原路径.exists() {
            return Ok(());
        }

        let 版本目录 = 版本目录(&self.作品目录, &产物.artifact_id);
        std::fs::create_dir_all(&版本目录)
            .map_err(|错| 创作错误::仓储(format!("版本目录建不出来：{错}")))?;

        let 文件名 = 原路径
            .file_name()
            .map(|名| 名.to_string_lossy().to_string())
            .unwrap_or_else(|| 产物.artifact_id.clone());
        let 目标 = 版本目录.join(文件名);

        // **已经归档过的不再拷一遍**：源与目标是同一个文件时
        // 拷贝会报错（同一个文件不能拷到自己身上）。
        if 原路径 == 目标 {
            return Ok(());
        }

        复制文件或目录(&原路径, &目标)
            .map_err(|错| 创作错误::仓储(format!("旧版产物归档失败：{错}")))?;

        // **产物记录改指归档那份**：摘要没变（复制的是同一份内容），
        // 位置变了——旧版从此有了一个不会被改写的位置。
        let mut 归档件 = 产物.clone();
        归档件.path = 目标.to_string_lossy().to_string();
        self.仓储.产物仓储().save_artifact(&归档件)?;
        Ok(())
    }

    /// 读任务。
    fn 载任务(&self, 任务标识: &str) -> Result<Task, 创作错误> {
        self.仓储
            .任务仓储()
            .load_task(任务标识)
            .map_err(|错| 创作错误::仓储(错.to_string()))?
            .ok_or_else(|| 创作错误::任务(format!("找不到这个任务：{任务标识}")))
    }

    /// 装生效人格。
    ///
    /// **取不到生效的人格版本就报错**：不许拿空人格往下跑——
    /// 溯源要求 `persona_release_id` 非空，空人格的产物溯源是假的。
    fn 装人格(&self, person_id: &str) -> Result<PersonaRuntimeContext, 创作错误> {
        let 运行时 = PersonaRuntime::new(self.仓储.人格仓储());
        运行时.load_active(person_id, "creation").map_err(|错| {
            创作错误::任务(format!(
                "这个人还没有生效的人格版本（person_id={person_id}），先在人格页发布一版再创作：{err}",
                err = 错
            ))
        })
    }

    /// 造执行上下文。
    ///
    /// **溯源要的四项一个都不能空**：人格版本、供应方、模型标识、
    /// 提示模板版本——留空的话产物登记那一步必然失败。
    fn 造执行上下文(
        &self,
        person_id: &str,
        任务标识: &str,
        请求: &str,
        人格: &PersonaRuntimeContext,
    ) -> Result<ExecutionRequest, 创作错误> {
        let model_id = self
            .模型
            .models()
            .into_iter()
            .find(|模型| 模型.modalities.contains(&Modality::Text))
            .map(|模型| 模型.model_id)
            .ok_or_else(|| {
                创作错误::任务(format!(
                    "模型供应方 {} 没有支持文本的模型，创作流水线走不下去",
                    self.模型.provider_id()
                ))
            })?;
        Ok(ExecutionRequest {
            person_id: person_id.to_string(),
            task_id: 任务标识.to_string(),
            task_type: "creation".to_string(),
            user_request: 请求.to_string(),
            persona_release_id: Some(人格.persona_release_id.clone()),
            knowledge_snapshot_id: String::new(),
            prompt_template_version: "creation-v1".to_string(),
            provider_id: self.模型.provider_id().to_string(),
            model_id,
            model_version: None,
            parameters: Default::default(),
            memory_selection: Vec::new(),
            knowledge_scope: Vec::new(),
            memory_context: Vec::new(),
            skill_versions: vec![SkillVersionRef {
                skill_id: "creation".to_string(),
                version: "1".to_string(),
            }],
            tool_versions: Vec::new(),
            privacy_policy_version: "privacy-v1".to_string(),
            content_ir_id: None,
            plan_override: None,
        })
    }

    /// 冻结这条任务的执行上下文（`docs/kernel.md` §7.3.1）。
    ///
    /// **库里已有就什么都不做**：快照只写一次，重跑不改它——
    /// 重跑这次的输入是哪几件产物，由产物的 `parent_artifact_id`
    /// 与 `source_step_id` 表达（§7.5）。
    ///
    /// **知识快照要真冻**：快照里的 `knowledge_snapshot_id` 不许为空，
    /// 记的是启动那一刻知识库里有哪些条目——创作这一步流水线眼下不检索知识，
    /// 但「这条任务是在什么条件下启动的」得答得上来。
    fn 冻快照(
        &self,
        person_id: &str,
        任务标识: &str,
        上下文: &ExecutionRequest,
        人格: &PersonaRuntimeContext,
    ) -> Result<(), 创作错误> {
        if self.仓储.任务仓储().load_context(任务标识)?.is_some() {
            return Ok(());
        }
        let 知识快照 = self.冻知识快照(person_id)?;
        let 计划 = 本次计划();
        let snapshot = TaskContextSnapshot {
            task_id: 任务标识.to_string(),
            persona_release_id: 人格.persona_release_id.clone(),
            knowledge_snapshot_id: 知识快照,
            memory_selection: 上下文.memory_selection.clone(),
            skill_versions: 上下文.skill_versions.clone(),
            prompt_template_version: 上下文.prompt_template_version.clone(),
            provider_id: 上下文.provider_id.clone(),
            model_id: 上下文.model_id.clone(),
            model_version: 上下文.model_version.clone(),
            model_parameters: 上下文.parameters.clone(),
            tool_versions: 上下文.tool_versions.clone(),
            privacy_policy_version: 上下文.privacy_policy_version.clone(),
            content_ir_id: 上下文.content_ir_id.clone(),
            engine_commits: 冻引擎提交(&self.引擎),
            identity_bundle_digest: 身份契约版本(&self.作品目录),
            rewrite_reason: None,
            // **计划与输入也冻住**：任务跑的是哪一版计划、哪份输入，
            // 事后得答得上来（`docs/kernel.md` §2.6.2、§7.3.1）。
            // **摘要取自计划本身**：别处自己拼一份，两边会算出不一样的值。
            plan_version: 计划.version,
            plan_digest: 计划.digest,
            input_digest: vp_common::文本摘要(&上下文.user_request),
            created_at: chrono::Utc::now(),
        };
        snapshot
            .validate()
            .map_err(|错| 创作错误::仓储(错.to_string()))?;
        self.仓储.任务仓储().save_context(&snapshot)?;
        Ok(())
    }

    /// 冻一份知识快照：启动那一刻这个人的知识库里有哪些条目。
    fn 冻知识快照(&self, person_id: &str) -> Result<String, 创作错误> {
        let 条目 = self
            .仓储
            .知识仓储()
            .list_items(person_id, &KnowledgeFilter::new())?;
        let 标识 = format!("ks-{}", uuid::Uuid::new_v4());
        let 快照 = KnowledgeSnapshot::new(
            标识.clone(),
            person_id,
            条目.into_iter().map(|项| 项.knowledge_id).collect(),
        )
        .map_err(|错| 创作错误::仓储(错.to_string()))?;
        self.仓储.知识仓储().save_snapshot(&快照)?;
        Ok(标识)
    }

    /// 建一批行，`seq` 从 `起始seq` 开始排。
    ///
    /// **要建哪几步由调用方说了算**：第一次跑是全部三步，
    /// 重跑是「这一步加上依赖它的那几步」——由依赖图算，不按位置
    /// （`docs/kernel.md` §2.6.2）。
    ///
    /// **尝试号按步骤名算**：同一个步骤的下一次尝试 = 它历史上的最大尝试号 + 1。
    /// 第一次跑的时候没有旧行，尝试号就是 1。
    fn 建步骤行(
        &self,
        任务标识: &str,
        要建的步骤: &[&str],
        起始seq: i64,
        上下文: &ExecutionRequest,
        旧行: &[TaskStep],
    ) -> Result<Vec<TaskStep>, 创作错误> {
        let mut 行 = Vec::new();
        for (偏移, 名) in 要建的步骤.iter().enumerate() {
            let 步 = 三步
                .iter()
                .find(|步| 步.名字 == *名)
                .ok_or_else(|| 创作错误::任务(format!("不知道这一步是什么：{名}")))?;
            let seq = 起始seq + 偏移 as i64;
            let mut 步行 = TaskStep::new(任务标识, format!("{任务标识}-s{seq}"), seq, 步.名字)
                .map_err(|错| 创作错误::任务(错.to_string()))?;
            步行.set_attempt(下一次尝试号(旧行, 步.名字));
            // **依赖写进行里**：这一步依赖哪几步，库里的行得说得清——
            // 「重跑一步要作废哪些」是照着依赖图算的（§2.6.2）。
            步行.set_depends_on(步.依赖.iter().map(|名| 名.to_string()).collect());
            步行.set_tool(步.通道);
            步行.input_template = Some(步.输入模板.to_string());
            if 步.有幂等键 {
                // **幂等键是「同一个请求写的是同一个文件」**：
                // 用请求的内容摘要，同一个请求重跑得到同一个键。
                // 第 3 步不给——它要配音，重跑要再花一次钱。
                步行.set_idempotency_key(format!(
                    "creation:{}",
                    vp_common::文本摘要(&上下文.user_request)
                ));
            }
            self.仓储.任务仓储().save_step(&步行)?;
            行.push(步行);
        }
        Ok(行)
    }

    /// 跑一批步骤：**按依赖图调度，不按位置**。
    ///
    /// `行` 是这次要跑的行（都还没跑）；`上游` 是跑之前就已经有的上游成果
    /// ——重跑时前面几步的输出与产物，按步骤名对号。
    ///
    /// **依赖满足了就跑，互不依赖的一波同时跑**（`docs/kernel.md` §2.6.2）：
    /// 每一波取「依赖全部完成」的那些步骤，各开一个线程、各用自己的仓储；
    /// 这一步的输入是**它的上游闭包**的输出，不是「排在它前面的所有步骤」
    /// ——没依赖的分支的输出不进它的输入。
    ///
    /// **一步失败只挡依赖它的那些步**：失败分支的后继等不到上游，
    /// 留在待执行；别的分支照跑。全部步骤到终态，任务才落 `completed`；
    /// 有分支失败就落 `failed`，错误里说清哪几步没跑起来。
    fn 跑步骤段(
        &'a self,
        任务标识: &str,
        人格: &PersonaRuntimeContext,
        上下文: &ExecutionRequest,
        行: &[TaskStep],
        上游: &上游成果,
    ) -> Result<(), 创作错误> {
        let 提示 = system_prompt(人格);

        // **调度只认行里的依赖**：行是库里的事实，依赖表从行上收出来。
        // 重跑批次里没有上游的行是正常的——上游不重跑，成果按名对号进来。
        let 依赖: 依赖表 = 行
            .iter()
            .map(|行| (行.name.clone(), 行.depends_on.clone()))
            .collect();

        // 输出与产物按步骤名对号：上游成果先铺底，这一波跑完的接着放。
        let mut 输出表: BTreeMap<String, String> = 上游.输出.clone();
        let mut 产物表: BTreeMap<String, String> = 上游.产物.clone();
        // 每行的状态本地镜像：线程落库自己的那行，调度看这份镜像。
        let mut 状态: Vec<StepStatus> = 行.iter().map(|行| 行.status).collect();
        let mut 失败们: Vec<(usize, 创作错误)> = Vec::new();

        loop {
            let 待跑: Vec<String> = 行
                .iter()
                .zip(&状态)
                .filter(|(_, 状态)| **状态 == StepStatus::Pending)
                .map(|(行, _)| 行.name.clone())
                .collect();
            if 待跑.is_empty() {
                break;
            }
            let 已完成: Vec<String> = 输出表.keys().cloned().collect();
            let 就绪 = 就绪步骤(&依赖, &待跑, &已完成);
            if 就绪.is_empty() {
                // 失败挡住了后继：这是预期——错误在下面一起报。
                if !失败们.is_empty() {
                    break;
                }
                // 没有失败还有步骤等不到上游：依赖图有问题
                // （入口的 `验证依赖` 没拦住的环）。当场停，别把任务挂死。
                let 原因 = format!("这些步骤等不到它们的上游：{}", 待跑.join("、"));
                self.落失败(任务标识, &原因)?;
                return Err(创作错误::任务(原因));
            }

            // **这一波要跑的东西 spawn 之前全部备好**：每步的输入、历史、
            // 父产物、通道与它自己那套仓储——线程之间不共享任何可变状态。
            let mut 波: Vec<波包> = Vec::new();
            for 就结名 in &就绪 {
                let 第几 = 行
                    .iter()
                    .position(|行| &行.name == 就结名)
                    .ok_or_else(|| 创作错误::任务(format!("就绪的步骤不在这一批里：{就结名}")))?;
                let 步行 = &行[第几];
                let 步 = 三步
                    .iter()
                    .find(|步| 步.名字 == 步行.name)
                    .ok_or_else(|| 创作错误::任务(format!("不知道这一步是什么：{}", 步行.name)))?;

                // 输入按模板来：`{request}` 是用户原话，其余是**上游闭包**的输出。
                // **按计划顺序拼**，不用闭包的回溯顺序——同一条链拼出来的输入
                // 跟串行那时候逐字一样。
                // **直接按闭包名查表**：上游可能在这一批里（这次也重跑），
                // 也可能只在上游成果里（上次跑的、这次不重跑）——批次里没有
                // 上游的行是常态，按批次行过滤会把它们漏掉。
                let 闭包 = 上游闭包(&依赖, 就结名);
                let 按计划序 = |名: &str| {
                    三步.iter()
                        .position(|步| 步.名字 == 名)
                        .unwrap_or(usize::MAX)
                };
                let mut 闭包名: Vec<&String> = 闭包.iter().collect();
                闭包名.sort_by_key(|名| 按计划序(名));
                let 输入 = if 步.输入模板 == "{request}" {
                    上下文.user_request.clone()
                } else {
                    闭包名
                        .iter()
                        .filter_map(|名| 输出表.get(*名))
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                let 历史: Vec<String> = 闭包名
                    .iter()
                    .filter_map(|名| 输出表.get(*名))
                    .cloned()
                    .collect();
                // **父产物 = 上游闭包里（按计划顺序）最后登记了产物的那件**：
                // 同一条链上就是紧挨着的前一步那件（跟串行那时候一致）。
                let 父产物 = 闭包名
                    .iter()
                    .filter_map(|名| 产物表.get(*名))
                    .next_back()
                    .cloned();

                // 每步线程现造一套仓储：端口 trait 没有 `Sync`，主服务的
                // 那套借不进去；SQLite 开着 WAL，多条连接写得进同一个库。
                let 仓储 = (self.再造仓储)()
                    .map_err(|错| 创作错误::任务(format!("这一步造不出自己的仓储：{错}")))?;
                波.push((第几, 步行.clone(), 步, 输入, 历史, 父产物, 仓储));
            }

            // **这一波同时跑**：互不依赖的步骤各占一个线程。
            // join 顺序与波包顺序一致，线程 panic 也能归到是哪一步。
            //
            // **spawn 只借 `Sync` 的东西**：通道的 `Arc` 与作品目录先取成
            // 本地量——`&创作服务` 里有仓储（没有 `Sync`），整个 `&self`
            // 借不进线程。
            let 波第几们: Vec<usize> = 波.iter().map(|(第几, ..)| *第几).collect();
            let 母稿通道 = Arc::clone(&self.通道.母稿);
            let 图文通道 = Arc::clone(&self.通道.图文);
            let 成片通道 = Arc::clone(&self.通道.成片);
            let 目录 = &self.作品目录;
            // `&str` 是 Copy 的：spawn 的 move 闭包抄走引用本身，不动那串提示。
            let 提示面: &str = 提示.as_str();
            let 结果们: Vec<(usize, Option<单步成果>, Option<String>)> =
                std::thread::scope(|一线程| {
                    let 把手: Vec<_> = 波
                        .into_iter()
                        .map(|(第几, 步行, 步, 输入, 历史, 父产物, 仓储)| {
                            let 通道: Arc<dyn 执行通道> = match 步.通道 {
                                "draft.write" => Arc::clone(&母稿通道),
                                "aid.compile" => Arc::clone(&图文通道),
                                _ => Arc::clone(&成片通道),
                            };
                            一线程.spawn(move || {
                                (
                                    第几,
                                    跑一步(
                                        仓储.as_ref(),
                                        通道.as_ref(),
                                        步,
                                        &步行,
                                        &输入,
                                        &历史,
                                        提示面,
                                        人格,
                                        上下文,
                                        目录,
                                        父产物.as_deref(),
                                    ),
                                )
                            })
                        })
                        .collect();
                    把手
                        .into_iter()
                        .zip(&波第几们)
                        .map(|(把手, 第几)| match 把手.join() {
                            Ok((返回的第几, 成果)) => (返回的第几, Some(成果), None),
                            Err(炸) => {
                                // 线程自己挂了（panic）也是这一步没做成——
                                // 说一句人话，别把 panic 的字面量甩给用户。
                                (
                                    *第几,
                                    None,
                                    Some(format!("这一步的线程挂了：{炸:?}")),
                                )
                            }
                        })
                        .collect()
                });

            for (第几, 成果, 炸) in 结果们 {
                let 名 = 行[第几].name.clone();
                match (成果, 炸) {
                    (Some(Ok((输出, 产物))), _) => {
                        状态[第几] = StepStatus::Completed;
                        输出表.insert(名, 输出);
                        if let Some(产物) = 产物 {
                            产物表.insert(行[第几].name.clone(), 产物);
                        }
                    }
                    (Some(Err(错)), _) => {
                        状态[第几] = StepStatus::Failed;
                        失败们.push((第几, 错));
                    }
                    (None, Some(话)) => {
                        // 线程 panic：那行还停在 `running`，把它落成 failed——
                        // 不然这一行永远停在「执行中」，恢复也认不出它。
                        let mut 当前 = 行[第几].clone();
                        let _ = 当前.fail(话.clone());
                        let _ = self.仓储.任务仓储().save_step(&当前);
                        状态[第几] = StepStatus::Failed;
                        失败们.push((第几, 创作错误::步骤 {
                            步序: 行[第几].seq,
                            原因: 话,
                        }));
                    }
                    (None, None) => unreachable!("join 的结果必有其一"),
                }
            }
        }

        if !失败们.is_empty() {
            // **失败按计划顺序报第一个**（跟串行那时候的错误口径一致），
            // 全部原因进任务；被挡住的步骤说清是谁挡的。
            失败们.sort_by_key(|(第几, _)| *第几);
            let 没跑: Vec<&str> = 行
                .iter()
                .zip(&状态)
                .filter(|(_, 状态)| **状态 == StepStatus::Pending)
                .map(|(行, _)| 行.name.as_str())
                .collect();
            let mut 原因 = 失败们
                .iter()
                .map(|(_, 错)| 错.to_string())
                .collect::<Vec<_>>()
                .join("；");
            if !没跑.is_empty() {
                原因.push_str(&format!("（{} 的上游失败了，这几步没跑）", 没跑.join("、")));
            }
            self.落失败(任务标识, &原因)?;
            let (_, 第一个) = 失败们.swap_remove(0);
            return Err(第一个);
        }

        // 全部步骤到终态：任务才落 `completed`。

        self.落完成(任务标识)
    }

    /// 把任务落成失败。
    fn 落失败(&self, 任务标识: &str, 原因: &str) -> Result<(), 创作错误> {
        let mut 任务 = self.载任务(任务标识)?;
        任务.record_error(原因);
        // 已经在 `failed` 上就不用再转一次。
        if 任务.status != TaskStatus::Failed {
            任务
                .transition_to(TaskStatus::Failed)
                .map_err(|错| 创作错误::任务(错.to_string()))?;
        }
        self.仓储.任务仓储().save_task(&任务)?;
        Ok(())
    }

    /// 把任务落成完成。
    fn 落完成(&self, 任务标识: &str) -> Result<(), 创作错误> {
        let mut 任务 = self.载任务(任务标识)?;
        if 任务.status == TaskStatus::Completed {
            return Ok(());
        }
        任务
            .transition_to(TaskStatus::Completed)
            .map_err(|错| 创作错误::任务(错.to_string()))?;
        self.仓储.任务仓储().save_task(&任务)?;
        Ok(())
    }

    /// 查某一步登记的产物标识。
    ///
    /// **按来源步骤查，不按名字猜**：一条任务重跑过之后同名的步骤有好几行，
    /// 每一次跑出来的是不同的产物。
    fn 查步骤产物(&self, person_id: &str, 任务标识: &str, 步骤标识: &str) -> Option<String> {
        self.查步骤产物对象(person_id, 任务标识, 步骤标识)
            .map(|产物| 产物.artifact_id)
    }

    /// 查某一步登记的那件产物本身。
    ///
    /// **按来源步骤查**：产物只记来源步骤，不记步骤名——
    /// 同名的步骤重跑过之后有好几行，光看名字认不出是哪一次跑出来的那件。
    fn 查步骤产物对象(
        &self,
        person_id: &str,
        任务标识: &str,
        步骤标识: &str,
    ) -> Option<Artifact> {
        self.仓储
            .产物仓储()
            .list_artifacts(person_id, Some(任务标识))
            .ok()?
            .into_iter()
            .find(|产物| 产物.source_step_id.as_deref() == Some(步骤标识))
    }
}

/// 单步线程跑完拿回来的东西：输出文本与登记的产物标识。
type 单步成果 = Result<(String, Option<String>), 创作错误>;

/// 一波里一步要跑的全部东西。
///
/// **spawn 之前备齐**：行、步骤元数据、输入、历史、父产物、通道与
/// 它自己那套仓储——线程之间不共享任何可变状态。
type 波包<'a> = (
    usize,
    TaskStep,
    &'a 步子,
    String,
    Vec<String>,
    Option<String>,
    Box<dyn 创作仓储组>,
);

/// 在自己的线程里跑一步：过五道闸、调通道、核产物、落库、登产物。
///
/// **仓储是这一步自己那套**：并行分支的每步线程各开一条连接，
/// 线程之间不共享任何可变状态（`docs/kernel.md` §2.6.2）。
///
/// 失败时这一步的行落 `failed` 再把错带回去——落库用的也是这一步
/// 自己的仓储，跟成功那条路对称。任务的大账（`failed`/`completed`）
/// 由调度那一波收完之后再算：别的分支可能还在跑。
#[allow(clippy::too_many_arguments)]
fn 跑一步(
    仓储: &dyn 创作仓储组,
    通道: &dyn 执行通道,
    步: &步子,
    步行: &TaskStep,
    输入: &str,
    历史: &[String],
    提示: &str,
    人格: &PersonaRuntimeContext,
    上下文: &ExecutionRequest,
    作品目录: &Path,
    父产物: Option<&str>,
) -> 单步成果 {
    let 步序 = 步行.seq;

    // 那一步的行改成 `running`。
    let mut 当前 = 步行.clone();
    当前
        .start()
        .map_err(|错| 创作错误::步骤 { 步序, 原因: 错.to_string() })?;
    当前.payload = Some(步行.input_template.clone().unwrap_or_default());
    仓储.任务仓储().save_step(&当前)?;

    let 工具 = 执行器工具::借用(通道)
        .with_registry(仓储.工具仓储())
        .with_skills(仓储.技能仓储())
        .with_audit(仓储.审计仓储())
        .with_timeout_cap(步.时限上限);

    let 工具上下文 = ToolContext {
        request: 上下文,
        persona: 人格,
        history: 历史,
        claim_refs: &[],
        system_prompt: 提示,
    };

    // **先核产物，核过了这一步才算成功**（`docs/kernel.md` §2.9.1）：
    // 通道说「成了」只是它自己说，磁盘上得真有那件东西。
    // 核不过与通道报错走同一条路——这一步落 `failed`。
    let 跑出来 = match 工具.invoke(输入, &工具上下文) {
        Ok(结果) => 核产物(步序, 步, &结果.output, 作品目录)
            .map(|清单| (结果.output, 清单)),
        Err(错) => Err(创作错误::步骤 {
            步序,
            原因: 错.to_string(),
        }),
    };

    match 跑出来 {
        Ok((输出, 清单)) => {
            当前
                .complete(输出.clone())
                .map_err(|错| 创作错误::步骤 { 步序, 原因: 错.to_string() })?;
            仓储.任务仓储().save_step(&当前)?;
            let 产物 = 登记产物(
                仓储.产物仓储(),
                作品目录,
                &上下文.person_id,
                &步行.task_id,
                &当前.step_id,
                当前.attempt,
                步,
                人格,
                上下文,
                清单,
                父产物,
            )?;
            Ok((输出, 产物))
        }
        Err(错) => {
            当前
                .fail(错.to_string())
                .map_err(|错| 创作错误::步骤 { 步序, 原因: 错.to_string() })?;
            仓储.任务仓储().save_step(&当前)?;
            Err(错)
        }
    }
}

/// 把核过的产物登记进去，并写一份溯源。返回新产物的标识。
///
/// **登记的是核过的那件**（[`核产物`]）：路径在磁盘上真有、
/// 摘要已经算好。登记一个指向空处的产物是骗人。
///
/// **是自由函数不是方法**：并行分支的每一步线程用自己的那套仓储调它，
/// 不借主服务的 `&self`（端口 trait 没有 `Sync`，借不进线程）。
#[allow(clippy::too_many_arguments)]
fn 登记产物(
    产物仓储: &dyn ArtifactRepository,
    作品目录: &Path,
    person_id: &str,
    任务标识: &str,
    步骤标识: &str,
    尝试: i64,
    步: &步子,
    人格: &PersonaRuntimeContext,
    上下文: &ExecutionRequest,
    清单: 产物清单,
    父产物: Option<&str>,
) -> Result<Option<String>, 创作错误> {
    let 产物标识 = format!("artifact-{}", uuid::Uuid::new_v4());
    let mut 产物 = Artifact::new(
        person_id,
        产物标识.clone(),
        步.模态,
        清单.路径.to_string_lossy(),
    )
    .map_err(|错| 创作错误::仓储(错.to_string()))?;
    // **产物要挂在任务上**：不填的话「按任务查产物」查出来是空的。
    产物.task_id = Some(任务标识.to_string());
    产物.title = Some(步.名字.to_string());
    // **类型要按文件说**：产物是文件，文件类型就写在扩展名里。
    // 不写的话界面分不出正文与二进制——母稿是 Markdown，
    // 抽屉里就只能给一个下载链接，正文一个字也看不见
    // （`docs/ui.md` §5.6「正文 / 播放 / 导出」）。
    产物.mime_type = Some(产物类型(&清单.路径));
    // **来源步骤与父产物**：事后要答得出「这件是哪一步做的、
    // 它是从哪件来的」。只挂任务不够——重跑之后同名的步骤有好几行。
    产物.source_step_id = Some(步骤标识.to_string());
    产物.parent_artifact_id = 父产物.map(str::to_string);
    // **版本号 = 产出它的那次尝试**：重跑出来的是新的一件，
    // 旧的那件留着（`docs/kernel.md` §7.5）。
    产物.set_version(尝试);
    // **摘要与大小是核出来的，不是通道说的**：通道报路径，平台自己算。
    产物.record_digest(&清单.sha256, 清单.大小);
    产物仓储.save_artifact(&产物)?;

    let 溯源 = Provenance {
        artifact_id: 产物标识.clone(),
        persona_release_id: Some(人格.persona_release_id.clone()),
        knowledge_snapshot_id: None,
        memory_selection: None,
        skill_version_id: Some("creation@1".to_string()),
        prompt_template_version: Some(上下文.prompt_template_version.clone()),
        provider_id: Some(上下文.provider_id.clone()),
        model_id: Some(上下文.model_id.clone()),
        model_version: None,
        model_parameters: None,
        claim_refs: Vec::new(),
        evaluation_id: None,
        identity_contract_version: 身份契约版本(作品目录),
        // **实际跑的引擎与提交号**：由通道在跑完那一步时报出来，
        // 平台自己写死「产品核对过的那一版」是骗人的。
        engine_id: 清单.引擎,
        engine_version: 清单.引擎版本,
        created_at: chrono::Utc::now(),
    };
    // **溯源的四项必填一个都不能空**：缺了就报错，
    // 不许把一份空的溯源存进库——那份溯源是假的。
    溯源
        .validate()
        .map_err(|错| 创作错误::仓储(错.to_string()))?;
    产物仓储.save_provenance(&溯源)?;
    Ok(Some(产物标识))
}

/// 冻一份引擎提交：启动那一刻三个仓在盘上的提交号。
///
/// **读不出提交号的仓不记**（`docs/kernel.md` §7.3.1）：少一项比编一个
/// 假提交号强。每一步实际跑的是哪一版，由产物溯源记。
fn 冻引擎提交(引擎: &引擎路径) -> Vec<EngineCommitRef> {
    [
        ("aim", &引擎.aim),
        ("aid", &引擎.aid),
        ("aiv", &引擎.aiv),
    ]
    .into_iter()
    .filter_map(|(仓名, 目录)| {
        读提交号(目录).map(|提交| EngineCommitRef {
            engine_id: 仓名.to_string(),
            commit: 提交,
        })
    })
    .collect()
}

/// 一步要登记的产物：核过之后的样子。
struct 产物清单 {
    /// 磁盘上的位置。
    路径: PathBuf,
    /// 内容摘要。
    sha256: String,
    /// 字节数（目录是它里面所有文件的字节数之和）。
    大小: i64,
    /// 实际跑这一步的引擎仓。
    引擎: Option<String>,
    /// 实际跑这一步的引擎提交号。
    引擎版本: Option<String>,
}

/// 核一步的产物：通道说成了，磁盘上得真有。
///
/// **核不过这一步就不算成功**（`docs/kernel.md` §2.9.1）：
/// 通道报一个路径，平台不能照着登记——路径是它说的，文件得我们自己看见。
/// 之前登记的产物「路径按引擎规则拼、不核文件在不在」，等于把
/// 「引擎说成了」当成「东西出来了」。
fn 核产物(
    步序: i64,
    步: &步子,
    输出: &str,
    作品目录: &Path,
) -> Result<产物清单, 创作错误> {
    let 值: serde_json::Value =
        serde_json::from_str(输出.trim()).unwrap_or(serde_json::Value::Null);
    let Some(路径) = 产物路径(步, &值, 作品目录) else {
        return Err(创作错误::步骤 {
            步序,
            原因: format!(
                "{}这一步的输出里没说产物在哪（这一步的产物键是「{}」）：{输出}",
                步.名字, 步.产物键
            ),
        });
    };
    let (sha256, 大小) = 产物摘要(&路径).map_err(|原因| 创作错误::步骤 { 步序, 原因 })?;
    let 取文本 = |键: &str| {
        值.get(键)
            .and_then(|项| 项.as_str())
            .map(str::trim)
            .filter(|文本| !文本.is_empty())
            .map(str::to_string)
    };
    Ok(产物清单 {
        路径,
        sha256,
        大小,
        引擎: 取文本("引擎"),
        引擎版本: 取文本("引擎版本"),
    })
}

/// 算一件产物的摘要与大小；文件不在就报错。
///
/// **文件**：读全量字节算 sha256。
/// **目录**（图文编译的内容单元是目录）：把里面每个文件的相对路径与
/// 各自的摘要按路径排序拼起来再算一次——目录本身没有字节，
/// 不这么算就只能写个空摘要，那等于没核。
fn 产物摘要(路径: &Path) -> Result<(String, i64), String> {
    let 元数据 = std::fs::metadata(路径)
        .map_err(|错| format!("通道说产物在 {}，但那儿没有东西（{错}）——这一步不算成功", 路径.display()))?;
    if 元数据.is_file() {
        let 字节 = std::fs::read(路径)
            .map_err(|错| format!("产物 {} 读不出来（{错}）——这一步不算成功", 路径.display()))?;
        let 大小 = 字节.len() as i64;
        return Ok((vp_common::内容摘要(&字节), 大小));
    }
    let mut 条目: Vec<(String, String)> = Vec::new();
    let mut 大小 = 0i64;
    收集文件(路径, 路径, &mut 条目, &mut 大小)?;
    // **按相对路径排序再拼**：目录遍历的顺序不保证，顺序不一样摘要就不一样，
    // 同一份产物会被算成两个版本。
    条目.sort();
    let 文本 = 条目
        .iter()
        .map(|(相对, 摘要)| format!("{相对}\t{摘要}\n"))
        .collect::<String>();
    Ok((vp_common::内容摘要(文本.as_bytes()), 大小))
}

/// 把目录里的文件逐个收进清单。
fn 收集文件(
    根: &Path,
    目录: &Path,
    条目: &mut Vec<(String, String)>,
    大小: &mut i64,
) -> Result<(), String> {
    let 读目录 = std::fs::read_dir(目录)
        .map_err(|错| format!("产物目录 {} 读不出来（{错}）", 目录.display()))?;
    for 项 in 读目录 {
        let 项 = 项.map_err(|错| format!("产物目录 {} 里有项读不出来（{错}）", 目录.display()))?;
        let 路径 = 项.path();
        let 元数据 = std::fs::metadata(&路径)
            .map_err(|错| format!("产物 {} 读不出来（{错}）", 路径.display()))?;
        if 元数据.is_dir() {
            收集文件(根, &路径, 条目, 大小)?;
            continue;
        }
        let 字节 = std::fs::read(&路径)
            .map_err(|错| format!("产物 {} 读不出来（{错}）", 路径.display()))?;
        *大小 += 字节.len() as i64;
        let 相对 = 路径
            .strip_prefix(根)
            .unwrap_or(&路径)
            .to_string_lossy()
            .into_owned();
        条目.push((相对, vp_common::内容摘要(&字节)));
    }
    Ok(())
}

/// 校看重跑请求：任务标识不能空，步序得在这条流水线之内。
///
/// **为什么单独拆出来**：界面点「重跑」要**当场**知道这个步序有没有。
/// 重跑是在后台线程里跑的，线程里的错界面只能从任务里看——
/// 按钮点了没反应是最糟的一种（`docs/kernel.md` §9.1：说的话要有后台依据）。
///
/// **规矩住在这儿，不在壳里**：壳只做装配（`docs/kernel.md` §9）。
pub fn 校重跑请求(任务标识: &str, 步序: i64) -> Result<(), String> {
    if 任务标识.trim().is_empty() {
        return Err("没说要重跑哪一条任务".to_string());
    }
    if 步序 < 0 || 步序 >= 三步.len() as i64 {
        return Err(format!("没有第 {步序} 步（这条流水线一共三步）"));
    }
    Ok(())
}

/// 起后台线程要带的东西。
///
/// **为什么收成一个结构**：原来 `起后台线程` 收七个参数——人、任务、请求、
/// 作品目录、引擎、模型，再加两个闭包，参数一多，调用点摆错位也没人发现。
/// 收成一个结构以后，调用点只认一个「这条任务在什么条件下跑」的东西。
pub struct 创建任务参数 {
    /// 数字人标识。
    pub person_id: String,
    /// 任务标识。
    pub 任务标识: String,
    /// 用户请求原话。
    pub 请求: String,
    /// 作品根目录。
    pub 作品目录: PathBuf,
    /// 三个引擎仓的路径：冻结执行上下文时要读提交号。
    pub 引擎: 引擎路径,
    /// 模型适配器（`Send + Sync`），后台线程里跑三步用它。
    pub 模型: Arc<dyn ModelAdapter>,
}

/// 在后台线程里跑三步。
///
/// **线程内部自己造仓储**——端口 trait 一个 `Send`/`Sync` 都没有，
/// 主线程的仓储借不进去（`vp-storage` 是 dev-dependency，
/// 应用层造不出仓储来）。`造仓储` 由组合根给。
///
/// `参数` 里带着跑这条任务要的一切：人、任务标识、请求、作品目录、
/// 引擎与模型。冻结执行上下文要读三个引擎仓的提交号。
/// `模型`是 `Arc<dyn ModelAdapter>`（`ModelAdapter: Send + Sync`），
/// 所以它能进线程。
///
/// 返回 `JoinHandle`：主线程不等它。
pub fn 起后台线程<T, F>(
    参数: 创建任务参数,
    造仓储: F,
    造通道: impl FnOnce() -> 通道组 + Send + 'static,
) -> std::thread::JoinHandle<Result<(), String>>
where
    F: Fn() -> Result<T, String> + Send + Sync + 'static,
    T: 创作仓储组 + 'static,
{
    let 创建任务参数 {
        person_id,
        任务标识,
        请求,
        作品目录,
        引擎,
        模型,
    } = 参数;
    起后台线程跑(作品目录, 引擎, 模型, 造仓储, 造通道, move |服务| {
        服务.跑三步(&person_id, &任务标识, &请求)
    })
}

/// 在后台线程里跑一件事。
///
/// **线程内部自己造仓储**——端口 trait 一个 `Send`/`Sync` 都没有，
/// 主线程的仓储借不进去（`vp-storage` 是 dev-dependency，
/// 应用层造不出仓储来）。`造仓储` 由组合根给。
///
/// **`造仓储` 是 `Fn` 不是 `FnOnce`**：并行分支的每一步线程还要
/// 再造一套自己的仓储（`docs/kernel.md` §2.6.2——没有依赖的两步
/// 可以并行），工厂得能反复调。
///
/// `干活` 拿到服务自己跑：跑三步与重跑某一步都走它。
///
/// **服务借给 `干活` 的那一下，借的是服务自己的 `'a`**：
/// 跑三步要从服务里借通道，通道得活到调用结束。
pub fn 起后台线程跑<T, F, W>(
    作品目录: PathBuf,
    引擎: 引擎路径,
    模型: Arc<dyn ModelAdapter>,
    造仓储: F,
    造通道: impl FnOnce() -> 通道组 + Send + 'static,
    干活: W,
) -> std::thread::JoinHandle<Result<(), String>>
where
    F: Fn() -> Result<T, String> + Send + Sync + 'static,
    T: 创作仓储组 + 'static,
    W: for<'x> FnOnce(&'x 创作服务<'x>) -> Result<(), 创作错误> + Send + 'static,
{
    std::thread::spawn(move || {
        let 仓储 = 造仓储()?;
        // **工厂再包一层**：服务要的是「能反复调、吐 `Box<dyn>`」的那一个，
        // 组合根给的 `T` 是具体类型——在这里统一收口。
        let 再造仓储 =
            move || 造仓储().map(|仓储| Box::new(仓储) as Box<dyn 创作仓储组>);
        let 服务 = 创作服务::new(&仓储, 造通道(), 作品目录, 引擎, &*模型, &再造仓储);
        干活(&服务).map_err(|错| 错.to_string())
    })
}

/// 启动时把上次没跑完的创作任务收尾。
///
/// **不能永远停在 `running`**：应用被关掉时后台线程就没了，
/// 任务却还记着「执行中」。启动时扫一遍，把这种任务落成 `failed`
/// 并写清楚原因——用户看得见、能单独重跑。
///
/// **只收创作任务**：聊天任务停在 `running` 有别的收尾办法，
/// 这里不越界。
///
/// **走状态机**（`running → failed` 是合法的一条，`docs/kernel.md` §2.6.1）：
/// 直接改 `status` 会让数据库里的状态与状态图对不上。
pub fn 收尾没跑完的创作任务(
    仓储: &dyn TaskRepository,
    person_id: &str,
) -> Result<usize, RepositoryError> {
    let 任务们 = 仓储.list_tasks(person_id, &[TaskStatus::Running])?;
    let mut 收尾数 = 0;
    for 任务 in 任务们 {
        if 任务.task_type != "creation" {
            continue;
        }
        let mut 任务 = 任务;
        任务.record_error("应用在运行中被关掉，这一步没跑完。可以单独重跑。");
        任务
            .transition_to(TaskStatus::Failed)
            .map_err(|错| RepositoryError::Storage(format!("任务状态转移失败：{错}")))?;
        仓储.save_task(&任务)?;
        收尾数 += 1;
    }
    Ok(收尾数)
}

/// 把任务推到 `running`。
///
/// **走状态机允许的路**：`created → validating → pending → running`。
/// 直接改 `status` 会让数据库里的状态与 `docs/kernel.md` §2.6.1 的状态图对不上。
fn 推到运行中(任务: &mut Task) -> Result<(), 创作错误> {
    let 路径: &[TaskStatus] = match 任务.status {
        TaskStatus::Created => &[TaskStatus::Validating, TaskStatus::Pending, TaskStatus::Running],
        TaskStatus::Validating => &[TaskStatus::Pending, TaskStatus::Running],
        TaskStatus::Pending => &[TaskStatus::Running],
        // 失败过的任务重跑：先退回排队（状态机自己会记一次重试）。
        TaskStatus::Failed => &[TaskStatus::Pending, TaskStatus::Running],
        TaskStatus::WaitingTool | TaskStatus::Reviewing => &[TaskStatus::Running],
        TaskStatus::Paused => &[TaskStatus::Pending, TaskStatus::Running],
        TaskStatus::Running => &[],
        // **已经结束的任务不许回到运行中**：重跑只对没做完的任务有意义。
        TaskStatus::Completed
        | TaskStatus::Cancelled
        | TaskStatus::Rejected
        | TaskStatus::Archived => {
            return Err(创作错误::任务(format!(
                "任务已经是 {} 了，重跑只对没做完的任务有意义",
                任务.status.as_str()
            )))
        }
    };
    for 状态 in 路径 {
        任务
            .transition_to(*状态)
            .map_err(|错| 创作错误::任务(错.to_string()))?;
    }
    Ok(())
}

/// 从通道的输出里取出这一步的产物路径。
///
/// **各步的键不一样**：写母稿给的是绝对路径（`路径`），
/// 图文编译给的是内容单元目录（`units`），成片给的是片子（`片子`）。
/// 母稿还有一个相对路径（`doc`）——那是给后面几步传字段用的；
/// 登记产物要的是磁盘上真在的那个位置，所以先找绝对路径，
/// 找不到再拿相对路径拼作品目录。
fn 产物路径(步: &步子, 输出: &serde_json::Value, 作品目录: &Path) -> Option<PathBuf> {
    let 取 = |键: &str| {
        输出
            .get(键)
            .and_then(|值| 值.as_str())
            .map(str::trim)
            .filter(|文本| !文本.is_empty())
    };
    match 步.名字 {
        "写母稿" => 取("路径").map(PathBuf::from).or_else(|| {
            取("doc").map(|相对| {
                let 路径 = PathBuf::from(相对);
                if 路径.is_absolute() {
                    路径
                } else {
                    作品目录.join(路径)
                }
            })
        }),
        _ => 取(步.产物键).map(PathBuf::from),
    }
}

/// 按扩展名说产物的 MIME 类型。
///
/// **为什么按扩展名说**：产物是通道写出来的文件，文件类型就写在
/// 扩展名里——母稿是 `.md`，内容单元是 `.json`，片子是 `.mp4`。
/// 这比按步骤名硬编码可靠：换通道换文件名，类型跟着文件走。
///
/// **猜不出来就说不知道**（`application/octet-stream`）：
/// 编一个像模像样的类型，界面就会拿它去当正文显示——
/// 那比明说「不知道」更坏。
fn 产物类型(路径: &Path) -> String {
    match 路径.extension().and_then(|扩展| 扩展.to_str()) {
        Some("md") | Some("markdown") => "text/markdown".to_string(),
        Some("txt") => "text/plain".to_string(),
        Some("json") => "application/json".to_string(),
        Some("png") => "image/png".to_string(),
        Some("jpg") | Some("jpeg") => "image/jpeg".to_string(),
        Some("webp") => "image/webp".to_string(),
        Some("gif") => "image/gif".to_string(),
        Some("svg") => "image/svg+xml".to_string(),
        Some("mp3") => "audio/mpeg".to_string(),
        Some("wav") => "audio/wav".to_string(),
        Some("m4a") => "audio/mp4".to_string(),
        Some("mp4") => "video/mp4".to_string(),
        Some("webm") => "video/webm".to_string(),
        Some("mov") => "video/quicktime".to_string(),
        _ => "application/octet-stream".to_string(),
    }
}

/// 拼写母稿通道的人格提示：人格契约 + 形象契约。
///
/// **写母稿是「这个人在写」**：提示里得有「他是谁」与「他长什么样」。
/// 人格契约那一份由 `vp_agent_runtime::system_prompt` 拼，
/// 形象契约那一份从作品目录的 `model.json` 读。
///
/// **形象契约读不出来不是错误**：写母稿这一步不需要形象，
/// 要形象的是成片那一步（aiv 的立绘贴片）。
/// 读不出来就只用人格那一份——不为一个用不上的东西卡住整条流水线。
pub fn 母稿人格提示(人格: &PersonaRuntimeContext, 作品目录: &Path) -> String {
    let mut 段落 = vec![system_prompt(人格)];
    if let Some(形象) = 形象段落(作品目录) {
        段落.push(形象);
    }
    段落.join("\n\n")
}

/// 形象契约那一段提示。
///
/// **只取认得出的几项**：名字、定位、受众、禁忌、声音。
/// 剩下的（品牌色、素材位置）是给引擎看的，不是给写字的人看的。
fn 形象段落(作品目录: &Path) -> Option<String> {
    let 文本 = std::fs::read_to_string(身份契约路径(作品目录)).ok()?;
    let 契约 = 身份契约::from_json(&文本).ok()?;
    let mut 行: Vec<String> = Vec::new();
    let 加 = |行: &mut Vec<String>, 标签: &str, 值: &str| {
        let 值 = 值.trim();
        if !值.is_empty() {
            行.push(format!("{标签}：{值}"));
        }
    };
    加(&mut 行, "名字", &契约.identity.name);
    加(&mut 行, "定位", &契约.identity.positioning);
    加(&mut 行, "受众", &契约.identity.audience);
    if !契约.identity.taboos.is_empty() {
        加(&mut 行, "禁忌", &契约.identity.taboos.join("、"));
    }
    加(&mut 行, "声音", &契约.voice.voice_name);
    if 行.is_empty() {
        None
    } else {
        Some(format!("形象：\n{}", 行.join("\n")))
    }
}

/// 身份契约的版本：内容变了版本就变。
///
/// **文件不在或读不了就留 `None`**：不留空字符串——
/// 空字符串会被当成「有一个叫空的版本」。
fn 身份契约版本(作品目录: &Path) -> Option<String> {
    let 文本 = std::fs::read_to_string(身份契约路径(作品目录)).ok()?;
    身份契约::from_json(&文本).ok().map(|契约| 契约.版本())
}

/// 某个步骤最近一次跑完的那一行。
///
/// **按尝试号取最大**：重跑是追加行，旧行留着（`docs/kernel.md` §2.6.3），
/// 所以「最近一次」是尝试号最大的那行，不是查出来的第一行。
///
/// **已失效的行不算**：输入换过了，那一版的结果说的是上一次的事。
fn 最近一次完成的行<'a>(行: &'a [TaskStep], 名字: &str) -> Option<&'a TaskStep> {
    行.iter()
        .filter(|行| 行.name == 名字 && 行.status == StepStatus::Completed && 行.是当前事实())
        .max_by_key(|行| (行.attempt, 行.seq))
}

/// 某个步骤当前的那一行：尝试号最大的、没失效的那行。
///
/// **「当前」只看没失效的**：失效的那几行是历史，留着供比较与回滚。
fn 当前行<'a>(行: &'a [TaskStep], 名字: &str) -> Option<&'a TaskStep> {
    行.iter()
        .filter(|行| 行.name == 名字 && 行.是当前事实())
        .max_by_key(|行| (行.attempt, 行.seq))
}

/// 某个步骤的下一次尝试号。
///
/// **按步骤名算**：重跑的是这一步，同名的那一步历史上有几行，
/// 下一次就是最大的那个 + 1（`docs/kernel.md` §2.6.2）。
fn 下一次尝试号(行: &[TaskStep], 名字: &str) -> i64 {
    行.iter()
        .filter(|行| 行.name == 名字)
        .map(|行| 行.attempt)
        .max()
        .unwrap_or(0)
        + 1
}

/// 这次要重跑的是哪几步：这一步，加上**依赖它**的那些步。
///
/// **按依赖图算，不按位置**：排在后面但跟这一步没有依赖关系的，
/// 它的输入没换，不该跟着重跑——跟着跑了就是白花一次钱，
/// 还把一份没变过的结果换成了新的一份（`docs/kernel.md` §2.6.2）。
///
/// **按计划里的先后排**：要重跑的这几步得按依赖的顺序跑，
/// 上游还没出结果，下游跑了也是白跑。
fn 要重跑的步骤(步序: usize) -> Vec<&'static str> {
    let Some(起点) = 三步.get(步序) else {
        return Vec::new();
    };
    let 后继 = 后继闭包(&依赖表(), 起点.名字);
    三步
        .iter()
        .filter(|步| 步.名字 == 起点.名字 || 后继.contains(&步.名字.to_string()))
        .map(|步| 步.名字)
        .collect()
}

/// 这次要重跑的那一步的**上游**：它的输入来自哪几步。
///
/// **上游不重跑**：它们的产物还是上一次那件，这次拿来当输入
/// （`docs/kernel.md` §2.6.2）。按计划里的先后排。
fn 要重跑步骤的上游(步序: usize) -> Vec<&'static str> {
    let Some(起点) = 三步.get(步序) else {
        return Vec::new();
    };
    let 上游 = 上游闭包(&依赖表(), 起点.名字);
    三步
        .iter()
        .filter(|步| 上游.contains(&步.名字.to_string()))
        .map(|步| 步.名字)
        .collect()
}

/// 复制一个文件或一整个目录。
///
/// **目录要递归**：成片的产物是一个目录（片子、口播稿、贴片），
/// 只复制第一层等于没复制。
fn 复制文件或目录(源: &Path, 目标: &Path) -> std::io::Result<()> {
    if 源.is_dir() {
        std::fs::create_dir_all(目标)?;
        for 项 in std::fs::read_dir(源)? {
            let 项 = 项?;
            复制文件或目录(&项.path(), &目标.join(项.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(源, 目标)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 造一个只有身份标识的契约。
    fn 契约(名字: &str) -> 身份契约 {
        let mut 契约 = 身份契约::default();
        契约.identity.name = 名字.to_string();
        契约.identity.positioning = "写技术文的".to_string();
        契约.voice.voice_name = "沉稳男声".to_string();
        契约
    }

    #[test]
    fn 形象契约在时提示里有它() {
        let 目录 = tempfile::tempdir().expect("临时目录");
        let 路径 = 目录.path().join("model.json");
        std::fs::write(&路径, 契约("老王").to_json().expect("序列化")).expect("写契约");

        let 提示 = 形象段落(目录.path()).expect("形象那一段");

        assert!(提示.contains("老王"), "{提示}");
        assert!(提示.contains("写技术文的"), "{提示}");
        assert!(提示.contains("沉稳男声"), "{提示}");
    }

    #[test]
    fn 契约不在时没有形象那一段() {
        // **读不出来不是错误**：写母稿不需要形象，
        // 为一个用不上的东西卡住整条流水线才是糟的。
        let 目录 = tempfile::tempdir().expect("临时目录");
        assert!(形象段落(目录.path()).is_none());
    }

    /// 造一个人格上下文。
    fn 人格上下文() -> PersonaRuntimeContext {
        PersonaRuntimeContext {
            persona_id: "p1".to_string(),
            persona_release_id: "r1".to_string(),
            contract: vp_domain::persona::PersonaContract {
                schema_version: "1.0".to_string(),
                person_id: "p1".to_string(),
                identity: vp_domain::persona::Identity {
                    display_name: "老王".to_string(),
                    positioning: "写技术文的".to_string(),
                    ..Default::default()
                },
                ..Default::default()
            },
            loaded_fields: vp_persona_runtime::policy::ALWAYS_LOADED.to_vec(),
            redlines: Vec::new(),
        }
    }

    #[test]
    fn 母稿提示里有人格也有形象() {
        // **两样都要在**：提示里没有「他是谁」，
        // 母稿就只是个没有出处的文章。
        let 目录 = tempfile::tempdir().expect("临时目录");
        std::fs::write(
            目录.path().join("model.json"),
            契约("老王").to_json().expect("序列化"),
        )
        .expect("写契约");

        let 提示 = 母稿人格提示(&人格上下文(), 目录.path());

        assert!(提示.contains("你是 老王"), "人格那一份要在：{提示}");
        assert!(提示.contains("形象："), "形象那一份要在：{提示}");
    }

    #[test]
    fn 没有形象契约时母稿提示里还是有人格() {
        // **少一份不该少两份**：形象读不出来时，
        // 人格那一份照样在（不然整条流水线就停了）。
        let 目录 = tempfile::tempdir().expect("临时目录");

        let 提示 = 母稿人格提示(&人格上下文(), 目录.path());

        assert!(提示.contains("你是 老王"), "人格那一份要在：{提示}");
        assert!(!提示.contains("形象："), "没有契约就不该有形象那一段：{提示}");
    }

    #[test]
    fn 重跑请求要任务标识也要步序() {
        assert!(校重跑请求("t-1", 0).is_ok());
        assert!(校重跑请求("t-1", 2).is_ok());
        assert!(校重跑请求("  ", 0).is_err(), "空任务标识要被拒");
        assert!(校重跑请求("t-1", 3).is_err(), "越界的步序要被拒");
        assert!(校重跑请求("t-1", -1).is_err(), "负的步序要被拒");
    }

    #[test]
    fn 后继按依赖图算() {
        // **依赖是显式的**：重跑写母稿，图文编译与成片的输入都换了；
        // 重跑成片，后面没有谁依赖它。
        let 后继 = 后继闭包(&依赖表(), "写母稿");
        assert!(后继.contains(&"图文编译".to_string()));
        assert!(后继.contains(&"成片".to_string()), "闭包要一路走到底");

        let 末尾 = 后继闭包(&依赖表(), "成片");
        assert!(末尾.is_empty(), "最后一步后面没有后继");
    }

    #[test]
    fn 要重跑的是这一步加上依赖它的那些步() {
        // **重跑范围按依赖图算**：重跑写母稿，后面依赖它的两步都跟着跑；
        // 重跑成片，后面没有谁依赖它——只跑它自己。
        assert_eq!(要重跑的步骤(0), vec!["写母稿", "图文编译", "成片"]);
        assert_eq!(要重跑的步骤(1), vec!["图文编译", "成片"]);
        assert_eq!(要重跑的步骤(2), vec!["成片"]);
    }

    #[test]
    fn 上游不跟着重跑() {
        // **上游的产物还是上一次那件**：重跑图文编译，
        // 输入来自写母稿——那一步不重跑，拿它上一次的输出当输入。
        assert_eq!(要重跑步骤的上游(0), Vec::<&str>::new());
        assert_eq!(要重跑步骤的上游(1), vec!["写母稿"]);
        // 成片的输入链是写母稿 → 图文编译 → 成片，走到底就是前两步。
        assert_eq!(要重跑步骤的上游(2), vec!["写母稿", "图文编译"]);
    }

    #[test]
    fn 计划摘要钉住了() {
        // **改了计划要连版本一起改**：摘要按内容算，步骤或依赖一改摘要就变；
        // 版本号不会自己涨。用例把两样都钉着，改计划时得想清楚
        // 「这算不算新一版」——不然任务快照里记的还是老计划
        // （`docs/kernel.md` §2.6.2）。
        assert_eq!(计划版本, 2, "计划改了就该涨版本");
        assert_eq!(
            本次计划().digest,
            "4440541f3613b3ca4b7341811c61149ee77ea56cdc78aa2cc67b278dfdce73c7",
            "计划的摘要变了：要么改回去，要么涨版本并更新这条用例"
        );
    }

    #[test]
    fn 创作计划不用人点头() {
        // **三步都在本地做**：没有对外副作用，按产品策略直接跑
        // （`docs/kernel.md` §2.6.4）。
        assert!(
            !本次计划().要人点头(),
            "创作三步没有对外步骤，不该拦着人要点头"
        );
    }

    #[test]
    fn 依赖表跟着计划走() {
        // **依赖只有一处**：计划里的依赖就是步骤行上的依赖
        // （`docs/kernel.md` §2.6.2）。
        let 依赖 = 依赖表();
        assert_eq!(依赖.len(), 3);
        assert_eq!(依赖[1], ("图文编译".to_string(), vec!["写母稿".to_string()]));
    }

    // ── 并行分支：调度只认依赖图，不按位置 ──────────────────────────────
    //
    // 行上的依赖是调度唯一认的东西——下面两条用例故意把行上的依赖改掉
    // （图文编译不依赖写母稿），调度器就得让它们同时跑；
    // 串行的 for 循环做不到这一点，峰值计数就是判据。

    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;

    use vp_executor_runtime::通道错误;
    use vp_storage::repository::{
        OwnedArtifactRepository, OwnedAuditRepository, OwnedKnowledgeRepository,
        OwnedPersonRepository, OwnedPersonaRepository, OwnedSkillRepository, OwnedTaskRepository,
        OwnedToolRepository,
    };
    use vp_storage::sqlite::{apply_migrations, open_database};

    /// 通道被并发调用的记录：此刻在跑几步、峰值到过几步。
    #[derive(Default)]
    struct 并发记录 {
        在跑: AtomicUsize,
        峰值: AtomicUsize,
    }

    /// 一条假通道：写真文件、报出路径，并记下「同时有几步在跑」。
    ///
    /// **睡一小会儿**：两步真的同时跑的话，都落在这 300 毫秒里；
    /// 串行跑的话，后一步开始时前一步早就出来了——峰值就是判据。
    struct 数并发通道 {
        名称: &'static str,
        输出键: &'static str,
        产物路径: PathBuf,
        是目录: bool,
        故意失败: bool,
        记录: Arc<并发记录>,
        /// 每次执行收到的输入：调度给它什么，它就收什么。
        收到的输入: Mutex<Vec<String>>,
    }

    impl 数并发通道 {
        fn 执行体(&self, 输入: &str) -> Result<String, 通道错误> {
            self.收到的输入
                .lock()
                .expect("锁")
                .push(输入.to_string());
            let 在跑 = self.记录.在跑.fetch_add(1, Ordering::SeqCst) + 1;
            self.记录.峰值.fetch_max(在跑, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(300));
            self.记录.在跑.fetch_sub(1, Ordering::SeqCst);

            if self.故意失败 {
                return Err(通道错误::Failed {
                    name: self.名称.to_string(),
                    reason: "故意失败".to_string(),
                });
            }
            if self.是目录 {
                std::fs::create_dir_all(&self.产物路径).expect("建产物目录");
                std::fs::write(self.产物路径.join("unit-1.md"), "内容").expect("写产物");
            } else {
                if let Some(父) = self.产物路径.parent() {
                    std::fs::create_dir_all(父).expect("建产物父目录");
                }
                std::fs::write(&self.产物路径, "内容").expect("写产物");
            }
            Ok(format!(
                r#"{{"{}":{:?}}}"#,
                self.输出键,
                self.产物路径.to_string_lossy()
            ))
        }
    }

    impl 执行通道 for 数并发通道 {
        fn 名称(&self) -> &str {
            self.名称
        }

        fn 权限(&self) -> &[&str] {
            &[]
        }

        fn 时限(&self) -> Duration {
            Duration::from_secs(60)
        }

        fn 执行(&self, 输入: &str) -> Result<String, 通道错误> {
            self.执行体(输入)
        }
    }

    /// 单元测试自己的仓储组：`Owned*` 各开一条连接，指同一个 sqlite 文件。
    struct 单测仓储组 {
        人: OwnedPersonRepository,
        任务: OwnedTaskRepository,
        产物: OwnedArtifactRepository,
        技能: OwnedSkillRepository,
        工具: OwnedToolRepository,
        审计: OwnedAuditRepository,
        人格: OwnedPersonaRepository,
        知识: OwnedKnowledgeRepository,
    }

    impl 创作仓储组 for 单测仓储组 {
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

    /// 造一只空的实例库。返回仓储、临时目录与库路径（工厂要用）。
    fn 单测仓储() -> (单测仓储组, tempfile::TempDir, PathBuf) {
        let 目录 = tempfile::tempdir().expect("创建临时目录");
        let 库路径 = 目录.path().join("vpeople.sqlite");
        let 连接 = open_database(&库路径).expect("打开数据库");
        apply_migrations(&连接).expect("执行迁移");
        let 仓储 = 单测仓储组 {
            人: OwnedPersonRepository::open(&库路径).expect("开数字人仓储"),
            任务: OwnedTaskRepository::open(&库路径).expect("开任务仓储"),
            产物: OwnedArtifactRepository::open(&库路径).expect("开产物仓储"),
            技能: OwnedSkillRepository::open(&库路径).expect("开技能仓储"),
            工具: OwnedToolRepository::open(&库路径).expect("开工具仓储"),
            审计: OwnedAuditRepository::open(&库路径).expect("开审计仓储"),
            人格: OwnedPersonaRepository::open(&库路径).expect("开人格仓储"),
            知识: OwnedKnowledgeRepository::open(&库路径).expect("开知识仓储"),
        };
        (仓储, 目录, 库路径)
    }

    /// 再造一套仓储的工厂：并行分支的每步线程各用一套（同一个库文件）。
    fn 再造工厂(
        库路径: PathBuf,
    ) -> impl Fn() -> Result<Box<dyn 创作仓储组>, String> + Send + Sync {
        move || {
            let 连接 = open_database(&库路径).map_err(|错| 错.to_string())?;
            apply_migrations(&连接).map_err(|错| 错.to_string())?;
            Ok(Box::new(单测仓储组 {
                人: OwnedPersonRepository::open(&库路径).map_err(|错| 错.to_string())?,
                任务: OwnedTaskRepository::open(&库路径).map_err(|错| 错.to_string())?,
                产物: OwnedArtifactRepository::open(&库路径).map_err(|错| 错.to_string())?,
                技能: OwnedSkillRepository::open(&库路径).map_err(|错| 错.to_string())?,
                工具: OwnedToolRepository::open(&库路径).map_err(|错| 错.to_string())?,
                审计: OwnedAuditRepository::open(&库路径).map_err(|错| 错.to_string())?,
                人格: OwnedPersonaRepository::open(&库路径).map_err(|错| 错.to_string())?,
                知识: OwnedKnowledgeRepository::open(&库路径).map_err(|错| 错.to_string())?,
            }))
        }
    }

    /// 造一条步骤行：名字认通道，依赖显式给。
    fn 一行(任务: &str, 名字: &str, 依赖: &[&str], 序: i64) -> TaskStep {
        let mut 步行 = TaskStep::new(任务, format!("{任务}-s{序}"), 序, 名字).expect("建行");
        步行.set_depends_on(依赖.iter().map(|名| 名.to_string()).collect());
        步行.set_tool(match 名字 {
            "写母稿" => "draft.write",
            "图文编译" => "aid.compile",
            _ => "aiv.render",
        });
        步行.input_template =
            Some(if 名字 == "写母稿" { "{request}" } else { "{history}" }.to_string());
        步行
    }

    /// 造一份执行请求。
    fn 请求(person: &str, 任务: &str) -> ExecutionRequest {
        ExecutionRequest {
            person_id: person.into(),
            task_id: 任务.into(),
            task_type: "creation".into(),
            user_request: "写一篇".into(),
            persona_release_id: None,
            knowledge_snapshot_id: String::new(),
            prompt_template_version: "v1".into(),
            provider_id: "fake".into(),
            model_id: "fake".into(),
            model_version: None,
            parameters: BTreeMap::new(),
            memory_selection: Vec::new(),
            knowledge_scope: Vec::new(),
            memory_context: Vec::new(),
            skill_versions: Vec::new(),
            tool_versions: Vec::new(),
            privacy_policy_version: "v1".into(),
            content_ir_id: None,
            plan_override: None,
        }
    }

    /// 种一个数字人：任务表的外键指着它。
    fn 种数字人(仓储: &单测仓储组, person_id: &str) {
        use vp_domain::ports::PersonRepository as _;
        仓储
            .人
            .upsert_person(&vp_domain::ports::VPerson {
                person_id: person_id.to_string(),
                display_name: "测试数字人".into(),
                positioning: "写测试的".into(),
                instance_id: "inst-001".into(),
                created_at: chrono::Utc::now(),
                updated_at: chrono::Utc::now(),
            })
            .expect("建数字人");
    }

    /// 三条数并发的通道：两文件一目录，共享同一份并发记录。
    fn 三通道(
        作品: &Path,
        记录: &Arc<并发记录>,
        母稿失败: bool,
    ) -> [Arc<数并发通道>; 3] {
        [
            Arc::new(数并发通道 {
                名称: "draft.write",
                输出键: "路径",
                产物路径: 作品.join("母稿.md"),
                是目录: false,
                故意失败: 母稿失败,
                记录: Arc::clone(记录),
                收到的输入: Mutex::new(Vec::new()),
            }),
            Arc::new(数并发通道 {
                名称: "aid.compile",
                输出键: "units",
                产物路径: 作品.join("单元"),
                是目录: true,
                故意失败: false,
                记录: Arc::clone(记录),
                收到的输入: Mutex::new(Vec::new()),
            }),
            Arc::new(数并发通道 {
                名称: "aiv.render",
                输出键: "片子",
                产物路径: 作品.join("片子.mp4"),
                是目录: false,
                故意失败: false,
                记录: Arc::clone(记录),
                收到的输入: Mutex::new(Vec::new()),
            }),
        ]
    }

    fn 假引擎路径() -> 引擎路径 {
        引擎路径 {
            aim: PathBuf::from("/tmp/不存在的-aim"),
            aid: PathBuf::from("/tmp/不存在的-aid"),
            aiv: PathBuf::from("/tmp/不存在的-aiv"),
            解释器: "python3".to_string(),
        }
    }

    #[test]
    fn 互不依赖的步骤同时跑() {
        let (仓储, 目录, 库路径) = 单测仓储();
        种数字人(&仓储, "p1");
        let 作品 = 目录.path().join("作品");
        let 记录 = Arc::new(并发记录::default());
        let [母稿, 图文, 成片] = 三通道(&作品, &记录, false);
        let 造 = 再造工厂(库路径);
        let 模型 = test_support::假模型("无所谓".to_string());
        let 服务 = 创作服务::new(
            &仓储,
            通道组 {
                母稿,
                图文: Arc::clone(&图文) as Arc<dyn 执行通道>,
                成片: Arc::clone(&成片) as Arc<dyn 执行通道>,
            },
            作品,
            假引擎路径(),
            &模型,
            &造,
        );
        let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
        let mut 任务 = 服务.载任务(&任务标识).expect("载任务");
        推到运行中(&mut 任务).expect("推到运行中");
        仓储.任务仓储().save_task(&任务).expect("存任务");

        // **行上的依赖是调度唯一认的东西**：图文编译不依赖写母稿，
        // 它俩就该同时跑；成片依赖两步，等下一波。
        let 行 = vec![
            一行(&任务标识, "写母稿", &[], 0),
            一行(&任务标识, "图文编译", &[], 1),
            一行(
                &任务标识,
                "成片",
                &["写母稿", "图文编译"],
                2,
            ),
        ];
        for 步行 in &行 {
            仓储.任务仓储().save_step(步行).expect("存行");
        }
        服务.跑步骤段(
            &任务标识,
            &人格上下文(),
            &请求("p1", &任务标识),
            &行,
            &上游成果::default(),
        )
        .expect("跑完");

        assert_eq!(
            记录.峰值.load(Ordering::SeqCst),
            2,
            "互不依赖的两步该同时跑——串行的 for 循环峰值只有 1"
        );
        assert_eq!(图文.收到的输入.lock().expect("锁")[0], "", "没有依赖就没有上游输入");
        // 成片的输入是**它的上游闭包**的输出，按计划顺序拼成一段。
        let 成片输入 = 成片.收到的输入.lock().expect("锁");
        assert_eq!(成片输入.len(), 1, "成片只该跑一次");
        let 行的输出: Vec<String> = 行
            .iter()
            .take(2)
            .map(|步行| {
                仓储.任务仓储()
                    .list_steps(&任务标识)
                    .expect("查行")
                    .into_iter()
                    .find(|行| 行.name == 步行.name && 行.status == StepStatus::Completed)
                    .expect("完成的行")
                    .output
                    .expect("有输出")
            })
            .collect();
        assert_eq!(
            *成片输入,
            vec![行的输出.join("\n")],
            "成片的输入是两路上游按计划顺序拼的一段"
        );

        // 任务与全部行都到终态：completed。
        let 任务 = 服务.载任务(&任务标识).expect("载任务");
        assert_eq!(任务.status, TaskStatus::Completed);
        let 步骤 = 仓储.任务仓储().list_steps(&任务标识).expect("查行");
        for 名 in ["写母稿", "图文编译", "成片"] {
            assert!(
                步骤.iter()
                    .any(|行| 行.name == 名 && 行.status == StepStatus::Completed),
                "{名} 该完成"
            );
        }
    }

    #[test]
    fn 一步失败只挡依赖它的分支() {
        // **写母稿失败、图文编译与它互不依赖**：图文编译照样跑完、
        // 产物照样登记；成片（依赖写母稿）停在待执行；
        // 任务落 failed，错误说清谁挡了谁。
        let (仓储, 目录, 库路径) = 单测仓储();
        种数字人(&仓储, "p1");
        let 作品 = 目录.path().join("作品");
        let 记录 = Arc::new(并发记录::default());
        let [母稿, 图文, 成片] = 三通道(&作品, &记录, true);
        let 造 = 再造工厂(库路径);
        let 模型 = test_support::假模型("无所谓".to_string());
        let 服务 = 创作服务::new(
            &仓储,
            通道组 {
                母稿,
                图文: Arc::clone(&图文) as Arc<dyn 执行通道>,
                成片: Arc::clone(&成片) as Arc<dyn 执行通道>,
            },
            作品,
            假引擎路径(),
            &模型,
            &造,
        );
        let 任务标识 = 服务.建任务("p1", "写一篇").expect("建任务");
        let mut 任务 = 服务.载任务(&任务标识).expect("载任务");
        推到运行中(&mut 任务).expect("推到运行中");
        仓储.任务仓储().save_task(&任务).expect("存任务");

        let 行 = vec![
            一行(&任务标识, "写母稿", &[], 0),
            一行(&任务标识, "图文编译", &[], 1),
            一行(&任务标识, "成片", &["写母稿", "图文编译"], 2),
        ];
        for 步行 in &行 {
            仓储.任务仓储().save_step(步行).expect("存行");
        }
        let 结果 = 服务.跑步骤段(
            &任务标识,
            &人格上下文(),
            &请求("p1", &任务标识),
            &行,
            &上游成果::default(),
        );
        assert!(结果.is_err(), "有分支失败，任务该失败");

        // **别的分支没被拖着陪葬**：图文编译完成、产物登记了。
        let 步骤 = 仓储.任务仓储().list_steps(&任务标识).expect("查行");
        let 找 = |名字: &str| {
            步骤.iter()
                .find(|行| 行.name == 名字)
                .unwrap_or_else(|| panic!("找不到 {名字} 的行"))
        };
        assert_eq!(找("写母稿").status, StepStatus::Failed);
        assert_eq!(找("图文编译").status, StepStatus::Completed);
        assert_eq!(找("成片").status, StepStatus::Pending, "上游失败，它没跑");

        let 产物 = 仓储
            .产物仓储()
            .list_artifacts("p1", Some(&任务标识))
            .expect("查产物");
        assert!(
            产物.iter().any(|物| 物.path.ends_with("单元")),
            "并行分支完成的那步，产物照样登记"
        );
        assert!(
            成片.收到的输入.lock().expect("锁").is_empty(),
            "上游失败的步骤不该被调"
        );

        // 任务落 failed，错误里说清没跑起来的那一步是被谁挡的。
        // （步骤错误的口径是「第 N 步没做成」，被挡的步骤报名字。）
        let 任务 = 服务.载任务(&任务标识).expect("载任务");
        assert_eq!(任务.status, TaskStatus::Failed);
        let 错误 = 任务.error.unwrap_or_default();
        assert!(错误.contains("第 0 步没做成"), "失败原因要在：{错误}");
        assert!(错误.contains("故意失败"), "通道的话要带出来：{错误}");
        assert!(错误.contains("成片"), "被挡住的那步要说清：{错误}");
    }
}
