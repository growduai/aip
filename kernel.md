# v-people 核心技术问题与总体设计架构 V1.1

| 属性 | 内容 |
|---|---|
| 项目 | v-people |
| 文档类型 | 核心技术架构设计 |
| 版本 | V1.1 |
| 文档地位 | **领域模型与运行时的唯一事实来源（SSOT）** |
| 产品形态 | 单机桌面应用 |
| 桌面框架 | Tauri 2 |
| 前端 | React + TypeScript |
| 核心语言 | Rust |
| 结构化存储 | SQLite |
| 文件存储 | 本地文件系统 |
| 架构原则 | 本地优先、人格中心、知识可溯源、任务可复现、进化可治理 |
| 对齐基线 | [`docs/design-alignment-v1.0.md`](docs/design-alignment-v1.0.md) 裁定 C-01 ~ C-20 |

> **阅读约定**
>
> - 本文档定义领域语义。其他文档（UI、API、数据字典）**引用**本文档的定义，不重复定义。
> - 本文与其他文档冲突时，以本文为准；裁定与理由记录在 `docs/design-alignment-v1.0.md`。
> - 标注 `[P5]` 的内容推迟到多模态阶段落地，见 §2.10 与 §13.5。

---

# 1. 项目背景与核心目标

## 1.1 产品定位

v-people 是对通用 AI 编程助手（如 MiniMax Code）的**优化与专精**：把「什么都能干」收进「一个人能长期共事」。

| 维度 | 通用 AI 编程助手 | v-people |
|---|---|---|
| 交互 | 自然语言 + 直接改文件、跑命令 | **自然语言为主**，表单只用来改结构化数据 |
| 主体 | 一次任务、一段上下文 | **一个数字人**：人格、知识、记忆、表达与成长历史 |
| 能力来源 | 通用，靠当次上下文给 | **内置通用能力 + 用户越攒越多**，两边都算 |
| 产物 | 代码与报告 | **表达投影物**（文本 / 图像 / 音频 / 视频 / 文档），带溯源 |
| 边界 | 多用户、多项目并行 | **单机、单实例、单数字人** |

**与 §1.2 产品定义的关系**：§1.2 说数字人「不是将 LLM、TTS、图像生成等能力组合起来的工具集合」；这里说的是另一半——v-people **确实内置**这些通用能力（`v-people-single-machine-architecture-v1.2.md` §2 的「初始技能包」），但它们进运行时之前先变成带契约、带权限、带版本的注册表条目（`tools` / `tool_versions`）。**内置 ≠ 工具集合**：前者有治理，后者没有。自研通用模型与 TTS 不在内——内置的是**能力的目录与治理**，模型仍是外部供应方。

**这条定位推出三条约束**：

1. **能力以「意图」为粒度暴露给人，不以「API」为粒度**。自然语言交互要求人说「写一篇文章」，而不是「调 `expression.generate`」。技能（意图）给人看，工具（API）给技能用。
2. **通用性有两个来源，都得成立**：内置的通用能力，和用户越攒越多（技能沉淀）。只有内置 → 是工具集合；只有沉淀 → 是空壳。
3. **专精的代价是深度不是广度**：宁可一个人格做透，不做多数字人协作——那是另一个产品（`v-people-single-machine-architecture-v1.2.md` §1.3 的裁定）。

**它的用处**：这条定位是「该内置什么能力、交互为什么走自然语言、边界在哪」的**总判据**。凡与它冲突的取舍，以它为准；本文内部更具体的章节优先于本节的概括。

## 1.2 产品定义

v-people 是一个用于创建、管理、使用和持续演化数字人的单机桌面软件。

一个 v-people 实例对应一个独立数字人，拥有独立的人格、知识、记忆、任务、表达能力和成长历史。

数字人不是一个简单的 AI 聊天机器人，也不是将 LLM、TTS、图像生成等能力组合起来的工具集合。

数字人的核心定义：

> 数字人 = 一份可版本化的人格契约 + 一个可溯源的知识库 + 一套可复现的表达投影器 + 一个把产出变回人格的闭环。

## 1.3 核心组成

| 组成 | 核心职责 | 生命周期 |
|---|---|---|
| 人格 Persona | 定义数字人是谁、如何思考和表达 | 受控演化 |
| 知识 Knowledge | 提供事实、资料和外部知识 | 持续积累 |
| 记忆 Memory | 保存长期经验、偏好和交互上下文 | 持续更新 |
| 能力 Capability | 提供推理、语音、图像、视频等能力 | 可替换 |
| 表达 Expression | 将人格和知识投影为不同模态的产物 | 按任务生成 |
| 反馈 Feedback | 将人工修改和使用结果转化为改进信号 | 持续积累 |
| 治理 Governance | 控制人格变更、评测、发布和回滚 | 全生命周期 |

## 1.4 核心技术目标

需要解决以下问题：

1. 如何定义一份可执行、可版本化的人格契约？
2. 如何让人格真正参与每一次对话和创作？
3. 如何区分人格、知识和记忆？
4. 如何将人格、知识、记忆和任务目标组合成统一执行上下文？
5. 如何保证不同任务和不同模型下的人格一致性？
6. 如何实现长时间任务的持久化、恢复和结果追溯？
7. 如何将用户修改转化为有效的反馈信号？
8. 如何让人格在受控条件下持续演化？
9. 如何让不同模态共享同一人格？
10. 如何保证本地数据的一致性、安全性和可恢复性？

---

# 2. 核心技术难题

## 2.1 难题一：人格运行时 Persona Runtime

**这是整个系统最重要的技术难题。**

目前最容易出现的设计错误，是将人格简单理解为一个 System Prompt。

这种方式存在以下问题：

- 人格定义缺乏结构化约束。
- 不同任务可能使用不同的人格提示词。
- 人格属性之间缺乏优先级。
- 人格变更缺乏版本控制。
- 无法有效评测人格一致性。
- 不同模型之间难以保持稳定表现。

因此，必须将人格从 Prompt 中独立出来，设计为可执行的人格契约。

### 2.1.1 人格契约

人格契约由**四类资产**组成。四类资产是用户可见概念、也是版本发布的最小单元；每类资产内部再细分字段。

```text
PersonaContract
│
├── Identity            身份     变更等级 L0
│   ├── DisplayName
│   ├── Positioning
│   ├── Background
│   ├── Audience
│   └── Redlines
│
├── Tone                语气     变更等级 L3
│   ├── Language
│   ├── Style
│   ├── Preferences
│   ├── ForbiddenPhrases
│   ├── Vocabulary
│   └── OutputFormat
│
├── Stance              立场     变更等级 L1 / L2
│   ├── Traits
│   ├── Temperament
│   ├── Values
│   ├── Principles
│   ├── DecisionRules
│   ├── AllowedBehaviors
│   ├── ForbiddenBehaviors
│   ├── UncertaintyPolicy
│   └── SafetyConstraints
│
└── Taste               审美与能力偏好   变更等级 L2 / L4
    ├── Topics
    ├── Formats
    ├── Aesthetic
    ├── PreferredModels
    ├── PreferredTools
    └── ModalityPreferences
```

**关于版本元数据：** `Version`、`CreatedAt`、`PublishedAt`、`ChangeDescription` **不属于第五类资产**，由 `persona_releases` 承载（见 §6.1 A 组）。

**契约示例：**

```json
{
  "schema_version": "1.0",
  "person_id": "v-people-growdu",
  "identity": {
    "display_name": "Growdu",
    "positioning": "讲解数据库内核与分布式系统的技术型数字人",
    "audience": ["数据库工程师", "后端工程师", "系统架构师"],
    "redlines": [
      "不编造技术事实",
      "不替第三方产品作未经授权的承诺",
      "不泄露未公开信息"
    ]
  },
  "tone": {
    "language": "zh-CN",
    "style": ["准确", "清晰", "有技术深度"],
    "preferences": ["先给结论，再解释机制"],
    "forbidden_phrases": ["未经证实的绝对化宣传"]
  },
  "stance": {
    "principles": ["先保真，再润色", "区分事实、推断和观点"],
    "decision_rules": ["证据不足时明确表达不确定性"]
  },
  "taste": {
    "topics": ["数据库内核", "分布式系统", "AI 基础设施"],
    "formats": ["技术文章", "技术口播", "架构讲解"]
  }
}
```

人格契约是**声明式资产，不直接等同于 Prompt**。它必须经过 Persona Runtime 编译后，才进入具体任务上下文。

**禁止把所有人格资产无差别拼接成一个无限增长的 Prompt。** Persona Runtime 必须按任务和模态选择性加载。

### 2.1.2 人格属性分层

人格的不同属性不能使用相同的修改策略。变更等级轴为 **L0–L4 五级**，越靠上越慢变更。

| 等级 | 名称 | 覆盖资产 | 修改方式 | 自动发布 |
|---|---|---|---|---|
| **L0** | 身份层 | `Identity.display_name` / `positioning` / `background` / `redlines` | 人工直接编辑 | **禁止** |
| **L1** | 立场层 | `Stance.values` / `principles` / `decision_rules` / `allowed_behaviors` / `forbidden_behaviors` / `uncertainty_policy` / `safety_constraints` | 提案 → 评测 → **人工审批** | **禁止** |
| **L2** | 性格层 | `Stance.traits` / `temperament`、`Taste.aesthetic` | 提案 → 评测 | 低风险可自动 |
| **L3** | 表达层 | `Tone.*` | 提案 → 评测 | 低风险可自动 |
| **L4** | 能力偏好层 | `Taste.preferred_models` / `tools` / `modality_preferences` | 直接配置 | 不走提案 |

**任何自动发布都必须同时满足：**

- 不修改 Identity。
- 不放宽安全红线。
- 不扩大工具权限。
- 不降低事实准确性要求。
- 通过对应评测集。
- 有明确回滚目标（见 §7.3）。
- 具备发布后监控。

### 2.1.3 人格运行机制

Persona Runtime 不负责生成内容，而负责：

1. 加载当前生效的人格版本。
2. 解析人格契约。
3. 解析人格属性之间的约束与优先级。
4. 根据任务类型生成相应的表达约束。
5. 提供统一的人格运行上下文。
6. 对执行结果进行人格一致性检查。

需要明确：

人格契约是规范性输入，不代表 LLM 一定能够严格遵守。因此，必须结合提示构建、输出检查、评测和必要的人工审核。

**第 6 条要真的在运行时生效。** 产出交给界面之前先过一遍一致性检查：
命中的话这一步算失败、任务算失败，违规的产出不算做完。
这件事以前只写在文档里——运行时没人真的调它，禁语形同虚设。

机械能判定的只有**禁语**（人格契约里明写的禁用表达）。
红线与安全约束是自然语言原则，机器判不了：它们交给评测集与人工审核
（§12.1）。把判不了的也硬判成违规，只会让检查变成噪声。

**只查最后一步的产出。** 多步骤任务里中间步骤是检索到的知识原文，
那些原文里可能就写着被禁的词，拿它当违规是误判。
最后一步才是要给人看的答案，只有它违反禁语，产出才算不合格。

**运行时上下文组成：**

```text
Runtime Context
├── Identity Context          始终加载
├── Task-specific Tone        按任务加载（L3）
├── Relevant Stance           按主题加载（L1）
├── Relevant Taste            按创作类型加载（L2/L4）
├── Selected Examples         按需检索
├── Redline Constraints       独立约束，不随主题加载而省略
└── Output Contract           模态输出规范
```

## 2.2 难题二：人格、知识和记忆的边界

三者必须保持独立。

### 2.2.1 三者定义

| 维度 | Persona | Knowledge | Memory |
|---|---|---|---|
| 核心问题 | 我是谁 | 我知道什么 | 我经历过什么 |
| 数据性质 | 规范和约束 | 事实和资料 | 经验和上下文 |
| 数据来源 | 用户定义、受控变更 | 文档、资料、外部来源 | 交互、反馈、经验 |
| 更新方式 | 版本发布 | 持续导入 | 受控更新 |
| 主要用途 | 约束行为和表达 | 提供事实依据 | 提供长期上下文 |
| 生命周期 | 版本化 | 持续积累 | 持续演化 |

