# v-people

本机单机的数字人系统。一个应用实例对应一个数字人：它的人格、知识、记忆、
表达产物与成长历史都存在用户自己这台机器上，由用户自己保管、备份与迁移。

## 这是什么

v-people 是对通用 AI 编程助手（如 MiniMax Code）的**优化与专精**：
把「什么都能干」收进「一个人能长期共事」。

| 维度 | 通用 AI 编程助手 | v-people |
|---|---|---|
| 交互 | 自然语言 + 直接改文件、跑命令 | **自然语言为主**，表单只用来改结构化数据 |
| 主体 | 一次任务、一段上下文 | **一个数字人**：人格、知识、记忆、表达与成长历史 |
| 能力来源 | 通用，靠当次上下文给 | **内置通用能力 + 用户越攒越多**，两边都算 |
| 产物 | 代码与报告 | **表达投影物**（文本 / 图像 / 音频 / 视频 / 文档），带溯源 |
| 边界 | 多用户、多项目并行 | **单机、单实例、单数字人** |

它的核心不是模型调用，也不是页面数量，而是三个贯穿全系统的对象：

| 对象 | 回答的问题 | 是什么 |
|---|---|---|
| **Persona Contract** | 数字人是谁？ | 身份、性格、立场、表达风格与行为边界；四类资产，逐个资产发布 |
| **Persona Execution Context** | 执行任务时用什么？ | 人格、知识、记忆、任务目标、能力、权限与版本的统一组织；任务开始时冻结 |
| **Persona Evolution** | 数字人如何成长？ | 反馈 → 提案 → 评测 → 审批 → 发布 → 回滚的受控闭环，以 Persona Anchor 为漂移基准 |

领域语义、任务状态机、数据表与架构约束的规范在 `docs/kernel.md`。

## 平台与三个引擎仓的关系

「数字创作人」这条流水线要三个引擎仓。它们是**平台外面的仓**——
安装包里没有它们，平台也不拥有它们。

| 仓 | 干什么 | 本仓怎么用 |
|---|---|---|
| **aim** | 形象契约与素材 | 本仓产出 `model.json`，aiv 读它 |
| **aid** | 图文编译 | 吃本仓写出的母稿树，产出内容单元 |
| **aiv** | 出片流水线 | 吃本仓写出的骨架，产出配音与分镜 |

```
v-people（本仓）：母稿树 docs/ · 人格 · 任务 · 界面
  │
  │   文件与 CLI（跨仓零 import）
  │
  ├─→ aid（图文编译）：母稿树 → 内容单元
  ├─→ aiv（出片流水线）：骨架 → 配音 → 分镜
  └─   aim（形象契约与素材）：model.json（aiv 读它）
```

- **本仓是母稿层**：母稿树 `docs/`、人格、任务都在本仓；**下游三个仓是编译器**，
  它们吃本仓写出来的文件，不反过来管本仓。
- **缝只有文件与 CLI，跨仓零 import**：本仓不 import 引擎仓的任何模块，
  引擎仓也不 import 本仓的。这是「引擎变了本仓要红」能成立的前提——
  靠 import 连着的两块，改了一边另一边不会响。
- **引擎那边也有一个母稿层**（`aik` 仓），本仓不用它：本仓自己写母稿树，
  再把路径明确指给引擎（aid 收母稿树的位置参数，aiv 收 `AIK_DOCS`），
  覆盖掉它们默认的 `../aik/docs`。**别拿引擎仓 `REPOS.md` 那张图当本仓的图**——
  那边画的是 aik → aiv/aid，本仓站在 aik 那一层上。
- **红只有一个方向**：引擎改了本仓红；本仓改了缝上的东西，引擎那边不会红——
  那是引擎仓自己的事，改了 `model.json` 的字段或母稿树的形状，
  要跟引擎那边说一声。

路径怎么配、体检查什么、版本钉在哪个提交号、缝上那三十六条契约用例，
在 `docs/kernel.md` 的「引擎的获取与体检」一节。三个仓的地址与提交号也在那儿。

## 架构总览

分层方向是硬的，由 `crates/vp-application/tests/workspace_layout.rs` 逐条守卫：

```
UI → Application → Domain + Runtime → Infrastructure
```

领域层不碰界面与供应商，运行时只走仓储接口而不是具体存储，
只有存储层可以直接依赖数据库驱动，组合职责只允许出现在桌面壳。

