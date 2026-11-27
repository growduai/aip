# v-people 核心技术问题与总体设计架构 V1.0

| 属性 | 内容 |
|---|---|
| 项目 | v-people |
| 文档类型 | 核心技术架构设计 |
| 版本 | V1.0 |
| 产品形态 | 单机桌面应用 |
| 桌面框架 | Tauri 2 |
| 前端 | React + TypeScript |
| 核心语言 | Rust |
| 结构化存储 | SQLite |
| 文件存储 | 本地文件系统 |
| 架构原则 | 本地优先、人格中心、知识可溯源、任务可复现、进化可治理 |

---

# 1. 项目背景与核心目标

## 1.1 产品定义

v-people 是一个用于创建、管理、使用和持续演化数字人的单机桌面软件。

一个 v-people 实例对应一个独立数字人，拥有独立的人格、知识、记忆、任务、表达能力和成长历史。

数字人不是一个简单的 AI 聊天机器人，也不是将 LLM、TTS、图像生成等能力组合起来的工具集合。

数字人的核心定义：

> 数字人 = 一份可版本化的人格契约 + 一个可溯源的知识库 + 一套可复现的表达投影器 + 一个把产出变回人格的闭环。

## 1.2 核心组成

| 组成 | 核心职责 | 生命周期 |
|---|---|---|
| 人格 Persona | 定义数字人是谁、如何思考和表达 | 受控演化 |
| 知识 Knowledge | 提供事实、资料和外部知识 | 持续积累 |
| 记忆 Memory | 保存长期经验、偏好和交互上下文 | 持续更新 |
| 能力 Capability | 提供推理、语音、图像、视频等能力 | 可替换 |
| 表达 Expression | 将人格和知识投影为不同模态的产物 | 按任务生成 |
| 反馈 Feedback | 将人工修改和使用结果转化为改进信号 | 持续积累 |
| 治理 Governance | 控制人格变更、评测、发布和回滚 | 全生命周期 |

## 1.3 核心技术目标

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

建议将 Persona Contract 定义为结构化对象。

```text
PersonaContract
│
├── Identity
│   ├── Name
│   ├── Role
│   ├── Background
│   └── IdentityConstraints
│
├── Personality
│   ├── Traits
│   ├── Temperament
│   ├── Values
│   └── Preferences
│
├── Communication
│   ├── Language
│   ├── Tone
│   ├── Style
│   ├── Vocabulary
│   └── OutputFormat
│
├── BehavioralPolicy
│   ├── AllowedBehaviors
│   ├── ForbiddenBehaviors
│   ├── UncertaintyPolicy
│   └── SafetyConstraints
│
├── CapabilityPreference
│   ├── PreferredModels
│   ├── PreferredTools
│   └── ModalityPreferences
│
└── VersionMetadata
    ├── Version
    ├── CreatedAt
    ├── PublishedAt
    └── ChangeDescription
```

### 2.1.2 人格属性分层

不同人格属性不能使用相同的修改策略。

| 层次 | 属性 | 修改方式 |
|---|---|---|
| L0 身份层 | 名称、身份、核心背景 | 人工确认 |
| L1 立场层 | 核心价值观、行为原则 | 提案、评测、审批 |
| L2 性格层 | 性格特征、表达倾向 | 受控变更 |
| L3 表达层 | 语气、语言习惯、格式偏好 | 可通过反馈提出优化 |
| L4 能力偏好层 | 模型、工具、表达能力偏好 | 可配置和替换 |

### 2.1.3 人格运行机制

Persona Runtime 不负责生成内容，而负责：

1. 加载当前生效的人格版本。
2. 解析人格契约。
3. 解析人格属性之间的约束。
4. 根据任务类型生成相应的表达约束。
5. 提供统一的人格运行上下文。
6. 对执行结果进行人格一致性检查。

需要明确：

人格契约是规范性输入，不代表 LLM 一定能够严格遵守。因此，必须结合提示构建、输出检查、评测和必要的人工审核。

---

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

### 2.2.2 必须解决的边界问题

例如：

用户在一次对话中说：

> 我最近在研究 PostgreSQL 的并行逻辑解码。

这条信息可能属于：

- 当前对话上下文。
- 用户长期项目背景记忆。
- 一条需要归档的知识资料。

但它不应该自动改变数字人的人格。

另一个例子：

用户修改了一篇文章的语气。

这可能意味着用户的表达偏好发生变化，但不能直接将修改后的文章全部写入人格契约。

因此，需要明确三种数据的写入规则。

### 2.2.3 数据处理规则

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

---

## 2.3 难题三：Persona Execution Context

这是连接人格、知识、记忆和 Agent Runtime 的关键对象。

没有统一的执行上下文，各模块就会变成独立的数据管理系统，无法保证一次任务的执行一致性。