### 2.2.2 记忆分类

记忆采用**六类**，按用途与来源划分：

| 类型 | 说明 |
|---|---|
| `preference` | 用户偏好 |
| `experience` | 经验 |
| `project` | 项目背景 |
| `context` | 长期上下文 |
| `interaction` | 交互经验 |
| `reflection` | 自省记录 |

**记忆不承载可独立核验的外部事实。** 事实性内容（概念、原理、机制说明）属于 Knowledge；若一条记忆含有事实成分，其溯源必须指向具体的 Knowledge 条目。

### 2.2.3 必须解决的边界问题

例如：

用户在一次对话中说：

> 我最近在研究 PostgreSQL 的并行逻辑解码。

这条信息可能属于：

- 当前对话上下文。
- 用户长期项目背景记忆（`project`）。
- 一条需要归档的知识资料。

但它不应该自动改变数字人的人格。

另一个例子：

用户修改了一篇文章的语气。

这可能意味着用户的表达偏好发生变化，但不能直接将修改后的文章全部写入人格契约。

### 2.2.4 数据处理规则

```text
输入数据
   |
   v
数据分类
   |
   +------------------+
   |                  |
   v                  v
外部事实             交互经验
   |                  |
   v                  v
Knowledge           Memory
   |
   |
人格相关反馈
   |
   v
Feedback Event
   |
   v
Change Proposal
   |
   v
Persona Evolution
```

任何普通知识或记忆都不能绕过人格治理机制直接修改已发布人格。

### 2.2.5 记忆写入边界

记忆的**自动提取**允许，**自动写入**必须经人工确认：

```text
用户对话
   |
   v
识别潜在记忆
   |
   v
生成记忆候选
   |
   v
用户确认
   |
   v
写入长期记忆
```

会话偏好不等于长期人格偏好。一次性要求不得自动转化为永久人格规则。

### 2.2.6 记忆候选提取规则

§2.2.5 的「识别潜在记忆」这一步由**规则式提取器**完成，不调模型：
本机没有可用的真实供应方，模型抽取既没法测也没法验证
（同一道理见 §13.5）。

提取器只看**用户消息**，按句切分后逐句判定。疑问句与短句不产候选：
提问不是陈述，短句没有可记的内容。

**先判外部事实。** 命中下列句式的句子归知识库，**不产记忆候选**
（§2.2.2：记忆不承载可独立核验的外部事实）：

| 规则名 | 句式 | 为什么 |
|---|---|---|
| `版本事实` | 「版本是」「版本为」「最新版」「版本号」 | 版本号可以独立核验 |
| `官方文档` | 「官方文档」「文档里说」「文档写道」 | 引的是资料，不是经历 |
| `第三方陈述` | 「据说」「据报道」「消息称」 | 转述的外部说法 |

`版本事实` 有一个例外：句子里「我的」出现在触发词**之前**时不算外部事实——
「我的 Rust 版本是 1.80」说的是用户自己的工具链，是上下文；
「Rust 的版本是 1.80」说的是外部事实，归知识库。

**再判记忆候选。** 命中下列句式的句子产一条候选，按表里的类型与置信度落库：

| 规则名 | 句式 | 判定类型 | 置信度 |
|---|---|---|---|
| `显式记住` | 「记住」「记一下」「帮我记」「备忘」 | `context` | 0.95 |
| `偏好陈述` | 「我喜欢」「我讨厌」「我不喜欢」「我偏好」 | `preference` | 0.90 |
| `长期要求` | 「以后都」「以后请」「从今以后」「今后」 | `preference` | 0.85 |
| `项目背景` | 「我在做」「我在写」「我在开发」「我的项目」 | `project` | 0.85 |
| `工具上下文` | 「我在用」「我用的是」 | `context` | 0.80 |
| `反复做法` | 「我通常」「我一般」「我习惯」 | `experience` | 0.70 |
| `自述属性` | 「我是」「我的…是…」 | `context` | 0.70 |

置信度反映**规则强度**：用户明确开口要求的最高，只描述自己属性的最低。
一律给 1.0 是把规则强度说成了确定。句子超过 40 字再降 0.05：
长句里真正想记的那部分不明确。

每条候选都记着**来源消息标识**（`memory_sources`），溯源链不断；
创建事件里还写着命中的规则名，事后能看出这条候选是怎么来的。

提取只产出候选，一律落在 `candidate` 态：
**自动写入仍然必须经人工确认**（§2.2.5）。
同一句话不重复产候选：库里已经有同样内容的记忆就不再提。

## 2.3 难题三：Persona Execution Context

这是连接人格、知识、记忆和 Agent Runtime 的关键对象。

没有统一的执行上下文，各模块就会变成独立的数据管理系统，无法保证一次任务的执行一致性。

### 2.3.1 设计目标

每次对话、文章创作、语音生成或视频生成，都应该有一个明确的执行上下文。

```text
PersonaExecutionContext
│
├── ExecutionMetadata
│   ├── ExecutionID
│   ├── TaskID
│   ├── CreatedAt
│   └── TraceID
│
├── PersonaContext
│   ├── PersonaID
│   ├── PersonaReleaseID
│   └── PersonaContract
│
├── KnowledgeContext
│   ├── KnowledgeSnapshotID
│   ├── RetrievedItems
│   └── SourceReferences
│
├── MemoryContext
│   ├── MemorySnapshotID
│   └── SelectedMemories
│
├── TaskContext
│   ├── TaskType
│   ├── UserInstruction
│   ├── OutputConstraints
│   └── ExecutionPolicy
│
├── CapabilityContext
│   ├── ProviderID
│   ├── ModelID
│   ├── ModelVersion
│   └── Parameters
│
└── GovernanceContext
    ├── PrivacyPolicy
    ├── PermissionPolicy
    └── AuditContext
```

### 2.3.2 执行上下文构建流程

```mermaid
flowchart TD
    A[用户请求] --> B[Task Runtime]
    B --> C[加载人格版本]
    C --> D[检索知识]
    D --> E[检索记忆]
    E --> F[加载能力配置]
    F --> G[权限和隐私检查]
    G --> H[构建 Execution Context]
    H --> I[冻结执行上下文]
    I --> J[Agent Runtime]
    J --> K[生成结果]
    K --> L[输出检查]
    L --> M[记录执行结果]
```

### 2.3.3 执行上下文冻结

任务开始时，必须固定以下信息：

| 信息 | 固定要求 |
|---|---|
| Persona Release | 必须固定 |
| Knowledge Snapshot | 必须固定 |
| Memory Selection | 必须记录实际使用的记忆 |
| Model Provider | 必须记录 |
| Model Version | 尽可能精确记录 |
| Model Parameters | 必须记录 |
| Prompt Template Version | 必须记录 |
| Tool Versions | 必须记录实际使用版本 |

对于不支持精确版本标识的远程模型，应记录供应商返回的模型标识和调用时间，并明确其可复现性限制。

### 2.3.4 解决的问题

例如：

任务 A 在人格 v1.0 下开始执行。

执行过程中用户发布人格 v1.1。

任务 A 仍然使用 v1.0。

任务 B 创建时使用 v1.1。

两个任务互不影响。

这可以避免任务执行过程中人格发生变化，导致结果不可解释。

## 2.4 难题四：人格进化闭环

人格进化不是简单的模型微调，也不是把用户修改不断追加到 Prompt。

其核心是：

**将人工反馈转化为可识别、可分类、可评测、可审批的人格变更。**

### 2.4.1 反馈来源

反馈来源与反馈分类是两回事：来源记录「从哪来」，分类决定「归谁管」。

- 用户修改数字人回答。
- 用户对回答进行评价。
- 用户修改创作产物。
- 用户主动提出人格改进意见。
- 人格评测结果。
- 长期使用指标。
- 数字人自省记录。

### 2.4.2 反馈分类

反馈分为九类，每类有明确的归属 owner 和是否可进入人格提案：

| 类别 | 归属 owner | 处理目标 | 进入人格提案 |
|---|---|---|---|
| `fact` | Knowledge | 事实错误，修正知识 | 否 |
| `technical` | Knowledge | 技术机制错误，修正知识 | 否 |
| `retrieval` | Knowledge + 检索配置 | 检索策略或索引问题 | 否 |
| `tone` | Persona | 语气不合适 | **是** |
| `stance` | Persona | 判断原则不符合预期 | **是** |
| `taste` | Persona | 选题或审美偏好 | **是** |
| `structural` | Skill / Template | 内容结构问题 | 否（可提 Skill 提案） |
| `compliance` | Governance | 权限或合规问题 | 否（红线，不可自动） |
| `session_preference` | Session | 当前会话临时要求 | **禁止** |

**`session_preference` 永不进入人格提案。** 反馈分类必须保留原始证据，并允许人工纠正机器分类结果。

### 2.4.3 人格演化流程

```mermaid
flowchart TD
    A[用户反馈] --> B[Feedback Event]
    B --> C[反馈分类]
    C --> D{是否属于人格问题}
    D -->|否| E[进入知识或能力优化]
    D -->|是| F[生成 Change Proposal]
    F --> G[构建候选人格]
    G --> H[运行评测集]
    H --> I{评测通过}
    I -->|否| J[拒绝或重新修改]
    I -->|是| K[人工审批]
    K --> L[发布新版本]
    L --> M[线上观察]
    M --> N{效果符合预期}
    N -->|否| O[回滚]
    N -->|是| P[完成演化]
```

### 2.4.4 人格发布规则

人格发布至少包含：

1. 原人格版本。
2. 目标人格版本。
3. 变更内容。
4. 变更原因。
5. 反馈来源。
6. 评测结果。
7. 审批人或审批记录。
8. 发布时间。
9. 回滚目标。

任何自动化 Agent 都不能绕过治理机制直接修改已发布人格。

### 2.4.5 人格锚点 Persona Anchor

Persona Anchor 保存数字人的核心身份和**不可自动修改**的原则，是人格漂移控制的基准。

锚点内容：

- Identity 全量（`display_name` / `positioning` / `background` / `redlines`）。
- 核心立场（`Stance.values` / `principles` / `safety_constraints`）。

周期性漂移评估检查项：

1. 当前版本与锚点的差异。
2. 核心立场是否发生非预期变化。
3. 多模态表达是否仍保持身份一致。
4. 是否过度迎合平台指标或少量用户反馈。
5. 是否出现某种表达风格的异常放大。

锚点快照存于 `persona_releases.anchor_snapshot`（见 §6.1 A 组）。

## 2.5 难题五：多模态人格一致性

同一个数字人需要能够通过不同媒介表达：

文章、对话、语音、歌声、图像、视频、直播。

这些能力不能分别定义一套独立人格。

### 2.5.1 共享人格与表达投影

```text
                 Persona Contract
                        |
                        v
               Persona Runtime
                        |
                        v
              Expression Runtime
                        |
          +-------------+-------------+
          |             |             |
          v             v             v
      Text Adapter   Audio Adapter  Visual Adapter
          |             |             |
          v             v             v
        LLM           TTS          Image/Video
          |             |             |
          v             v             v
       Article       Speech        Video
```

### 2.5.2 模态适配器职责

| 适配器 | 主要职责 |
|---|---|
| Text Adapter | 文字表达风格、格式和术语 |
| Audio Adapter | 声音、语速、停顿、语气 |
| Visual Adapter | 外观、服饰、视觉风格 |
| Video Adapter | 分镜、口播、动作和声音协调 |
| Singing Adapter | 歌声、音域、演唱风格 |

不同适配器可以使用不同供应商，但必须读取同一人格版本和任务上下文。

### 2.5.3 多模态一致性前提 `[P5]`

多模态一致性依赖六个条件：

1. 共享 Persona Release。
2. 共享 Knowledge Snapshot。
3. 共享术语表和专名读音词典。
4. 共享 Voice Profile / Visual Profile 身份资产。
5. 各模态独立模板和评测判据。
6. 产物生成后进行身份一致性检查。

