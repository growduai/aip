//! CLI 外壳（detailed-design §14）：每命令 = 一个用例的薄壳；
//! `--json` 信封 + 退出码是唯一机器界面。

pub mod catalog;
pub mod chat;
pub mod document;
pub mod goal;
pub mod learn;
pub mod media;
pub mod model;
pub mod person;
pub mod provider;
pub mod task;
pub mod wizard;
use crate::app::workshop;
pub mod workspace;

async fn tree_of_commit(
    pool: &sqlx::SqlitePool,
    root: &Path,
    commit_id: &str,
) -> Result<Vec<crate::core::timeline::TreeEntry>> {
    let (th,): (String,) = sqlx::query_as("SELECT tree_hash FROM commits WHERE commit_id=?")
        .bind(commit_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AipError::Usage(format!("提交不存在：{commit_id}")))?;
    crate::core::timeline::tree_entries(pool, root, &th).await
}

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use serde_json::json;

use crate::core::workspace as ws;
use crate::error::{AipError, Result};

#[derive(Parser, Debug)]
#[command(name = "aip", version, about = "aip：本地数字人工作区 CLI")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Cmd,
    #[arg(long, global = true, value_name = "PATH", help = "工作区路径")]
    pub workspace: Option<std::path::PathBuf>,
    #[arg(long, global = true, help = "输出版本化 JSON 信封")]
    pub json: bool,
}

#[derive(Subcommand, Debug)]
pub enum Cmd {
    /// 制作数字人素材。运行 aip workshop help 查看命令表
    #[command(disable_help_flag = true)]
    Workshop {
        #[arg(long)]
        image_provider: Option<String>,
        #[arg(long)]
        voice_provider: Option<String>,
        /// 指定 models/<人物>/model.json
        #[arg(long)]
        model: Option<std::path::PathBuf>,
        /// 允许本次调用外部素材生成服务
        #[arg(long)]
        allow_remote: bool,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// 统一注册、查看和检查对话与媒体供应商
    Provider {
        #[command(subcommand)]
        command: provider::Command,
    },
    /// 工作区初始化、状态、备份
    Workspace {
        #[command(subcommand)]
        command: WorkspaceCmd,
    },
    /// 管理数字人
    Person {
        #[command(subcommand)]
        command: PersonCmd,
    },
    /// 配置模型后端（模型是运行依赖，不是数字人本身）
    Model {
        #[command(subcommand)]
        command: ModelCmd,
    },
    /// 会话管理
    Conversation {
        #[command(subcommand)]
        command: ConversationCmd,
    },
    /// 授权文档工作区与文档导入/查看
    Document {
        #[command(subcommand)]
        command: DocumentCmd,
    },
    /// 多步任务（状态机、审批、断点恢复）
    Task {
        #[command(subcommand)]
        command: TaskCmd,
    },
    /// 学习活动与候选规则审核
    Learn {
        #[command(subcommand)]
        command: LearnCmd,
    },
    /// 媒体供应商配置（可插拔：minimax/glm/…，决策 D7 修订）
    Media {
        #[command(subcommand)]
        command: MediaCmd,
    },
    /// 已审口播的配音候选：生成、预览、确认或拒绝
    Narration {
        #[command(subcommand)]
        command: NarrationCmd,
    },
    /// 从资料到成片的统一制作记录
    Production {
        #[command(subcommand)]
        command: ProductionCmd,
    },
    /// 表现配置绑定（通道 → 供应商，随 Person 提交版本化）
    Presentation {
        #[command(subcommand)]
        command: PresentationCmd,
    },
    /// 人格契约（编辑/发布/历史）
    Persona {
        #[command(subcommand)]
        command: PersonaCmd,
    },
    /// 产物查看与溯源
    Artifact {
        #[command(subcommand)]
        command: ArtifactCmd,
    },
    /// 生成语音（声音通道）
    Speak {
        person: String,
        #[arg(value_name = "TEXT")]
        text: String,
        #[arg(long, value_name = "ID", help = "缺省用 presentation 绑定")]
        provider: Option<String>,
        #[arg(long, value_name = "MODEL")]
        voice_model: Option<String>,
        #[arg(long)]
        production: Option<std::path::PathBuf>,
    },
    /// 生成图片（图片通道）
    Image {
        person: String,
        #[arg(value_name = "PROMPT")]
        prompt: String,
        #[arg(long, value_name = "ID", help = "缺省用 presentation 绑定")]
        provider: Option<String>,
        #[arg(long, value_name = "MODEL")]
        image_model: Option<String>,
    },
    /// 生成视频（视频通道；生成式为异步任务，--timeout 控制等待上限）
    Video {
        person: String,
        #[arg(value_name = "PROMPT")]
        prompt: String,
        #[arg(long, value_name = "ID", help = "缺省用 presentation 绑定")]
        provider: Option<String>,
        #[arg(long, value_name = "MODEL")]
        video_model: Option<String>,
        #[arg(long, value_name = "SECS", default_value = "600")]
        timeout: u64,
    },
    /// 恢复等待已提交的视频任务（超时/中断后用 task_id 恢复）
    VideoPoll {
        person: String,
        task_id: String,
        #[arg(long, value_name = "ID")]
        provider: Option<String>,
        #[arg(long, value_name = "SECS", default_value = "600")]
        timeout: u64,
    },
    /// 技能记录（Person 私有，经学习形成）
    Skill {
        #[command(subcommand)]
        command: SkillCmd,
    },
    /// 运行 Person 私有评测集
    Evaluate {
        #[command(subcommand)]
        command: EvaluateCmd,
    },
    /// 自动评测：任务经对话管线真实执行 → 草稿 → 断言 → 指标报告
    EvalAuto {
        person: String,
        #[arg(long, value_name = "SUITE")]
        suite: String,
        #[arg(long, value_name = "PROFILE")]
        model: String,
    },
    /// 与数字人自然语言对话
    Chat {
        /// Person ID 或精确显示名
        person: String,
        #[arg(long, value_name = "ID", help = "恢复指定会话")]
        conversation: Option<String>,
        #[arg(long, value_name = "TEXT", help = "单轮模式（脚本化）")]
        message: Option<String>,
        #[arg(
            long,
            value_name = "PROFILE",
            default_value = "",
            help = "默认使用数字人的 dialogue 绑定，未绑定则使用 mock"
        )]
        model: String,
        #[arg(long, help = "强制本地后端（M0 未实现，会报错）")]
        offline: bool,
        #[arg(
            long,
            value_name = "FILE",
            help = "语音提问：先转写为文本再进入对话（需 voice 通道 ASR 供应商）"
        )]
        audio: Option<String>,
    },
    /// 能力目录：命令表的机器可读视图（契约四格齐全）
    Capabilities,
    /// 数字人的自主工作目标
    Goal {
        #[arg(long)]
        person: String,
        #[command(subcommand)]
        command: goal::Command,
    },
    /// 检查 Python 项目快照，传 --confirm 快照摘要后在隔离副本中运行 unittest
    Code {
        #[arg(long)]
        person: String,
        project: String,
        #[arg(long)]
        confirm: Option<String>,
    },
    /// 已安装外部能力（协议 v1）
    Capability {
        #[command(subcommand)]
        command: CapabilityCmd,
    },
    /// 就绪度体检：schema、完整性、人格发布、通道绑定、凭据配置（只报告不修改）
    Doctor {
        /// 聚焦单个 Person（缺省体检全部）
        #[arg(long, value_name = "PERSON")]
        person: Option<String>,
    },
    /// 身份素材登记（素材本体入对象库；同 (person, 哈希) 幂等）
    Asset {
        #[command(subcommand)]
        command: AssetCmd,
    },
}

#[derive(Subcommand, Debug)]
pub enum CapabilityCmd {
    /// 扫描指定目录并校验 capability.toml，不执行能力程序
    Discover {
        #[arg(required = true, value_name = "DIR")]
        directories: Vec<PathBuf>,
    },
    /// 将能力登记到当前工作区（安装后默认禁用）
    Install { directory: PathBuf },
    /// 预检兼容升级，--apply 确认迁移安装与未完成制作
    Upgrade {
        directory: PathBuf,
        #[arg(long)]
        apply: bool,
    },
    /// 列出已安装能力及授权状态
    List,
    /// 列出已登记的操作及本工作区是否可用
    Operations,
    /// 校验上一版本并按需回滚
    Rollback {
        id: String,
        #[arg(long)]
        apply: bool,
    },
    /// 执行本地文件任务图（按依赖分批并行）
    Flow {
        #[arg(long)]
        person: String,
        plan: PathBuf,
        source: PathBuf,
    },
    /// 列出可用流水线，可按数字人过滤
    Pipelines {
        #[arg(long)]
        person: Option<String>,
    },
    /// 从工作区卸载能力并清除授权记录
    Uninstall { id: String },
    /// 启用已安装能力
    Enable { id: String },
    /// 禁用能力并阻止新调用
    Disable { id: String },
    /// 授予清单声明的一项权限
    Grant { id: String, permission: String },
    /// 撤销一项已授予权限
    Revoke { id: String, permission: String },
    /// 管理平台账号凭据（明文保存在工作区 config/accounts.json）
    #[command(subcommand)]
    Account(AccountCmd),
    /// 查看或设置某个数字人加载的能力
    Person {
        #[arg(value_name = "PERSON")]
        person: String,
        #[command(subcommand)]
        command: PersonCapabilityCmd,
    },
    /// 打印能力协议 v1 说明（Markdown）
    Protocol,
    /// 按规格生成能力脚手架目录：清单、入口、示例、自测脚本、README
    Scaffold {
        #[arg(value_name = "OUT_DIR")]
        out_dir: PathBuf,
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        summary: Option<String>,
        #[arg(long, value_name = "LANG", default_value = "python")]
        language: String,
        /// 操作名=一句话说明，可重复；第一个操作会带示例实现
        #[arg(long = "operation", value_name = "OP=DESC", required = true)]
        operations: Vec<String>,
        #[arg(long = "permission", value_name = "PERM")]
        permissions: Vec<String>,
    },
    /// 对单个已发现能力执行一次协议 v1 请求
    Invoke {
        #[arg(value_name = "CAPABILITY_DIR")]
        directory: PathBuf,
        #[arg(value_name = "TASK_DIR")]
        task_dir: PathBuf,
        #[arg(value_name = "REQUEST_JSON")]
        request: PathBuf,
        #[arg(long, default_value_t = 120)]
        timeout: u64,
        /// 为账号类操作注入平台账号凭据（按 options.platform 解析，格式 platform:id）
        #[arg(long, value_name = "PLATFORM:ID")]
        account: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum PersonCapabilityCmd {
    /// 列出该人物可加载的能力及当前状态
    List,
    /// 把能力加载给该人物
    Load {
        #[arg(value_name = "CAPABILITY")]
        id: String,
    },
    /// 从该人物卸下能力
    Unload {
        #[arg(value_name = "CAPABILITY")]
        id: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum AccountCmd {
    /// 列出已配置账号（不含 secret）
    List,
    /// 新增或覆盖账号；secret 从标准输入读取，不出现在命令行
    Set {
        #[arg(value_name = "PLATFORM")]
        platform: String,
        #[arg(value_name = "ID")]
        id: String,
        #[arg(long, value_name = "APPID")]
        appid: String,
        #[arg(long, value_name = "NOTE")]
        note: Option<String>,
    },
    /// 删除账号
    Remove {
        #[arg(value_name = "PLATFORM")]
        platform: String,
        #[arg(value_name = "ID")]
        id: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum ModelCmd {
    /// 创建/更新模型 profile（交互输入，或全部 --flags 非交互）
    Configure {
        #[arg(long, value_name = "ID")]
        id: Option<String>,
        #[arg(long, value_name = "PROVIDER")]
        provider: Option<String>,
        #[arg(long, value_name = "URL", help = "到 /v1 的 base；ollama 可省略")]
        endpoint: Option<String>,
        #[arg(long, value_name = "MODEL")]
        model: Option<String>,
        #[arg(
            long,
            value_name = "KEY",
            help = "API Key（决策 D17：明文写入工作区配置）"
        )]
        api_key: Option<String>,
        #[arg(
            long,
            value_name = "JSON",
            help = "供应商私有参数透传（如 GLM: {\"thinking\":{\"type\":\"disabled\"}}）"
        )]
        extra_json: Option<String>,
    },
    /// 列出模型 profile
    List,
    /// 连通性测试（不代表质量评测）
    Test { id: String },
}

#[derive(Subcommand, Debug)]
pub enum DocumentCmd {
    /// 授权目录管理
    Workspace {
        #[command(subcommand)]
        command: DocumentWorkspaceCmd,
    },
    /// 导入文档为 revision 1（须在授权目录内）
    Add {
        path: String,
        #[arg(long, value_name = "PERSON")]
        person: String,
    },
    /// 列出该 Person 的文档
    List {
        #[arg(long, value_name = "PERSON")]
        person: String,
    },
    /// 显示解析后的块结构
    Show {
        id: String,
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "REV")]
        revision: Option<i64>,
    },
    /// 在草稿区创建新文档（L1，不触碰外部目录）
    Draft {
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "NAME")]
        name: String,
        #[arg(long, value_name = "FILE", help = "初始内容文件；缺省创建空草稿")]
        from: Option<String>,
    },
    /// 提交 PatchSet 提案并输出预览（不生效）
    Patch {
        id: String,
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "REV")]
        base: i64,
        #[arg(long, value_name = "FILE", help = "PatchSet JSON 文件")]
        ops: String,
    },
    /// 应用已确认的 PatchSet（base 漂移即 E_CONFLICT）
    Apply {
        id: String,
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "FILE", help = "PatchSet JSON 文件")]
        patch_file: String,
    },
    /// 覆盖源文件（L3：审批卡片确认；目标哈希漂移即失效）
    Overwrite {
        id: String,
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "FILE", help = "PatchSet JSON 文件")]
        patch_file: String,
    },
    /// 检测源文件外部修改（必要时生成 external_change revision）
    Sync {
        id: String,
        #[arg(long, value_name = "PERSON")]
        person: String,
    },
    /// 两 revision 行级差异
    Diff {
        id: String,
        #[arg(long, value_name = "PERSON")]
        person: String,
        a: i64,
        b: i64,
    },
}

