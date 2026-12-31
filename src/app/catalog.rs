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
        details: "### 使用方式\n在对话中说「在 demo 项目写一个 Python 计算器及单元测试，并检查语法」。文件保存在当前人物的 code 目录。对话仅检查语法。可通过 aip code 查看 Python 快照并显式确认在隔离副本中运行单元测试。",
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
        id: "aip.voice",
        title: "声音",
        description: "支持本地录音、音色与生成试听。导入样音不自动克隆声音。",
        details: "在 AIF 人物素材中独立导入、预览、确认并选回历史候选。支持本地录音、音色与生成试听。导入样音不自动克隆声音。",
        core: false,
    },
    Builtin {
        id: "aip.image",
        title: "图像",
        description: "支持真人照片与生成形象。",
        details: "在 AIF 人物素材中独立导入、预览、确认并选回历史候选。支持真人照片与生成形象。",
        core: false,
    },
    Builtin {
        id: "aip.brand",
        title: "品牌",
        description: "管理品牌名和图形标识。",
        details: "在 AIF 人物素材中独立导入、预览、确认并选回历史候选。管理品牌名和图形标识。",
        core: false,
    },
    Builtin {
        id: "aip.video",
        title: "视频",
        description: "管理真人出镜视频和品牌片头、片尾。",
        details: "在 AIF 人物素材中独立导入、预览、确认并选回历史候选。管理真人出镜视频和品牌片头、片尾。",
        core: false,
    },
    Builtin {
        id: "aip.studio",
        title: "人物版本保存",
        description: "将确认的各项身份素材组合为可供制作复用的人物版本。",
        details: "在 AIF 人物素材中独立导入、预览、确认并选回历史候选。将确认的各项身份素材组合为可供制作复用的人物版本。",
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
        description: "按能力声明的流水线推进多阶段制作，每阶段停在对应的人工审核门。",
        details: "\
### 做什么
把一份文档按能力清单声明的流水线推进：每个阶段是一个任务，停在对应的人工审核门；接受的步骤不重跑，结果未知的步骤转人工核实。阶段顺序、要什么上游材料与产物类型都由能力方声明，宿主不写死流程。
### 输入与输出
- 输入：来源文档（.md / .txt）、标题、字数与字幕字数上限、流水线名（工作区有多条时）。
- 输出：制作记录、各阶段的任务与产物。
### 在哪里用
AIF「制作记录」新建制作、任务详情继续执行、CLI `aip production create/resume`。
### 相关能力
`aip.narration`、声明了 `pipelines` 的外部能力。工作区没有可用流水线时表单显示原因并禁止提交。",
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