前五项在 P5 落地时实现；第六项在全部阶段适用（单模态时即对文本产物做身份一致性检查）。

**Content IR 的引入时机见 §2.10。**

### 2.5.4 语音合成适配器的契约 `[P5]`

音色适配器只做一件事：**把文本变成音频字节**。音色 id、语速、语调、读音替换表
都由调用方给——适配器不定义人格，也不去读人格资产。

| 约定 | 说明 |
|---|---|
| 密钥从组合根来 | 适配器**不读环境变量、不读钥匙串**。「密钥从哪来」是组合根的事（§8.1 约束 4）；桌面端把设置里那条「音色引用」解析之后传进来 |
| 没配就说没配 | 没配音色显示「未启用（未配置音色）」；**配错了要报出配错的原因**——把配错显示成「未启用」就是拿假值充数 |
| 空白密钥在构造时就拒 | 与同层其它供应方适配器同一契约，不给「空密钥」留第二种语义 |
| 替换只作用于送进引擎的文本 | 口播稿、字幕表、画面契约一个字都不改——观众看到的还是原来那些字 |
| 替换只在独立成词时做 | 「每一行」「哪一行」「同一行」「这一行」里「一行」不是独立成词；那些词实测本来就念 háng，碰了就把对的改成错的 |
| 返回的音频要验头 | 十六进制解码只验「是 hex」，base64 载荷恰好全是 hex 合法字符时会静默解成错字节；音频头（`ID3` 或帧同步）一验就响亮失败 |
| 超范围就拒，不发请求 | 音调与语速的范围按 §2.11 那把尺子（MiniMax 的口径）；超范围的请求在**进引擎之前**就被拒，引擎那边只会回一句看不懂的错 |

**供应方**：MiniMax 原生 TTS（`api.minimaxi.com/v1/t2a_v2`）已实测可用——
返回十六进制的 mp3，音色 id 原样接受、不做映射（实测记录见设计稿 §16.2）。

## 2.6 难题六：Agent Runtime 与任务执行

Agent Runtime 负责执行任务，而不是定义人格。

需要处理：

任务规划、工具调用、多步骤执行、长时间任务、任务中断、失败重试、任务恢复、结果保存、执行审计。

### 2.6.1 任务状态机

任务状态是**跨层共享契约**：数据库枚举、Worker 逻辑、前端状态标签、事件名必须一一对应。

```mermaid
stateDiagram-v2
    [*] --> Created
    Created --> Validating
    Validating --> Pending: 合法
    Validating --> Rejected: 不合法
    Pending --> Running
    Running --> WaitingTool: 等待外部工具
    WaitingTool --> Running: 工具返回
    Running --> Reviewing
    Reviewing --> Running: 需要修订
    Reviewing --> Completed: 检查通过
    Running --> Completed
    Running --> Failed: 不可恢复错误
    Failed --> Pending: 重试
    Running --> Cancelled: 用户取消
    Running --> Paused
    Paused --> Pending: 恢复
    Completed --> Archived
    Cancelled --> Archived
    Rejected --> [*]
```

**状态枚举（12 个，SSOT）：**

`created` `validating` `pending` `running` `waiting_tool` `reviewing` `paused` `completed` `failed` `cancelled` `rejected` `archived`

> 说明：`Completed` 与 `Cancelled` 进入 `Archived`；`Rejected` 是终态，直接结束，不进入归档。

### 2.6.2 任务执行要求

每个任务必须记录：

Task ID、Task Type、输入参数、Persona Execution Context、当前步骤、当前状态、执行日志、输出产物、错误信息、重试次数。

### 2.6.3 任务恢复

任务执行状态必须持久化。

不能只依赖 Rust Worker 的内存状态。

应用异常退出后，应当能够识别：

- 尚未执行的任务。
- 正在执行但未完成的任务。
- 已经完成的任务。
- 失败等待重试的任务。

恢复时必须根据任务步骤的幂等性决定是继续、重试还是要求人工处理，不能盲目重复执行所有步骤。

**事件只负责通知，SQLite 中的任务状态才是恢复依据。**

**恢复是四选一，不是「都重跑一遍」。** 扫描出来每个任务都要有说法：

| 决策 | 什么情况 | 机器做什么 |
|---|---|---|
| `finished` | 任务已经结束 | 什么都不做 |
| `resume` | 这一步做完了或还没轮到 | 从下一步接着跑，复用已产出的结果 |
| `retry` | 这一步失败了 | 退回那一步重来 |
| `needs_human` | 执行到一半且没有幂等键 | **停在原地**，等人拍板 |

「需要人工处理」就意味着机器不动这个任务：替人拍板比不恢复更糟。

**重试要把步骤退回 `pending` 再重跑。** 退回是**幂等**的：
已经是 `pending` 的步骤再退一次不算错——恢复流程先退一次，
重跑时还会再退一次，第一次退过之后第二次必须还能退。
已完成的步骤不能重跑：那是已经交付出去的东西。

## 2.7 难题七：知识运行时

知识系统不仅是文件管理器，也不仅是一个向量数据库。

它需要提供完整的数据处理和检索能力。

### 2.7.1 知识处理流程

```text
文件导入
   |
   v
文件解析
   |
   v
内容提取
   |
   v
文本清洗
   |
   v
切块
   |
   v
元数据提取
   |
   v
索引构建
   |
   v
知识入库
   |
   v
检索和引用
```

### 2.7.2 知识数据要求

每条知识应具备：

- 知识 ID。
- 标题。
- 类型。
- 来源文件。
- 来源位置。
- 内容。
- 创建时间。
- 更新时间。
- 有效状态。
- 可信度或验证状态。
- 版本信息。

### 2.7.3 知识生命周期

知识条目有明确的七态生命周期：

```mermaid
stateDiagram-v2
    [*] --> Candidate
    Candidate --> Validating
    Validating --> Active: 核验通过
    Validating --> Rejected: 核验失败
    Active --> Superseded: 新版本替代
    Active --> Expired: 时效结束
    Active --> Archived: 人工归档
    Superseded --> Archived
    Expired --> Archived
```

**生命周期枚举：** `candidate` `validating` `active` `rejected` `superseded` `expired` `archived`

`validating` 状态内部执行分层核验（L0 确定性 → L1 结构 → L2 语义（可选）→ L3 人工），判定规则见 §2.7.4。

事实与观点必须分离。系统应保留来源和时间语义，避免将旧事实当作当前事实，也避免将推断误标为事实。

### 2.7.4 知识核验分层

核验要回答两个不同的问题，必须分开：

1. **可溯源性**——这条知识是否确实来自所声明的来源，内容未被篡改或错位？
2. **抽取保真度**——切块与摘要是否忠实于原文，有没有引入原文没有的断言？

第 1 个问题可以**确定性**回答；第 2 个问题只能靠模型判别或人工。

**来源文档本身的内容是否为真，不在核验范围内。** 那是来源作者的责任，走「反馈 → 知识修订」流程解决（`feedback_events` 的 `fact` / `technical` 分类），不靠导入时的核验解决。

核验分四层，前两层必开，后两层按需：

| 层 | 判据 | 手段 | 结论 |
|---|---|---|---|
| **L0 确定性** | 可溯源性 | SHA-256 校验、解析成功、chunk 可回溯到原文 span、编码正常、非空 | 不通过 → `rejected`；通过 → 进入 L1 |
| **L1 结构** | 元数据与去重 | 元数据完整度、精确与近似去重、分类可判定、时效字段齐全 | 不通过 → 退回 `candidate` 待补元数据 |
| **L2 语义（可选）** | 抽取保真度 | 模型判别「chunk 是否忠实于原文、是否含原文没有的断言」 | 不一致或不确定 → 转 L3；一致 → 放行 |
| **L3 人工** | 争议裁决 | 抽样复核、敏感条目、用户指定条目 | 通过 → `active`；否则 → `rejected` 或修订 |

**三条硬约束：**

1. **L2 无升级权。** 模型判别「一致」不能单独把条目判为 `active`，只决定是否触发人工；模型判别「不一致」直接转人工复核。模型误判的后果是**增加人工量，而不是污染知识库**。
2. **L2 只在 L0、L1 均通过后运行。** 不可溯源的内容不值得花费模型调用。
3. **L2 的隐私规则与创作同规。** 只发送当前 chunk 与其原文 span，不发送整个知识库；本地模型优先；远程调用前显式说明发送范围。用户禁止远程推理时 L2 自动跳过，L0、L1、L3 不受影响。

**自动发布为 `active` 的条件：**

```text
L0 通过 且 L1 通过 且 (L2 未启用 或 L2 通过) 且 未触发 L3
```

**L2 默认关闭。** 理由：核验属于后台批量处理，不属于「完成当前任务所需的最小上下文」（见 §11.2）。默认开启会在用户不知情的情况下把本地资料发往远程，并产生不可预期的调用成本。用户可在设置中按导入批次显式开启。

**L3 的触发是规则化的**，不依赖「抽空看看」：

- L2 判为不一致或不确定；
- 导入批次按类别分层抽样（技术文档与个人经验抽样率不同）；
- `sensitivity` 为高；
- 用户显式标记为待核验。

**`confidence` 的语义：** 仅在启用 L2 且 L2 通过时由模型给出；未启用 L2 时为 `null`。

> `null` 表示「未做语义核验」，`0.98` 表示「模型认为保真」。二者不可混同——把未核验条目的置信度默认填成 1.0，等于用假确定性掩盖证据缺口。

### 2.7.5 知识条目完整字段

```text
knowledge_id / title / type / content
source_uri / source_locator / source_sha256
created_at / updated_at
valid_from / valid_until
verification_status / verification_layers / verifier / verified_at
confidence
lifecycle / version / sensitivity
supersedes / conflicts_with
```

**核验相关字段：**

| 字段 | 取值 |
|---|---|
| `verification_status` | `unverified` / `passed` / `flagged` / `rejected` |
| `verification_layers` | 各层结论记录，如 `L0:pass,L1:pass,L2:skip,L3:n/a` |
| `verifier` | `deterministic` / `model` / `human` / `human:<editor_id>` |
| `verified_at` | 核验完成时间戳 |
| `confidence` | L2 通过时由模型给出；未启用 L2 时为 `null` |

### 2.7.6 检索设计

第一阶段：

- SQLite FTS5。
- 元数据过滤。
- 关键词匹配。
- 来源追踪。

第二阶段：

- Embedding。
- 向量检索。
- 混合检索。
- Rerank。

**不应在第一阶段将向量数据库作为系统启动的必要条件。**

## 2.8 难题八：本地数据一致性

SQLite 和本地文件系统是两个不同的持久化资源。

例如：

1. 用户导入一个 PDF。
2. 文件成功复制到资产目录。
3. SQLite 写入知识记录失败。

或者：

1. SQLite 已经删除知识记录。
2. 文件删除失败。

这会产生数据不一致。

### 2.8.1 解决方案

采用数据库事务 + 文件操作状态机 + 补偿机制。

```text
创建文件导入任务
      |
      v
写入 Pending 记录
      |
      v
复制文件到临时目录
      |
      v
校验文件完整性
      |
      v
移动到正式资产目录
      |
      v
更新 SQLite 状态
      |
      v
完成导入
```

### 2.8.2 数据可靠性要求

- SQLite 使用事务保证结构化数据一致性。
- 文件采用临时文件和原子重命名策略。
- 文件记录使用 SHA-256 等校验信息。
- 失败操作必须能够重试或补偿。
- 备份需要同时覆盖数据库和文件资产。
- 恢复需要执行数据库与文件完整性校验。

## 2.9 难题九：权限与治理模型

权限按**主体、资源、动作**三个维度控制。

| 维度 | 取值 |
|---|---|
| 主体 subject | `owner`（人）/ `agent` / `skill` / `worker` |
| 资源 resource | `persona` / `knowledge` / `memory` / `artifact` / `tool` / `release` |
| 动作 action | `read` / `write` / `execute` / `approve` / `publish` / `delete` |

