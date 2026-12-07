//! 创作命令：把前端意图翻译成编排层调用。
//!
//! 依据 `docs/ui.md` §4.6：创作工坊把数字人的人格与知识投影到具体表达形式，
//! 产物统一进 Artifacts，「我的作品」展示最近产物。
//!
//! 业务规则在 `vp_application::services::studio` 与 `services::multimodal`；
//! 这一层只做两件事：装配依赖、把结果摆成前后端之间的词汇。
//!
//! DTO 的类型名与字段名一个字都不改——它们是前后端之间的契约
//! （`apps/desktop/contract/studio.json`），改名要连着改契约。
//!
//! **命令按依赖拆开**：一个命令只拿它要用的仓储——
//! 桌面壳那边锁一次仓储就是一次全局停顿，为了列身份资产去锁住
//! 十几把锁不划算（`docs/kernel.md` §8.1 约束 3）。

use std::path::Path;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::Serialize;
use vp_domain::artifact::{Artifact, Modality, Provenance};
use vp_domain::events::{事件名, 标识事件};
use vp_domain::expression_asset::IdentityAsset;
use vp_domain::ports::{
    ArtifactRepository, AuditRepository, IdentityAssetRepository, MemoryRepository,
    SettingsRepository, SkillRepository,
};
use vp_domain::task::{Task, TaskExecutionOptions};

use crate::services::asset::{AssetService, 保存声音资产入参};
use crate::services::env::ExecutionEnv;
use crate::services::multimodal::{MultimodalRequest, MultimodalService};
use crate::services::studio::StudioService;

/// 一次创作的结果。
#[derive(Debug, Clone, Serialize)]
pub struct StudioRun {
    /// 跑完的任务。
    pub task: Task,
    /// 这一轮产出的产物。
    pub artifacts: Vec<Artifact>,
    /// 最终内容。
    pub output: String,
}

/// 一次多模态表达的结果。
#[derive(Debug, Clone, Serialize)]
pub struct MultimodalRun {
    /// 共享的内容中间层标识。
    ///
    /// 每个产物都记着它：这几个产物说的是同一件事。
    pub content_ir_id: String,
    /// 内容中间层在磁盘上的位置。
    pub content_ir_path: String,
    /// 这一轮产出的产物。
    pub artifacts: Vec<Artifact>,
}

/// 产物的内容。
///
/// 文本类产物给正文，二进制类产物给 base64——
/// 界面要能预览正文、播放音频、显示图片（`docs/ui.md` §5.6）。
#[derive(Debug, Clone, Serialize)]
pub struct ArtifactContent {
    /// 产物标识。
    pub artifact_id: String,
    /// 产物模态。
    pub modality: Modality,
    /// 媒体类型。
    pub mime_type: String,
    /// 产物在磁盘上的位置。
    pub path: String,
    /// 产物的字节数。
    pub size_bytes: i64,
    /// 文本类产物的正文。
    pub text: Option<String>,
    /// 二进制类产物的内容（base64）。
    pub data_base64: Option<String>,
}

/// 产物内容摘要。
///
/// **只给摘要，不给全文**：作品抽屉要能一眼看出这是什么，
/// 但正文要单独调「读产物内容」——详情页不该一次拉走整份作品。
#[derive(Debug, Clone, Serialize)]
pub struct ArtifactSummary {
    /// 媒体类型。
    pub mime_type: String,
    /// 产物的字节数。
    pub size_bytes: i64,
    /// 落库时记下的内容摘要（校验产物没被动过）。
    pub sha256: Option<String>,
    /// 产物文件还在不在磁盘上。
    ///
    /// 资产目录被清过就会不在——界面得说清「文件没了」，
    /// 不能让人对着一个空产物猜。
    pub file_exists: bool,
    /// 文本类产物的开头若干字。
    pub text_preview: Option<String>,
}

/// 产物详情：产物本体 + 溯源 + 内容摘要。
///
/// **溯源单列**：产物溯源是 `docs/kernel.md` §7.5 的硬要求，
/// 详情页不带着它，用户就看不出这作品是谁、凭哪一版人格做出来的。
#[derive(Debug, Clone, Serialize)]
pub struct ArtifactDetail {
    /// 产物本体。
    pub artifact: Artifact,
    /// 产物溯源。
    pub provenance: Option<Provenance>,
    /// 内容摘要。
    pub content: ArtifactSummary,
}