```
crates/
  vp-common/              通用类型，零内部依赖
  vp-domain/              领域契约：人格四资产、任务 12 态、仓储接口
  vp-storage/             SQLite 适配器与 schema（唯一允许依赖数据库驱动的层）
  vp-provider/            模型供应商适配
  vp-persona-runtime/     人格运行时
  vp-agent-runtime/       智能体运行时
  vp-knowledge-runtime/   知识运行时
  vp-memory-runtime/      记忆运行时
  vp-expression-runtime/  表达运行时
  vp-governance-runtime/  治理运行时
  vp-task-runtime/        任务运行时
  vp-executor-runtime/    执行运行时：对外做事的通道
  vp-application/         编排层：命令入口、服务、工作流
apps/desktop/
  src/                    React + TypeScript 前端（8 页路由骨架，主界面、对话、人格、知识、记忆、创作工坊、进化七页已实现）
  src-tauri/              Tauri 2 桌面壳（仓库唯一的组合根）
  contract/               前后端共享的契约文件
docs/                     全部文档：领域与界面 SSOT、产品约束、裁定记录、手册
migrations/               SQLite schema
tools/                    文档一致性校验脚本
```

根目录只留三个入口：`README.md`（这是什么）、`AGENTS.md` 与
`CLAUDE.md`（怎么干活）。其余文档一律在 `docs/` 下——根目录混着规范、
架构稿与裁定记录，读的人得自己分辨哪份是 SSOT、哪份是历史稿。

### 能力与实现状态

| 能力域 | 运行时 crate | 状态 |
|---|---|---|
| 人格 | `vp-persona-runtime` | 已实现 |
| 知识与记忆 | `vp-knowledge-runtime` / `vp-memory-runtime` | 已实现 |
| 对话、创作与任务 | `vp-agent-runtime` / `vp-task-runtime` / `vp-expression-runtime` | 已实现 |
| 人格成长闭环 | `vp-governance-runtime` | 已实现 |
| 多模态表达 | `vp-expression-runtime` | 已实现 |
| 能力接线 | `vp-application` / `vp-provider` | 前置已实现，欠安装包签名 |

阶段划分与每个阶段的验收标准在 `docs/kernel.md` 的实施路线一节——
**那里是本仓实施顺序的唯一出处**，本 README 不复述阶段表。
产品化（安装包、备份恢复、升级、日志与诊断）属最后一段，
欠账与边界见下面的「已知边界与欠账」。

### 文档

| 文档 | 角色 |
|---|---|
| `docs/kernel.md` | 领域 SSOT：人格契约、任务状态机、数据表、架构约束 |
| `docs/ui.md` | 界面 SSOT：一级导航、页面布局、视觉规范 |
| `docs/ui-debt.md` | `docs/ui.md` 的附属清单：文档承诺过、界面上还没有的欠债，与实现自身的毛病 |
| `docs/v-people-single-machine-architecture-v1.2.md` | 产品约束：单机部署、数据目录、隐私、交付清单 |
| `docs/design-alignment-v1.0.md` | 跨文档裁定记录（裁定 C-01~C-20、待拍板 D-1~D-5） |
| `docs/ui-debugging-guide.md` | 开发手册：环境准备、界面启动与调试流程（不是 SSOT） |
| `docs/user-guide.md` | 用户手册：安装、配置、使用、隐私、备份、故障排查（不是 SSOT） |
| `docs/contributing.md` | 参与贡献：规矩、流程、提交前自检清单（不是 SSOT） |
| `AGENTS.md` | AI 编程助手的作业说明：读文档顺序、分层边界、风格、提交自检、本机环境坑（不是 SSOT） |
| `docs/ci.md` | 流水线说明：跑什么、覆盖规模、已知缺口（不是 SSOT） |
| `docs/superpowers/specs/` | 设计与落地文档：每条设计决定为什么这么定、落地到什么程度（不是 SSOT） |

改实现前先读对应 SSOT；改完跑一致性校验。

## 人格

| 能力 | 位置 |
|---|---|
| 人格加载、版本解析、约束生成、运行上下文 | `crates/vp-persona-runtime` |
| Persona Anchor、漂移检查、一致性检查 | `crates/vp-persona-runtime/src/anchor.rs` |
| 字段级版本比较 | `crates/vp-persona-runtime/src/compare.rs` |
| 草稿、发布、回滚、任务版本绑定 | `crates/vp-application/src/services/persona.rs` |
| 编辑器、页签、变更等级、版本比较 | `apps/desktop/src/pages/persona` |

要点：

- 人格契约是声明式资产，按任务类型**选择性加载**，恒定层（身份、红线、禁语、
  安全约束）永远在场——不把所有资产无差别拼进上下文。
- 发布必须留下审批人、评测记录与明确的回滚目标。
- 回滚不是抹掉历史，而是用目标版本的资产重新发布一个新版本。
- 任务启动时固定人格版本，执行期间人格怎么变都不影响这次任务。
- Persona Anchor 由首个发布确立、后续沿用，红线被删会被漂移检查发现。

这一块的规范在 `docs/kernel.md`。

## 知识与记忆