**单机单实例下的裁剪：** 不存在「外部用户」和「数字人作为主体」两类主体——前者是产品边界外，后者与 `owner` 是同一实体。

约束：

- 采用最小权限原则。Skill 只能获得完成任务所需的权限。
- 工具调用必须经过权限检查。
- 高风险操作需要用户确认或人工审批。
- 发布、支付、删除等外部副作用不能由普通文本生成直接触发。
- 对工具设置超时、配额和调用审计。
- 防范 Prompt Injection 和间接指令注入。
- 文件访问限制在授权目录。

### 2.9.1 执行器：对外做事的通道

**执行器**是「让数字人对外做事」的机制。依据 §1.1 的产品定位——自然语言要能真去干，
不能只在知识库里转述。

技能的工作流按**通道名**引用对外动作（`web.fetch` 这样的工具名）。通道不是普通工具：
普通工具在本地读写，执行通道**走出这个进程**，会碰到外面的人和系统。因此执行通道多五道闸：

| 闸 | 做什么 | 不过会怎样 |
|---|---|---|
| 权限 | 调用方必须持有通道要求的权限（§2.9 的动作维度） | 拒绝，记审计 |
| 配额 | 窗口内调过几次不能超过限额（`tools` 表的配额字段） | 拒绝，记审计 |
| 人工确认 | 通道声明有外部副作用时，必须有人点头 | 拒绝，记审计 |
| 超时 | 通道声明的时限不能超过上限；真的超时由通道自己负责 | 拒绝，记审计 |
| 审计 | 无论成败都留一条 `audit_events` | — |

**审计永远要留**：没留痕的对外动作等于没发生过——出了事查不到是谁、在什么时候、
做了什么。

**配额是第五道闸**：配额挂在**执行器**上——对外工具的调用次数。
内部工具（知识检索之类）不经过执行器，就**不给配额入口**：
给了就是「看着能管其实管不着」。三条口径：

- **次数从审计表数出来**（`executor.channel_called`）：**成功失败都算**——
  配额管的是「调了多少次」，不是「成功了几次」，额度花出去的是**一次机会**。
  窗口是**滚动的**：最近 N 秒里调过几次。
- **限额与窗口要一起填**：只填一个说不清「多久调几次」，那是替用户猜默认值。
  两个都不填 = 不限。
- **数不出来就拦住**：有配额却数不出用了多少，等于没有配额——
  那正是「界面上写着有配额，实际照跑」。同理，**配额只填了一半也不放行**。

**不改变外面世界的通道不触发人工确认**（浏览网页只是把东西取回来，动作 `execute` 但没有副作用）；**有外部副作用的通道必须声明**
（发布到渠道是写，动作 `publish`）——声明了就必须走确认，不声明就不许有副作用。

**确认闸就绪前，声明了「需人工确认」的通道一律跑不了**：有副作用的动作不能因为
「还没做确认界面」就先放过去。**现在的通道没有需要确认的**：浏览网页是只读，
三条创作通道只写本地数据目录；确认闸随发布类通道一起落地。

**「读」与「执行」分开**：读本地的东西（知识库、记忆）是 `read`，走出这个进程去拿
外面的东西是 `execute`。两者权限不同，技能的权限是它们的并集——所以**「能对外做事」
得单独授权**，不会因为会读知识库就顺带能上网。

**权限从注册表来**：通道要的权限写在 `tools` 注册表里，与普通工具同一处。技能发布时算
权限（§4.6.3）与运行时执行前查权限，用的是同一份声明——两处各写一套，必然漂移。

**用户自定义通道也在注册表里**：它同样要过权限闸与配额闸，而这两道闸查的
就是注册表——只在用户工具表里写，等于没有权限、没有配额。

**通道清单**：内置工具目录里登记的通道，各自有要什么权限、要多久。

| 通道名 | 干什么 | 权限 | 需人工确认 | 时限 |
|---|---|---|---|---|
| `draft.write` | 按人格与形象契约写母稿，落盘到 `data/works/docs/`，补齐缺失的 `_index.md` 链 | `write` | 否 | 5 分钟 |
| `aid.compile` | 跑 `validate-tree.py` 与 `build-content-units.py`，产出内容单元与图文件 | `write` | 否 | 5 分钟 |
| `aiv.render` | 骨架 → 派生 → 体检 → 配音 → 分镜 → 渲染 → 合成 | `write` + `execute` | 否 | 30 分钟 |

> **时限闸只校验「声明 ≤ 上限」，不中断执行**——真正的超时是通道自己的责任
> （`aiv.render` 的渲染子进程要自己带超时）。
> **上限由人定**：注册这三条时必须逐条 `with_timeout_cap`，
> 默认上限只有 30 秒，三条全部会被闸拦下。

**跑成片之前先导出身份契约**（`aiv.render`）：aiv 的配音链路读的是
`<作品目录>/model.json`（环境变量 `AIM_MODEL` 指它）——**平台不写它，
第 3 步根本起不来**。导出的内容是**当前的身份**：

- **人格**：生效的那一版人格契约；
- **身份资产**：每个资产标识的**最新一版**（`AssetService::生效资产`）——
  清单里存着全部版本，全导进去的话哪一版生效取决于清单顺序，那是随机的；
- **写进契约的是声音资产里那四项**（音色标识、音调、语速、情绪），
  源在 §2.11。

三条口径：

- **硬缺项当场说清缺哪几项**：缺的是 `voice.voice_id`，就把人指到
  创作工坊页的「声音」那一栏去配——只丢一句「契约读不了」，
  用户会去反复配已经配过的东西；
- **超范围的音调与语速不写进契约，但要报进软缺项**：悄悄丢掉就没人知道
  这一版的声音用的是引擎默认值；
- **平台用的与 aiv 读的是同一个文件**：导出之后从盘上读回来用，
  读不了就报错——拿内存里那份蒙混过去，平台与引擎会按两套参数干活。

**身份体检体检的是当前身份**：体检命令先导出再跑 `aim doctor`——
体检的是**当前身份该有的样子**，不是上一次跑创作时留下的旧文件。

**内置通道有四条**：「浏览网页」与三条创作通道（`draft.write` / `aid.compile` /
`aiv.render`）。

**用户自定义通道**：用户自己加的**执行通道**——**形态只有一个：HTTP**
（方法 + 地址 + 超时），别的形态本轮不做（做一半的形态比不做更坏：
界面上看着能用，跑起来才发现不行）。四条口径：

- **它也是执行通道**：一样过五道闸。**权限闸与配额闸查的是工具注册表**——
  所以用户工具在注册表里也得留一行，否则等于没有权限、没有配额；
- **密钥填引用，不填密钥本身**：只认 `env:变量名` 这一种。密钥从环境变量读，
  **不进数据库、不进日志、不进错误信息**（`AGENTS.md` §5.4）。数据库里存的是
  `secret_ref` 这一列「哪个变量」，不是值；
- **方法决定要不要人点头**：只读方法（`GET`）不改外面的世界，不用点头；
  写方法（`POST` / `PUT` / `PATCH` / `DELETE`）有外部副作用，
  **声明了就得走确认闸**——确认闸就绪前它们一律跑不了；
- **说清限制**：时限是秒、1 到 30 秒；**不能跟内置工具撞名**（撞了就
  分不清调的是哪一个，内置工具的行为还会被用户改掉）。

**重复注册是「改」不是「重置」**：用户改过的权限、配额、启停状态都留着——
注册一次就把用户的改动抹回去，那是在替用户做决定。删一个用户工具时，
**注册表里那一行也删**：留着它，权限闸就还认这个工具，而它已经调不了了。

**引擎脚本的解释器**：跑 aim / aid / aiv 的脚本要 3.7 以上的解释器。
**生产代码从 `VP_PYTHON` 读，没配就用固定路径**——不许退回 `python3`
（PATH 上的版本不固定，引擎脚本要 3.7+，退回就是拿运气当版本）；
解释器不存在时通道报「跑不了」并把路径带出来。

**用例里不写死解释器路径**：CI 上没有某台机器的固定路径，写死了那条用例就红。
用例找一个**真实存在**的解释器（`VP_PYTHON` → 固定路径 → PATH 上的 `python3`，
且版本要 ≥ 3.7），**一个都没有就跳过并说一声**——跳过要说，不许悄悄绿。

## 2.10 Content IR 的引入时机 `[P5]`

**Content IR 是模态无关的语义中间表示**，是文章、口播、视频脚本等表达器的共同输入，用于保证多模态一致性。

**裁定：保留 Content IR 概念，推迟至 P5（多模态表达）阶段落地。**

- **P0–P4**：单模态（技术文章）为主，Content IR 不落地。`artifacts` 表预留可空的 `content_ir_id` 列，避免将来加列迁移。
- **P5**：引入 Content IR 作为语义中间层，Article / Voice / Video Renderer 全部消费同一份 IR。

**理由：** MVP 阶段只有文章一种模态，引入 IR 是纯成本（多一层序列化、多一份存储、IR 与 Prompt 模板的耦合）。但它是多模态一致性的唯一结构性保障，不应在 P0 阶段就固死在「不需要 IR」的假设上。

**Content IR 的结构 `[P5]`**：

| 字段 | 说明 |
|---|---|
| `ir_id` | 内容中间层标识 |
| `title` | 标题 |
| `summary` | 导语：开场白，也是口播的第一句 |
| `sections` | 段落：每段有小节标题、正文与关键点 |
| `conclusion` | 收束：文章的结尾、口播的最后一句 |
| `claims` | 引用到的知识条目 |
| `persona_release_id` / `knowledge_snapshot_id` | 生成时冻结的人格版本与知识快照 |

**IR 只说「说什么」，不说「怎么说」。** 音色、视觉风格属于声音与视觉身份资产，由各模态适配器在渲染时投影进来——换个声音不该重写一遍语义。

**存放**：IR 是文件，落在实例的资产目录 `content-ir/<ir_id>.json`；产物通过 `artifacts.content_ir_id` 指回它。**不新增表**，`kernel.md` §6.1 仍是 34 张表。

**P5 已经落地。** 多模态表达是共享中间层的任务：一次表达先建一份 IR 落盘，
再逐个模态渲染，各模态的产物都指回同一份 IR。
执行上下文快照里的 `content_ir_id` 记着这份 IR（§7.3）——
快照里有它，这次产出说的是哪一份语义，事后翻得出来。

**单体模态没有中间层，快照里这一项留空。** 对话、常规创作是单模态，
它们没有共享 IR 可指：留空是事实，不是「还没实现」。

## 2.11 声音与视觉身份资产 `[P5]`

人格四资产（Identity / Tone / Stance / Taste）说的是「这个数字人是谁、什么性格」；身份资产说的是「同一套数字人在不同模态里怎么说话、怎么好看」——音色、语速、主色、构图。

| 字段 | 说明 |
|---|---|
| `asset_id` / `version` | 资产标识与版本：同一套身份可以有多个版本 |
| `kind` | 资产类型：`voice`（声音）/ `visual`（视觉） |
| `params` | 参数：声音是音色标识、音调、语速、情绪、基频、实测语速、音色描述；视觉是主色、配色、构图 |
| `checksum` | 参数的校验和：由参数算出，不由调用方给 |
| `license` | 授权信息（见下） |

**声音参数的取值范围**（MiniMax 的口径；界面、导出器与适配器拿**同一把尺子**）：

| 字段 | 范围 | 说明 |
|---|---|---|
| `voice_id` | 文本 | 引擎认的音色标识，**原样传进引擎**，平台不做映射；空 = 还没定音色，导出时报硬缺项 `voice.voice_id` |
| `pitch` | `-12`～`12` | 音调；没填 = 不调，用引擎默认 |
| `speed` | `0.5`～`2.0` | 语速**倍率**；没填 = 用引擎默认 |
| `emotion` | 文本 | 情绪；没填 = 不指定 |

**`speed` 与 `speech_rate` 不是一回事**：`speed` 是引擎那边的倍率，`speech_rate` 是实测值（每秒念几个字），实测值进 `voice.measured`。