/// 创作命令：建任务、跑任务、看作品与溯源。
///
/// 依赖一次带齐：创作要读人格、知识与记忆，还要落产物与留痕
/// （`docs/kernel.md` §5.2）。执行环境由组合根装配好再交进来——
/// 这一层不碰具体存储实现（`docs/kernel.md` §8.1 约束 3）。
pub struct 创作命令<'a> {
    env: &'a ExecutionEnv<'a>,
    /// 技能仓储：挑技能要用。
    skills: &'a dyn SkillRepository,
    /// 记忆仓储：检索长期记忆要用。
    memory: &'a dyn MemoryRepository,
    /// 配置仓储：模型档案要用。
    settings: &'a dyn SettingsRepository,
    /// 审计仓储：执行通道的每次调用都要留痕（`docs/kernel.md` §2.9.1）。
    audits: &'a dyn AuditRepository,
    /// 当前数字人。
    person_id: String,
}

impl<'a> 创作命令<'a> {
    /// 造一个创作命令。
    pub fn new(
        env: &'a ExecutionEnv<'a>,
        skills: &'a dyn SkillRepository,
        memory: &'a dyn MemoryRepository,
        settings: &'a dyn SettingsRepository,
        audits: &'a dyn AuditRepository,
        person_id: &str,
    ) -> Self {
        Self {
            env,
            skills,
            memory,
            settings,
            audits,
            person_id: person_id.to_string(),
        }
    }

    /// 创作编排服务。
    fn service(&self) -> StudioService<'a> {
        StudioService::new(self.env)
            .with_skills(self.skills)
            .with_memory(self.memory)
            .with_settings(self.settings)
            .with_audit(self.audits)
    }

    /// 创建一个创作任务。
    ///
    /// 任务先落库，界面上立刻能看到它；跑起来是另一次调用。
    ///
    /// `options` 是用户选好的执行上下文（`docs/ui.md` §4.6.3）：
    /// 人格版本、知识范围、记忆范围、模型档案。
    /// 选项跟着任务走，隔一会儿才跑或者重试时用的还是同一份选择。
    pub fn 创建任务(
        &self,
        task_type: String,
        input: String,
        options: Option<TaskExecutionOptions>,
    ) -> Result<Task, String> {
        self.service()
            .create_task(&self.person_id, &task_type, &input, options)
            .map_err(to_string)
    }

    /// 跑一个创作任务。
    pub fn 跑任务(&self, task_id: String) -> Result<StudioRun, String> {
        let 结局 = self.service().run(&task_id).map_err(to_string)?;

        // 产物生成了就说一声：作品抽屉不用轮询就知道有新东西
        // （`docs/kernel.md` §9.2）。
        for 产物 in &结局.artifacts {
            self.发产物事件(产物);
        }

        Ok(StudioRun {
            task: 结局.task,
            artifacts: 结局.artifacts,
            output: 结局.output,
        })
    }

    /// 列出当前数字人的产物。
    pub fn 列出产物(&self) -> Result<Vec<Artifact>, String> {
        self.service().artifacts(&self.person_id).map_err(to_string)
    }

    /// 读出某个产物的溯源。
    pub fn 读产物溯源(&self, artifact_id: String) -> Result<Option<Provenance>, String> {
        self.service().provenance(&artifact_id).map_err(to_string)
    }

    /// 说一声「产物生成了」。
    fn 发产物事件(&self, 产物: &Artifact) {
        if let Some(events) = self.env.events {
            events.发布(&标识事件(事件名::产物已创建, &产物.artifact_id, &self.person_id));
        }
    }
}

/// 多模态表达命令：一次产出多个模态。
pub struct 表达命令<'a> {
    env: &'a ExecutionEnv<'a>,
    /// 身份资产：声音与视觉身份。
    identity_assets: &'a dyn IdentityAssetRepository,
    /// 当前数字人。
    person_id: String,
}

impl<'a> 表达命令<'a> {
    /// 造一个多模态表达命令。
    pub fn new(
        env: &'a ExecutionEnv<'a>,
        identity_assets: &'a dyn IdentityAssetRepository,
        person_id: &str,
    ) -> Self {
        Self {
            env,
            identity_assets,
            person_id: person_id.to_string(),
        }
    }