| 能力 | 位置 |
|---|---|
| 知识七态生命周期、四层核验引擎 | `crates/vp-domain/src/knowledge` |
| 文档解析：Markdown / TXT / PDF / DOCX | `crates/vp-knowledge-runtime/src/parser.rs` |
| 导入流水线：清洗 → 切块 → 核验 → 入库 → 索引 | `crates/vp-knowledge-runtime/src/runtime.rs` |
| FTS5 全文索引与中文检索 | `crates/vp-storage/src/repository/search.rs` |
| 记忆六类四态、事件与来源 | `crates/vp-domain/src/memory` |
| 记忆候选、确认、修订、失效、合并 | `crates/vp-memory-runtime/src/runtime.rs` |
| 冲突识别与人工裁决 | `crates/vp-memory-runtime/src/conflict.rs` |
| 知识与记忆的编排服务 | `crates/vp-application/src/services` |
| 知识页、记忆页 | `apps/desktop/src/pages/knowledge`、`apps/desktop/src/pages/memory` |

要点：

- 知识与记忆是两条分开的路：知识承载可独立核验的外部事实，
  记忆是不承载事实的长期经验。
- 记忆的自动提取只产出候选，写入长期记忆必须人工确认且必须带确认人；
  修订已确认的记忆会退回待确认。
- 核验分四层：L0 确定性、L1 结构、L2 语义、L3 人工。L0 失败驳回条目，
  L1 失败退回候选补元数据，L2 不一致转人工复核，L3 由人裁决，
  裁决结果写进核验记录。
- **核验说得清为什么**：逐层明细落库（`verification_layer_records`），
  每一层带判据逐条结果、核验人与核验时间；摘要串与明细不许互相矛盾，
  没跑过的层没有核验人。
- **L2 语义核验默认关闭**：默认开启会在用户不知情时把本地资料发往远程
  并产生不可预期费用。未启用 L2 时置信度显示「未核验」而不是数字。
- 文件导入支持 Markdown、TXT、PDF、DOCX；原始文件落 `data/assets/knowledge/`，
  条目来源指向落盘后的资产文件。图片、音视频与 URL 需要 OCR、转写与联网
  能力，当前明确报不支持，而不是导入一堆乱码。
- 冲突识别只做确定性召回（语气相反、取值不同），判定权归人：裁决时
  保留的那条若是候选会先被确认，另一条若是候选就拒绝掉，
  若是已确认记忆就标记为被取代。

这一块的规范在 `docs/kernel.md`。

## 对话、创作与任务

| 能力 | 位置 |
|---|---|
| 智能体运行时：任务规划、工具调用、多步骤执行 | `crates/vp-agent-runtime` |
| 任务运行时：12 态状态机、步骤落库、恢复决策 | `crates/vp-task-runtime` |
| 表达运行时：适配器选择、内容落盘、产物与溯源 | `crates/vp-expression-runtime` |
| 模型适配接口与本地 mock 供应方 | `crates/vp-provider` |
| 任务、产物、会话、技能领域模型 | `crates/vp-domain/src/task`、`artifact`、`conversation`、`skill` |
| 对话、创作与任务编排服务 | `crates/vp-application/src/services` |
| 桌面壳的对话、创作与任务命令 | `apps/desktop/src-tauri/src` |
| 对话页、创作工坊 | `apps/desktop/src/pages/chat`、`apps/desktop/src/pages/studio` |

要点：

- 一次对话走完「记用户消息 → 建任务并冻结执行上下文 → 跑智能体 →
  记数字人回复」，每条数字人回复都带引用来源。
- 执行上下文在跑之前冻结并落库：人格版本、知识快照、记忆选择、模型供应方
  与标识、模型版本、模型参数、提示模板版本、工具版本。对话页右侧展示的就是
  这份快照，不是界面上另编的一套说法。
- 每一步落三次库（待执行 / 执行中 / 完成），中途崩溃靠「执行中」那一条恢复。
  恢复决策按步骤幂等性给：完成或跳过→下一步继续，待执行→从该步继续，
  失败→重试，执行中→带「外部提交」幂等键的不重发（先去外面的系统核实），
  有普通幂等键才重试，没有幂等键就要求人工处理。
  创作工坊的任务列表上方会列出待恢复的任务，并把该从哪一步接着做直接写出来。
- **事件只负责通知，SQLite 里的任务状态才是恢复依据。**
- 产物一律落在本机 `data/assets/artifacts/`，并带一条溯源：模型供应方与标识、
  人格版本、知识快照、提示模板版本、技能版本。
- 智能体运行时的人格上下文只能经人格运行时拿，它自己不定义人格；
  模型供应方同样不定义人格。
- 组合根是唯一同时依赖编排层与具体存储的地方，桌面壳命令一律两层：
  薄壳取状态，真正的逻辑在 `*_of(&AppState)` 里，可被测试直接调用。

这一块的规范在 `docs/kernel.md`。

## 人格成长闭环