### 2.3.1 设计目标

每次对话、文章创作、语音生成或视频生成，都应该有一个明确的执行上下文。

建议定义：

`PersonaExecutionContext`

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

---

## 2.4 难题四：人格进化闭环

人格进化不是简单的模型微调，也不是把用户修改不断追加到 Prompt。

其核心是：

**将人工反馈转化为可识别、可分类、可评测、可审批的人格变更。**

### 2.4.1 反馈来源

- 用户修改数字人回答。
- 用户对回答进行评价。
- 用户修改创作产物。
- 用户主动提出人格改进意见。
- 人格评测结果。
- 长期使用指标。
- 数字人自省记录。

### 2.4.2 反馈分类

建议将反馈分为：

| 类型 | 处理目标 |
|---|---|
| Factual | 知识错误，修正知识 |
| Retrieval | 检索错误，优化检索策略 |
| Personality | 人格表现不一致，提出人格改进 |
| Style | 表达风格不符合偏好 |
| Instruction | 任务指令执行失败 |
| Capability | 模型或工具能力不足 |
| Safety | 违反行为边界 |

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

---

## 2.5 难题五：多模态人格一致性

同一个数字人需要能够通过不同媒介表达。

例如：

- 文章。
- 对话。
- 语音。
- 歌声。
- 图像。
- 视频。
- 直播。

这些能力不能分别定义一套独立人格。

### 2.5.1 共享人格与表达投影

建议采用：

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

---

## 2.6 难题六：Agent Runtime 与任务执行

Agent Runtime 负责执行任务，而不是定义人格。

需要处理：

- 任务规划。
- 工具调用。
- 多步骤执行。
- 长时间任务。
- 任务中断。
- 失败重试。
- 任务恢复。
- 结果保存。
- 执行审计。

### 2.6.1 任务状态机

```mermaid
stateDiagram-v2
    [*] --> Created
    Created --> Pending
    Pending --> Running
    Running --> Completed
    Running --> Failed
    Running --> Cancelled
    Running --> Paused
    Paused --> Pending
    Failed --> Pending: Retry
    Completed --> Archived
    Cancelled --> Archived
    Archived --> [*]
```

### 2.6.2 任务执行要求

每个任务必须记录：

- Task ID。
- Task Type。
- 输入参数。
- Persona Execution Context。
- 当前步骤。
- 当前状态。
- 执行日志。
- 输出产物。
- 错误信息。
- 重试次数。

### 2.6.3 任务恢复

任务执行状态必须持久化。

不能只依赖 Rust Worker 的内存状态。

应用异常退出后，应当能够识别：

- 尚未执行的任务。
- 正在执行但未完成的任务。
- 已经完成的任务。
- 失败等待重试的任务。

恢复时必须根据任务步骤的幂等性决定是继续、重试还是要求人工处理，不能盲目重复执行所有步骤。

---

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

### 2.7.3 检索设计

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

不应在第一阶段将向量数据库作为系统启动的必要条件。

---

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

---

# 3. 核心设计架构

## 3.1 总体架构

v-people 采用单机分层架构。

不使用微服务，不引入分布式任务调度，不使用多租户架构。