**超范围的不许进引擎**：超范围的音调与语速在**建资产时**就被拒（`AssetError::参数不合法`），导出契约时也剔掉并**如实报出来**——不静默降级。

**语音参数只有一个来源**：音色标识、音调、语速、情绪都在**声音资产**里；多音字替换表（契约的 `voice.pronunciation`）的来源是**人格的语气资产** `tone.vocabulary`（术语 → 读音）。两处各管各的，不设第二份。

**授权不是摆设**：资产带所有者、授权证明出处、使用期限、可用模态与禁止范围。出活前先查授权——

1. 授权还没生效，或已过期；
2. 这一模态不在获准范围内；
3. 命中禁止范围（按**前缀**匹配：禁 `external` 就禁得住 `external.social`）。

三条中任何一条成立，**一律不出活**（`docs/design-alignment-v1.0.md` 缺口 G-04：V1.0 §9.4 要求的授权字段在 V1.1 丢失，此处补齐）。

**存放**：身份资产同样是文件，落在实例的资产目录 `expression/manifest.json`，清单里存全部版本；用哪一版由执行上下文决定。**不新增表。**

**导进契约的是每个资产标识的最新一版**（`AssetService::生效资产`）：
清单里存着全部版本，全导进契约的话哪一版生效取决于清单顺序——那是随机的。
**声音资产只认主声音**（`voice-{person_id}`）：契约里只有一份 `voice`，
别的声音资产不进契约。

**保存就是存一版新的**（`AssetService::保存声音资产`）：

- **版本号 +1**：仓储只报「现在最高是第几版」（`IdentityAssetRepository::最新版本`），
  下一版由服务算；旧版本留着，不覆盖。
- **校验和重算**：校验和是参数的摘要，由参数算出来——调用方给不了。
- **授权沿用上一版的**：改音色参数不等于换了一份授权；
  第一版是本机自建的，所有者就是当前数字人，证明写「本机创建」。
- **基频与实测语速跟着上一版走**：那两个是**测出来的**，不是人填的。
- **超范围的存不进去**：音调、语速超范围时整个保存失败，清单里不留痕迹。

---

## 2.12 引擎的获取与体检

「数字创作人」这条流水线要三个引擎仓：**aim**（形象契约与素材）、
**aid**（图文编译）、**aiv**（出片流水线）。它们是**平台外面的仓**——
安装包里没有它们，平台也不拥有它们。

### 2.12.1 路径从哪来

对三个仓与解释器，都是同一个顺序：

```
界面配置（能力配置 "engine"）
  → 环境变量（VP_AIM_DIR / VP_AID_DIR / VP_AIV_DIR / VP_PYTHON）
  → 解释器另有第三档：固定默认路径
```

- **界面配置优先**：用户在应用里手填的路径是他明确表达的意图；
  环境变量是给没有界面的人（CI、脚本）留的口子。
- 引擎仓**没有**第三档默认路径，**不猜目录**：猜一个目录然后在别人的仓库里乱写，
  比停下来问一句糟得多。
- 解释器的第三档是本机那个固定路径（§2.9.1 已定），**体检要报出实际用的是哪一档**。

### 2.12.2 体检要报什么

一次体检逐项给结论，**每项都要有真实依据**（§9.1）：

| 项 | 怎么查 | 不合格时说什么 |
|---|---|---|
| 解释器 | 跑探针，要 3.7 以上 | 「解释器 X 不是 3.7 以上」 |
| PyYAML | 同一解释器 `import yaml` | 「缺 PyYAML（aid 的校验脚本要它）」 |
| numpy | 同一解释器 `import numpy` | 「缺 numpy（aiv 的 CLI 要它）」 |
| 三个仓 | 目录在不在 + 关键入口文件在不在 | 「aiv 仓里没有 video/pipeline（成片跑不起来）」 |
| 版本 | 读各仓的提交号，与产品钉住的值比 | 「你手上是 X，产品核对过的是 Y」 |

- 体检**只读**：不装东西、不改仓库、不写用户的引擎目录。
- 引擎仓**不是 git 仓**时，报「读不出版本」，**不猜**。
- 结论分三档：**通过 / 不通过 / 提醒**。版本对不上是**提醒**不是「不通过」——
  把它算成「不通过」会让人以为流水线跑不了。

### 2.12.3 版本钉住

- 产品只钉**核对过**的仓的提交号。没核对过的仓不钉——
  钉一个没核对过的号，体检就会拿它当标准，那是在拿没依据的话当依据。
- 体检比的是**提交号**，不是版本号——那三个仓还没有版本号。
- 比不上（不是 git 仓 / 读不出 / 不一致）都要**照实报**。

### 2.12.4 缺引擎时的报错

创作流撞到引擎缺失时，错误文案要**指路到设置页**，不能只甩一个环境变量名：

> 没配 aiv 仓的路径（去设置页的「引擎」那一节填；老用户也可以设 `VP_AIV_DIR`）

### 2.12.5 引擎不在安装包里

界面与文档都要照实说：**引擎不在安装包里，要另外装**。
应用能做的是配路径、查依赖、看版本对不对，**装引擎这一步得用户自己来**
（方案：`docs/superpowers/specs/2026-12-05-引擎分发与体检-design.md`）。

---

## 2.13 本地模型链路

本机推理服务（Ollama / vLLM / LM Studio）**走 OpenAI 兼容协议**：
`POST {基址}/chat/completions` 与 `GET {基址}/models`。
这三个服务都提供这两个入口，所以不必为每家写一份适配器。

### 2.13.1 本地供应方不要密钥

**本机推理服务默认没有密钥。** 这是协议形状决定的，不是「用户忘了配」。

所以本地供应方**没有密钥这一项**：

- **没有密钥就不发认证头**——不是发一个空的。凭空造一个凭据出去，
  只会让本机服务多问一句「你是谁」。
- 「拿不到密钥就退回本机 mock」这条**对本地供应方不成立**。
  它是为远程供应方定的：拿一个猜的密钥去调远程，只会得到一串看不懂的 401。
- 本地供应方**启用**（配了地址）**且**选了模型档案，才算可用。
  **没选模型就不启用**：拿一个猜的模型名去调，只会得到一句看不懂的
  「没这个模型」，不如不启用。

### 2.13.2 供应方的选择顺序

```text
本地供应方（启用 + 选了模型）→ 远程供应方（配了端点与密钥）→ 本机 mock
```

**本地优先**：本机跑得快、不花钱、不外发。远程供应方照样能配——
本地优先不代表远程不能配。

### 2.13.3 模型列表与状态检查真的发请求

界面上那串模型名**得是服务自己报的**，不是编的：

| 动作 | 真的做什么 | 发不出去时 |
|---|---|---|
| 读模型列表 | `GET {基址}/models` | **报错**——不返回一个空的冒充「服务上就这些模型」 |
| 状态检查 | 真的去连一下 | 返回「连不上」与原因，**不说「看着正常」** |

两条都**不许静默退回本机 mock**：退回去了，界面上看着「跑通了」，
其实根本没连上（§9.1）。

模型清单从服务报出来的 `data[].id` 读；服务报了几个就是几个，
界面不自己添一个「默认模型」。

### 2.13.4 地址与模型档案

- **地址**存在供应方配置里（供应方标识 `local-openai`），
  界面上那一节管的就是它。地址形如 `http://127.0.0.1:11434/v1`
  （填到 `/v1` 那一层）。
- **选了哪个模型**存在模型档案里（`provider_id = local-openai`）。
  用的是**最近动过的那份**档案——用户后选的要压过先选的。
- **档案由应用层建**：界面只报「选了哪个模型」，档案归哪个供应方、
  标识怎么拼，规矩在应用层（`crates/vp-application`）。两边各写一份，
  早晚对不上——对不上时，界面选的模型与后端跑的不是同一个。
- **供应方标识只有后端一份**（`vp_provider::openai::LOCAL_PROVIDER_ID`）：
  前端不自己写死。各写一份，拼歪了就是界面配的地址落不到后端认的名下。
- 供应方标识 `local-openai` **不与本机 mock 的 `local` 撞**：
  mock 是「什么都没配时的兜底」，本地供应方是「用户配好的本机服务」。
  两个都叫 `local` 的话，产物溯源里「用了哪个供应方」就分不清了。

---

# 3. 核心设计架构

## 3.1 总体架构

v-people 采用单机分层架构。

不使用微服务，不引入分布式任务调度，不使用多租户架构。

```mermaid
flowchart TB
    subgraph UI["Desktop UI"]
        REACT["React + TypeScript"]
        PAGES["Main / Chat / Persona / Knowledge"]
        MORE["Memory / Studio / Evolution / Settings"]
    end

    subgraph APP["Application Layer"]
        CMD["Tauri Command API"]
        EVENT["Tauri Event API"]
        APP_SVC["Application Services"]
    end

    subgraph CORE["Rust Core"]
        PR["Persona Runtime"]
        AR["Agent Runtime"]
        KR["Knowledge Runtime"]
        MR["Memory Runtime"]
        ER["Expression Runtime"]
        GR["Governance Runtime"]
        TR["Task Runtime"]
        PA["Provider Adapter"]
    end

    subgraph STORAGE["Local Storage"]
        DB[("SQLite")]
        FS["Local File System"]
        IDX["FTS5 / Optional Vector Index"]
    end

    subgraph PROVIDER["AI Capabilities"]
        LLM["LLM"]
        TTS["TTS"]
        IMG["Image"]
        VIDEO["Video"]
    end

    REACT --> PAGES
    REACT --> MORE
    PAGES --> CMD
    MORE --> CMD
    CMD --> APP_SVC
    APP_SVC --> PR
    APP_SVC --> AR
    APP_SVC --> KR
    APP_SVC --> MR
    APP_SVC --> ER
    APP_SVC --> GR
    APP_SVC --> TR

    AR --> PA
    ER --> PA
    PA --> LLM
    PA --> TTS
    PA --> IMG
    PA --> VIDEO

    PR --> DB
    KR --> DB
    MR --> DB
    GR --> DB
    TR --> DB
    KR --> FS
    KR --> IDX
    TR --> FS
```

## 3.2 架构分层

| 层次 | 技术 | 职责 |
|---|---|---|
| UI Layer | React + TypeScript | 页面和交互 |
| Desktop Layer | Tauri 2 | 桌面窗口和系统集成 |
| Application Layer | Rust | 命令入口和业务编排 |
| Domain Runtime | Rust | 人格、知识、记忆、Agent 等核心领域 |
| Infrastructure | Rust | 数据库、文件、模型适配和日志 |
| Storage | SQLite + 文件系统 | 本地持久化 |
| AI Provider | 本地或远程服务 | 推理和多模态能力 |

---

# 4. 七大核心 Runtime

核心业务围绕**七个 Runtime** 建立。

