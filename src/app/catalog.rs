//! 内置能力目录：AIP 自带、随主程序分发的能力。与外部安装的能力一样按人物选择加载。
//! `core` 的三项（对话、人格、编程）是数字人的基本定义，不能卸下。
//! `details` 是能力管理界面展开后的详细说明（Markdown）。
use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Builtin {
    pub id: &'static str,
    pub title: &'static str,
    pub description: &'static str,
    /// 详细说明：做什么、输入输出、在哪里用、相关能力。Markdown。
    pub details: &'static str,
    pub core: bool,
}

pub const BUILTINS: &[Builtin] = &[
    Builtin {
        id: "aip.code",
        title: "编程",
        description: "在对话中编写、检索和修改当前人物的项目代码。",
        details: "### 使用方式\n在对话中说「在 demo 项目写一个 Python 计算器及单元测试，并检查语法」。文件保存在当前人物的 code 目录。语法检查需要本机安装 Python 3，不执行脚本或测试。",
        core: true,
    },
    Builtin {
        id: "aip.chat",
        title: "对话",
        description: "与人物对话，使用已发布的人格和已审核记忆。",
        details: "\
### 做什么
以人物已发布的人格设定为系统提示，结合已审核的记忆与检索到的知识片段回答问题。对话只读取已发布版本，草稿人格不参与。
### 输入与输出
- 输入：用户消息、当前人物提交、可选的会话历史。
- 输出：助手回复；回复中产生的事实与偏好可进入记忆候选，需审核后才影响后续对话。
### 在哪里用
AIF「对话」页、CLI `aip chat`。对话不依赖素材完成度，新人物写完人格即可开始。
### 相关能力
`aip.memory`（沉淀记忆）、`aip.document`（检索知识）、`aip.persona`（修订人格）。人物未加载 `aip.memory` 时对话不读取长期记忆。",
        core: true,
    },
    Builtin {
        id: "aip.persona",
        title: "人格",
        description: "编辑、发布、比较和恢复人格修订。",
        details: "\
### 做什么
定义人物是谁：身份、性格、说话方式、价值观、知识与边界。编辑产生草稿，发布后对话立即生效，保存人物版本后用于按版本交付。
### 输入与输出
- 输入：人格文本（Markdown）。
- 输出：人格修订；AIF 人物页显示当前版本与历史。
### 在哪里用
AIF 创建数字人的第一步、「人格」页、CLI `aip persona edit/publish`。这是数字人的基本能力，不能卸下。
### 相关能力
`aip.studio`（声音、形象等素材）、`aip.chat`（立即用新人格对话）。修改人格后引用旧提交的素材需要重新确认。",
        core: true,
    },
    Builtin {
        id: "aip.document",
        title: "文档与知识",
        description: "授权目录、导入文档、检索片段、修订提案。",
        details: "\
### 做什么
把本地目录或导入的文档授权给人物使用，按片段建立索引；对话和任务需要时检索相关片段并给出出处。可以针对文档提出修订提案，由人确认后写回。
### 输入与输出
- 输入：授权目录（.md / .txt 等文本）、导入的单个文档、检索词。
- 输出：带出处的片段列表、修订提案（不直接改原文件）。
### 在哪里用
AIF「素材」页的导入、对话中的知识引用、`aip.production` 的讲稿来源、CLI `aip document`。
### 相关能力
`aip.learning`（从修订中学习规则）、外部 `aik`（更重的文档解析与结构化）。未加载时对话与制作不读取知识库。",
        core: false,
    },
    Builtin {
        id: "aip.memory",
        title: "记忆",
        description: "从对话沉淀事实与偏好，经审核后进入上下文。",
        details: "\
### 做什么
从对话中提取事实、偏好和一次性要求，形成记忆候选；经审核后进入人物的长期上下文。一次性要求在下一次交付后自动失效。
### 输入与输出
- 输入：对话内容、人物提交。
- 输出：记忆条目（事实 / 偏好 / 一次性要求）、审核记录、冲突提示。
### 在哪里用
AIF 人物页「记忆」区、对话上下文装配、CLI `aip memory`。
### 相关能力
`aip.chat`、`aip.learning`。低置信或冲突条目转人工审核，不自动写入。",
        core: false,
    },
    Builtin {
        id: "aip.learning",
        title: "示范学习",
        description: "通过示范和纠正教规则，用新题评估掌握程度。",
        details: "\
### 做什么
通过示例和纠正让人物学会一类规则（格式、口径、禁忌），再用新题评估掌握程度；评估结果决定规则是否进入人物配置。
### 输入与输出
- 输入：示范样例（题与期望答案）、纠正、评估题。
- 输出：学到的规则、评估报告（通过率、失败样例）。
### 在哪里用
CLI `aip learn`、`aip skill`；AIF 中作为人物培养的入口（按人物加载后出现）。
### 相关能力
`aip.memory`（沉淀具体事实）、`aip.persona`（沉淀稳定性格）。评估不通过的规则不进入正式配置。",
        core: false,
    },
    Builtin {
        id: "aip.studio",
        title: "素材工作室",
        description: "声音、形象、品牌名、标识、片头、片尾六项素材的制作与确认。",
        details: "\
### 做什么
按声音、形象、品牌名、标识、片头、片尾的顺序逐项预览并确认候选，六项都有效后保存为一次人物提交。支持导入本地文件和选回历史候选；替换上游素材后，引用它的环节需要重新确认。
### 输入与输出
- 输入：本地素材文件（音频、图片、视频）或外部能力生成的候选。
- 输出：六项素材的有效版本，随人物提交保存。
### 在哪里用
AIF「制作」页的素材工作室、CLI `aip presentation studio` 与 `aip asset`。远程生成与片头片尾合成目前由外部能力提供。
### 相关能力
外部 `aiv`（口播、分镜、成片）、`aip.narration`（口播与录音）。未加载时人物无法完成声音 / 图像 / 视频三项构成。",
        core: false,
    },
    Builtin {
        id: "aip.narration",
        title: "口播与录音",
        description: "生成口播候选、试听、绑定录音。",
        details: "\
### 做什么
从文档或要点生成口播候选稿，人工审核通过后试听，并把一版录音绑定到该口播稿；录音与稿件必须同稿同人物。
### 输入与输出
- 输入：来源文档、字数上限、人物。
- 输出：口播稿版本（待审 / 已接受 / 已退回）、绑定的录音文件及摘要。
### 在哪里用
AIF「制作记录」、任务详情中的口播审核区、CLI `aip narration`。
### 相关能力
外部 `aiv` 的 `script.propose` 生成候选；`aip.production` 把口播推进到分镜与成片。",
        core: false,
    },
    Builtin {
        id: "aip.production",
        title: "制作流程",
        description: "把文档变成讲稿、分镜和成片的任务编排与人工审核门。",
        details: "\
### 做什么
把一份文档推进为讲稿 → 配音 → 分镜 → 成片，每个阶段是一个任务，停在对应的人工审核门；接受的步骤不重跑，结果未知的步骤转人工核实。
### 输入与输出
- 输入：来源文档（.md / .txt）、标题、字幕字数上限。
- 输出：口播任务、分镜任务、渲染任务及成片产物。
### 在哪里用
AIF「制作记录」新建制作、任务详情继续执行、CLI `aip production create/resume`。
### 相关能力
`aip.narration`、外部 `aiv`（`script.propose` / `storyboard.plan` / `video.render`）。未安装 aiv 时表单显示原因并禁止提交。",
        core: false,
    },
    Builtin {
        id: "aip.bundle",
        title: "素材包导出",
        description: "按人物提交导出交换包与已确认素材。",
        details: "\
### 做什么
按指定人物提交导出交换包（人格、记忆、素材清单）与已确认的素材文件，用于备份、迁移或交给其他系统。
### 输入与输出
- 输入：人物、提交。
- 输出：交换包 ZIP 与导出清单（含摘要）。
### 在哪里用
AIF 人物页「导出」与顶部「导入」、CLI `aip person export|import`。
### 相关能力
`aip.persona`、`aip.studio`。导出只包含已发布 / 已确认内容，不含草稿与未审核记忆。",
        core: false,
    },
];