    /// 一次多模态表达。
    ///
    /// 一次调用产出多个模态，它们共享同一份内容中间层
    /// （`docs/kernel.md` §13.6）。
    pub fn 多模态表达(
        &self,
        input: String,
        modalities: Vec<Modality>,
        scopes: Vec<String>,
    ) -> Result<MultimodalRun, String> {
        let 服务 = MultimodalService::new(self.env, self.identity_assets);

        let 结局 = 服务
            .express(MultimodalRequest {
                person_id: self.person_id.clone(),
                task_id: None,
                input,
                modalities,
                scopes,
            })
            .map_err(to_string)?;

        // 产物生成了就说一声：作品抽屉不用轮询就知道有新东西
        // （`docs/kernel.md` §9.2）。
        for 产物 in &结局.artifacts {
            if let Some(events) = self.env.events {
                events.发布(&标识事件(事件名::产物已创建, &产物.artifact_id, &self.person_id));
            }
        }

        Ok(MultimodalRun {
            content_ir_id: 结局.ir.ir_id.clone(),
            // 中间层落在资产目录里：产物要指回它，磁盘上也得摸得着。
            content_ir_path: self
                .env
                .assets_dir
                .join("content-ir")
                .join(format!("{}.json", 结局.ir.ir_id))
                .to_string_lossy()
                .to_string(),
            artifacts: 结局.artifacts,
        })
    }
}

/// 身份资产命令：声音与视觉身份。
pub struct 身份资产命令<'a> {
    identity_assets: &'a dyn IdentityAssetRepository,
    /// 当前数字人。
    ///
    /// **主声音的标识要带上它**：一份实例一份声音，
    /// 标识是定出来的（`voice-{person_id}`），不是随机的。
    person_id: String,
}

impl<'a> 身份资产命令<'a> {
    /// 造一个身份资产命令。
    pub fn new(identity_assets: &'a dyn IdentityAssetRepository, person_id: &str) -> Self {
        Self {
            identity_assets,
            person_id: person_id.to_string(),
        }
    }

    /// 列出身份资产。
    ///
    /// 声音与视觉资产带着授权信息：界面上要让人看得见
    /// 「这个声音是谁的、还能用到什么时候」（`docs/kernel.md` §2.11）。
    pub fn 列出身份资产(&self) -> Result<Vec<IdentityAsset>, String> {
        self.identity_assets.list_assets(None).map_err(to_string)
    }

    /// 保存一份声音资产。
    ///
    /// **存的是新一版**：版本号 +1、校验和重算，旧版本留在清单里
    /// （`docs/kernel.md` §2.11）。
    ///
    /// 音调、语速超范围的**存不进去**——报错由领域层给出，
    /// 这一层不另写一套范围。
    pub fn 保存声音资产(&self, 入参: &保存声音资产入参) -> Result<IdentityAsset, String> {
        let 服务 = AssetService::new(self.identity_assets, &self.person_id);
        服务.保存声音资产(入参).map_err(to_string)
    }
}

/// 产物命令：读内容与导出。
///
/// 只拿产物仓储：这两件事不跑任务，也不需要人格与记忆。
pub struct 产物命令<'a> {
    artifacts: &'a dyn ArtifactRepository,
}

impl<'a> 产物命令<'a> {
    /// 造一个产物命令。
    pub fn new(artifacts: &'a dyn ArtifactRepository) -> Self {
        Self { artifacts }
    }

    /// 读出一个产物的详情。
    ///
    /// 详情 = 产物本体 + 溯源 + 内容摘要。溯源另有一个命令
    /// （`get_artifact_provenance`），这里带上它是因为详情页要一次看全：
    /// 产物是什么、从哪儿来、还在不在。
    pub fn 读产物详情(&self, artifact_id: String) -> Result<ArtifactDetail, String> {
        let 产物 = self
            .artifacts
            .load_artifact(&artifact_id)
            .map_err(to_string)?
            .ok_or_else(|| format!("找不到产物：{artifact_id}"))?;

        let 溯源 = self
            .artifacts
            .load_provenance(&artifact_id)
            .map_err(to_string)?;

        Ok(ArtifactDetail {
            content: 内容摘要(&产物),
            artifact: 产物,
            provenance: 溯源,
        })
    }