| 能力 | 位置 |
|---|---|
| 反馈事件、九类分类与归属 | `crates/vp-domain/src/feedback` |
| 变更提案、变更等级、发布门禁、审计事件 | `crates/vp-domain/src/governance` |
| 反馈分类、提案构建、候选人格、漂移、门禁、评测 | `crates/vp-governance-runtime` |
| 反馈、提案、评测、审计与发布记录仓储 | `crates/vp-storage/src/repository` |
| 治理编排服务 | `crates/vp-application/src/services/governance.rs` |
| 桌面壳的治理命令 | `apps/desktop/src-tauri/src/governance.rs` |
| 人格进化页 | `apps/desktop/src/pages/evolution` |
| 对话页的消息反馈条 | `apps/desktop/src/pages/chat` |

要点：

- 反馈不能直接改已发布的人格：它先变成一条提案，走完评测与审批才轮得到
  发布。分类由系统判定，允许人工纠正，纠正之后按纠正后的分类走，
  不重新判定；会话临时要求（`session_preference`）永不进人格提案。
- **评测跑的是确定性规则，不是模型判断**：本机的模型供应方是本地 mock
  供应方，不联网也不做语义理解，拿它来判「事实准确」只会得到像模像样的
  假分数。跑不了的评测集（事实准确、来源可溯、多模态）老实标成「不适用」
  并说清为什么没跑；身份、红线、事实、回归这些必须通过项，没跑过按不通过算。
- **门禁不写死阈值**：事实准确比的是新旧版本的实测分数；没有基线就证明不了
  「不得低于基线」，这一项就不能算通过。
- 身份层与立场层变更必须人工批准；发布那一刻会**再判一次门禁**——
  审批通过之后人格可能又变了。
- 漂移分三档：正常、关注（核心立场只增不减，是过度迎合的迹象）、
  越界（身份被改、红线被删、安全约束被删、立场被削弱），
  越界阻断自动发布。
- 每一步都留审计凭据：发了哪一版、凭什么发的、回到哪一版。
- **反馈从对话页就能提**：每条数字人回复下面有六个动作
  ——有帮助、没有帮助、修改回答、加入知识库、生成记忆、提交人格改进建议。
  反馈的**来源**由动作决定，**分类**由后台判定并允许人工纠正：
  两者在界面上不混为一谈。

这一块的规范在 `docs/kernel.md`。

## 多模态表达

| 能力 | 位置 |
|---|---|
| Content IR 内容中间层 | `crates/vp-domain/src/content_ir` |
| 声音与视觉身份资产、授权模型 | `crates/vp-domain/src/expression_asset` |
| 表达运行时接 IR、四种模态适配器 | `crates/vp-expression-runtime/src/runtime.rs`、`adapters` |
| 手写 PNG 编码器与 WAV 合成器 | `crates/vp-expression-runtime/src/png.rs`、`wav.rs` |
| 身份资产文件仓储 | `crates/vp-storage/src/repository/identity_asset.rs` |
| 多模态表达编排服务 | `crates/vp-application/src/services/multimodal.rs` |
| 桌面壳的创作命令 | `apps/desktop/src-tauri/src/studio.rs` |
| 创作工坊、顶栏与作品抽屉 | `apps/desktop/src/pages/studio`、`src/components` |

要点：

- **一次表达产出多种模态，它们共享同一份内容中间层**：
  所有产物都记着同一个 `content_ir_id`，那份 IR 落在磁盘上，谁都能翻出来看。
- **IR 只说「说什么」，不说「怎么说」**：音色、语速、主色、构图属身份资产，
  两件事分开放，别混在一份结构里。
- **授权有牙齿**：适配器在授权未生效、已过期、该模态未获准或命中禁止范围时
  一律拒绝出活。授权不过就不出活，不是出完再打标签。
- **身份资产不新增表**：资产是文件（清单在 `data/assets/expression/manifest.json`），
  数据表仍是 36 张。IR 同理，是文件不是表，落在
  `data/assets/artifacts/content-ir/`，产物靠 `content_ir_id` 指回它。
- **产物能预览、能导出**：文本给正文，图像与音频给 base64，
  导出是拷贝一份到 `data/exports/`，原件不动。
- **稿子看得见**：产物按扩展名记下自己的类型，母稿是 Markdown 就按 Markdown
  摊开（标题、列表、代码块）；数字人的回复也是稿子，同样摊开。
  你自己发的话原样显示——`**` 就是两个星号。
- 创作工坊有两条产出路径，说清楚：只勾文本模态走创作任务流
  （可暂停、重试、恢复），勾了别的模态走多模态表达。

这一块的规范在 `docs/kernel.md`。

## 能力接线