pub fn find(id: &str) -> Option<&'static Builtin> {
    BUILTINS.iter().find(|b| b.id == id)
}

/// 外部能力清单没有写说明时使用的通用权限说明。
pub fn permission_hint(p: &str) -> Option<&'static str> {
    Some(match p {
        "input.read" => "读取宿主准备的输入文件（文档、素材、摘要）。",
        "output.write" => "在工作区内写出产物与回执。",
        "account.use" => "使用已登记账号的凭据（经环境变量注入，进程不落盘）。",
        "network" => "访问网络。",
        _ => return None,
    })
}

/// 外部能力清单没有写说明时使用的通用操作说明；专用操作由能力方在清单 `[meta.operations]` 自述。
pub fn operation_hint(op: &str) -> Option<&'static str> {
    Some(match op {
        "document.propose" => "解析文档，产出结构化候选稿供审核。",
        "article.adapt" => "把文章适配为平台图文包（正文、配图、封面）。",
        "publish.check" => "只读检查：核对交付物与平台限制，不上传。",
        "publish.submit" => "向平台提交一次发布（或建草稿），返回回执。",
        "publish.status" => "按回执只读查询平台侧状态。",
        "script.propose" => "由文档生成口播候选稿。",
        "storyboard.plan" => "按已接受的口播稿与录音规划分镜。",
        "video.render" => "渲染成片。",
        _ => return None,
    })
}