    /// 读出产物的内容。
    pub fn 读产物内容(&self, artifact_id: String) -> Result<ArtifactContent, String> {
        let 产物 = self
            .artifacts
            .load_artifact(&artifact_id)
            .map_err(to_string)?
            .ok_or_else(|| format!("找不到产物：{artifact_id}"))?;

        let 字节 = std::fs::read(&产物.path).map_err(|错误| format!("读取产物失败：{错误}"))?;
        let mime_type = 产物
            .mime_type
            .clone()
            .unwrap_or_else(|| "application/octet-stream".to_string());
        // 文本类产物给正文，二进制类产物给 base64：
        // 界面要能显示正文、播音频、看图片（`docs/ui.md` §5.6）。
        let 是文本 = mime_type.starts_with("text/") || mime_type == "application/json";

        Ok(ArtifactContent {
            artifact_id: 产物.artifact_id.clone(),
            modality: 产物.modality,
            mime_type,
            path: 产物.path.clone(),
            size_bytes: 产物.size_bytes.unwrap_or(字节.len() as i64),
            text: 是文本.then(|| String::from_utf8_lossy(&字节).to_string()),
            data_base64: (!是文本).then(|| BASE64.encode(&字节)),
        })
    }

    /// 导出一个产物。
    ///
    /// 导出是**拷贝**：原件还在资产目录里，导出件另存一份。
    /// 产物是数字人的劳动成果，不能因为导出一次就少了一份（`docs/kernel.md` §7.4）。
    pub fn 导出产物(&self, artifact_id: String, 导出目录: &Path) -> Result<String, String> {
        let 产物 = self
            .artifacts
            .load_artifact(&artifact_id)
            .map_err(to_string)?
            .ok_or_else(|| format!("找不到产物：{artifact_id}"))?;

        let 源 = std::path::PathBuf::from(&产物.path);
        if !源.exists() {
            return Err(format!("产物文件不在磁盘上：{}", 产物.path));
        }
        std::fs::create_dir_all(导出目录).map_err(|错误| format!("建导出目录失败：{错误}"))?;

        let 文件名 = 源
            .file_name()
            .map(|名| 名.to_string_lossy().to_string())
            .unwrap_or_else(|| 产物.artifact_id.clone());
        // 文件名带上产物标识：不同产物可能同名，导出件不能互相覆盖。
        let 目标 = 导出目录.join(format!("{}-{}", 产物.artifact_id, 文件名));
        std::fs::copy(&源, &目标).map_err(|错误| format!("导出失败：{错误}"))?;

        Ok(目标.to_string_lossy().to_string())
    }
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}

/// 摘要预览留多少字。
///
/// 够界面显示一行的量；再多就是正文了，正文有专门的命令。
const 摘要字数: usize = 200;

/// 算摘要时最多读多少字节。
///
/// 只读开头：视频、图片动辄几十兆，摘要不需要整个文件。
const 预览字节: usize = 4096;

/// 算一个产物的内容摘要。
///
/// 文件不在磁盘上时如实说不在——界面上不能拿一个猜的字节数充数
/// （`AGENTS.md` §9.1）。
fn 内容摘要(产物: &Artifact) -> ArtifactSummary {
    let mime_type = 产物
        .mime_type
        .clone()
        .unwrap_or_else(|| "application/octet-stream".to_string());

    let 文件 = std::fs::File::open(Path::new(&产物.path)).ok();
    let 文件在 = 文件.is_some();

    let mut 字节数 = 产物.size_bytes.unwrap_or(0);
    let mut 预览 = None;

    if let Some(文件) = &文件 {
        字节数 = 文件.metadata().map(|元| 元.len()).unwrap_or(0) as i64;
        // 文本类产物给开头一段；二进制不给——base64 的开头看不出是什么。
        let 是文本 = mime_type.starts_with("text/") || mime_type == "application/json";
        if 是文本 {
            预览 = 读开头(文件).map(|文本| 文本.chars().take(摘要字数).collect());
        }
    }

    ArtifactSummary {
        mime_type,
        size_bytes: 字节数,
        sha256: 产物.sha256.clone(),
        file_exists: 文件在,
        text_preview: 预览,
    }
}

/// 读文件开头的一段文本。
fn 读开头(文件: &std::fs::File) -> Option<String> {
    use std::io::Read;

    let mut 字节 = Vec::new();
    文件.take(预览字节 as u64).read_to_end(&mut 字节).ok()?;
    Some(String::from_utf8_lossy(&字节).to_string())
}