| 能力 | 位置 |
|---|---|
| 模型供应方、模型档案与能力配置的领域契约 | `crates/vp-domain/src/settings` |
| 配置仓储与能力配置仓储 | `crates/vp-storage/src/repository/settings.rs` |
| 设置服务：核验分层与隐私开关的硬规则 | `crates/vp-application/src/services/settings.rs` |
| 技能服务：挑技能、绑版本 | `crates/vp-application/src/services/skill.rs` |
| 技能工作流解析与技能计划 | `crates/vp-agent-runtime/src/plan.rs` |
| 记忆文本检索 | `crates/vp-memory-runtime/src/runtime.rs` |
| 桌面壳的设置与技能命令 | `apps/desktop/src-tauri/src/settings.rs`、`skill.rs` |
| 设置页 | `apps/desktop/src/pages/settings` |

要点：

- **三张配置表早就在，接线是这一条补的**：`provider_configs`、
  `model_profiles`、`capability_configs` 与 `skills`、`skill_versions`
  都在 36 张表里，此前**没有任何仓储读它们**。
- **密钥不落库**：供应方配置只存系统钥匙串的引用，
  明文密钥混进 `config` 会被校验挡下来——否则一次备份就把密钥带走了。
- **L0 与 L1 恒开不可关**：关掉它们等于撤了「可溯源」与「结构完整」
  两道关口。L2 语义核验默认关闭，开它要先确认发送范围与费用。
- **技能按工作流挑**：工作流写着这个技能服务哪些任务类型，
  按任务类型挑就按这份声明来；挑不到就是没有，不硬塞一个。
  技能的工作流还会成为这次执行的计划。
- **新实例自带三个内置技能**：知识问答（对话）、技术文章写作（文章）、
  视频脚本（脚本）。没有技能就没人能看见技能链路怎么跑。
  内置技能只在不存在时种下——用户改过的不会被下次启动覆盖回去。
- **记忆检索是确定性的**：按查询与记忆正文的二元组重合度召回，
  只取已人工确认的记忆。召回调的都是能复现的规则，不是模型判断。
- **执行上下文由用户定**：人格版本、知识范围、记忆范围与模型档案四项
  跟着任务走，隔一会儿才跑或者重试时用的还是同一份选择。
  没选范围就是什么都不限。
- **主界面工作台是读视图**：对话次数、知识条目、创作产物与成长评分
  都取自库里真有的数；没评测过就显示「还没评过分」，不拿零分充数。
- **模型档案必须属于实际在跑的那个供应方**：挑了别家的档案却让本机
  供应方来生成，产物溯源里的「用了哪个模型」就成了假话——宁可报错。

这一块的规范在 `docs/kernel.md`。

## 已知边界与欠账

这一节说的是**现在还做不到什么**——写清楚，是为了不让人以为做不到的事已经能做。

- **真实供应方接了 MiniMax，但默认还是本地 mock**：设置里配了 `minimax`
  供应方，或环境变量里有 `MINIMAX_API_KEY`，就用真的；没配就用 mock
  （不联网、不花钱、结果可复现）。**MiniMax 有两个入口，形状不一样**：
  开放平台走 OpenAI 形状（`POST {base_url}/chat/completions`），agent 网关
  走 Anthropic 形状（`POST {base_url}/messages`）——按端点自动判断，也能用
  `MINIMAX_API_SHAPE` 显式指定。密钥的来源有三处，按优先级：设置里的
  供应方配置（存的是引用 `api_key_ref = "env:VAR"`）→ 环境变量 →
  **凭据文件** `~/.config/v-people/credentials.toml`（桌面用户配一次就
  长期用，不必每次 export；文件权限要 600）。也可以用
  `keychain:minimax` 从系统钥匙串取（macOS 实现，`security` 命令行）。
- **端点与 key 要对上同一个站点**：国内站 `api.minimaxi.com`、国际站
  `api.minimax.io`，两边的 key 不通用。拿国内站的 key 打国际站，报的是
  `invalid api key (2049)`——看着像 key 错了，其实是站点错了。
- **本机手上没有平台 API key**：现在能真调的只有 agent 网关的 OAuth 令牌，
  它会过期；生产要的是开放平台的 `sk-…` key。开放平台的**嵌入**路由
  （`embo-01`）适配器已经写好，拿到 key 就能用。
- **四种模态产出的是真文件，但不是真片子**：语音是可播放的 WAV，
  图像是真 PNG，视频是「分镜清单 + 封面帧」——真 mp4 要等真实供应方。
- **记忆检索与技能链路已经接上，但召回调的都是确定性的东西**：
  记忆按二元组重合度召回，技能按工作流声明的任务类型挑——
  都是能复现的规则，不是模型判断。接真实供应方后才谈得上语义召回。
- **执行上下文能调，但只有创作工坊有面板**：创作工坊可以选人格版本、
  知识范围、记忆范围与模型档案；对话页只展示这次真正冻结的上下文，
  还没有调节入口。