/// 能力市场条目：已知能力的介绍。是否已安装在运行时与工作区合并。
#[derive(Debug, Clone, Copy, Serialize)]
pub struct MarketEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    /// Markdown 详细说明，与各仓库清单 `[meta]` 保持一致。
    pub description: &'static str,
    /// 提供方：AIP 系列或第三方。
    pub provider: &'static str,
    /// 本地安装时通常从哪里拿：目录名提示。
    pub source_hint: &'static str,
}

pub const MARKET: &[MarketEntry] = &[
    MarketEntry {
        id: "aid",
        name: "AID 图文适配",
        summary: "把文章适配成平台图文包：正文、配图与封面，先在本地排版预览，不满意可退回。",
        description: "### 做什么\n读取一篇文章，按目标平台（当前微信公众号）的标题、正文、图片规则重排，生成图文包与可预览的排版结果。\n\n### 输入与输出\n- `article.adapt`：一份 document 与可选配图 → `article_bundle` 与 `preview`。缺图或标题超限时指出需修订处，无外部写入。\n\n### 在哪里用\nAIF「制作」页的图文任务；产物可进入「分发前检查」「创建公众号草稿」。\n\n### 外部影响\n无。",
        provider: "AIP 系列",
        source_hint: "aid 仓库根目录（含 capability.toml 与 bin/）",
    },
    MarketEntry {
        id: "aiu",
        name: "AIU 分发",
        summary: "把已审核的图文或视频发到平台：先只读预检，再经确认提交一次，可按回执查询状态。",
        description: "### 做什么\n对接内容平台发布接口。当前实现微信公众号：上传图文包为草稿并返回 `media_id`，不群发。\n\n### 操作\n- `publish.check`：只读预检。\n- `publish.submit`：经确认提交一次，返回回执。\n- `publish.status`：按回执查询草稿状态。\n\n### 外部影响\n`publish.submit` 会在平台创建草稿并上传封面临时素材；不群发、不删除。结果未知时转人工核实，不自动重发。\n\n### 账号\n凭据由 CLI `aip capability account set wechat <引用> --appid <appid>` 登记到工作区 `config/accounts.json`。",
        provider: "AIP 系列",
        source_hint: "aiu 仓库根目录",
    },
    MarketEntry {
        id: "aik",
        name: "AIK 知识处理",
        summary: "解析文档并产出结构化候选稿，供人物审核后作为知识使用。",
        description: "### 做什么\n对较复杂的文档做解析与结构化，产出 `document.propose` 候选稿。\n\n### 输入与输出\n一份 document → 结构化候选稿，等待审核。\n\n### 外部影响\n无。",
        provider: "AIP 系列",
        source_hint: "aik 仓库根目录",
    },
    MarketEntry {
        id: "aiv",
        name: "AIV 口播与视频",
        summary: "从文档生成口播稿、按录音规划分镜并渲染成片。",
        description: "### 做什么\n- `script.propose`：文档 → 口播候选稿，任务详情审核。\n- `storyboard.plan`：已接受的口播稿 + 同稿录音 → 分镜。\n- `video.render`：录音、人物素材、片头片尾 → 成片。\n\n### 在哪里用\nAIF「制作记录」。\n\n### 前置条件\n渲染需要 Python 环境可用的 Pillow 与 fontTools。\n\n### 外部影响\n无。",
        provider: "AIP 系列",
        source_hint: "aiv 仓库根目录",
    },
];

pub fn market_find(id: &str) -> Option<&'static MarketEntry> {
    MARKET.iter().find(|m| m.id == id)
}
