# aip

[Apple Silicon 独立安装版](docs/standalone.md)随包提供 Python 与音视频依赖，解压后运行 install.command。

一个用于定义、培养、集成能力并导出数字人的本地 CLI 框架。**对话是每个数字人的核心必需通道**（自然语言交互处理任务、学习成长，文档等产物带版本和来源）；**声音、图片、视频是可选扩展通道**，按需绑定。数字人的身份、人格、媒体资产、知识、记忆和私有技能沿版本时间线演进；用户可提交版本、创建分支、比较差异、合并或回滚，并导出迁移。

## 这是什么

| 维度 | 通用 AI 编程助手 | aip |
|---|---|---|
| 交互 | 自然语言 + 直接改文件、跑命令 | **自然语言为主**，表单只用来改结构化数据 |
| 主体 | 一次任务、一段上下文 | **可持续成长的数字人**：身份、人格、素材、知识、记忆与技能 |
| 能力来源 | 通用，靠当次上下文给 | **内置通用能力 + 用户越攒越多**，两边都算 |
| 对外表现 | 通用聊天界面 | **对话（必需）+ 声音、图片、视频（可选，按需绑定）**；文档等任务产物带版本和来源 |
| 边界 | 多用户、多项目并行 | **本地工作区管理多个可导出的数字人** |

它的核心是可持续成长、可移植且有版本时间线的完整数字人：

| 对象 | 回答的问题 | 是什么 |
|---|---|---|
| **Person** | 一个数字人由什么组成？ | 身份、人格、声音、形象、知识、记忆、技能与成长记录 |
| **Skill** | 数字人能做什么？ | 有明确输入输出、实现依赖和评估方法的具体能力；可学习、集成、组合和替换 |
| **Learning & Export** | 如何成长并迁移？ | 记录学习证据与掌握状态；将数字人版本和依赖清单导出，在其他环境校验恢复 |

领域模型见 [`docs/kernel.md`](docs/kernel.md)，产品需求与验收章程见 [`docs/product.md`](docs/product.md)，版本与多模态架构见 [`docs/modules.md`](docs/modules.md)，实现级详细设计（字段、schema、状态机、协议与验收细化）见 [`docs/detailed-design.md`](docs/detailed-design.md)，技术选型见 [`docs/select.md`](docs/select.md)，开源产品与组件调研见 [`docs/research-and-technology-selection.md`](docs/research-and-technology-selection.md)，运行时见 [`docs/runtime.md`](docs/runtime.md)，产品化差距见 [`docs/product-gap.md`](docs/product-gap.md)。配置、使用与测试验收见[配置手册](docs/configuration.md)、[用户手册](docs/user-guide.md)与[测试手册](docs/testing.md)；命令设计见 [`docs/cli.md`](docs/cli.md)，各版本变更见 [`CHANGELOG.md`](CHANGELOG.md)。

## 实现状态

**已有能力**包括对话运行时、文档工作区、审批、任务状态机与恢复、学习闭环、时间线 DAG、`.aip` 导入导出、可插拔媒体、人格契约、评测和备份恢复。操作见[制作与交付](docs/studio.md)和[人物形象训练](docs/portrait.md)。

**真实联调**：GLM（glm-4.6）对话全链路 ✅（工具循环、带 span 引用的来源纪要）；MiniMax 四通道 ✅——对话（批量工具循环 + E2E-01）、语音（65KB MP3）、图片（160KB JPEG）、视频（两条 MP4 全流程）；**PostgreSQL 内核专家培养实测** ✅（学习增益可测量，原始数据见 reports/pg-kernel-training.md，全流程教程见 [docs/mowhite-walkthrough.md](docs/mowhite-walkthrough.md)）。

产品能力总览与通道矩阵见[产品手册](docs/product-manual.md)；首份质量基线见 `reports/baseline-2026-12.md`（双模型 4 轮全 pass、引用 25/25）。

## 快速上手

预编译包：从 [GitHub Release](https://github.com/growduai/aip/releases) 下载（linux x86_64 / macOS，含 SHA256 校验和；无 Windows 版）。

```bash
cargo build
export AIP=target/debug/aip

# 工作区与数字人
$AIP --workspace ~/aip workspace init
$AIP --workspace ~/aip person create --name Alice

# 配置对话模型（OpenAI 兼容端点；api_key 明文存于工作区配置，决策 D17）
$AIP --workspace ~/aip model configure --id glm --provider openai-compatible \
    --endpoint https://open.bigmodel.cn/api/paas/v4 --model glm-4.6 --api-key sk-xxx \
    --extra-json '{"thinking":{"type":"disabled"}}'
$AIP --workspace ~/aip model test glm

# 授权文档并导入
$AIP --workspace ~/aip document workspace add ~/docs --access read
$AIP --workspace ~/aip document add ~/docs/meeting.md --person Alice

# 对话：带来源起草纪要
$AIP --workspace ~/aip chat Alice --model glm --message "根据会议记录起草决策纪要，每条事实标注来源"

# 媒体通道（可插拔：minimax/glm）
$AIP --workspace ~/aip media provider add --provider minimax \
    --endpoint https://api.minimaxi.com --api-key eyJ... \
    --models '{"tts":"speech-2.5-hd-preview","image":"image-01","video":"MiniMax-Hailuo-02"}'
$AIP --workspace ~/aip speak Alice --provider minimax-media "你好，我是 Alice"
$AIP --workspace ~/aip image Alice --provider minimax-media "数字人形象插画"
$AIP --workspace ~/aip presentation configure Alice --channel voice --provider minimax-media
$AIP --workspace ~/aip speak Alice "绑定后无需 --provider"
$AIP --workspace ~/aip video Alice --provider minimax-media "数字人对镜头挥手"  # 异步任务，超时可用 video-poll 恢复
```

更多命令：`aip --help`；测试：`cargo test`。

## 数字人生产交接

本地生产交接支持按数字人提交读取文档和接收待审反馈，见 [CLI](docs/cli.md)。

## 外部能力协议 v1（首轮实现）

```bash
aip capability discover ./extensions
aip --workspace ~/aip capability install ./extensions/example
aip --workspace ~/aip capability grant example input.read
aip --workspace ~/aip capability grant example output.write
aip --workspace ~/aip capability enable example
aip --workspace ~/aip capability invoke ./extensions/example ./tmp/task ./tmp/task/request.json --timeout 30
```

发现只解析清单，不执行入口。安装后默认禁用；调用前需逐项授予清单声明权限并启用。调用时验证输入摘要，执行后核验请求编号及产物路径和 SHA-256。扩展程序必须可信；当前任务数据库调度、审核挂接与断点恢复仍在后续 M2 范围。

## 数字人制作（源码版）

从新人物开始，逐项生成和确认音色、人物图、品牌名、Logo、片头和片尾。 参见[操作指南](docs/studio.md)。

## 配置中心与初始化向导

工作区内运行 `aip provider add` 注册模型，再用 `aip presentation studio Teacher init` 开始六步向导。详见[制作手册](docs/studio.md)。

[数字人素材制作](docs/workshop.md)介绍开发构建中的 `aip workshop`、依赖及离线处理流程。