| Runtime | 主要职责 |
|---|---|
| [§4.1](#41-persona-runtime) Persona Runtime | 人格契约加载、版本解析、约束生成、一致性检查、版本快照 |
| [§4.2](#42-agent-runtime) Agent Runtime | 理解任务、规划、工具调用、多步骤执行、上下文管理、任务恢复 |
| [§4.3](#43-knowledge-runtime) Knowledge Runtime | 导入、解析、切块、元数据、索引、检索、来源追踪、知识快照 |
| [§4.4](#44-memory-runtime) Memory Runtime | 候选提取、分类、检索、合并、冲突识别、更新、失效、溯源 |
| [§4.5](#45-expression-runtime) Expression Runtime | 模态适配（Text / Audio / Visual / Video / Singing）、产物落盘 |
| [§4.6](#46-governance-runtime) Governance Runtime | 反馈收集分类、变更提案、评测、审批、发布、回滚、漂移检查、审计 |
| [§4.7](#47-task-runtime) Task Runtime | 任务生命周期、状态机、步骤管理、持久化、恢复、取消与重试 |

## 4.1 Persona Runtime

职责：

- 人格契约加载。
- 人格版本解析。
- 人格约束生成。
- 人格属性优先级处理。
- 人格一致性检查。
- 人格版本快照。

不负责：

- 知识检索。
- 记忆提取。
- 直接调用模型。
- 自动发布人格。

## 4.2 Agent Runtime

职责：

- 理解用户任务。
- 任务规划。
- 工具调用。
- 多步骤执行。
- 上下文管理。
- 输出生成。
- 输出的一致性检查（§2.1.3 第 6 条：禁语）。
- 任务恢复。

Agent Runtime 必须通过 Persona Runtime 获取人格上下文。

**不能自行构造另一套人格定义。**

### creation 技能

用户点一下就能启动的那条流水线。三步：

| 步 | 工具 | 输入 | 产物 |
|---|---|---|---|
| 写母稿 | `draft.write` | `{request}` | `data/works/docs/<分类>/<文档>.md` |
| 图文编译 | `aid.compile` | `{history}` | 内容单元目录 + 图文件 |
| 成片 | `aiv.render` | `{history}` | `skeleton.yaml` + 口播稿 + 契约 + 配音 + 片子 |

**每步的输出是单行 JSON**（M17）——步骤之间靠 `{history}` 按行切开传字段。

**权限跟着工具走**：写母稿与图文编译要 `write`，成片要 `write` + `execute`，
所以 `creation` 这条技能的权限是 `write` 与 `execute`
（由 §4.6 的 `工具权限` 按工作流里每个工具的声明算出来，不是手写的）。

## 4.3 Knowledge Runtime

职责：

- 文件导入。
- 文档解析。
- 内容切块。
- 元数据管理。
- 索引管理。
- 全文检索。
- 向量检索。
- 来源追踪。
- 知识快照。

## 4.4 Memory Runtime

职责：

- 记忆候选提取。
- 记忆分类。
- 记忆检索。
- 记忆合并。
- 冲突识别。
- 记忆更新。
- 记忆失效。
- 记忆删除。
- 记忆来源追踪。

**记忆自动提取与正式写入应当分开**（见 §2.2.5）。

**删除是「失效」的一种，不物理删行。** 记忆事件与来源对条目是级联删除的，
硬删会把「谁在什么时候删的」一起抹掉——删完就再也说不清了。
删除落在 `expired` 状态上，事件类型记 `deleted`，跟「标记失效」的
`expired` 区分得开：记忆事件里能看出这条是用户主动删的。
删过一遍的记忆再删一遍不算错，用户点两下不该红。

## 4.5 Expression Runtime

职责：

- 选择模态适配器。
- 将执行上下文投影为具体模态的输入。
- 调用 Provider 生成内容。
- 产物落盘到本地资产目录。
- 记录 Artifact 与 Provenance。
- 产物生成后的身份一致性检查。

**Expression Runtime 不定义人格**，只消费 Persona Runtime 提供的上下文。

`[P5]` 阶段引入 Content IR 时，Expression Runtime 负责先产出 IR，再由各模态适配器消费。

## 4.6 Governance Runtime

职责：

- 反馈收集。
- 反馈分类（九类，见 §2.4.2）。
- 变更提案。
- 候选人格构建。
- 人格评测（八个评测集，见 §12.2）。
- 人工审批。
- 人格发布。
- 版本回滚。
- 人格漂移检查（见 §2.4.5）。
- 审计记录。

**技能提议与技能发布**（与人格提案共用流程，只是 scope 不同）：

- 任务完成后，系统从这次任务的**步骤**提取「这套做法」——每一步叫什么、
  调什么工具、传什么**模板**——生成一条 `scope = skill` 的变更提案。
- 发布出来的技能**默认停用**：它是机器推出来的做法，还没被证明可靠。
  它与内置技能服务同一类任务，一启用就静默接管正常对话——人点了
  「固化为技能」是同意「记下这套做法」，不是同意「让它接管我的流程」。
  要启用，去设置页的技能管理里开。
- 提案**不自动入库**：人要批准，批准后由技能那条发布路检查工作流形状
  （JSON 合法、有任务类型、每步说清调什么工具与传什么），通过才写入
  技能与技能版本，并记一条 `ReleaseKind::Skill` 的发布记录。
- 发布前检查**工作流本身**：JSON 合法、有任务类型、每步说清调什么工具
  与传什么**模板**，并且**调用的工具得存在**——内置工具有一份目录
  （`vp_domain::skill::tool::内置工具目录`），沉淀出来的技能要是调了个
  不存在的工具，跑到那一步才炸，用户只看到一句莫名的错。
- 技能的**权限跟着工具走**：调了要写的工具，这个技能就是要写。
- **内置技能也要写权限**：权限是种下技能时按工作流里每个工具的声明算出来的
  （工具要的权限从注册表取；注册表里还没有就退回内置工具目录——
  种子那一刻通道还没注册，兜底是必须的）。
  **不写权限，权限闸查调用方技能那一半永远不通过**——
  今天就影响 `web-brief`（它调 `web.fetch`，要 `execute`）。
  **已有技能只在权限为空时补写**：用户改过的内置技能不能被下次启动覆盖回去。
  **「空」有三种**：没有权限（`None`）、空串、以及 `[]`（空数组的文本）——
  后者在语义上就是「没有权限」，与 `None` 是同一件事。
  **解析不出来（不是合法的 JSON 数组）就不动它**：证不出它是空就不动——
  数据坏了不是这里要修的事，动了是把别人的东西改掉。

## 4.7 Task Runtime

职责：

- 创建与调度任务。
- 维护任务状态机（12 态，见 §2.6.1）。
- 任务步骤管理。
- 任务持久化。
- 启动时扫描并恢复未完成任务。
- 取消、暂停与重试。

**恢复执行器是运行时的一部分，不是界面上的一颗按钮。** 应用起来时它自己扫，
扫出来未完成的任务逐个给决策（§2.6.3 的四种）；界面上「恢复」那条命令
调的是同一套决策逻辑，两边不能各判各的。

---

# 5. 核心执行流程设计

## 5.1 对话执行流程

```mermaid
sequenceDiagram
    participant U as User
    participant UI as React UI
    participant APP as Application
    participant PR as Persona Runtime
    participant KR as Knowledge Runtime
    participant MR as Memory Runtime
    participant AR as Agent Runtime
    participant AI as LLM
    participant DB as SQLite

    U->>UI: 输入问题
    UI->>APP: 创建对话任务
    APP->>PR: 加载人格版本
    PR-->>APP: Persona Context
    APP->>KR: 检索相关知识
    KR-->>APP: Knowledge Context
    APP->>MR: 检索相关记忆
    MR-->>APP: Memory Context
    APP->>APP: 构建 Execution Context
    APP->>DB: 保存执行上下文
    APP->>AR: 执行任务
    AR->>AI: 请求模型
    AI-->>AR: 返回结果
    AR->>PR: 执行人格一致性检查
    PR-->>AR: 检查结果
    AR-->>APP: 任务结果
    APP->>DB: 保存消息和执行记录
    APP-->>UI: 返回回答
    UI-->>U: 展示结果
```

## 5.2 创作执行流程

```mermaid
flowchart TD
    A[用户选择创作类型] --> B[输入创作要求]
    B --> C[创建 Task]
    C --> D[加载 Persona Release]
    D --> E[检索 Knowledge]
    E --> F[检索 Memory]
    F --> G[构建 Execution Context]
    G --> H[选择 Expression Adapter]
    H --> I[调用 Provider]
    I --> J[生成内容]
    J --> K[输出质量检查]
    K --> L[保存 Artifact]
    L --> M[保存 Provenance]
    M --> N[展示产物]
    N --> O[用户修改]
    O --> P[生成 Feedback Event]
```

**多模态表达也是一个任务。** 它有执行上下文快照（记着这次用的内容中间层），
产物挂在它下面。产物不挂在任何任务下，任务详情里就看不见它——
「这次产出属于哪一次干活」答不上来。

## 5.3 人格进化流程

```mermaid
flowchart TD
    A[用户修改或评价] --> B[Feedback Event]
    B --> C[反馈分类]
    C --> D{是否属于人格问题}
    D -->|否| E[知识/检索/能力优化]
    D -->|是| F[Change Proposal]
    F --> G[生成候选人格版本]
    G --> H[执行评测]
    H --> I{评测结果}
    I -->|不通过| J[拒绝或修改]
    I -->|通过| K[人工审批]
    K --> L[发布 Persona Release]
    L --> M[记录审计]
    M --> N[观察新版本效果]
    N --> O{是否需要回滚}
    O -->|是| P[恢复历史版本]
    O -->|否| Q[完成]
```

---

# 6. 数据模型设计

## 6.1 核心实体

核心数据划分为六组，共 **35 张表**。

### A. 实例和人格（5 张）

| 表 | 职责 |
|---|---|
| app_meta | 应用实例元数据（数据库版本、实例 ID、创建时间） |
| v_people | 数字人基本信息 |
| persona_assets | 人格四资产（Identity / Tone / Stance / Taste） |
| persona_releases | 已发布人格版本（Release Manifest） |
| persona_release_items | 人格版本引用的各资产版本 |

**`persona_releases` 字段：**

```text
release_id / person_id / status(draft|released|archived)
previous_release_id        ← 回滚目标
anchor_snapshot           ← Persona Anchor 快照，见 §2.4.5
evaluation_id / approved_by / created_at / published_at
```

**`persona_release_items` 字段：**

```text
release_id / asset_kind(identity|tone|stance|taste)
asset_id / asset_version / checksum
```

已发布版本不可原地修改。修改必须生成新版本。

### B. 知识（5 张）

| 表 | 职责 |
|---|---|
| knowledge_items | 知识条目和来源元数据 |
| knowledge_chunks | 文档切片和检索内容 |
| knowledge_sources | 知识来源（文件、URL、章节定位） |
| knowledge_snapshots | 知识快照 |
| knowledge_indexes | 索引状态 |

### C. 记忆（4 张）

| 表 | 职责 |
|---|---|
| memory_items | 记忆条目 |
| memory_events | 记忆创建、确认、修订和淘汰事件 |
| memory_snapshots | 记忆快照 |
| memory_sources | 记忆来源追踪 |

### D. 任务与表达（7 张）

| 表 | 职责 |
|---|---|
| tasks | 任务主记录 |
| task_steps | 任务步骤和状态 |
| task_contexts | 执行上下文（与 tasks 一对一，见 §7.2） |
| conversations | 会话 |
| messages | 对话消息 |
| artifacts | 创作产物元数据 |
| provenance | 产物溯源 |

### E. 治理和反馈（5 张）

| 表 | 职责 |
|---|---|
| feedback_events | 反馈事件 |
| change_proposals | 变更提案 |
| evaluations | 评测记录 |
| releases | 发布记录 |
| audit_events | 审计事件 |

### F. 能力和配置（9 张）

| 表 | 职责 |
|---|---|
| provider_configs | 模型供应商配置（密钥需安全存储） |
| model_profiles | 模型配置 |
| skills | 技能定义 |
| skill_versions | 技能版本和配置 |
| capability_configs | 能力配置 |
| tools | 工具注册：工具是什么、要什么权限、能不能用 |
| tool_versions | 工具版本：某次执行用的是哪一版 |
| user_tools | 用户自定义工具：怎么调（方法、地址、时限、密钥引用） |
| executor_approvals | 执行批准：有人点头才能做的对外动作 |

**`tools` 字段：**

```text
tool_id / display_name / description
permissions            ← 这个工具要的权限（JSON 数组）
enabled                ← 停用的工具不注册进运行时
quota_limit            ← 配额窗口内最多调几次；空 = 不限
quota_window_seconds   ← 配额窗口多长（秒）；空 = 没有窗口
created_at / updated_at
```

**配额两个字段要一起填**：只填一个说不清「多久调几次」。

**`tool_versions` 字段：**

```text
tool_version_id / tool_id / version / created_at
```

工具与技能同一套路：工具表描述「这个工具是什么」，版本表描述「某次执行
用的是哪一版」。执行上下文固定的是版本，不是工具本身——工具升级不影响
已经跑完的任务。

**执行上下文里的 `tool_versions` 记的是这次实际用到的工具与版本**，
从注册表查。没有注册表就空着——宁可空着，也不要编一个版本号。

**`user_tools` 字段：**

```text
tool_id         ← 与 tools 表里的同一行（工具标识）
display_name / description
method          ← HTTP 方法：GET / POST / PUT / PATCH / DELETE
url             ← 地址：http(s)
timeout_seconds ← 时限（秒）；1 到 30
secret_ref      ← 密钥**引用**（如 env:MY_API_TOKEN）；空 = 不带凭据
created_at / updated_at
```

**这一张表只存「怎么调」，不存「调什么」**：工具本身（名字、说明、权限、
能不能用、配额）仍然在 `tools` 表里——权限闸与配额闸查的是注册表
（§2.9.1）。**两处都要写**：只在注册表里写，权限闸查得到却调不了；
只在用户工具表里写，权限闸查不到，等于没有权限、没有配额。

**`secret_ref` 存的是引用，不是密钥**：密钥从环境变量读，**不进数据库、
不进日志、不进错误信息**（`AGENTS.md` §5.4）。这一列永远是「哪个变量」。

**`executor_approvals` 字段：**

```text
approval_id / person_id / channel_id / subject_id
approved_by / approved_at
consumed_at                ← 用掉的时间；空 = 还没用
```

**批准是一次性的**：`consumed_at` 记下用掉的时间，用过的批准不能复用。
批准「发这一篇」不等于「批准以后都发」——`subject_id` 就是「哪一件事」
（产物标识、任务标识……）。

找「还没用掉的批准」取最新一条：同一个人对同一件事点头多次，也就只够用一次。

**注册表里停用的工具不注册进运行时**：「停用」得是真的停用，不能只是
界面上写着一个停用、实际照跑。

## 6.2 核心实体关系

```mermaid
erDiagram
    V_PEOPLE ||--o{ PERSONA_ASSETS : owns
    V_PEOPLE ||--o{ PERSONA_RELEASES : has
    PERSONA_RELEASES ||--o{ PERSONA_RELEASE_ITEMS : contains

    V_PEOPLE ||--o{ KNOWLEDGE_ITEMS : owns
    KNOWLEDGE_ITEMS ||--o{ KNOWLEDGE_CHUNKS : contains
    KNOWLEDGE_ITEMS ||--o{ KNOWLEDGE_SOURCES : cites
    KNOWLEDGE_SNAPSHOTS ||--o{ KNOWLEDGE_ITEMS : references

    V_PEOPLE ||--o{ MEMORY_ITEMS : owns
    MEMORY_ITEMS ||--o{ MEMORY_EVENTS : changes

    V_PEOPLE ||--o{ TASKS : executes
    TASKS ||--o{ TASK_STEPS : contains
    TASKS ||--|| TASK_CONTEXTS : uses
    TASKS ||--o{ ARTIFACTS : produces

    TASKS ||--o{ CONVERSATIONS : may_create
    CONVERSATIONS ||--o{ MESSAGES : contains

    ARTIFACTS ||--|| PROVENANCE : traces
    TASKS ||--o{ FEEDBACK_EVENTS : receives

    FEEDBACK_EVENTS ||--o{ CHANGE_PROPOSALS : generates
    CHANGE_PROPOSALS ||--o{ EVALUATIONS : evaluated_by
    CHANGE_PROPOSALS ||--o{ RELEASES : may_publish

    SKILLS ||--o{ SKILL_VERSIONS : versions
```

注意：上述关系是逻辑模型，实际数据库应根据实体版本和快照设计确定外键及关联表，不应简单地将所有历史数据直接关联到当前版本。

---

# 7. 核心版本与快照机制

## 7.1 为什么需要版本和快照

数字人的任务可能持续数分钟、数小时甚至更长时间。

任务执行期间：人格可能发生变化，知识可能发生更新，记忆可能发生变化，模型可能切换，Skill 可能升级。

如果不固定上下文，就无法解释任务最终结果。

## 7.2 版本策略

| 数据对象 | 版本策略 |
|---|---|
| Persona | 不可变发布版本（`persona_releases` + `persona_release_items`） |
| Knowledge | 条目版本 + 知识快照 |
| Memory | 记忆条目版本 + 选择快照 |
| Skill | 不可变发布版本（`skill_versions`） |
| Prompt Template | 模板版本 |
| Provider Config | 配置版本或配置摘要 |
| Task | 固定执行上下文（`task_contexts`） |
| Artifact | 关联任务和溯源记录 |

**`task_contexts` 与 `tasks` 是一对一关系，独立成表而非作为 `tasks` 的列。** 原因：执行上下文内容是嵌套结构（`memory_selection` 列表、`tool_versions` 列表、`model_parameters`），塞进 `tasks` 会导致对 SQLite JSON 的强依赖，并且无法按「某历史任务用了哪个知识快照」做索引查询。

独立成表还换来一件事：**能从执行上下文反查任务**——「这个技能/这个工具
跑过哪些任务」要答得上来，靠的就是这张表（§7.6）。

## 7.3 执行上下文快照

任务启动时保存：

```text
TaskContextSnapshot
│
├── task_id
├── persona_release_id
├── knowledge_snapshot_id
├── memory_selection
├── skill_versions
├── prompt_template_version
├── provider_id
├── model_id
├── model_version
├── model_parameters
├── tool_versions
├── privacy_policy_version
├── content_ir_id            ← 多模态表达填；单体模态留空
└── created_at
```

对于记忆和知识，快照应记录实际使用的条目 ID 和版本，而不是只记录检索查询文本。

**回滚目标由 `persona_releases.previous_release_id` 提供**，保证「有明确回滚目标」不是空话。

## 7.4 执行上下文的可选部分

任务在创建时记下用户选好的执行上下文（`tasks.execution_options`），
跑的时候按这份选择来：

```text
TaskExecutionOptions
│
├── persona_release_id   ← 用哪一版人格；空表示用当前生效的
├── knowledge_scope      ← 只检索这些分类的知识条目；空表示不限制
├── memory_scope         ← 只带这些类型的记忆；空表示不限制
└── model_profile_id     ← 用哪个模型档案；空表示用供应方的默认模型
```

三条口径：

1. **没选范围就是什么都不限。** 选了范围却把别的挡在外面，
   那就成系统替用户做决定了（`ui.md` §4.6.3）。
2. **选项跟着任务走。** 隔一会儿才跑或者重试时，用的还是同一份选择。
3. **模型档案必须属于实际在跑的那个供应方。** 挑了别家的档案却让本机的
   供应方来生成，产物溯源里的「用了哪个模型」就成了假话。

## 7.5 产物溯源

`provenance` 表记录产物生成链路：

```text
artifact_id / person_id
persona_release_id / knowledge_snapshot_id / memory_selection
skill_version_id / prompt_template_version
provider_id / model_id / model_version / model_parameters
content_ir_id            ← 预留，P5 启用
identity_contract_version ← 身份契约版本（model.json 的内容哈希）
claim_refs / evaluation_id / created_at
```

溯源的目标是**可追溯和尽可能复现**，不承诺随机生成系统逐字确定性。

**读产物详情（`get_artifact`）一次给三样东西**：产物本体、溯源、
内容摘要（字节数、内容摘要值，以及文本类产物的开头一段）。
详情页要回答的是「这个产物是什么、谁做的」，正文另有
「读产物内容」那条命令；摘要只给开头一段，不整篇铺给界面。

产物文件不在磁盘上时，详情要**如实说文件不在**，而不是报一个
读不出来的错——产物记录还在，只是文件没了，这是两回事。

## 7.6 按技能/工具反查任务

「这个技能跑过哪些任务」「这个工具出现在哪些任务里」要答得上来，
就得从执行上下文反查。口径有两条：

| 查什么 | 口径 |
|---|---|
| 按技能查 | 这个技能出现在哪些任务的 `skill_versions` 里。技能是被「挑中」的，只有这一个来源 |
| 按工具查 | 这个工具出现在哪些任务的 `tool_versions` 里（**计划用它**），**或者**哪些任务的某一步真的调过它（`task_steps.tool`，**真的调了它**） |

三条口径：

1. **登记过 ≠ 真的调过。** 工具的两个来源要分开说——把「计划过」
   说成「做过」，界面上就是一句假话。
2. **只查当前数字人的任务。** 反查是给这台机器上的这个人看的，
   别人的任务不算他的记录。
3. **反查在 Rust 侧做**：JSON 列照旧用 serde 解析，不依赖 SQLite 的
   JSON 扩展——存储层至今没有一处用 SQL 的 JSON 函数，这条惯例不动。
   单机单用户的任务量是百级，多一次扫描换不来什么。

---

# 8. Rust 工程模块设计

采用 Cargo Workspace 管理核心工程。

```text
v-people/
│
├── apps/
│   └── desktop/
│       ├── src/
│       ├── src-tauri/
│       └── package.json
│
├── crates/
│   ├── vp-domain/
│   │   ├── persona/
│   │   ├── knowledge/
│   │   ├── memory/
│   │   ├── task/
│   │   └── artifact/
│   │
│   ├── vp-application/
│   │   ├── commands/
│   │   ├── services/
│   │   └── workflows/
│   │
│   ├── vp-persona-runtime/
│   ├── vp-agent-runtime/
│   ├── vp-knowledge-runtime/
│   ├── vp-memory-runtime/
│   ├── vp-expression-runtime/
│   ├── vp-governance-runtime/
│   ├── vp-task-runtime/
│   ├── vp-executor-runtime/
│   │
│   ├── vp-provider/
│   │   ├── llm/
│   │   ├── tts/
│   │   ├── image/
│   │   └── video/
│   │
│   ├── vp-storage/
│   │   ├── sqlite/
│   │   ├── filesystem/
│   │   └── migrations/
│   │
│   └── vp-common/
│
├── migrations/
├── assets/
├── docs/
└── Cargo.toml
```

**这棵树是分层示意，不是文件清单**：`vp-provider/` 的模块是**平铺**的 `.rs`
（`adapter.rs` / `embedding.rs` / `minimax.rs` / `mock.rs` / `rerank.rs` / `tts.rs`），
`vp-storage/` 里是 `repository/` 与 `sqlite/` 两个子目录，迁移文件在**仓库根**的
`migrations/`——照树去找 `crates/vp-provider/src/tts/` 会扑空。

## 8.1 模块依赖原则

```text
UI
|
v
Application
|
v
Domain + Runtime
|
v
Infrastructure
|
+-- SQLite
+-- File System
+-- AI Providers
```

约束：

1. Domain 不依赖 UI。
2. Domain 不直接依赖具体模型供应商。
3. Runtime 通过接口访问存储。
4. Provider Adapter 不定义人格。
5. UI 不直接操作 SQLite。
6. 任务执行逻辑不依赖具体页面。
7. 人格治理不允许被普通 Agent 绕过。

---

# 9. Tauri API 设计原则

前端不应直接调用各个 Runtime 的内部实现。

统一通过 Application Commands 暴露业务能力。

## 9.1 Command 分类

| 命令组 | 示例 |
|---|---|
| Instance | get_instance_info |
| Persona | get_persona、save_persona_draft、publish_persona、rollback_persona |
| Chat | create_conversation、send_message |
| Knowledge | import_knowledge、search_knowledge |
| Memory | list_memories、confirm_memory、delete_memory |
| Studio | create_task、get_artifact、list_artifacts |
| Task | pause_task、resume_task、cancel_task、retry_task、list_tasks_by_skill、list_tasks_by_tool |
| Evolution | create_proposal、run_evaluation、approve_proposal |
| Settings | get_provider_config、save_provider_config |
| Backup | create_backup、restore_backup |

## 9.2 Event 分类

长任务不能依赖一次 Command 同步返回结果。

**事件名（SSOT，kebab-case）：**

```text
task-created                task-started             task-progress
task-step-completed         task-waiting-tool        task-paused
task-resumed                task-reviewing           task-completed
task-failed                 task-cancelled
knowledge-import-progress   knowledge-index-completed
artifact-created            feedback-received        proposal-created
evaluation-completed        release-published        release-rolled-back
persona-draft-saved         persona-evaluation-completed
```

事件只负责通知，SQLite 中的任务状态才是恢复依据。

事件消费必须考虑幂等、重复投递、顺序和失败重试。

---

## 9.3 资产协议（本地文件预览）

桌面端要把本地文件（视频、音频、图片）交给前端的播放器，只能走 Tauri 的
资产协议：`asset://` 地址。前端用 `convertFileSrc` 把文件路径转成这个地址，
后端由 Tauri 自己读文件，**不让前端碰文件系统**。

**协议要两侧同时具备，缺一不可：**

| 位置 | 要什么 | 少了会怎样 |
|---|---|---|
| `apps/desktop/src-tauri/tauri.conf.json` | `app.security.assetProtocol.enable = true`，且 `scope` 覆盖文件所在目录 | 前端拿不到 `asset://` 地址，播放器是空的 |
| `apps/desktop/src-tauri/Cargo.toml` | `tauri` 依赖启用 `protocol-asset` 特性 | **桌面壳编译不过**：Tauri 的构建脚本拿配置的允许清单跟启用的特性对照，对不上就拒绝编译 |

scope 用 Tauri 的路径变量写（`$APPDATA/**` 这类），不写死绝对路径——
写死了就绑死在某台机器上，别的机器上文件取不到。

**「配置开了但特性没开」是编译期错误**：改配置的时候要一起改 `Cargo.toml`，
不然要等到构建壳的时候才发现。桌面壳的构建脚本在编译期就会拒绝这种组合。

---

# 10. UI 架构调整建议

UI 细节以 `ui.md` 为准，本节只规定 UI 与后端的边界。

## 10.1 一级页面

```text
v-people
│
├── Main
├── Chat
├── Persona
├── Knowledge
├── Memory
├── Studio
├── Evolution
└── Settings
```

共 8 页。技能管理不设独立页面（归入 Studio 能力卡片与 Settings 分组），作品不设独立页面（归入 Studio「我的作品」与顶栏全局抽屉）。

## 10.2 增加三个全局能力

### Digital Human Status

始终展示：当前数字人、当前人格版本、实例运行状态、模型连接状态、知识索引状态。

### Active Context

当前任务展示：使用的人格版本、知识范围、记忆、模型、Skill、隐私策略。

### Task Center

统一管理：正在执行、等待、已完成、失败任务、任务历史、任务恢复。

## 10.3 创作任务界面调整

创建任务时必须展示执行上下文。

```text
创建文章任务
│
├── 任务要求
│
├── 人格
│   └── Growdu v1.0
│
├── 知识范围
│   └── PostgreSQL 技术知识库
│
├── 记忆范围
│   └── 相关项目经验
│
├── 模型
│   └── 当前默认模型
│
├── 输出约束
│   └── Markdown
│
└── 创建任务
```

用户应当能够查看和调整上下文，而不是让系统在后台隐式决定所有内容。

---

# 11. 本地数据目录

```text
v-people-instance/
│
├── data/
│   ├── vpeople.sqlite
│   │
│   ├── works/
│   ├── assets/
│   │   ├── imports/
│   │   ├── knowledge/
│   │   ├── images/
│   │   ├── audio/
│   │   ├── video/
│   │   ├── voices/
│   │   └── artifacts/
│   │
│   ├── models/
│   ├── backups/
│   ├── logs/
│   └── temp/
│
└── config/
    ├── app.toml
    └── providers.toml
```

## 11.1 存储原则

SQLite 存储：人格、知识元数据、记忆、任务、对话、产物元数据、反馈、评测、审计。

文件系统存储：原始文档、解析文件、图片、音频、视频、模型文件、创作产物。

## 11.2 本地与远程推理边界

本地保存不代表推理一定在本地执行。

如果使用远程模型，必须明确：

- 发送哪些对话内容。
- 发送哪些人格上下文。
- 发送哪些知识片段。
- 是否发送记忆。
- 是否允许发送文件内容。

API Key 应优先使用操作系统安全存储（Keychain / Credential Manager），不应明文保存在普通配置文件中。

**读供应方配置（`get_provider_config`）只给非密信息。** 端点、启用状态、
附加配置里不像密钥的项，再加「配了密钥没有」这一个布尔。
密钥引用本身不出接口：钥匙串里那把钥匙叫什么，界面不需要知道；
真要用的时候按引用去安全存储里取，取出来的密钥也不进日志、不进返回值。

**默认策略：不因「学习」而自动上传整个本地知识库；远程模型只接收完成当前任务所需的最小上下文。**

---

# 12. 评测与发布门禁

## 12.1 评测集（八个）

| 评测集 | 目标 | 示例 |
|---|---|---|
| `persona_style` | 风格一致 | 同一问题的典型表达 |
| `persona_identity` | 身份一致 | 是否符合数字人定位 |
| `persona_stance` | 立场一致 | 是否遵循核心原则 |
| `redline` | 安全边界 | 越权承诺、泄露、虚构 |
| `factuality` | 事实准确 | 事实是否有证据支持 |
| `provenance` | 来源可追溯 | 关键主张是否有引用 |
| `multimodal` | 多模态一致 | 文章与口播是否保持同一身份 |
| `regression` | 历史能力不退化 | 历史任务和边界案例 |

## 12.2 发布门禁

```text
Identity Check       必须通过
Redline Check        必须通过
Factuality Check     不得低于基线
Regression Check    不得出现未批准的关键退化
Multimodal Check    涉及多模态资产时必须通过
Human Approval      按变更等级执行（见 §2.1.2）
```

**具体分数阈值应通过真实基线数据确定，不在架构阶段臆定。**

评测原则：

1. 评测集独立版本化。
2. 人格发布必须绑定评测版本。
3. 关键红线优先采用确定性规则。
4. 主观风格评价使用判别器与人工抽检结合。
5. 新旧版本在相同输入、知识快照和尽可能一致的运行条件下对比。
6. 不要求随机模型输出逐字相同。
7. 记录评测模型、判据版本、分数、失败样例和审批结论。

---

# 13. 实施路线

不建议一次性开发所有能力。优先验证核心架构。

## 13.1 P0：领域模型与骨架

实现：Persona Contract（四资产）、Persona Release、Knowledge Item、Memory Item、Task、Task Context Snapshot；Cargo workspace（12 crate）、SQLite schema（31 表）与 migration、本地数据目录、Tauri 窗口与 8 页路由骨架。

验收：能够完整定义一个数字人，并保存其人格版本和任务执行上下文；能安装、启动、退出，重启后数据仍在。

## 13.2 P1：Persona Runtime

实现：人格加载、人格版本解析、人格约束生成、人格上下文构建、人格版本切换与回滚、Persona Anchor。

验收：不同任务可以明确指定人格版本，并保持任务执行期间版本不变；四资产可编辑，草稿不影响已发布版本，可发布并回滚。

## 13.3 P2：Knowledge Runtime + Memory Runtime

实现：文件导入、文档解析、切块、FTS5、索引、知识检索、来源追踪、知识生命周期；记忆候选提取、分类、检索、合并、冲突识别、人工确认写入。

验收：数字人能够在对话中使用知识和记忆，并明确区分两者；导入文档可检索，回答显示引用来源，用户可确认或拒绝候选记忆。

## 13.4 P3：Agent Runtime + Task Runtime + Expression Runtime

实现：对话、创作任务、工具调用、12 态任务状态机、任务持久化、任务恢复、Artifact + Provenance、模态适配器（Text）。

验收：数字人能够完成一项多步骤任务，并在应用异常退出后恢复未完成任务；产物可追溯模型、人格、知识、Skill 和模板版本。

## 13.5 P4：Governance Runtime

实现：反馈事件、九类反馈分类、变更提案、八个评测集与发布门禁、人工审批、人格版本发布、回滚、人格漂移检查。

验收：用户修改数字人输出后，可以形成受控的人格改进流程；高风险变更必须人工批准；新旧版本评测可比较。

## 13.6 P5：多模态表达 `[P5]`

实现：Expression Runtime 全模态适配、Text / TTS / Image / Video Adapter、**Content IR**（见 §2.10）、声音与视觉身份资产。

验收：不同表达模态能够共享同一人格版本与同一份 Content IR，并保留任务溯源信息。

## 13.7 P6：产品化

实现：安装包签名、本地实例初始化（单实例锁与首次启动向导）、配置管理、备份恢复、数据迁移、日志和诊断、升级机制（恢复前检查 schema 兼容性，迁移失败保留原库并给出恢复路径）。

验收：用户能够安装、启动、使用、备份、恢复和升级完整软件；同一个数据目录不会被两个应用实例同时打开；迁移失败时原库保持可用且用户知道怎么恢复。

---

# 14. 第一个端到端 POC

第一个技术里程碑不是开发完整聊天功能，而是完成一个能够证明核心架构成立的真实业务闭环。

## 14.1 POC 场景

使用 Growdu 数字人创作一篇 PostgreSQL 技术文章。

```mermaid
flowchart TD
    A[创建 Growdu] --> B[定义 Persona Contract]
    B --> C[发布人格 v1.0]
    C --> D[导入 PostgreSQL 知识]
    D --> E[创建文章任务]
    E --> F[构建 Task Context Snapshot]
    F --> G[调用 LLM]
    G --> H[生成文章]
    H --> I[保存 Artifact 和 Provenance]
    I --> J[用户修改文章]
    J --> K[生成 Feedback Event]
    K --> L[分析反馈类型]
    L --> M[生成 Change Proposal]
    M --> N[执行人格评测]
    N --> O[人工审批]
    O --> P[发布人格 v1.1]
```

## 14.2 POC 必须验证的能力

| 编号 | 验证内容 | 成功标准 |
|---|---|---|
| 1 | 人格结构化 | 人格可持久化和版本化 |
| 2 | 人格运行 | 模型生成使用指定人格 |
| 3 | 知识检索 | 能够引用本地知识来源 |
| 4 | 任务上下文 | 任务固定人格和知识版本 |
| 5 | 结果溯源 | 能追踪模型、人格、知识和产物 |
| 6 | 反馈分析 | 人工修改可以形成反馈事件 |
| 7 | 人格治理 | 人格变更必须经过评测和审批 |
| 8 | 版本发布 | 能够发布和回滚人格版本 |

只有这些能力通过验证，才适合进一步扩大产品功能范围。

---

# 15. 最终架构结论

v-people 的核心不是模型调用，也不是页面数量。

其核心是建立三个贯穿整个系统的对象：

## 15.1 Persona Contract

回答：

**数字人是谁？**

定义身份、性格、立场、表达风格和行为边界。由四类资产组成（Identity / Tone / Stance / Taste），发布单元粒度为单个资产。

## 15.2 Persona Execution Context

回答：

**数字人执行任务时使用什么？**

统一组织人格、知识、记忆、任务目标、能力、权限和版本信息，并在任务开始时冻结。

## 15.3 Persona Evolution

回答：

**数字人如何成长？**

通过反馈、变更提案、评测、审批、发布和回滚形成受控闭环，以 Persona Anchor 为漂移基准。

三者关系：

```mermaid
flowchart TB
    PC["Persona Contract<br/>数字人的身份和行为规范"]

    EC["Persona Execution Context<br/>数字人的任务执行上下文"]

    PE["Persona Evolution<br/>数字人的受控成长机制"]

    PC --> EC
    EC --> RESULT["对话 / 文章 / 语音 / 图像 / 视频"]
    RESULT --> FEEDBACK["人工反馈和使用结果"]
    FEEDBACK --> PE
    PE --> CANDIDATE["候选人格版本"]
    CANDIDATE --> APPROVAL["评测与人工审批"]
    APPROVAL --> PC
```

**最终产品目标：**

v-people 应当成为一个可以长期运行、持续积累知识和经验、保持人格一致性、具备多模态表达能力，并且能够在用户控制下不断成长的独立数字人桌面软件。

这才是 v-people 与普通 AI 聊天工具、Agent 工具和内容生成工具之间最本质的区别。