#[derive(Subcommand, Debug)]
pub enum DocumentWorkspaceCmd {
    /// 授权目录（路径规范化，symlink 逃逸被拒）
    Add {
        directory: String,
        #[arg(
            long,
            value_name = "LEVELS",
            help = "逗号分隔：read,draft,edit-copy,overwrite,external-send,delete"
        )]
        access: String,
        #[arg(long, value_name = "FMTS", help = "逗号分隔扩展名，默认 md,txt")]
        formats: Option<String>,
    },
    /// 列出授权
    List,
    /// 撤销授权
    Revoke { grant_id: String },
}

#[derive(Subcommand, Debug)]
pub enum NarrationCmd {
    /// 从已确认口播生成一个配音候选；相同请求自动复用未处理候选
    Generate {
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "TASK")]
        task: String,
        #[arg(long, value_name = "ID", help = "缺省用 presentation 绑定")]
        provider: Option<String>,
        #[arg(long, help = "显式授权调用配置的 TTS 服务")]
        allow_remote: bool,
        #[arg(long, help = "复用被拒绝后重新发起生成")]
        force: bool,
    },
    List {
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "TASK")]
        task: String,
        #[arg(long, value_name = "STATUS", help = "pending|accepted|rejected")]
        status: Option<String>,
    },
    Show {
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "TASK")]
        task: String,
        candidate: String,
    },
    /// 导出候选音频供人工试听
    Preview {
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "TASK")]
        task: String,
        candidate: String,
        #[arg(long)]
        output: PathBuf,
    },
    Reject {
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "TASK")]
        task: String,
        candidate: String,
        #[arg(long, value_name = "NOTE")]
        note: String,
    },
    /// 接受候选并写入任务录音；MP3 等音频会转换成 16 位 PCM WAV
    Accept {
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "TASK")]
        task: String,
        candidate: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum ProductionCmd {
    /// 创建制作记录并推进到第一个人工门；流水线由能力清单声明
    Create {
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "FILE")]
        source: PathBuf,
        #[arg(long, value_name = "TITLE")]
        title: Option<String>,
        #[arg(long, value_name = "GOAL", default_value = "production")]
        goal: String,
        /// 流水线名称或 能力ID:流水线名，当前人物仅有一个可用选项时可省略
        #[arg(long, value_name = "PIPELINE")]
        pipeline: Option<String>,
        #[arg(long, value_name = "N", default_value_t = 20)]
        max_chars: i64,
        #[arg(long, value_name = "N", default_value_t = 20)]
        subtitle_chars: i64,
    },
    List {
        #[arg(long, value_name = "PERSON")]
        person: String,
    },
    Status {
        #[arg(long, value_name = "PERSON")]
        person: String,
        production: String,
    },
    /// 推进到下一个人工门；不会自动批准任何审核
    Resume {
        #[arg(long, value_name = "PERSON")]
        person: String,
        production: String,
        /// 字数上限：缺省用创建制作时记下的值。
        #[arg(long, value_name = "N")]
        max_chars: Option<i64>,
        /// 字幕字数：缺省用创建制作时记下的值。
        #[arg(long, value_name = "N")]
        subtitle_chars: Option<i64>,
    },
    Doctor {
        #[arg(long, value_name = "PERSON")]
        person: String,
        production: String,
    },
    Export {
        #[arg(long, value_name = "PERSON")]
        person: String,
        production: String,
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Subcommand, Debug)]
pub enum TaskCmd {
    /// 预览单份资料写作请求，显式确认后调用模型
    Compose {
        #[arg(long)]
        person: String,
        #[arg(long)]
        profile: String,
        #[arg(long)]
        source: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long)]
        confirm_send: Option<String>,
    },
    /// 将指定人物已审核的顺序任务快照导出为母稿，不覆盖已有文件
    ExportMaster {
        id: String,
        #[arg(long)]
        person: String,
        #[arg(long)]
        output: PathBuf,
    },
    /// 从已审核的篇目之后续选
    Next {
        #[arg(long)]
        person: String,
        #[arg(long)]
        queue: PathBuf,
    },
    /// 将已声明的输入文件复制到待执行步骤
    Stage {
        id: String,
        step_id: String,
        input: String,
        source: PathBuf,
    },
    /// 创建任务（步骤来自 JSON：[{"kind":"draft","name":"...","content":"..."},
    /// {"kind":"review"},{"kind":"deliver"}]）
    Create {
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "TITLE")]
        title: String,
        #[arg(long, value_name = "GOAL")]
        goal: String,
        #[arg(long, value_name = "FILE", help = "步骤 JSON 文件")]
        steps: String,
    },
    List {
        #[arg(long, value_name = "PERSON")]
        person: Option<String>,
    },
    Show {
        id: String,
    },
    /// 运行到 review 门/完成/失败
    Run {
        id: String,
    },
    /// 暂停 / 恢复 / 取消 / 审阅接受
    Pause {
        id: String,
    },
    Resume {
        id: String,
    },
    Cancel {
        id: String,
    },
    /// 导入或核对已审口播的本地录音
    Recording {
        id: String,
        #[arg(long)]
        person: String,
        #[arg(long, requires = "script_sha256")]
        input: Option<PathBuf>,
        #[arg(long, requires = "input")]
        script_sha256: Option<String>,
    },
    ScriptReview {
        id: String,
        #[arg(long, conflicts_with = "revision")]
        return_note: Option<String>,
        #[arg(long)]
        revision: Option<PathBuf>,
    },
    Accept {
        id: String,
        #[arg(long)]
        script_sha256: Option<String>,
    },
    /// 人工回填 NeedsHuman 步骤结果：--confirm 附 --output（实际执行完成）
    /// 或 --reset（副作用未落地，允许重试）
    Resolve {
        id: String,
        step_id: String,
        #[arg(long, help = "确认步骤已实际执行并回填结果")]
        confirm: bool,
        #[arg(long, help = "核实副作用未落地，允许重试")]
        reset: bool,
        #[arg(long, value_name = "FILE", help = "输出引用 JSON 文件（confirm 必填）")]
        output: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum LearnCmd {
    /// 开始学习活动（可选绑定技能名，技能以 learning 态创建）
    Start {
        person: String,
        #[arg(value_name = "GOAL")]
        goal: Option<String>,
        #[arg(long, value_name = "NAME")]
        skill: Option<String>,
    },
    /// 列出待审候选（规则即记忆，D14）
    List { person: String },
    /// 审核候选：accept / edit / reject / expire
    Review {
        candidate_id: String,
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(
            long,
            value_name = "ACTION",
            default_value = "accept",
            help = "accept|edit|reject"
        )]
        action: String,
        #[arg(long, value_name = "TEXT", help = "edit 时的新内容 / reject 时的理由")]
        text: Option<String>,
        #[arg(long, value_name = "DURATION", help = "有效期（如 30d）")]
        expire: Option<String>,
        #[arg(long, value_name = "SUITE", help = "rule 类回归门：suite id")]
        suite: Option<String>,
        #[arg(long, value_name = "DOC", help = "rule 类回归门：产物文档 id")]
        artifact: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum SkillCmd {
    List {
        person: String,
    },
    Show {
        person: String,
        skill_id: String,
    },
    /// 记录一次练习（learning → practicing）
    Practice {
        person: String,
        skill_id: String,
    },
    /// 运行技能评测（绑定 suite 或 --suite；不改变状态）
    Evaluate {
        person: String,
        skill_id: String,
        #[arg(long, value_name = "SUITE")]
        suite: Option<String>,
        #[arg(long, value_name = "DOC")]
        artifact: String,
    },
    /// 人工确认 mastered（D10：须引用一次 pass 评测）
    Master {
        person: String,
        skill_id: String,
        #[arg(long, value_name = "EVAL_RUN_ID")]
        eval: String,
    },
    /// 回归检查（mastered 技能回归失败自动降级 practicing）
    Regression {
        person: String,
        skill_id: String,
        #[arg(long, value_name = "SUITE")]
        suite: Option<String>,
        #[arg(long, value_name = "DOC")]
        artifact: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum EvaluateCmd {
    /// 运行确定性断言（suite 相对产物文档）
    Run {
        person: String,
        #[arg(long, value_name = "SUITE")]
        suite: String,
        #[arg(long, value_name = "DOC")]
        artifact: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum MediaCmd {
    /// 媒体供应商管理
    Provider {
        #[command(subcommand)]
        command: MediaProviderCmd,
    },
}

#[derive(Subcommand, Debug)]
pub enum PresentationCmd {
    /// 数字人逐项生成、预览、确认与版本保存
    Studio {
        person: String,
        #[command(subcommand)]
        action: wizard::Command,
    },
    /// 从指定提交导出已发布人格、样音、形象和品牌视频 ZIP
    Bundle {
        person: String,
        #[arg(long)]
        commit: String,
        #[arg(long)]
        output: std::path::PathBuf,
    },
    /// 检查当前已提交数字人的音色及品牌素材
    Identity { person: String },
    /// 导入 AIP v3 品牌、音色参数、形象与片头片尾
    ImportModel {
        person: String,
        model: std::path::PathBuf,
        #[arg(long)]
        logo: Option<std::path::PathBuf>,
    },
    /// 显示当前绑定（dialogue/voice/image/video）
    Show { person: String },
    /// 绑定通道（voice/image/video → 媒体供应商；dialogue → 模型 profile）
    Configure {
        person: String,
        #[arg(long, value_name = "CHANNEL")]
        channel: String,
        #[arg(long, value_name = "ID", help = "媒体供应商 id 或模型 profile id")]
        provider: String,
        #[arg(long, value_name = "MODEL")]
        model: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum MediaProviderCmd {
    Add {
        #[arg(long, value_name = "ID")]
        id: Option<String>,
        #[arg(
            long,
            value_name = "PROVIDER",
            help = "minimax|glm|piper 或外部供应商名"
        )]
        provider: String,
        #[arg(long, value_name = "URL")]
        endpoint: String,
        #[arg(long, value_name = "KEY")]
        api_key: Option<String>,
        #[arg(long, value_name = "JSON", help = "通道模型 JSON")]
        models: Option<String>,
        /// builtin（缺省）| external——external 走进程 + 文件信封
        #[arg(long, value_name = "SCOPE")]
        scope: Option<String>,
        /// external 必配：可执行文件路径
        #[arg(long, value_name = "CMD")]
        command: Option<String>,
    },
    List,
}

#[derive(Subcommand, Debug)]
pub enum PersonaCmd {
    Diff {
        person: String,
        revision_id: String,
    },
    Restore {
        person: String,
        revision_id: String,
    },
    /// 显示当前发布契约与修订历史
    Show {
        #[arg(long, value_name = "PERSON")]
        person: String,
    },
    /// 编辑（产生新 draft 修订）
    Edit {
        #[arg(long, value_name = "PERSON")]
        person: String,
        #[arg(long, value_name = "FILE", help = "契约内容文件（Markdown）")]
        from: String,
    },
    /// 发布 draft 修订（同一时刻仅一份 published）
    Publish {
        #[arg(long, value_name = "PERSON")]
        person: String,
        revision_id: String,
    },
    /// 导出 published 正本给外部程序（文件或信封；X4）
    Export {
        #[arg(long, value_name = "PERSON")]
        person: String,
        /// 写入文件（缺省打进信封 data）
        #[arg(long, value_name = "FILE")]
        output: Option<String>,
    },
}

#[derive(Subcommand, Debug)]
pub enum AssetCmd {
    /// 登记素材文件（读文件 → 对象库 → 登记；同 (person, 哈希) 幂等返回既有行）
    Add {
        #[arg(long, value_name = "PERSON")]
        person: String,
        /// 素材文件路径
        file: String,
        /// image | voice | video | font | other（缺省按扩展名推断）
        #[arg(long, value_name = "KIND")]
        kind: Option<String>,
        /// 许可说明
        #[arg(long)]
        license: Option<String>,
        /// 备注
        #[arg(long)]
        notes: Option<String>,
    },
    /// 列出 Person 的身份素材
    List {
        #[arg(long, value_name = "PERSON")]
        person: String,
    },
    /// 显示素材登记与对象库位置
    Show { asset_id: String },
    /// 移除登记（不删对象库内容；确认加 --yes）
    Remove {
        asset_id: String,
        #[arg(long)]
        yes: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum ArtifactCmd {
    /// 列出 Person 产物
    List { person: String },
    /// 显示产物及其溯源链（run → tool_calls → base_refs）
    Show {
        artifact_id: String,
        #[arg(long, value_name = "PERSON")]
        person: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum ConversationCmd {
    /// 列出活跃会话（--person 按 ID/名称过滤）
    List {
        #[arg(long, value_name = "PERSON")]
        person: Option<String>,
    },
    /// 显示会话消息历史
    Show { id: String },
    /// 删除会话（软删；不影响已审核记忆/知识）
    Delete { id: String },
}

#[derive(Subcommand, Debug)]
pub enum PersonCmd {
    /// 修改基本信息或状态，恢复使用 active
    Update {
        person: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        bio: Option<String>,
        #[command(flatten)]
        details: crate::app::person::Details,
        #[arg(long,value_parser=["active","paused","archived"])]
        state: Option<String>,
    },
    /// 从数据库重建人物资料文件
    Repair { person: String },
    /// 创建数字人（交互输入，或 --name/--bio 非交互）
    Create {
        #[arg(long, value_name = "NAME")]
        name: Option<String>,
        #[arg(long, value_name = "TEXT")]
        bio: Option<String>,
        #[command(flatten)]
        details: crate::app::person::Details,
    },
    /// 列出全部数字人
    List,
    /// 显示某个数字人
    Show { id: String },
    /// 提交当前状态为不可变快照
    Commit {
        person: String,
        #[arg(short = 'm', value_name = "MSG")]
        message: String,
    },
    /// 分支管理
    Branch {
        #[command(subcommand)]
        command: BranchCmd,
    },
    /// 从审稿记录生成待审核的规则候选
    Feedback {
        person: String,
        #[arg(long)]
        commit: String,
        #[arg(long)]
        document: String,
        #[arg(long)]
        revision: String,
        #[arg(long)]
        note: String,
    },
    /// 导出指定提交的生产身份，可选附带一份已提交文档
    Handoff {
        person: String,
        #[arg(long)]
        commit: String,
        #[arg(long)]
        document: Option<String>,
    },
    /// 版本历史
    History {
        person: String,
        #[arg(long, value_name = "N", default_value = "20")]
        limit: i64,
    },
    /// 两个提交的树差异
    Diff {
        person: String,
        a: String,
        b: String,
    },
    /// 打标签
    Tag {
        person: String,
        name: String,
        commit: String,
    },
    /// 完整性自检
    Fsck { person: String },
    /// 合并分支（路径选边；冲突须 --decision 逐条裁决）
    Merge {
        person: String,
        source_branch: String,
        #[arg(long, value_name = "BRANCH")]
        into: Option<String>,
        #[arg(long = "decision", value_name = "PATH=ours|theirs")]
        decisions: Vec<String>,
    },
    /// 回滚到历史提交（生成新提交，不删历史）
    Revert { person: String, commit: String },
    /// 导出 .aip 包
    Export {
        person: String,
        #[arg(long, value_name = "FILE")]
        output: String,
    },
    /// 导入 .aip 包（校验通过才写入；同 ID 冲突转新副本）
    Import { file: String },
}

#[derive(Subcommand, Debug)]
pub enum BranchCmd {
    Create {
        person: String,
        name: String,
        #[arg(long, value_name = "REV")]
        from: Option<String>,
    },
    Checkout {
        person: String,
        name: String,
    },
    List {
        person: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum WorkspaceCmd {
    /// 比对旧制作队列，--apply 仅保存历史证据
    ImportHistory {
        #[arg(long)]
        person: String,
        #[arg(long)]
        progress: PathBuf,
        #[arg(long)]
        runs: PathBuf,
        #[arg(long)]
        queue: PathBuf,
        #[arg(long)]
        apply: bool,
    },
    /// 初始化工作区（不联网、不建 Person、不索密钥）
    Init {
        #[arg(long, value_name = "DIR", help = "工作区目录（默认当前目录）")]
        path: Option<std::path::PathBuf>,
        #[arg(long, help = "接管已有工作区：只补目录与迁移，不覆盖配置")]
        adopt: bool,
    },
    /// 显示工作区状态与健康摘要
    Status,
    /// 只读迁移预检：检查新工作区、配置、v0.1.0 绑定与活跃任务
    Preflight {
        #[arg(
            long,
            value_name = "FILE",
            help = "v0.1.0 workspace.toml；缺省只检查新工作区"
        )]
        legacy_config: Option<std::path::PathBuf>,
    },
    /// 以 knowledge_chunks 全量重建 FTS 索引（归档/恢复后的一致性修复）
    RebuildFts,
    /// 备份工作区（SQLite 一致副本 + 文件树 + 哈希清单）
    Backup {
        #[arg(long, value_name = "DIR", help = "备份输出目录（默认 <ws>/backups）")]
        output: Option<String>,
    },
    /// 从备份恢复（哈希全量校验 → 预览 → 确认换入；当前数据移入安全区）
    Restore {
        backup_dir: String,
        #[arg(long, help = "跳过交互确认（脚本化）")]
        yes: bool,
    },
}

pub async fn run() -> i32 {
    let cli = Cli::parse();
    if let Cmd::Workshop {
        image_provider,
        voice_provider,
        model,
        allow_remote,
        args,
    } = cli.command
    {
        return workshop::run(
            &ws::resolve(cli.workspace.as_deref()),
            model,
            allow_remote,
            args,
            cli.json,
            image_provider,
            voice_provider,
        )
        .await;
    }
    let json = cli.json;
    match dispatch(cli).await {
        Ok(()) => 0,
        Err(e) => {
            print_error(&e, json);
            e.exit_code()
        }
    }
}

async fn dispatch(cli: Cli) -> Result<()> {
    match cli.command {
        Cmd::Workshop { .. } => unreachable!("handled before workspace dispatch"),
        Cmd::Workspace { command: ws_cmd } => match ws_cmd {
            WorkspaceCmd::Init { path, adopt } => {
                let explicit = path.as_deref().or(cli.workspace.as_deref());
                let root = ws::resolve(explicit);
                let out = crate::app::workspace::init(&root, adopt).await?;
                workspace::print_init(&out, cli.json);
                Ok(())
            }
            WorkspaceCmd::Status => {
                let root = ws::resolve(cli.workspace.as_deref());
                let out = crate::app::workspace::status(&root).await?;
                workspace::print_status(&out, cli.json);
                Ok(())
            }
            WorkspaceCmd::ImportHistory {
                person,
                progress,
                runs,
                queue,
                apply,
            } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let _guard = ws::acquire_writer_lock(&root)?;
                let pool = crate::app::open_workspace(&root).await?;
                let p = crate::app::person::resolve(&pool, &person).await?;
                let result = crate::app::legacy::import(
                    &pool,
                    &p.person_id,
                    &progress,
                    &runs,
                    &queue,
                    apply,
                )
                .await?;
                if cli.json {
                    print_ok(result, true)
                } else {
                    println!("{}", serde_json::to_string_pretty(&result)?)
                }
                Ok(())
            }
            WorkspaceCmd::Preflight { legacy_config } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let out = crate::app::preflight::preflight(&root, legacy_config.as_deref()).await?;
                workspace::print_preflight(&out, cli.json);
                Ok(())
            }
            WorkspaceCmd::RebuildFts => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                let _guard = ws::acquire_writer_lock(&root)?;
                let (before, inserted) = crate::app::workspace::rebuild_fts(&pool).await?;
                pool.close().await;
                if cli.json {
                    print_ok(json!({"before": before, "inserted": inserted}), true);
                } else {
                    println!(
                        "FTS 重建完成：{} → {} 行（以 knowledge_chunks 为准）",
                        before, inserted
                    );
                    println!("复查：aip workspace status");
                }
                Ok(())
            }
            WorkspaceCmd::Backup { output } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                let out_dir = match output {
                    Some(d) => PathBuf::from(d),
                    None => root.join("backups"),
                };
                let _guard = ws::acquire_writer_lock(&root)?;
                let m = crate::app::backup::backup(&root, &out_dir, &pool).await?;
                pool.close().await;
                if cli.json {
                    print_ok(serde_json::to_value(&m).expect("serialize"), true);
                } else {
                    println!(
                        "备份完成：{} 个文件，schema 版本 {}",
                        m.files.len(),
                        m.schema_version
                    );
                }
                Ok(())
            }
            WorkspaceCmd::Restore { backup_dir, yes } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                let bdir = PathBuf::from(&backup_dir);
                let _guard = ws::acquire_writer_lock(&root)?;
                let preview = crate::app::backup::restore_prepare(&pool, &root, &bdir).await?;
                pool.close().await;
                if !yes {
                    println!(
                        "⚠ 恢复将覆盖当前工作区数据（当前数据移入 backups/pre-restore-*）\n  备份：{backup_dir}\n  预览：{}",
                        preview.display()
                    );
                    print!("确认换入？[a] 确认  [n] 取消：");
                    use std::io::Write as _;
                    let _ = std::io::stdout().flush();
                    let mut line = String::new();
                    std::io::stdin().read_line(&mut line)?;
                    if line.trim() != "a" {
                        return Err(AipError::PolicyDenied("用户取消恢复".into()));
                    }
                }
                let pool = crate::app::open_workspace(&root).await?;
                // 预览阶段的工作区写锁仍然有效。
                crate::app::backup::restore_swap_in(&pool, &root, &preview).await?;
                pool.close().await;
                if cli.json {
                    print_ok(json!({"restored": true}), true);
                } else {
                    println!("恢复完成；建议 aip workspace status 核对。");
                }
                Ok(())
            }
        },
        Cmd::Conversation { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let res = match command {
                ConversationCmd::List { person } => {
                    let pid = match person.as_deref() {
                        Some(spec) => {
                            let p = crate::app::person::resolve(&pool, spec).await?;
                            Some(p.person_id)
                        }
                        None => None,
                    };
                    let cs = crate::app::conversation::list(&pool, pid.as_deref()).await?;
                    chat::print_conversations(&cs, cli.json);
                    Ok(())
                }
                ConversationCmd::Show { id } => {
                    let msgs = crate::app::conversation::messages(&pool, &id).await?;
                    chat::print_messages(&msgs, cli.json);
                    Ok(())
                }
                ConversationCmd::Delete { id } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    crate::app::conversation::soft_delete(&pool, &id).await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(json!({"deleted": id}), true);
                    } else {
                        println!("会话已删除：{id}");
                    }
                    return Ok(());
                }
            };
            pool.close().await;
            res
        }
        Cmd::Document { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let res = match command {
                DocumentCmd::Workspace { command } => match command {
                    DocumentWorkspaceCmd::Add {
                        directory,
                        access,
                        formats,
                    } => {
                        let levels: Vec<String> =
                            access.split(',').map(|s| s.trim().to_string()).collect();
                        let fmts: Vec<String> = formats
                            .map(|f| f.split(',').map(|s| s.trim().to_string()).collect())
                            .unwrap_or_else(|| {
                                crate::app::document::DEFAULT_FORMATS
                                    .iter()
                                    .map(|s| s.to_string())
                                    .collect()
                            });
                        let _guard = ws::acquire_writer_lock(&root)?;
                        let g = crate::app::document::grant_add(
                            &pool,
                            Path::new(&directory),
                            &levels,
                            &fmts,
                        )
                        .await?;
                        pool.close().await;
                        document::print_grant(&g, cli.json);
                        return Ok(());
                    }
                    DocumentWorkspaceCmd::List => {
                        let gs = crate::app::document::grant_list(&pool).await?;
                        pool.close().await;
                        document::print_grants(&gs, cli.json);
                        Ok(())
                    }
                    DocumentWorkspaceCmd::Revoke { grant_id } => {
                        let _guard = ws::acquire_writer_lock(&root)?;
                        crate::app::document::grant_revoke(&pool, &grant_id).await?;
                        pool.close().await;
                        println!("授权已撤销：{grant_id}");
                        Ok(())
                    }
                },
                DocumentCmd::Add { path, person } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let o =
                        crate::app::document::import(&pool, &root, &p.person_id, Path::new(&path))
                            .await?;
                    pool.close().await;
                    document::print_import(&o, cli.json);
                    Ok(())
                }
                DocumentCmd::List { person } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let docs = crate::app::document::doc_list(&pool, &p.person_id).await?;
                    pool.close().await;
                    document::print_docs(&docs, cli.json);
                    Ok(())
                }
                DocumentCmd::Show {
                    id,
                    person,
                    revision,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let rev = revision.unwrap_or(0);
                    let blocks = crate::app::document::doc_blocks(
                        &pool,
                        &root,
                        &p.person_id,
                        &id,
                        if rev == 0 { None } else { Some(rev) },
                    )
                    .await?;
                    let current: (i64,) = sqlx::query_as(
                        "SELECT current_revision FROM documents WHERE person_id=? AND document_id=?",
                    )
                    .bind(&p.person_id)
                    .bind(&id)
                    .fetch_one(&pool)
                    .await?;
                    pool.close().await;
                    document::print_blocks(
                        &id,
                        if rev == 0 { current.0 } else { rev },
                        &blocks,
                        cli.json,
                    );
                    Ok(())
                }
                DocumentCmd::Draft { person, name, from } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let content = match from {
                        Some(f) => std::fs::read_to_string(&f)?,
                        None => String::new(),
                    };
                    let o = crate::app::document::draft_create(
                        &pool,
                        &root,
                        &p.person_id,
                        &name,
                        &content,
                    )
                    .await?;
                    pool.close().await;
                    document::print_import(&o, cli.json);
                    Ok(())
                }
                DocumentCmd::Patch {
                    id,
                    person,
                    base,
                    ops,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let ops_json = std::fs::read_to_string(&ops)?;
                    let ops: Vec<crate::services::patch::PatchOp> =
                        serde_json::from_str(&ops_json)?;
                    let patch = crate::app::document::patch_propose(
                        &pool,
                        &root,
                        &p.person_id,
                        &id,
                        base,
                        ops,
                    )
                    .await?;
                    pool.close().await;
                    document::print_patch(&patch, cli.json);
                    Ok(())
                }
                DocumentCmd::Apply {
                    id,
                    person,
                    patch_file,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let body = std::fs::read_to_string(&patch_file)?;
                    let patch: crate::services::patch::PatchSet = serde_json::from_str(&body)?;
                    if patch.document_id != id {
                        return Err(AipError::Usage("PatchSet 与目标文档不一致".into()));
                    }
                    let new_rev =
                        crate::app::document::patch_apply(&pool, &root, &p.person_id, &patch)
                            .await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(json!({"document_id": id, "revision": new_rev}), true);
                    } else {
                        println!("已提交：{id} → rev {new_rev}");
                    }
                    Ok(())
                }
                DocumentCmd::Overwrite {
                    id,
                    person,
                    patch_file,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let body = std::fs::read_to_string(&patch_file)?;
                    let patch: crate::services::patch::PatchSet = serde_json::from_str(&body)?;
                    if patch.document_id != id {
                        return Err(AipError::Usage("PatchSet 与目标文档不一致".into()));
                    }
                    // 审批卡片（§14.3）：目标 + 影响 + 哈希绑定 + 有效期
                    let (grant_id, rel_path): (String, String) = sqlx::query_as(
                        "SELECT grant_id, rel_path FROM documents WHERE person_id=? AND document_id=? AND status='active'",
                    )
                    .bind(&p.person_id)
                    .bind(&id)
                    .fetch_one(&pool)
                    .await?;
                    if grant_id.starts_with("draft:") {
                        return Err(AipError::PolicyDenied(
                            "草稿无源文件；用 aip document patch/apply".into(),
                        ));
                    }
                    let (root_path,): (String,) =
                        sqlx::query_as("SELECT root_path FROM workspace_grants WHERE grant_id=?")
                            .bind(&grant_id)
                            .fetch_one(&pool)
                            .await?;
                    let source = Path::new(&root_path).join(&rel_path);
                    let current_hash = crate::ids::sha256_hex(&std::fs::read(&source)?);
                    let req = crate::app::approval::create(
                        &pool,
                        &p.person_id,
                        "overwrite",
                        &source.display().to_string(),
                        &current_hash,
                        &format!(
                            "用基于 rev {} 的补丁覆盖源文件（{} 操作）",
                            patch.base_revision,
                            patch.ops.len()
                        ),
                    )
                    .await?;
                    pool.close().await;
                    if !cli.json {
                        println!("⚠ 覆盖源文件  {}", req.target_path);
                        println!("  操作：overwrite（{}）", req.risk_level);
                        println!(
                            "  变更：{} 操作（预览: aip document diff）",
                            patch.ops.len()
                        );
                        println!(
                            "  当前文件哈希：sha256:{}  审批基于哈希：sha256:{}",
                            &current_hash[..12],
                            &current_hash[..12]
                        );
                        println!("  [a] 确认  [n] 拒绝  有效期至 {}", req.expires_at);
                        print!("选择：");
                        use std::io::Write as _;
                        let _ = std::io::stdout().flush();
                        let mut line = String::new();
                        std::io::stdin().read_line(&mut line)?;
                        match line.trim() {
                            "a" => {}
                            "n" => {
                                let pool = crate::app::open_workspace(&root).await?;
                                crate::app::approval::deny(
                                    &pool,
                                    &req.approval_id,
                                    "user rejected",
                                )
                                .await?;
                                pool.close().await;
                                return Err(AipError::PolicyDenied("用户拒绝覆盖源文件".into()));
                            }
                            other => {
                                return Err(AipError::Usage(format!("无效选择：{other}")));
                            }
                        }
                    } else {
                        // 非交互模式必须显式带上已批准的 approval_id（脚本化）
                        pool.close().await;
                        return Err(AipError::PolicyDenied(format!(
                            "--json 模式不接受交互确认；先经交互批准后用 --approval {} 执行",
                            req.approval_id
                        )));
                    }
                    let pool = crate::app::open_workspace(&root).await?;
                    crate::app::approval::approve(&pool, &req.approval_id).await?;
                    let new_rev = crate::app::document::overwrite_source(
                        &pool,
                        &root,
                        &p.person_id,
                        &patch,
                        &req.approval_id,
                    )
                    .await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(
                            json!({"document_id": id, "revision": new_rev, "approval": req.approval_id}),
                            true,
                        );
                    } else {
                        println!("已覆盖源文件：{id} → rev {new_rev}（前版已备份，可撤销）");
                    }
                    Ok(())
                }
                DocumentCmd::Sync { id, person } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let r = crate::app::document::sync_external(&pool, &root, &p.person_id, &id)
                        .await?;
                    pool.close().await;
                    match r {
                        Some(rev) if !cli.json => println!("检测到外部修改，生成 external_change rev {rev}；基于旧 revision 的补丁将被拒绝"),
                        Some(rev) => print_ok(json!({"external_change": rev}), true),
                        None if !cli.json => println!("无外部修改"),
                        None => print_ok(json!({"external_change": null}), true),
                    }
                    Ok(())
                }
                DocumentCmd::Diff { id, person, a, b } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let d = crate::app::document::doc_diff(&pool, &root, &p.person_id, &id, a, b)
                        .await?;
                    pool.close().await;
                    document::print_diff(&d, cli.json);
                    Ok(())
                }
            };
            pool.close().await;
            res
        }
        Cmd::Task { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let needs_lock = !matches!(
                command,
                TaskCmd::Next { .. } | TaskCmd::List { .. } | TaskCmd::Show { .. }
            );
            // 写锁在任务执行期间一直持有，守卫随作用域结束释放。
            let _guard = if needs_lock {
                Some(ws::acquire_writer_lock(&root)?)
            } else {
                None
            };
            let res = async {
                match command {
                    TaskCmd::ExportMaster { id, person, output } => {
                        let p = crate::app::person::resolve(&pool, &person).await?;
                        let result =
                            crate::app::sequence::export_master(&pool, &p.person_id, &id, &output)
                                .await?;
                        if cli.json {
                            print_ok(result, true)
                        } else {
                            println!("母稿已导出 {}", output.display())
                        }
                        Ok(())
                    }
                    TaskCmd::Compose {
                        person,
                        profile,
                        source,
                        output,
                        confirm_send,
                    } => {
                        let result = crate::app::compose::compose(
                            &pool,
                            &person,
                            &profile,
                            &source,
                            &output,
                            confirm_send.as_deref(),
                        )
                        .await?;
                        if cli.json {
                            print_ok(result, true)
                        } else {
                            println!("{}", serde_json::to_string_pretty(&result)?)
                        }
                        Ok(())
                    }
                    TaskCmd::Next { person, queue } => {
                        let p = crate::app::person::resolve(&pool, &person).await?;
                        let rows = serde_json::from_slice(&std::fs::read(queue)?)?;
                        let queue = crate::app::sequence::Queue::parse(&rows)?;
                        let result = json!({"next":queue.next(&pool,&p.person_id).await?});
                        if cli.json {
                            print_ok(result, true)
                        } else {
                            println!("{result}")
                        }
                        Ok(())
                    }
                    TaskCmd::Stage {
                        id,
                        step_id,
                        input,
                        source,
                    } => {
                        let digest =
                            crate::app::task::stage(&pool, &root, &id, &step_id, &input, &source)
                                .await?;
                        if cli.json {
                            print_ok(json!({"path":input,"sha256":digest}), true);
                        } else {
                            println!("已暂存 {input} {digest}");
                        }
                        Ok(())
                    }
                    TaskCmd::Create {
                        person,
                        title,
                        goal,
                        steps,
                    } => {
                        let p = crate::app::person::resolve(&pool, &person).await?;
                        let body = std::fs::read_to_string(&steps)?;
                        let specs: Vec<crate::app::task::StepSpec> = serde_json::from_str(&body)?;
                        let id =
                            crate::app::task::create(&pool, &p.person_id, &title, &goal, &specs)
                                .await?;
                        if cli.json {
                            print_ok(json!({"task_id": id}), true);
                        } else {
                            println!("任务已创建：{id}（Planned）");
                            println!("下一步：aip task run {id}");
                        }
                        Ok(())
                    }
                    TaskCmd::List { person } => {
                        let pid = match person.as_deref() {
                            Some(spec) => {
                                Some(crate::app::person::resolve(&pool, spec).await?.person_id)
                            }
                            None => None,
                        };
                        let ts = crate::app::task::list(&pool, pid.as_deref()).await?;
                        task::print_list(&ts, cli.json);
                        Ok(())
                    }
                    TaskCmd::Show { id } => {
                        let t = crate::app::task::show(&pool, &id).await?;
                        task::print_show(&t, cli.json);
                        Ok(())
                    }
                    TaskCmd::Run { id } => {
                        let state = crate::app::task::run(&pool, &root, &id).await?;
                        task::print_state(&id, &state, cli.json);
                        Ok(())
                    }
                    TaskCmd::Pause { id } => {
                        crate::app::task::pause(&pool, &id).await?;
                        task::print_state(&id, "Paused", cli.json);
                        Ok(())
                    }
                    TaskCmd::Resume { id } => {
                        // Paused → 继续运行；NeedsHuman → 先 resolve 回填核实结果（不盲目重跑）
                        let (state, _): (String, String) =
                            sqlx::query_as("SELECT state, person_id FROM tasks WHERE task_id=?")
                                .bind(&id)
                                .fetch_one(&pool)
                                .await?;
                        let state = match state.as_str() {
                            "NeedsHuman" => {
                                return Err(AipError::PolicyDenied(
                                    "任务处于 NeedsHuman；先 aip task resolve <task-id> <step-id> --confirm|--reset 回填核实结果，再 resume，或 cancel".into(),
                                ));
                            }
                            _ => crate::app::task::run(&pool, &root, &id).await?,
                        };
                        task::print_state(&id, &state, cli.json);
                        Ok(())
                    }
                    TaskCmd::Resolve {
                        id,
                        step_id,
                        confirm,
                        reset,
                        output,
                    } => {
                        if !confirm && !reset {
                            return Err(AipError::Usage("需指定 --confirm 或 --reset".into()));
                        }
                        let refs = match output.as_deref() {
                            Some(f) => {
                                let body = std::fs::read_to_string(f)?;
                                Some(serde_json::from_str::<serde_json::Value>(&body)?)
                            }
                            None if confirm => {
                                return Err(AipError::Usage(
                                    "--confirm 需附 --output <json> 回填真实结果（无证据不放行）"
                                        .into(),
                                ));
                            }
                            None => None,
                        };
                        let state =
                            crate::app::task::resolve_step(&pool, &id, &step_id, confirm, refs)
                                .await?;
                        task::print_state(&id, &state, cli.json);
                        Ok(())
                    }
                    TaskCmd::Cancel { id } => {
                        crate::app::task::cancel(&pool, &id).await?;
                        task::print_state(&id, "Cancelled", cli.json);
                        Ok(())
                    }
                    TaskCmd::Recording {
                        id,
                        person,
                        input,
                        script_sha256,
                    } => {
                        let p = crate::app::person::resolve(&pool, &person).await?;
                        let result = crate::app::recording::recording(
                            &pool,
                            &root,
                            &p.person_id,
                            &id,
                            input.as_deref(),
                            script_sha256.as_deref(),
                        )
                        .await?;
                        if cli.json {
                            print_ok(result, true)
                        } else {
                            println!("{}", serde_json::to_string_pretty(&result)?)
                        }
                        Ok(())
                    }
                    TaskCmd::ScriptReview {
                        id,
                        return_note,
                        revision,
                    } => {
                        let data = crate::app::script_review::review(
                            &pool,
                            &root,
                            &id,
                            return_note.as_deref(),
                            revision.as_deref(),
                        )
                        .await?;
                        if cli.json {
                            print_ok(data, true)
                        } else {
                            println!("{}", serde_json::to_string_pretty(&data)?)
                        }
                        Ok(())
                    }
                    TaskCmd::Accept { id, script_sha256 } => {
                        crate::app::task::accept_checked(&pool, &id, script_sha256.as_deref())
                            .await?;
                        task::print_state(&id, "Completed", cli.json);
                        Ok(())
                    }
                }
            };
            let res = res.await;
            pool.close().await;
            res
        }
        Cmd::Learn { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let res = match command {
                LearnCmd::Start {
                    person,
                    goal,
                    skill,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let goal_text = goal.unwrap_or_else(|| "未填写目标".into());
                    let (activity, sid) = crate::app::learning::start(
                        &pool,
                        &p.person_id,
                        &goal_text,
                        skill.as_deref(),
                    )
                    .await?;
                    pool.close().await;
                    learn::print_started(&activity, &sid, cli.json);
                    Ok(())
                }
                LearnCmd::List { person } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let cs = crate::services::memory::list_pending(&pool, &p.person_id).await?;
                    pool.close().await;
                    learn::print_candidates(&cs, cli.json);
                    Ok(())
                }
                LearnCmd::Review {
                    candidate_id,
                    person,
                    action,
                    text,
                    expire,
                    suite,
                    artifact,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let until = expire.as_ref().map(|e| {
                        // 简单时长：Nd → now + N 天（D11：只支持天）
                        let days: i64 = e
                            .strip_suffix('d')
                            .and_then(|n| n.parse().ok())
                            .unwrap_or(30);
                        let t = time::OffsetDateTime::now_utc() + time::Duration::days(days);
                        t.format(&time::format_description::well_known::Rfc3339)
                            .expect("rfc3339")
                    });
                    match action.as_str() {
                        "accept" => {
                            let (memory_id, report) = crate::app::learning::accept_rule_candidate(
                                &pool,
                                &root,
                                &p.person_id,
                                &candidate_id,
                                until.as_deref(),
                                suite.as_deref(),
                                artifact.as_deref(),
                                "scripted",
                            )
                            .await?;
                            pool.close().await;
                            learn::print_review_done(
                                &candidate_id,
                                "accept",
                                memory_id.as_deref(),
                                report.as_ref(),
                                cli.json,
                            );
                            Ok(())
                        }
                        "edit" => {
                            let text = text
                                .clone()
                                .ok_or_else(|| AipError::Usage("edit 需要 --text 新内容".into()))?;
                            crate::services::memory::edit(
                                &pool,
                                &p.person_id,
                                &candidate_id,
                                &text,
                            )
                            .await?;
                            pool.close().await;
                            learn::print_review_done(&candidate_id, "edit", None, None, cli.json);
                            Ok(())
                        }
                        "reject" => {
                            let reason = text.clone().unwrap_or_default();
                            crate::services::memory::reject(
                                &pool,
                                &p.person_id,
                                &candidate_id,
                                &reason,
                            )
                            .await?;
                            pool.close().await;
                            learn::print_review_done(&candidate_id, "reject", None, None, cli.json);
                            Ok(())
                        }
                        other => Err(AipError::Usage(format!(
                            "未知审核动作 {other}（accept|edit|reject）"
                        ))),
                    }
                }
            };
            // 各分支已自行 close（重复 close 为 no-op）
            pool.close().await;
            res
        }
        Cmd::Skill { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            match command {
                SkillCmd::List { person } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
                        "SELECT skill_id, name, goal, state FROM skills WHERE person_id=? ORDER BY created_at",
                    )
                    .bind(&p.person_id)
                    .fetch_all(&pool)
                    .await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(
                            serde_json::Value::Array(
                                rows.iter()
                                    .map(|(skill_id, name, goal, state)| {
                                        json!({"skill_id": skill_id, "name": name, "goal": goal, "state": state})
                                    })
                                    .collect(),
                            ),
                            true,
                        );
                    } else if rows.is_empty() {
                        println!("（该 Person 没有技能记录）");
                    } else {
                        for (skill_id, name, goal, state) in rows {
                            println!("{}  {:<12} {:<10} {}", skill_id, name, state, goal);
                        }
                    }
                    Ok(())
                }
                SkillCmd::Show { person, skill_id } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let row: Option<(String, String, String, String, Option<String>)> = sqlx::query_as(
                        "SELECT skill_id, name, goal, state, mastery_revision FROM skills WHERE person_id=? AND skill_id=?",
                    )
                    .bind(&p.person_id)
                    .bind(&skill_id)
                    .fetch_optional(&pool)
                    .await?;
                    pool.close().await;
                    let Some((sid, name, goal, state, mastery)) = row else {
                        return Err(AipError::Usage(format!("技能不存在：{skill_id}")));
                    };
                    if cli.json {
                        print_ok(
                            json!({"skill_id": sid, "name": name, "goal": goal, "state": state, "mastery_revision": mastery}),
                            true,
                        );
                    } else {
                        println!("技能：{sid}");
                        println!("名称：{name}  状态：{state}");
                        println!("目标：{goal}");
                        let mastery_disp = mastery.clone().unwrap_or_else(|| "-".into());
                        println!("掌握依据：{mastery_disp}");
                    }
                    Ok(())
                }
                SkillCmd::Practice { person, skill_id } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let state =
                        crate::app::learning::practice(&pool, &p.person_id, &skill_id).await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(json!({"skill_id": skill_id, "state": state}), true);
                    } else {
                        println!("技能 {skill_id} → {state}");
                    }
                    Ok(())
                }
                SkillCmd::Evaluate {
                    person,
                    skill_id,
                    suite,
                    artifact,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let r = crate::app::learning::evaluate(
                        &pool,
                        &root,
                        &p.person_id,
                        &skill_id,
                        suite.as_deref(),
                        &artifact,
                        "cli",
                    )
                    .await?;
                    pool.close().await;
                    learn::print_eval(&r, cli.json);
                    if !cli.json && r.verdict == "pass" {
                        println!(
                            "确认 mastered：aip skill master {} {} --eval {}",
                            person, skill_id, r.eval_run_id
                        );
                    }
                    Ok(())
                }
                SkillCmd::Master {
                    person,
                    skill_id,
                    eval,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    crate::app::learning::master(&pool, &p.person_id, &skill_id, &eval).await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(
                            json!({"skill_id": skill_id, "state": "mastered", "mastery_revision": eval}),
                            true,
                        );
                    } else {
                        println!("技能 {skill_id} → mastered（依据 {eval}，已审计）");
                    }
                    Ok(())
                }
                SkillCmd::Regression {
                    person,
                    skill_id,
                    suite,
                    artifact,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let (state, r) = crate::app::learning::regression_check(
                        &pool,
                        &root,
                        &p.person_id,
                        &skill_id,
                        suite.as_deref().unwrap_or(""),
                        &artifact,
                        "cli",
                    )
                    .await?;
                    pool.close().await;
                    learn::print_eval(&r, cli.json);
                    if !cli.json {
                        println!(
                            "技能状态：{state}{}",
                            if state == "practicing" && r.verdict != "pass" {
                                "（回归失败，已从 mastered 降级）"
                            } else {
                                ""
                            }
                        );
                    }
                    Ok(())
                }
            }
        }
        Cmd::Evaluate { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            match command {
                EvaluateCmd::Run {
                    person,
                    suite,
                    artifact,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let r = crate::app::learning::run_suite(
                        &pool,
                        &root,
                        &p.person_id,
                        &suite,
                        &artifact,
                        "cli",
                    )
                    .await?;
                    pool.close().await;
                    learn::print_eval(&r, cli.json);
                    Ok(())
                }
            }
        }
        Cmd::Provider { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let value = provider::run(&pool, &root, command, cli.json).await?;
            if cli.json {
                print_ok(value, true)
            } else {
                println!("{}", serde_json::to_string_pretty(&value)?);
            }
            Ok(())
        }
        Cmd::Media { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            match command {
                MediaCmd::Provider {
                    command:
                        MediaProviderCmd::Add {
                            id,
                            provider,
                            endpoint,
                            api_key,
                            models,
                            scope,
                            command,
                        },
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let scope = match scope.as_deref() {
                        None | Some("builtin") => "builtin".to_string(),
                        Some("external") => "external".to_string(),
                        Some(other) => {
                            return Err(AipError::Usage(format!(
                                "--scope 要是 builtin|external 之一，收到：{other}"
                            )))
                        }
                    };
                    if scope == "external" {
                        // X2：白名单只管内置；external 供应商任意 id + 必配 command
                        if command.as_deref().map(str::trim).unwrap_or("").is_empty() {
                            return Err(AipError::Usage(
                                "scope=external 必配 --command（可执行文件路径，调用契约见 vai aip.md §四.1）".into(),
                            ));
                        }
                    } else if !crate::adapters::media::BUILTIN_PROVIDERS
                        .contains(&provider.as_str())
                    {
                        return Err(AipError::Usage(format!(
                            "未知内置媒体供应商：{provider}（{}）",
                            crate::adapters::media::dispatch_hint()
                        )));
                    }
                    let cfg = crate::config::MediaProviderConfig {
                        id: id.unwrap_or_else(|| media::auto_provider_id(&provider)),
                        provider,
                        endpoint,
                        api_key: api_key.filter(|s| !s.is_empty()),
                        models: models
                            .as_deref()
                            .and_then(|m| serde_json::from_str(m).ok())
                            .unwrap_or_else(|| json!({})),
                        scope: Some(scope),
                        command,
                    };
                    crate::app::media::save_provider(&root, &cfg)?;
                    media::print_providers(&[cfg], cli.json);
                    Ok(())
                }
                MediaCmd::Provider {
                    command: MediaProviderCmd::List,
                } => {
                    let path = root.join("config/models.json");
                    let mc: crate::config::ModelsConfig = serde_json::from_str(
                        &std::fs::read_to_string(&path)
                            .unwrap_or_else(|_| "{\"schema_version\":1}".into()),
                    )?;
                    media::print_providers(&mc.media_providers, cli.json);
                    Ok(())
                }
            }
        }
        Cmd::Narration { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let result = match command {
                NarrationCmd::Generate {
                    person,
                    task,
                    provider,
                    allow_remote,
                    force,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let _guard = ws::acquire_writer_lock(&root)?;
                    crate::app::narration::generate(
                        &pool,
                        &root,
                        &p.person_id,
                        &task,
                        provider.as_deref(),
                        allow_remote,
                        force,
                    )
                    .await?
                }
                NarrationCmd::List {
                    person,
                    task,
                    status,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    crate::app::narration::list(&pool, &p.person_id, &task, status.as_deref())
                        .await?
                }
                NarrationCmd::Show {
                    person,
                    task,
                    candidate,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    crate::app::narration::show(&pool, &p.person_id, &task, &candidate).await?
                }
                NarrationCmd::Preview {
                    person,
                    task,
                    candidate,
                    output,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let _guard = ws::acquire_writer_lock(&root)?;
                    crate::app::narration::preview(
                        &pool,
                        &root,
                        &p.person_id,
                        &task,
                        &candidate,
                        &output,
                    )
                    .await?
                }
                NarrationCmd::Reject {
                    person,
                    task,
                    candidate,
                    note,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let _guard = ws::acquire_writer_lock(&root)?;
                    crate::app::narration::reject(&pool, &p.person_id, &task, &candidate, &note)
                        .await?
                }
                NarrationCmd::Accept {
                    person,
                    task,
                    candidate,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let _guard = ws::acquire_writer_lock(&root)?;
                    crate::app::narration::accept(&pool, &root, &p.person_id, &task, &candidate)
                        .await?
                }
            };
            pool.close().await;
            if cli.json {
                print_ok(result, true);
            } else {
                println!("{}", serde_json::to_string_pretty(&result)?);
            }
            Ok(())
        }
        Cmd::Production { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let result = match command {
                ProductionCmd::Create {
                    person,
                    source,
                    title,
                    goal,
                    pipeline,
                    max_chars,
                    subtitle_chars,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let _guard = ws::acquire_writer_lock(&root)?;
                    crate::app::production::create(
                        &pool,
                        &root,
                        &p.person_id,
                        &source,
                        title.as_deref(),
                        &goal,
                        max_chars,
                        subtitle_chars,
                        pipeline.as_deref(),
                    )
                    .await?
                }
                ProductionCmd::List { person } => {
                    crate::app::production::list(&pool, &root, &person).await?
                }
                ProductionCmd::Status { person, production } => {
                    crate::app::production::status(&pool, &root, &person, &production).await?
                }
                ProductionCmd::Resume {
                    person,
                    production,
                    max_chars,
                    subtitle_chars,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    crate::app::production::resume(
                        &pool,
                        &root,
                        &person,
                        &production,
                        max_chars,
                        subtitle_chars,
                    )
                    .await?
                }
                ProductionCmd::Doctor { person, production } => {
                    crate::app::production::doctor(&pool, &root, &person, &production).await?
                }
                ProductionCmd::Export {
                    person,
                    production,
                    output,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    crate::app::production::export(&pool, &root, &person, &production, &output)
                        .await?
                }
            };
            pool.close().await;
            if cli.json {
                print_ok(result, true);
            } else {
                println!("{}", serde_json::to_string_pretty(&result)?);
            }
            Ok(())
        }
        Cmd::Speak {
            person,
            text,
            provider,
            voice_model,
            production,
        } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let p = crate::app::person::resolve(&pool, &person).await?;
            let _guard = ws::acquire_writer_lock(&root)?;
            let o = crate::app::media::speak(
                &pool,
                &root,
                &p.person_id,
                provider.as_deref(),
                &text,
                voice_model,
                production.as_deref(),
            )
            .await?;
            pool.close().await;
            media::print_generation(&o, cli.json);
            Ok(())
        }
        Cmd::Image {
            person,
            prompt,
            provider,
            image_model,
        } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let p = crate::app::person::resolve(&pool, &person).await?;
            let _guard = ws::acquire_writer_lock(&root)?;
            let o = crate::app::media::generate_image(
                &pool,
                &root,
                &p.person_id,
                provider.as_deref(),
                &prompt,
                image_model,
            )
            .await?;
            pool.close().await;
            media::print_generation(&o, cli.json);
            Ok(())
        }
        Cmd::Video {
            person,
            prompt,
            provider,
            video_model,
            timeout,
        } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let p = crate::app::person::resolve(&pool, &person).await?;
            let _guard = ws::acquire_writer_lock(&root)?;
            let (provider_id, task_id) = crate::app::media::submit_video(
                &pool,
                &root,
                &p.person_id,
                provider.as_deref(),
                &prompt,
                video_model,
            )
            .await?;
            pool.close().await;
            println!(
                "任务已提交：{task_id}（provider {provider_id}）；等待完成（最长 {timeout}s）…"
            );
            let pool = crate::app::open_workspace(&root).await?;
            let o = crate::app::media::wait_video(
                &pool,
                &root,
                &p.person_id,
                &provider_id,
                &task_id,
                timeout,
            )
            .await;
            pool.close().await;
            match o {
                Ok(o) => {
                    media::print_generation(&o, cli.json);
                    Ok(())
                }
                Err(AipError::Media {
                    code: "E_TIMEOUT",
                    message: _,
                }) => {
                    eprintln!("等待超时。任务仍在供应商侧进行，恢复：aip video poll {person} {task_id} --provider {provider_id}");
                    Err(AipError::Media {
                        code: "E_TIMEOUT",
                        message: format!("任务 {task_id} 等待超时，可用 poll 恢复"),
                    })
                }
                Err(e) => Err(e),
            }
        }
        Cmd::VideoPoll {
            person,
            task_id,
            provider,
            timeout,
        } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let p = crate::app::person::resolve(&pool, &person).await?;
            let provider_id = match provider.as_deref() {
                Some(id) => id.to_string(),
                None => crate::app::presentation::media_provider(&pool, &p.person_id, "video")
                    .await?
                    .ok_or_else(|| {
                        AipError::ConfigMissing("未绑定 video 供应商；--provider 指定".into())
                    })?,
            };
            let _guard = ws::acquire_writer_lock(&root)?;
            let o = crate::app::media::wait_video(
                &pool,
                &root,
                &p.person_id,
                &provider_id,
                &task_id,
                timeout,
            )
            .await;
            pool.close().await;
            match o {
                Ok(o) => {
                    media::print_generation(&o, cli.json);
                    Ok(())
                }
                Err(AipError::Media {
                    code: "E_TIMEOUT",
                    message: _,
                }) => Err(AipError::Media {
                    code: "E_TIMEOUT",
                    message: format!("任务 {task_id} 仍在进行，稍后再 poll"),
                }),
                Err(e) => Err(e),
            }
        }
        Cmd::Presentation { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            match command {
                PresentationCmd::Studio { person, action } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let out = wizard::run(
                        &pool,
                        &root,
                        &p.person_id,
                        &p.current_branch,
                        action,
                        cli.json,
                    )
                    .await?;
                    if cli.json {
                        print_ok(out, true);
                    } else if out["directory"].is_string() {
                        wizard::print_report(&out);
                    } else {
                        println!("{}", serde_json::to_string_pretty(&out)?);
                    }
                    Ok(())
                }
                PresentationCmd::Bundle {
                    person,
                    commit,
                    output,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let out =
                        crate::app::bundle::export(&pool, &root, &p.person_id, &commit, &output)
                            .await?;
                    if cli.json {
                        print_ok(out, true);
                    } else {
                        println!("{}", serde_json::to_string_pretty(&out)?);
                    }
                    Ok(())
                }
                PresentationCmd::Identity { person } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let profile = crate::app::identity::current(&pool, &root, &p.person_id)
                        .await?
                        .ok_or_else(|| {
                            crate::error::AipError::ConfigMissing("请导入数字人并提交".into())
                        })?;
                    if cli.json {
                        print_ok(profile, true);
                    } else {
                        println!("{}", serde_json::to_string_pretty(&profile)?);
                    }
                    Ok(())
                }
                PresentationCmd::ImportModel {
                    person,
                    model,
                    logo,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let profile = crate::app::identity::import(
                        &pool,
                        &root,
                        &p.person_id,
                        &model,
                        logo.as_deref(),
                    )
                    .await?;
                    if cli.json {
                        print_ok(profile, true);
                    } else {
                        println!("{}", serde_json::to_string_pretty(&profile)?);
                    }
                    Ok(())
                }
                PresentationCmd::Show { person } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let bindings = crate::app::presentation::list(&pool, &p.person_id).await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(
                            serde_json::Value::Array(
                                bindings
                                    .iter()
                                    .map(|(c, b)| json!({"channel": c, "binding": b}))
                                    .collect(),
                            ),
                            true,
                        );
                    } else if bindings.is_empty() {
                        println!("（无绑定；aip presentation configure）");
                    } else {
                        for (c, b) in bindings {
                            println!(
                                "{:<10} → {} {}",
                                c,
                                b.provider,
                                b.model.as_deref().unwrap_or("")
                            );
                        }
                    }
                    Ok(())
                }
                PresentationCmd::Configure {
                    person,
                    channel,
                    provider,
                    model,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    crate::app::presentation::bind(
                        &pool,
                        &p.person_id,
                        &channel,
                        &crate::app::presentation::Binding {
                            provider: provider.clone(),
                            model: model.clone(),
                        },
                    )
                    .await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(
                            json!({"channel": channel, "provider": provider, "model": model}),
                            true,
                        );
                    } else {
                        println!("已绑定：{channel} → {provider}");
                    }
                    Ok(())
                }
            }
        }
        Cmd::EvalAuto {
            person,
            suite,
            model,
        } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let p = crate::app::person::resolve(&pool, &person).await?;
            let prof = crate::app::model::get(&pool, &model).await?;
            let adapter = crate::adapters::model::for_profile(&prof)?;
            let model_ref = prof.model.clone();
            let _guard = ws::acquire_writer_lock(&root)?;
            println!("自动评测中（suite {suite} × 模型 {}）…", prof.model);
            let r = crate::app::learning::run_auto_evaluation(
                &pool,
                &root,
                &p.person_id,
                &suite,
                &adapter,
                &model,
                &model_ref,
                "580s",
            )
            .await;
            pool.close().await;
            match r {
                Ok(report) => {
                    learn::print_eval(&report.eval, cli.json);
                    if !cli.json {
                        println!("产物草稿：{}", report.draft_document_id);
                        println!(
                            "指标：完成率 {} / 引用 {}/{}",
                            report.metrics["completion_rate"],
                            report.metrics["citations_resolved"],
                            report.metrics["citations_total"]
                        );
                        println!(
                            "Run：{}（G1–G8 数据已绑定四元组落库）",
                            report.metrics["task_run_id"]
                        );
                    }
                    Ok(())
                }
                Err(e) => Err(e),
            }
        }
        Cmd::Persona { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let (person, command) = match command {
                PersonaCmd::Diff {
                    person,
                    revision_id,
                } => (person, PersonaAction::Diff(revision_id)),
                PersonaCmd::Restore {
                    person,
                    revision_id,
                } => (person, PersonaAction::Restore(revision_id)),
                PersonaCmd::Show { person } => (person, PersonaAction::Show),
                PersonaCmd::Edit { person, from } => (person, PersonaAction::Edit { from }),
                PersonaCmd::Publish {
                    person,
                    revision_id,
                } => (person, PersonaAction::Publish { revision_id }),
                PersonaCmd::Export { person, output } => (person, PersonaAction::Export { output }),
            };
            enum PersonaAction {
                Diff(String),
                Restore(String),
                Show,
                Edit { from: String },
                Publish { revision_id: String },
                Export { output: Option<String> },
            }
            let pool = pool;
            let p = crate::app::person::resolve(&pool, &person).await?;
            let res = match command {
                PersonaAction::Diff(rid) => {
                    let diff =
                        crate::app::persona::compare(&pool, &root, &p.person_id, &rid).await?;
                    if cli.json {
                        print_ok(json!({"diff":diff}), true)
                    } else {
                        println!("{diff}")
                    }
                    Ok(())
                }
                PersonaAction::Restore(rid) => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let new =
                        crate::app::persona::restore(&pool, &root, &p.person_id, &rid).await?;
                    if cli.json {
                        print_ok(json!({"revision_id":new}), true)
                    } else {
                        println!("已恢复为新修订 {new}，请保存人物版本")
                    }
                    Ok(())
                }
                PersonaAction::Show => {
                    let snapshot_matches =
                        crate::app::persona::snapshot_matches(&pool, &root, &p.person_id).await?;
                    let revisions = crate::app::persona::list(&pool, &p.person_id).await?;
                    let published =
                        crate::app::persona::published_content(&pool, &root, &p.person_id).await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(
                            json!({
                                "published": published,"snapshot_matches":snapshot_matches,
                                "revisions": revisions.iter().map(|r| serde_json::to_value(r).expect("serialize")).collect::<Vec<_>>(),
                            }),
                            true,
                        );
                    } else {
                        if !snapshot_matches {
                            println!("当前人格与分支快照不同，请保存人物版本")
                        }
                        match published {
                            Some(text) => println!("当前发布契约：\n{text}"),
                            None => println!("（尚无发布契约；aip persona edit）"),
                        }
                        if !revisions.is_empty() {
                            println!("修订历史：");
                            for r in revisions {
                                println!(
                                    "  {}  {}  {}",
                                    r.revision_id,
                                    r.status,
                                    r.published_at.as_deref().unwrap_or("-")
                                );
                            }
                        }
                    }
                    Ok(())
                }
                PersonaAction::Edit { from } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let content = std::fs::read_to_string(&from)?;
                    let rid =
                        crate::app::persona::edit(&pool, &root, &p.person_id, &content).await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(json!({"revision_id": rid, "status": "draft"}), true);
                    } else {
                        println!("草稿修订：{rid}");
                        println!("发布：aip persona publish {person} {rid}");
                    }
                    Ok(())
                }
                PersonaAction::Publish { revision_id } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    crate::app::persona::publish(&pool, &p.person_id, &revision_id).await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(
                            json!({"revision_id": revision_id, "status": "published"}),
                            true,
                        );
                    } else {
                        println!("已发布：{revision_id}");
                    }
                    Ok(())
                }
                PersonaAction::Export { output } => {
                    let e =
                        crate::app::persona::export_published(&pool, &root, &p.person_id).await?;
                    match output {
                        Some(f) => {
                            std::fs::write(&f, &e.content)?;
                            pool.close().await;
                            if cli.json {
                                print_ok(
                                    json!({
                                        "person_id": e.person_id,
                                        "revision_id": e.revision_id,
                                        "published_at": e.published_at,
                                        "output": f,
                                        "content_chars": e.content.chars().count(),
                                    }),
                                    true,
                                );
                            } else {
                                println!(
                                    "已导出 {} 修订 {}（published {}）→ {f}",
                                    e.person_id, e.revision_id, e.published_at
                                );
                            }
                        }
                        None => {
                            pool.close().await;
                            if cli.json {
                                print_ok(serde_json::to_value(&e)?, true);
                            } else {
                                println!(
                                    "person: {} 修订: {} published: {}",
                                    e.person_id, e.revision_id, e.published_at
                                );
                                println!("{}", e.content);
                            }
                        }
                    }
                    Ok(())
                }
            };
            res
        }
        Cmd::Artifact { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            match command {
                ArtifactCmd::List { person } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let rows: Vec<(String, String, String, String)> = sqlx::query_as(
                        "SELECT artifact_id, kind, format, created_at FROM artifacts WHERE person_id=? ORDER BY created_at DESC",
                    )
                    .bind(&p.person_id)
                    .fetch_all(&pool)
                    .await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(
                            serde_json::Value::Array(
                                rows.iter()
                                    .map(|(id, kind, format, at)| {
                                        json!({"artifact_id": id, "kind": kind, "format": format, "created_at": at})
                                    })
                                    .collect(),
                            ),
                            true,
                        );
                    } else if rows.is_empty() {
                        println!("（无产物）");
                    } else {
                        for (id, kind, format, at) in rows {
                            println!("{id}  {kind}  {format}  {at}");
                        }
                    }
                    Ok(())
                }
                ArtifactCmd::Show {
                    artifact_id,
                    person,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let row: Option<(String, String, String, String, String, String)> = sqlx::query_as(
                        "SELECT artifact_id, kind, content_hash, format, base_refs, created_at FROM artifacts WHERE person_id=? AND artifact_id=?",
                    )
                    .bind(&p.person_id)
                    .bind(&artifact_id)
                    .fetch_optional(&pool)
                    .await?;
                    let run_row: Option<(String, String, String)> = sqlx::query_as(
                        "SELECT r.run_id, r.status, r.model_profile FROM runs r JOIN artifacts a ON a.run_id=r.run_id WHERE a.artifact_id=?",
                    )
                    .bind(&artifact_id)
                    .fetch_optional(&pool)
                    .await?;
                    let tools: Vec<(String, String, String)> = if let Some((rid, _, _)) = &run_row {
                        sqlx::query_as(
                            "SELECT tool_id, status, substr(params_summary,1,80) FROM tool_calls WHERE run_id=?",
                        )
                        .bind(rid)
                        .fetch_all(&pool)
                        .await?
                    } else {
                        vec![]
                    };
                    pool.close().await;
                    let Some((id, kind, content_hash, format, base_refs, created_at)) = row else {
                        return Err(AipError::Usage(format!("产物不存在：{artifact_id}")));
                    };
                    if cli.json {
                        print_ok(
                            json!({
                                "artifact_id": id, "kind": kind, "format": format,
                                "content_hash": content_hash,
                                "base_refs": serde_json::from_str::<serde_json::Value>(&base_refs).unwrap_or_default(),
                                "created_at": created_at,
                                "provenance": {
                                    "run": run_row.map(|(rid, status, profile)| {
                                        json!({"run_id": rid, "status": status, "model_profile": profile})
                                    }),
                                    "tool_calls": tools.iter().map(|(t, s, p)| {
                                        json!({"tool": t, "status": s, "params": p})
                                    }).collect::<Vec<_>>()
                                }
                            }),
                            true,
                        );
                        return Ok(());
                    }
                    println!("产物：{id}（{kind}，{format}）");
                    println!("内容哈希：{content_hash}");
                    println!("创建于：{created_at}");
                    println!("base_refs：{base_refs}");
                    if let Some((rid, status, profile)) = run_row {
                        println!("溯源 Run：{rid}（{status}，模型 {profile}）");
                        for (t, s2, p2) in tools {
                            println!("  工具 {t} [{s2}] {p2}");
                        }
                    }
                    Ok(())
                }
            }
        }
        Cmd::Person { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let people_root = root.join("people");
            let res = match command {
                PersonCmd::Update {
                    person,
                    name,
                    bio,
                    details,
                    state,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let p = crate::app::person::update_with_details(
                        &pool,
                        &people_root,
                        &p.person_id,
                        name.as_deref(),
                        bio.as_deref(),
                        state.as_deref(),
                        details,
                    )
                    .await?;
                    person::print_show(&p, cli.json);
                    Ok(())
                }
                PersonCmd::Repair { person } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    crate::app::person::write_projection(&people_root, &p)?;
                    person::print_show(&p, cli.json);
                    Ok(())
                }
                PersonCmd::Create { name, bio, details } => {
                    let (name, bio) = person::prompt_name_bio(name, bio)?;
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::create_with_details(
                        &pool,
                        &people_root,
                        &name,
                        &bio,
                        details,
                    )
                    .await?;
                    person::print_create(&p, cli.json);
                    Ok(())
                }
                PersonCmd::List => {
                    let ps = crate::app::person::list(&pool).await?;
                    person::print_list(&ps, cli.json);
                    Ok(())
                }
                PersonCmd::Show { id } => {
                    let p = crate::app::person::get(&pool, &id).await?;
                    person::print_show(&p, cli.json);
                    Ok(())
                }
                PersonCmd::Commit { person, message } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let cid = crate::core::timeline::commit(
                        &pool,
                        &root,
                        &p.person_id,
                        &p.current_branch,
                        &message,
                        "user",
                    )
                    .await?;
                    pool.close().await;
                    person::print_commit(&cid, cli.json);
                    Ok(())
                }
                PersonCmd::Branch { command } => match command {
                    BranchCmd::Create { person, name, from } => {
                        let _guard = ws::acquire_writer_lock(&root)?;
                        let p = crate::app::person::resolve(&pool, &person).await?;
                        let head = crate::core::timeline::branch_create(
                            &pool,
                            &p.person_id,
                            &name,
                            from.as_deref(),
                        )
                        .await?;
                        pool.close().await;
                        person::print_branch_created(&name, &head, cli.json);
                        Ok(())
                    }
                    BranchCmd::Checkout { person, name } => {
                        let _guard = ws::acquire_writer_lock(&root)?;
                        let p = crate::app::person::resolve(&pool, &person).await?;
                        crate::core::timeline::checkout(&pool, &p.person_id, &name).await?;
                        pool.close().await;
                        person::print_checkout(&name, cli.json);
                        Ok(())
                    }
                    BranchCmd::List { person } => {
                        let p = crate::app::person::resolve(&pool, &person).await?;
                        let rows: Vec<(String, String)> = sqlx::query_as(
                            "SELECT name, head_commit_id FROM branches WHERE person_id=? ORDER BY name",
                        )
                        .bind(&p.person_id)
                        .fetch_all(&pool)
                        .await?;
                        pool.close().await;
                        person::print_branches(&rows, &p.current_branch, cli.json);
                        Ok(())
                    }
                },
                PersonCmd::Feedback {
                    person,
                    commit,
                    document,
                    revision,
                    note,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let doc = crate::app::handoff::export(
                        &pool,
                        &root,
                        &person,
                        &commit,
                        Some(&document),
                    )
                    .await?;
                    let candidate = crate::services::memory::propose(
                        &pool,
                        &person,
                        &note,
                        "rule",
                        json!([{"commit":commit,"document":document,"revision":revision,
                                "source_hash":doc["document"]["sha256"]}]),
                    )
                    .await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(
                            json!({"candidate_id":candidate.candidate_id,"status":candidate.status}),
                            true,
                        );
                    } else {
                        println!("候选 {}", candidate.candidate_id);
                    }
                    Ok(())
                }
                PersonCmd::Handoff {
                    person,
                    commit,
                    document,
                } => {
                    let data = crate::app::handoff::export(
                        &pool,
                        &root,
                        &person,
                        &commit,
                        document.as_deref(),
                    )
                    .await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(data, true);
                    } else {
                        println!("{}", serde_json::to_string_pretty(&data)?);
                    }
                    Ok(())
                }
                PersonCmd::History { person, limit } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let head =
                        crate::core::timeline::head(&pool, &p.person_id, &p.current_branch).await?;
                    let Some(h) = head else {
                        pool.close().await;
                        println!("（当前分支还没有提交；aip person commit）");
                        return Ok(());
                    };
                    let log = crate::core::timeline::log(&pool, &h, limit).await?;
                    pool.close().await;
                    person::print_history(&log, cli.json);
                    Ok(())
                }
                PersonCmd::Diff { person, a, b } => {
                    let _p = crate::app::person::resolve(&pool, &person).await?;
                    let ta = tree_of_commit(&pool, &root, &a).await?;
                    let tb = tree_of_commit(&pool, &root, &b).await?;
                    pool.close().await;
                    let d = crate::core::timeline::diff_trees(&ta, &tb);
                    person::print_tree_diff(&a, &b, &d, cli.json);
                    Ok(())
                }
                PersonCmd::Tag {
                    person,
                    name,
                    commit,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    crate::core::timeline::tag(&pool, &p.person_id, &name, &commit).await?;
                    pool.close().await;
                    person::print_tagged(&name, &commit, cli.json);
                    Ok(())
                }
                PersonCmd::Fsck { person } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let problems = crate::core::timeline::fsck(&pool, &root, &p.person_id).await?;
                    pool.close().await;
                    person::print_fsck(&problems, cli.json);
                    Ok(())
                }
                PersonCmd::Merge {
                    person,
                    source_branch,
                    into,
                    decisions,
                } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let into = into.unwrap_or_else(|| p.current_branch.clone());
                    let mut dmap = std::collections::HashMap::new();
                    for d in &decisions {
                        let (path, choice) = d.split_once('=').ok_or_else(|| {
                            AipError::Usage("--decision 需要 PATH=ours|theirs".into())
                        })?;
                        dmap.insert(path.to_string(), choice.to_string());
                    }
                    let (cid, conflicts) = crate::app::timeline_ops::merge(
                        &pool,
                        &root,
                        &p.person_id,
                        &into,
                        &source_branch,
                        &dmap,
                    )
                    .await?;
                    pool.close().await;
                    person::print_merge(&cid, &conflicts, cli.json);
                    if !conflicts.is_empty() {
                        return Err(AipError::Conflict(format!(
                            "存在 {} 个未裁决冲突；用 --decision PATH=ours|theirs 重试",
                            conflicts.len()
                        )));
                    }
                    Ok(())
                }
                PersonCmd::Revert { person, commit } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let cid = crate::app::timeline_ops::revert(
                        &pool,
                        &root,
                        &p.person_id,
                        &p.current_branch,
                        &commit,
                    )
                    .await?;
                    pool.close().await;
                    person::print_commit(&cid, cli.json);
                    Ok(())
                }
                PersonCmd::Export { person, output } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let m = crate::app::exchange::export(
                        &pool,
                        &root,
                        &p.person_id,
                        Path::new(&output),
                    )
                    .await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(serde_json::to_value(&m).expect("serialize"), true);
                    } else {
                        println!(
                            "已导出：{output}（revision {}，{} 条目）",
                            m.person_revision,
                            m.entries.len()
                        );
                    }
                    Ok(())
                }
                PersonCmd::Import { file } => {
                    let _guard = ws::acquire_writer_lock(&root)?;
                    let (new_id, m) =
                        crate::app::exchange::import(&pool, &root, Path::new(&file)).await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(
                            json!({"person_id": new_id, "package_id": m.package_id}),
                            true,
                        );
                    } else {
                        println!(
                            "已导入：{new_id}（{}；校验 {} 条目全部通过）",
                            m.display_name,
                            m.entries.len()
                        );
                        println!("导入后技能不会自动执行、模型不会自动连接（kernel.md）");
                    }
                    Ok(())
                }
            };
            pool.close().await;
            res
        }
        Cmd::Model { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let res = match command {
                ModelCmd::Configure {
                    id,
                    provider,
                    endpoint,
                    model,
                    api_key,
                    extra_json,
                } => {
                    model::configure(
                        &pool, id, provider, endpoint, model, api_key, extra_json, cli.json,
                    )
                    .await
                }
                ModelCmd::List => {
                    let ps = crate::app::model::list(&pool).await?;
                    model::print_list(&ps, cli.json);
                    Ok(())
                }
                ModelCmd::Test { id } => {
                    let r = crate::app::model::test(&pool, &id).await?;
                    model::print_test(&r, cli.json);
                    Ok(())
                }
            };
            pool.close().await;
            res
        }
        Cmd::Chat {
            person,
            conversation,
            message,
            model,
            offline,
            audio,
        } => {
            let root = ws::resolve(cli.workspace.as_deref());
            chat::run_chat(
                &root,
                person,
                conversation,
                message,
                &model,
                offline,
                audio,
                cli.json,
            )
            .await
        }
        Cmd::Code {
            person,
            project,
            confirm,
        } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let pid = crate::app::person::resolve(&pool, &person).await?.person_id;
            crate::app::capability::ensure_person_loaded(&pool, &pid, "aip.code").await?;
            let result =
                crate::app::code::project(&root, &pid, &project, confirm.as_deref()).await?;
            if cli.json {
                print_ok(result, true);
            } else {
                println!("{}", serde_json::to_string_pretty(&result)?);
            }
            Ok(())
        }
        Cmd::Goal { person, command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let value = goal::run(&root, &person, command).await?;
            if cli.json {
                print_ok(value, true);
            } else {
                println!("{}", serde_json::to_string_pretty(&value)?);
            }
            Ok(())
        }
        Cmd::Capabilities => {
            let catalog = catalog::catalog_json();
            if cli.json {
                print_ok(catalog, true);
            } else {
                println!("{}", serde_json::to_string_pretty(&catalog)?);
            }
            Ok(())
        }
        Cmd::Capability { command } => match command {
            CapabilityCmd::Protocol => {
                println!("{}", crate::app::capability_kit::PROTOCOL_GUIDE);
                Ok(())
            }
            CapabilityCmd::Scaffold {
                out_dir,
                id,
                name,
                summary,
                language,
                operations,
                permissions,
            } => {
                use std::collections::BTreeMap;
                let mut ops = BTreeMap::new();
                for item in &operations {
                    let (op, desc) = item
                        .split_once('=')
                        .ok_or_else(|| AipError::Usage("操作格式为 op=说明".into()))?;
                    ops.insert(op.trim().to_string(), desc.trim().to_string());
                }
                let spec = crate::app::capability_kit::ScaffoldSpec {
                    id,
                    name,
                    summary: summary.unwrap_or_default(),
                    description: String::new(),
                    language,
                    operations: ops,
                    permissions,
                };
                let kit = crate::app::capability_kit::scaffold(&spec)?;
                let root = out_dir.join(&kit.id);
                if root.exists() {
                    return Err(AipError::Usage(format!("目录已存在：{}", root.display())));
                }
                for (rel, body) in &kit.files {
                    let path = root.join(rel);
                    if !path.starts_with(&root) {
                        return Err(AipError::Usage("脚手架路径越界".into()));
                    }
                    std::fs::create_dir_all(path.parent().expect("parent"))?;
                    std::fs::write(&path, body)?;
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(
                        root.join(format!("bin/{}.py", kit.id)),
                        std::fs::Permissions::from_mode(0o755),
                    );
                    let _ = std::fs::set_permissions(
                        root.join(format!("bin/{}.mjs", kit.id)),
                        std::fs::Permissions::from_mode(0o755),
                    );
                }
                println!(
                    "已生成 {}（{} 个文件）。进入目录执行 {} 自测，通过后打包安装。",
                    root.display(),
                    kit.files.len(),
                    kit.selftest
                );
                if cli.json {
                    print_ok(
                        serde_json::json!({"directory": root, "files": kit.files.keys().collect::<Vec<_>>()}),
                        false,
                    );
                }
                Ok(())
            }
            CapabilityCmd::Discover { directories } => {
                let found = crate::app::capability::discover(&directories)?;
                let items: Vec<_> = found
                    .iter()
                    .map(|cap| {
                        json!({
                            "id": cap.manifest.id,
                            "version": cap.manifest.version,
                            "protocol": cap.manifest.protocol,
                            "operations": cap.manifest.operations,
                            "permissions": cap.manifest.permissions,
                            "root": cap.root,
                        })
                    })
                    .collect();
                if cli.json {
                    print_ok(
                        json!({"protocol": crate::app::capability::PROTOCOL_VERSION, "capabilities": items}),
                        true,
                    );
                } else {
                    println!("{} 个能力通过协议检查", items.len());
                    for item in &items {
                        println!("{} {}", item["id"], item["version"]);
                    }
                }
                Ok(())
            }
            CapabilityCmd::Rollback { id, apply } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let _guard = ws::acquire_writer_lock(&root)?;
                let pool = crate::app::open_workspace(&root).await?;
                let report = crate::app::upgrade::rollback(&pool, &id, apply).await?;
                if cli.json {
                    print_ok(report, true);
                } else {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                }
                Ok(())
            }
            CapabilityCmd::Upgrade { directory, apply } => {
                let _guard = ws::acquire_writer_lock(&ws::resolve(cli.workspace.as_deref()))?;
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                let report = crate::app::upgrade::run(&pool, &directory, apply).await?;
                if cli.json {
                    print_ok(report, true);
                } else {
                    println!("{}", serde_json::to_string_pretty(&report)?);
                }
                Ok(())
            }
            CapabilityCmd::Install { directory } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                let capability = crate::app::capability::load(&directory)?;
                crate::app::capability::install(&pool, &capability).await?;
                pool.close().await;
                let result = json!({"id": capability.manifest.id, "version": capability.manifest.version, "enabled": false});
                if cli.json {
                    print_ok(result, true);
                } else {
                    println!(
                        "能力已登记（默认禁用）：{} {}",
                        capability.manifest.id, capability.manifest.version
                    );
                }
                Ok(())
            }
            CapabilityCmd::Person { person, command } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                let p = crate::app::person::resolve(&pool, &person).await?;
                match command {
                    PersonCapabilityCmd::List => {
                        let items =
                            crate::app::capability::person_report(&pool, &p.person_id).await?;
                        pool.close().await;
                        if cli.json {
                            print_ok(serde_json::to_value(items)?, true);
                        } else {
                            println!("{} · {}", p.display_name, p.person_id);
                            for i in items {
                                println!(
                                    "{} {} loaded={} ready={} operations={:?}",
                                    i.id, i.version, i.loaded, i.ready, i.operations
                                );
                            }
                        }
                    }
                    PersonCapabilityCmd::Load { id } => {
                        crate::app::capability::set_person(&pool, &p.person_id, &id, true).await?;
                        pool.close().await;
                        println!("已把 {} 加载给 {}", id, p.display_name);
                    }
                    PersonCapabilityCmd::Unload { id } => {
                        crate::app::capability::set_person(&pool, &p.person_id, &id, false).await?;
                        pool.close().await;
                        println!("已从 {} 卸下 {}", p.display_name, id);
                    }
                }
                Ok(())
            }
            CapabilityCmd::Account(cmd) => {
                let root = ws::resolve(cli.workspace.as_deref());
                match cmd {
                    AccountCmd::List => {
                        let items = crate::app::accounts::list(&root)?;
                        if cli.json {
                            print_ok(serde_json::to_value(items)?, true);
                        } else if items.is_empty() {
                            println!("尚未配置账号。先运行 aip capability account set wechat <id> --appid <appid>");
                        } else {
                            for i in items {
                                println!(
                                    "{} {} appid={} {}",
                                    i["platform"],
                                    i["id"],
                                    i["appid"],
                                    i["note"].as_str().unwrap_or("")
                                );
                            }
                        }
                    }
                    AccountCmd::Set {
                        platform,
                        id,
                        appid,
                        note,
                    } => {
                        let mut secret = String::new();
                        std::io::stdin().read_line(&mut secret)?;
                        // 平台集合与账号格式由能力清单声明，宿主不内置平台规则。
                        {
                            let pool = crate::app::open_workspace(&root).await?;
                            let platforms = crate::app::operations::platforms(&pool).await?;
                            if !platforms.is_empty() && !platforms.iter().any(|p| p == &platform) {
                                pool.close().await;
                                return Err(crate::error::AipError::Usage(format!(
                                    "当前已安装能力不支持平台 {platform}（支持：{}）",
                                    platforms.join("、")
                                )));
                            }
                            if let Some((prefix, length)) =
                                crate::app::operations::account_rule(&pool, &platform).await?
                            {
                                if let Some(prefix) = &prefix {
                                    if !appid.trim().starts_with(prefix.as_str()) {
                                        pool.close().await;
                                        return Err(crate::error::AipError::Usage(format!(
                                            "appid 应以 {prefix} 开头"
                                        )));
                                    }
                                }
                                if let Some(length) = length {
                                    if appid.trim().chars().count() != length {
                                        pool.close().await;
                                        return Err(crate::error::AipError::Usage(format!(
                                            "appid 应为 {length} 位"
                                        )));
                                    }
                                }
                            }
                            pool.close().await;
                        }
                        crate::app::accounts::set(
                            &root,
                            &platform,
                            &id,
                            &appid,
                            secret.trim(),
                            note.as_deref().unwrap_or(""),
                        )?;
                        println!("已保存 {platform} 账号 {id}（secret 明文保存在工作区 config/accounts.json，请保护该目录及备份）");
                    }
                    AccountCmd::Remove { platform, id } => {
                        crate::app::accounts::remove(&root, &platform, &id)?;
                        println!("已删除 {platform} 账号 {id}");
                    }
                }
                Ok(())
            }
            CapabilityCmd::Flow {
                person,
                plan,
                source,
            } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let _guard = ws::acquire_writer_lock(&root)?;
                let pool = crate::app::open_workspace(&root).await?;
                let result = crate::app::flow::run(&pool, &root, &person, &plan, &source).await?;
                if cli.json {
                    print_ok(result, true);
                } else {
                    println!("{}", serde_json::to_string_pretty(&result)?);
                }
                Ok(())
            }
            CapabilityCmd::Pipelines { person } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                let pid = match person {
                    Some(name) => Some(crate::app::person::resolve(&pool, &name).await?.person_id),
                    None => None,
                };
                let flows = crate::app::pipeline::available(&pool, pid.as_deref()).await?;
                let selectors: Vec<_> = flows.iter().map(|p| p.selector()).collect();
                if cli.json {
                    print_ok(serde_json::to_value(selectors)?, true);
                } else {
                    for name in selectors {
                        println!("{name}");
                    }
                }
                Ok(())
            }
            CapabilityCmd::Operations => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                let items = crate::app::operations::overview(&pool).await?;
                pool.close().await;
                if cli.json {
                    print_ok(serde_json::to_value(items)?, true);
                } else {
                    for item in items {
                        println!(
                            "{} {} {}{}{}",
                            item["capability"],
                            item["operation"],
                            if item["ready"] == serde_json::json!(true) {
                                "ready"
                            } else {
                                "unavailable"
                            },
                            if item["external"] == serde_json::json!("publish") {
                                " external=publish"
                            } else {
                                ""
                            },
                            if item["review"] == serde_json::json!(true) {
                                " review"
                            } else {
                                ""
                            },
                        );
                    }
                }
                Ok(())
            }
            CapabilityCmd::List => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                let items = crate::app::capability::list(&pool).await?;
                pool.close().await;
                if cli.json {
                    print_ok(serde_json::to_value(items)?, true);
                } else {
                    for item in items {
                        println!(
                            "{} {} {} grants={:?}",
                            item.id,
                            item.version,
                            if item.enabled { "enabled" } else { "disabled" },
                            item.granted
                        );
                    }
                }
                Ok(())
            }
            CapabilityCmd::Uninstall { id } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                crate::app::capability::uninstall(&pool, &id).await?;
                pool.close().await;
                let result = json!({"id": id, "installed": false});
                if cli.json {
                    print_ok(result, true);
                } else {
                    println!("能力已卸载：{id}");
                }
                Ok(())
            }
            CapabilityCmd::Enable { id } => {
                let enabled = true;
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                crate::app::capability::set_enabled(&pool, &id, enabled).await?;
                pool.close().await;
                let result = json!({"id": id, "enabled": enabled});
                if cli.json {
                    print_ok(result, true);
                } else {
                    println!("能力 {}：已启用", id);
                }
                Ok(())
            }
            CapabilityCmd::Disable { id } => {
                let enabled = false;
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                crate::app::capability::set_enabled(&pool, &id, enabled).await?;
                pool.close().await;
                let result = json!({"id": id, "enabled": enabled});
                if cli.json {
                    print_ok(result, true);
                } else {
                    println!("能力 {}：{}", id, if enabled { "已启用" } else { "已禁用" });
                }
                Ok(())
            }
            CapabilityCmd::Grant { id, permission } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                crate::app::capability::grant_installed(&pool, &id, &permission, "user").await?;
                pool.close().await;
                let result = json!({"id": id, "permission": permission, "granted": true});
                if cli.json {
                    print_ok(result, true);
                } else {
                    println!("已授权 {}：{}", id, permission);
                }
                Ok(())
            }
            CapabilityCmd::Revoke { id, permission } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                crate::app::capability::revoke(&pool, &id, &permission).await?;
                pool.close().await;
                let result = json!({"id": id, "permission": permission, "granted": false});
                if cli.json {
                    print_ok(result, true);
                } else {
                    println!("已撤销 {}：{}", id, permission);
                }
                Ok(())
            }
            CapabilityCmd::Invoke {
                directory,
                task_dir,
                request,
                timeout,
                account,
            } => {
                let root = ws::resolve(cli.workspace.as_deref());
                let pool = crate::app::open_workspace(&root).await?;
                let capability = crate::app::capability::load(&directory)?;
                crate::app::capability::ensure_authorized(&pool, &capability).await?;
                let request: serde_json::Value = serde_json::from_slice(&std::fs::read(request)?)?;
                let operation = request
                    .get("operation")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| AipError::Usage("能力请求缺少 operation".into()))?
                    .to_string();
                let env = match account.as_deref() {
                    None => None,
                    Some(spec) => {
                        let (platform, id) = spec
                            .split_once(':')
                            .ok_or_else(|| AipError::Usage("账号格式为 platform:id".into()))?;
                        let credentials = crate::app::accounts::credentials(&root, platform, id)?;
                        Some(crate::app::accounts::env_for(platform, id, &credentials))
                    }
                };
                let response = crate::app::capability::invoke(
                    &capability,
                    &operation,
                    &task_dir,
                    request,
                    timeout,
                    env.as_ref().map(|(n, v)| (n.as_str(), v.as_str())),
                )
                .await?;
                pool.close().await;
                if cli.json {
                    print_ok(serde_json::to_value(response)?, true);
                } else {
                    println!("{}", serde_json::to_string_pretty(&response)?);
                }
                Ok(())
            }
        },
        Cmd::Doctor { person } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            let checks = crate::app::doctor::run(&pool, &root, person.as_deref()).await?;
            if cli.json {
                print_ok(serde_json::to_value(&checks)?, true);
            } else {
                for c in &checks {
                    println!(
                        "{} {}: {}",
                        if c.ok { "✓" } else { "✗" },
                        c.check,
                        serde_json::to_string(&c.detail).unwrap_or_default()
                    );
                }
                let red = checks.iter().filter(|c| !c.ok).count();
                println!(
                    "体检 {} 项：{} 绿 / {} 红（只报告，不修改）",
                    checks.len(),
                    checks.len() - red,
                    red
                );
            }
            Ok(())
        }
        Cmd::Asset { command } => {
            let root = ws::resolve(cli.workspace.as_deref());
            let pool = crate::app::open_workspace(&root).await?;
            match command {
                AssetCmd::Add {
                    person,
                    file,
                    kind,
                    license,
                    notes,
                } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let added = crate::app::asset::add(
                        &pool,
                        &root,
                        &p.person_id,
                        Path::new(file.as_str()),
                        kind.as_deref(),
                        license.as_deref(),
                        notes.as_deref(),
                    )
                    .await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(serde_json::to_value(&added)?, true);
                    } else {
                        if !added.registered {
                            println!("同哈希已登记，幂等返回既有行");
                        }
                        println!("{}", serde_json::to_string_pretty(&added.asset)?);
                    }
                    Ok(())
                }
                AssetCmd::List { person } => {
                    let p = crate::app::person::resolve(&pool, &person).await?;
                    let items = crate::app::asset::list(&pool, &p.person_id).await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(serde_json::to_value(&items)?, true);
                    } else {
                        println!("{} 项", items.len());
                        println!("{}", serde_json::to_string_pretty(&items)?);
                    }
                    Ok(())
                }
                AssetCmd::Show { asset_id } => {
                    let v = crate::app::asset::show(&pool, &root, &asset_id).await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(v, true);
                    } else {
                        println!("{}", serde_json::to_string_pretty(&v)?);
                    }
                    Ok(())
                }
                AssetCmd::Remove { asset_id, yes } => {
                    if !yes {
                        pool.close().await;
                        return Err(AipError::Usage(
                            "移除素材登记影响可追溯性：确认请加 --yes".into(),
                        ));
                    }
                    let a = crate::app::asset::remove(&pool, &asset_id).await?;
                    pool.close().await;
                    if cli.json {
                        print_ok(serde_json::to_value(&a)?, true);
                    } else {
                        println!(
                            "已移除登记 {}（对象库内容保留：{}）",
                            a.asset_id, a.content_hash
                        );
                    }
                    Ok(())
                }
            }
        }
    }
}

pub fn print_ok(data: serde_json::Value, json: bool) {
    if json {
        println!("{}", json!({"schema_version": 1, "ok": true, "data": data}));
    }
}

fn print_error(e: &AipError, json: bool) {
    if json {
        eprintln!(
            "{}",
            json!({
                "schema_version": 1, "ok": false,
                "error": {"code": e.code(), "message": e.to_string(), "hint": e.hint()}
            })
        );
    } else {
        eprintln!("错误 [{}]: {e}", e.code());
        if let Some(h) = e.hint() {
            eprintln!("提示：{h}");
        }
    }
}