- **顶栏的备份入口已经能用**：点一下就建一份当前实例的备份（一键备份），
  结果直接显示在顶栏。备份**恢复**功能在设置页（建备份、列记录、发起
  恢复，重启后生效）。
- **顶栏的「帮助」入口已经能用**：用户手册**随应用打包**
  （`tauri.conf.json` 的 `bundle.resources`），点开就是左侧目录 + 右侧正文，
  不联网也能看。
- **产品化只差安装包签名**：备份与恢复、日志与诊断、升级前自动备份、恢复前的
  schema 兼容检查、迁移失败时的恢复路径都做完了；签名的证书放不进仓库
  （Windows 要 Authenticode 证书）。**安装包本身不签名也能装**，
  只是系统会弹告警——所以「打包」与「签名」是两笔账，不混在一处。
- **目标平台是 Windows 与 Linux**：首发平台原先定的是 macOS，现在改掉——
  macOS 的安装包要签名与公证，证书放不进仓库，把交付压在那条路上
  等于把交付押在本轮做不了的事上。
- **引擎的缝对着真引擎核过，但用户机器上那一版管不了**：平台与 aim / aid / aiv
  三个仓之间是文件与 CLI 的缝，仓里的假通道证明不了缝还对得上——所以 CI 里有一道
  「真引擎的跨仓契约」，按**钉住的地址与提交号**拉三个真仓跑一遍。
  引擎改了本仓会红。但**装在用户机器上的那一版引擎**对不对得上，本仓管不了：
  那是应用里「设置 → 引擎 → 体检」那一节的事。
- **评测只覆盖文本**：多模态一致、事实准确与来源可溯在本机跑不了，
  评测记录里标成「不适用」并写明原因，没有证据就不放行。
- **对话页的「修改回答」不改写历史**：改写后的内容作为反馈证据留着，
  原消息不动——历史不可篡改。没命中分类规则的反馈兜底成会话临时，
  要等人在进化页纠正分类才有去处。「加入知识库」与「生成记忆」各走各的
  流水线：知识条目要核验，记忆候选要人确认。
- **向量检索做完了，但本机默认的嵌入是词袋不是语义**：关键词（BM25）与
  向量（余弦）两路的名次用 RRF 融合，两路的过滤口径一致（生命周期、
  核验状态、知识分类）。默认用本机确定性词袋向量——能分出用词重叠，
  **分不出同义不同词**；配了 MiniMax 的 `embo-01`（1536 维，已归一化）
  才是语义向量。**对话与创作里的检索也走向量那路**。
- **重排做完了，但默认不开，用的是对话模型**：融合后的候选会再排一遍。
  **MiniMax 开放平台没有重排端点**——拿对话模型当重排器是眼下唯一能接上
  真实供应方的路子，代价是每次检索多一次模型调用，所以默认关闭
  （设 `MINIMAX_RERANK=1` 或 `MINIMAX_RERANK_MODEL` 才开）。没开时顺序还是
  融合后的名次；重排器报错、模型给出读不懂的内容，都退回融合后的顺序——
  **检索不会因为精排失败而失败**。重排只换顺序不换候选，过滤口径两路一样。
- **别的发布渠道还没接**：现在只支持微信公众号草稿箱。
- 记忆事件类型固定六种（数据库 CHECK 约束），「判定为不冲突」这类裁决
  暂不落库，前端在会话内记住已忽略的冲突对。
- **日志会轮转，目录权限是 700**：单个日志文件超 5MB 就轮转，只留最新
  30 份；实例目录只有本人能访问。

## 交付清单验收

V1.0 是否完成，以 `docs/v-people-single-machine-architecture-v1.2.md` §12 的清单为准。
下面逐项写明**验的是什么**与**证据在哪儿**——清单不是许愿池，勾上的项
在代码里都找得到对应的东西（文档守卫 [23] 逐项查）。