```mermaid
flowchart TB
    subgraph UI["Desktop UI"]
        REACT["React + TypeScript"]
        PAGES["Home / Chat / Persona / Knowledge"]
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

# 4. 五大核心 Runtime

建议将核心业务围绕五个 Runtime 建立。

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
- 任务恢复。

Agent Runtime 必须通过 Persona Runtime 获取人格上下文。

不能自行构造另一套人格定义。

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
- 记忆来源追踪。

记忆自动提取与正式写入应当分开。

## 4.5 Governance Runtime

职责：

- 反馈收集。
- 反馈分类。
- 变更提案。
- 候选人格构建。
- 人格评测。
- 人工审批。
- 人格发布。
- 版本回滚。
- 审计记录。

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

建议将核心数据划分为六组。

### A. 实例和人格

| 表 | 职责 |
|---|---|
| app_meta | 应用实例元数据 |
| v_people | 数字人基本信息 |
| persona_assets | 人格素材 |
| persona_releases | 已发布人格版本 |
| persona_release_items | 人格版本具体内容 |

### B. 知识

| 表 | 职责 |
|---|---|
| knowledge_items | 知识条目 |
| knowledge_chunks | 知识切块 |
| knowledge_sources | 知识来源 |
| knowledge_snapshots | 知识快照 |
| knowledge_indexes | 索引状态 |

### C. 记忆

| 表 | 职责 |
|---|---|
| memory_items | 记忆条目 |
| memory_events | 记忆变化事件 |
| memory_snapshots | 记忆快照 |
| memory_sources | 记忆来源 |

### D. 任务与表达

| 表 | 职责 |
|---|---|
| tasks | 任务 |
| task_steps | 任务步骤 |
| task_contexts | 执行上下文 |
| conversations | 对话 |
| messages | 消息 |
| artifacts | 创作产物 |
| provenance | 产物溯源 |

### E. 治理和反馈

| 表 | 职责 |
|---|---|
| feedback_events | 反馈事件 |
| change_proposals | 变更提案 |
| evaluations | 评测记录 |
| releases | 发布记录 |
| audit_events | 审计事件 |

### F. 能力和配置

| 表 | 职责 |
|---|---|
| provider_configs | 模型供应商配置 |
| model_profiles | 模型配置 |
| skill_versions | Skill 版本 |
| capability_configs | 能力配置 |

## 6.2 核心实体关系

```mermaid
erDiagram
    V_PEOPLE ||--o{ PERSONA_RELEASES : owns
    PERSONA_RELEASES ||--o{ PERSONA_RELEASE_ITEMS : contains

    V_PEOPLE ||--o{ KNOWLEDGE_ITEMS : owns
    KNOWLEDGE_ITEMS ||--o{ KNOWLEDGE_CHUNKS : contains
    KNOWLEDGE_SNAPSHOTS ||--o{ KNOWLEDGE_ITEMS : references

    V_PEOPLE ||--o{ MEMORY_ITEMS : owns
    MEMORY_ITEMS ||--o{ MEMORY_EVENTS : changes

    V_PEOPLE ||--o{ TASKS : executes
    TASKS ||--o{ TASK_STEPS : contains
    TASKS ||--|| TASK_CONTEXTS : uses
    TASKS ||--o{ ARTIFACTS : produces

    TASKS ||--o{ CONVERSATIONS : may_create
    CONVERSATIONS ||--o{ MESSAGES : contains

    ARTIFACTS ||--o{ PROVENANCE : traces
    TASKS ||--o{ FEEDBACK_EVENTS : receives

    FEEDBACK_EVENTS ||--o{ CHANGE_PROPOSALS : generates
    CHANGE_PROPOSALS ||--o{ EVALUATIONS : evaluated_by
    CHANGE_PROPOSALS ||--o{ RELEASES : may_publish
```

注意：上述关系是逻辑模型，实际数据库应根据实体版本和快照设计确定外键及关联表，不应简单地将所有历史数据直接关联到当前版本。

---

# 7. 核心版本与快照机制

## 7.1 为什么需要版本和快照

数字人的任务可能持续数分钟、数小时甚至更长时间。

任务执行期间：

- 人格可能发生变化。
- 知识可能发生更新。
- 记忆可能发生变化。
- 模型可能切换。
- Skill 可能升级。

如果不固定上下文，就无法解释任务最终结果。

## 7.2 版本策略

| 数据对象 | 版本策略 |
|---|---|
| Persona | 不可变发布版本 |
| Knowledge | 条目版本 + 知识快照 |
| Memory | 记忆条目版本 + 选择快照 |
| Skill | 不可变发布版本 |
| Prompt Template | 模板版本 |
| Provider Config | 配置版本或配置摘要 |
| Task | 固定执行上下文 |
| Artifact | 关联任务和溯源记录 |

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
└── created_at
```

对于记忆和知识，快照应记录实际使用的条目 ID 和版本，而不是只记录检索查询文本。

---

# 8. Rust 工程模块设计

建议采用 Cargo Workspace 管理核心工程。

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
| Persona | get_persona、save_persona_draft、publish_persona |
| Chat | create_conversation、send_message |
| Knowledge | import_knowledge、search_knowledge |
| Memory | list_memories、create_memory |
| Studio | create_task、get_artifact |
| Task | pause_task、resume_task、cancel_task |
| Evolution | create_proposal、run_evaluation |
| Settings | get_provider_config、save_provider_config |
| Backup | create_backup、restore_backup |

## 9.2 Event 分类

长任务不能依赖一次 Command 同步返回结果。

建议通过事件通知：

```text
task-created
task-started
task-progress
task-step-completed
task-completed
task-failed
task-paused
task-cancelled

knowledge-import-progress
knowledge-index-completed

persona-draft-saved
persona-evaluation-completed
persona-release-published
```

事件只负责通知，SQLite 中的任务状态才是恢复依据。

---

# 10. UI 架构调整建议

原有八个页面继续保留，但需要从功能页面升级为统一数字人工作空间。

## 10.1 一级页面

```text
v-people
│
├── Home
├── Chat
├── Persona
├── Knowledge
├── Memory
├── Studio
├── Evolution
└── Settings
```

## 10.2 增加三个全局能力

### Digital Human Status

始终展示：

- 当前数字人。
- 当前人格版本。
- 实例运行状态。
- 模型连接状态。
- 知识索引状态。

### Active Context

当前任务展示：

- 使用的人格版本。
- 使用的知识范围。
- 使用的记忆。
- 使用的模型。
- 使用的 Skill。
- 隐私策略。

### Task Center

统一管理：

- 正在执行的任务。
- 等待任务。
- 已完成任务。
- 失败任务。
- 任务历史。
- 任务恢复。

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

SQLite 存储：

- 人格。
- 知识元数据。
- 记忆。
- 任务。
- 对话。
- 产物元数据。
- 反馈。
- 评测。
- 审计。

文件系统存储：

- 原始文档。
- 解析文件。
- 图片。
- 音频。
- 视频。
- 模型文件。
- 创作产物。

## 11.2 本地与远程推理边界

本地保存不代表推理一定在本地执行。

如果使用远程模型，必须明确：

- 发送哪些对话内容。
- 发送哪些人格上下文。
- 发送哪些知识片段。
- 是否发送记忆。
- 是否允许发送文件内容。

API Key 应优先使用操作系统安全存储，不应明文保存在普通配置文件中。

---

# 12. 核心技术风险与解决策略

| 风险 | 影响 | 解决策略 |
|---|---|---|
| 人格只是 Prompt | 人格不稳定 | Persona Contract + Runtime |
| 人格、知识、记忆混淆 | 数据污染 | 独立数据模型和写入策略 |
| 执行上下文变化 | 结果不可复现 | Task Context Snapshot |
| 反馈直接改人格 | 人格失控 | Feedback + Proposal + Evaluation |
| 多模态人格不一致 | 数字人身份分裂 | 共享人格 + Expression Adapter |
| Agent 任务无法恢复 | 数据丢失 | 持久化任务状态和步骤 |
| 知识来源丢失 | 无法验证事实 | Provenance |
| SQLite 和文件不一致 | 数据损坏 | 补偿机制和完整性检查 |
| 云端模型泄露上下文 | 隐私风险 | 最小化上下文和发送前确认 |
| 模型升级造成行为变化 | 表现不稳定 | 模型版本记录和回归评测 |

---

# 13. 实施路线

不建议一次性开发所有能力。

应该优先验证核心架构。

## P0：核心数据模型

实现：

- Persona Contract。
- Persona Release。
- Knowledge Item。
- Memory Item。
- Task。
- Task Context Snapshot。

验收：

能够完整定义一个数字人，并保存其人格版本和任务执行上下文。

## P1：Persona Runtime

实现：

- 人格加载。
- 人格版本解析。
- 人格约束生成。
- 人格上下文构建。
- 人格版本切换。

验收：

不同任务可以明确指定人格版本，并保持任务执行期间版本不变。

## P2：Knowledge Runtime + Memory Runtime

实现：

- 文件导入。
- 文档解析。
- FTS5。
- 知识检索。
- 来源追踪。
- 记忆提取。
- 记忆检索。
- 人工确认写入。

验收：

数字人能够在对话中使用知识和记忆，并明确区分两者。

## P3：Agent Runtime

实现：

- 对话。
- 创作任务。
- 工具调用。
- 任务状态机。
- 任务持久化。
- 任务恢复。
- 产物管理。

验收：

数字人能够完成一项多步骤任务，并在应用异常退出后恢复未完成任务。

## P4：Governance Runtime

实现：

- 反馈事件。
- 反馈分类。
- 变更提案。
- 评测集。
- 人格版本发布。
- 回滚。

验收：

用户修改数字人输出后，可以形成受控的人格改进流程。

## P5：多模态能力

实现：

- Text Adapter。
- TTS Adapter。
- Image Adapter。
- Video Adapter。

验收：

不同表达模态能够共享同一人格版本，并保留任务溯源信息。

## P6：产品化

实现：

- 安装包。
- 本地实例初始化。
- 配置管理。
- 备份恢复。
- 数据迁移。
- 日志和诊断。
- 升级机制。

验收：

用户能够安装、启动、使用、备份、恢复和升级完整软件。

---

# 14. 第一个端到端 POC

建议第一个技术里程碑不是开发完整聊天功能，而是完成一个能够证明核心架构成立的真实业务闭环。

## 14.1 POC 场景

使用 Growdu 数字人创作一篇 PostgreSQL 技术文章。

流程：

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

定义身份、性格、立场、表达风格和行为边界。

## 15.2 Persona Execution Context

回答：

**数字人执行任务时使用什么？**

统一组织人格、知识、记忆、任务目标、能力、权限和版本信息。

## 15.3 Persona Evolution

回答：

**数字人如何成长？**

通过反馈、变更提案、评测、审批、发布和回滚形成受控闭环。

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