| 清单项 | 状态 | 验收方式与证据 |
|---|---|---|
| v-people 桌面应用源代码和可构建工程 | 已完成 | `cargo build --workspace`、`npm run build`（`tsc --noEmit` + `vite build`）通过；`apps/desktop/src-tauri/tauri.conf.json` 的 bundle 配置齐全 |
| SQLite schema 与 migration | 已完成 | `migrations/` 下的十二个迁移共 36 张表（`001_initial.sql` 31 张 + `005_tools.sql` 2 张 + `006_executor_approvals.sql` 1 张 + `009_user_tools.sql` 1 张 + `010_verification_layer_records.sql` 1 张；`011_artifact_lineage.sql` 与 `012_context_freeze.sql` 只加列不加表）；`crates/vp-storage/tests/schema.rs` 断言表名与裁定清单逐名一致、恰好 36 张；迁移的幂等、失败回滚、不留半截表都有测试 |
| 本地文件资产管理模块 | 已完成 | 资产目录 `data/assets/{imports,knowledge,voices,visuals,images,audio,video,artifacts}`；`FileIdentityAssetRepository` 与 `tests/identity_asset.rs`；命令 `list_identity_assets`、`export_artifact`、`import_knowledge_file` |
| Persona 编辑、版本发布和回滚 | 已完成 | 命令 `save_persona_draft`、`publish_persona`、`rollback_persona`、`list_persona_versions`、`compare_persona_versions`；桌面 9 例 + `persona_service` |
| Chat 与本地会话历史 | 已完成 | 命令 `create_conversation`、`list_conversations`、`list_messages`、`send_message`；表 `conversations`/`messages`；桌面 11 例 + `chat_service` |
| 文档导入、知识检索和来源展示 | 已完成 | 命令 `import_knowledge`、`import_knowledge_file`、`search_knowledge`、`review_knowledge`、`reindex_knowledge`、`delete_knowledge`；表 `knowledge_items`/`knowledge_chunks`/`knowledge_sources` 与 FTS5 索引；桌面 13 例 |
| 长期记忆查看、确认、修订和删除 | 已完成 | 命令 `list_memories`、`propose_memory`、`confirm_memory`、`reject_memory`、`revise_memory`、`expire_memory`、`merge_memory`、`list_memory_events`/`list_memory_sources`；**「删除」= 过期**：kernel 的记忆生命周期里没有物理删除态 |
| 任务列表、进度、取消、重试和恢复 | 已完成 | 命令 `list_tasks`、`get_task_detail`、`pause_task`、`resume_task`、`cancel_task`、`retry_task`、`recover_tasks`、`delete_task`；12 态状态机；桌面 13 例 |
| Artifact 管理和 Provenance | 已完成 | 命令 `list_artifacts`、`get_artifact_provenance`、`read_artifact_content`、`export_artifact`；表 `artifacts`/`provenance`；桌面 17 例 |
| Feedback Event 与 Change Proposal | 已完成 | 命令 `record_governance_feedback`、`submit_answer_feedback`、`submit_artifact_feedback`、`generate_proposal_from_feedback`、`create_governance_proposal`、`list_governance_proposals`；表 `feedback_events`/`change_proposals`；桌面 16 例 |
| 基础评测和人工审批 | 已完成（只覆盖文本） | 命令 `submit_proposal_evaluation`、`list_governance_evaluations`、`approve_governance_proposal`、`publish_governance_proposal`、`rollback_governance_release`、`list_governance_audit_events`；八个评测集。**边界**：多模态一致、事实准确、来源可溯在本机标「不适用」 |
| Provider 配置和隐私控制 | 已完成 | 命令 `list_provider_configs`、`save_provider_config`、`list_model_profiles`、`save_model_profile`、`get_capability_config`、`set_capability_switch`；L0/L1 恒开不可关，L2 语义核验默认关闭 |
| 首次启动向导和单实例初始化 | 已完成 | 实例锁 `crates/vp-storage/src/instance_lock.rs`；向导 `crates/vp-storage/src/setup.rs` 与前端 `SetupWizard.tsx` |
| Agent Runtime 与至少两个可用 Skill | 已完成 | 三个内置技能开箱即有（`种下内置技能`）；技能链路 `SkillService::挑技能` 按工作流挑 |
| 完整备份、恢复和迁移 | 已完成 | `crates/vp-storage/src/backup.rs`（zip 备份包 + sha256 校验和 + 待恢复区 + 引用完整性检查）与 `migrate.rs`；恢复前查 schema 兼容性，迁移失败给出恢复路径 |
| 自动化测试、安装说明和用户手册 | 已完成 | `docs/ui-debugging-guide.md` 覆盖环境准备、启动、打包与排障；`docs/user-guide.md` 覆盖安装、配置、使用、隐私、备份与故障排查，并**随应用打包**（顶栏「帮助」直接看） |
| Linux 桌面安装包（deb） | 已完成 | CI 的打包任务真的打出 `.deb`（`.github/workflows/ci.yml` 的 `release` job，`npm run desktop:build -- --ci --bundles deb`），产物作为 artifact `desktop-bundle-linux` 上传，用 `if-no-files-found: error` 卡住「打不出来也算成功」 |
| Windows 桌面安装包（NSIS） | **已完成** | 流水线里已经接上了（`ci.yml` 的 `release-windows` job，`npm run desktop:build -- --ci --bundles nsis`，产物作为 artifact `desktop-bundle-windows` 上传，用 `if-no-files-found: error` 卡住「打不出来也算成功」）；**跑出来过真的 `.exe`**：流水线运行 `47648772192`（提交 `e7451f9`）在 `windows-latest` 上打出了 `v-people_0.1.0_x64-setup.exe`，那个 job 还在 Windows 上把桌面壳的用例跑了一遍（success）——「任务写好了」不算证据，**产物与那一轮绿**才算 |

## 环境要求与构建

Rust 1.90+、Node.js 20+（开发实测 25.7）、npm 10+。

```bash
# Rust：全工作区测试
cargo test --workspace

# Rust：静态检查
cargo clippy --workspace --all-targets

# 文档契约校验（--cross 启用跨文档检查）
python3 tools/check-docs-consistency.py --cross

# 前端
cd apps/desktop
npm ci
npm run test          # vitest
npm run build         # tsc --noEmit && vite build

# 桌面端
npm run desktop:dev
npm run desktop:build
```

第一次在这个仓库上跑界面，先读
[`docs/ui-debugging-guide.md`](docs/ui-debugging-guide.md)：它讲清了两条启动路径
（`npm run dev` 与 `npm run desktop:dev`）的区别、环境准备（含 Rust 版本与
MSVC 工具链）、前后端各自的调试手段，以及常见故障的排查办法。

## 持续集成

`.github/workflows/ci.yml` 在每次 push 到 `main` 与每个 PR 上跑八道检查：

| 任务 | 内容 |
|---|---|
| Rust 测试 | `cargo test --workspace --locked`（含 Tauri 桌面壳） |
| 前端类型检查与测试 | `npm run typecheck` + `npm run test` + `npm run build` |
| 文档一致性守卫 | `python tools/check-docs-consistency.py --cross` + 守卫脚本自己的测试 |
| 静态检查 | `cargo clippy --workspace --all-targets --locked -- -D warnings`（门禁）+ `cargo fmt --all --check`（只报告，不拦截） |
| 依赖审计 | `cargo audit` + `npm audit --audit-level=high` |
| 桌面安装包打包（Linux） | `npm run desktop:build -- --ci --bundles deb`，产出 `.deb` 并上传 |
| 桌面安装包打包（Windows） | `npm run desktop:build -- --ci --bundles nsis`，产出 NSIS `.exe` 并上传；这个 job 还在 Windows 上跑一遍桌面壳的用例（平台差异只有在本平台上跑才暴露） |
| 真引擎的跨仓契约 | 按**钉住的地址与提交号**拉 aim / aid / aiv 三个仓，跑真的引擎：平台写出的母稿树、身份契约与骨架要能被引擎认。引擎变了本仓就红——不是等用户装不上才发现 |

Rust 相关的任务大部分跑在 Linux runner 上，必须先装 Tauri 2 的系统依赖
（`libwebkit2gtk-4.1-dev`、`libayatana-appindicator3-dev` 等），
否则桌面壳 crate 编译不过。Windows 那道跑在 `windows-latest` 上，
用 MSVC 工具链，runner 自带 WebView2 与链接器。

打包任务用的是**真前端产物**：`tauri build` 会先跑 `npm run build`，
再把产物嵌进二进制——这条链路以前一次都没在 CI 里跑过。

每次运行的结论与日志尾部会写到 `ci/status` 分支的 `ci-status.md`，
不打开 GitHub 网页也能看到八道检查各自的结果。

流水线的完整说明——每个 job 跑什么、当前覆盖规模、结果怎么回写到 `ci/status`
分支、以及已知缺口（安装包没签名、Rust 全量测试仍只跑 Linux、rustfmt 还没设门禁等）——
见 [`docs/ci.md`](docs/ci.md)。

## 本机数据目录

一个应用实例对应一个独立的数据目录，首次启动自动创建 36 张表与首个数字人：

```
Windows   %APPDATA%\cn.growduai.vpeople\
Linux     ~/.local/share/cn.growduai.vpeople/
macOS     ~/Library/Application Support/cn.growduai.vpeople/   （本轮不在范围）
  data/vpeople.sqlite     实例数据库
  data/instance.lock      实例锁（单实例，见下）
  data/assets/…           导入、知识、语音、图像、音视频与作品
  config/                 实例配置
```

知识导入的原始文件落在 `data/assets/knowledge/`，文件名保留原名，
便于在界面上辨认来源；创作与对话产出的产物落在 `data/assets/artifacts/`。

## 单实例与首次启动向导

**一个数据目录只能被一个实例打开。** 启动时应用会在
`data/instance.lock` 上加**实例锁**（操作系统级的文件锁）；拿不到就直接
退出，并说清是哪个目录被占用。锁由内核在进程退出时释放，应用崩溃也不会
留下要人工清理的死锁。

**首次启动会弹出首次启动向导**（三步）：这是什么 → 给数字人起名 → 完成。
走完的名字立刻出现在侧边栏与顶栏。

向导**只出现在真正空白的实例上**：已经有对话、知识、记忆或产物的实例，
不会再被弹一次「欢迎使用」——那不是引导，是骚扰。想从头再来只能整个
删掉实例目录（见调试手册 §7.5）。
