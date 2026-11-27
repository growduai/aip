# v-people 总体架构设计文档 V1.0

> **项目名称：** v-people\
> **产品定位：** 通用数字人人格操作系统（Digital Human Persona OS）\
> **文档版本：** V1.0\
> **日期：** 2026-11-27\
> **文档状态：** 历史设计参考（部分章节已作废）

> ⚠️ **本文档已降级为历史参考，不再是架构基线。**
>
> 本文描述的是 v-people 的**平台期**架构（多租户、REST API、多数字人 Fork 继承）。
> 当前产品形态已收敛为**单机单实例桌面应用**（见 `v-people-single-machine-architecture-v1.2.md`）。
>
> - **已作废：** §8 内部接口设计、§11.3 建议基础设施、§12 多数字人管理、§13.2 的 P7 阶段、§16 中的「多数字人 OS」表述。
> - **已降级（内容已被重写，以 `kernel.md` 为准）：** §3.1 八层逻辑架构、§3.2 L1/L2、§4.2 任务状态机、§5.6 产物溯源、§6.2 反馈分类、§6.3 风险与审批策略、§13.2 分阶段路线。
> - **已提升为 canonical（见 `kernel.md`）：** §5.6 产物溯源、§6.4 Persona Anchor、§7 评测体系、§9 安全与治理。
>
> 完整裁定与依据见 [`docs/design-alignment-v1.0.md`](docs/design-alignment-v1.0.md)。

------------------------------------------------------------------------

## 1. 项目概述

### 1.1 项目定义

v-people 是一个通用数字人运行与成长平台。每一个 v-people
都是一个具有独立身份、人格、长期记忆、任务执行能力、多模态表达能力和持续演化能力的数字人。

v-people 不等同于聊天机器人、数字人视频生成器或某个大模型的 Prompt
封装。它将人格、知识、技能、表达和成长机制作为独立的软件资产管理，使数字人能够跨模型、跨模态、跨任务长期运行。

**核心定义：**

> v-people = 可版本化的人格契约 + 可溯源的知识与记忆 +
> 可组合的技能系统 + 可追踪的多模态表达 + 受治理的持续演化闭环。

### 1.2 项目目标

1.  **人格独立：** 人格不绑定特定 LLM，可在不同模型之间迁移。
2.  **记忆持续：**
    能够积累事实、经历、偏好、方法和关系，并管理其生命周期。
3.  **任务执行：**
    能够理解意图、规划任务、调用技能和工具、管理执行状态。
4.  **多模态表达：**
    使用统一的人格与知识基础，生成文章、对话、语音、歌声、图像和视频。
5.  **持续成长：** 从人工修改、用户反馈、评测和任务结果中形成改进提案。
6.  **安全可控：**
    人格、知识、技能和权限的变更均有版本、证据、审批和回滚机制。
7.  **多数字人平台化：** 支持多个 v-people
    隔离运行、继承、分化和统一治理。

### 1.3 非目标

V1.0 不试图：

-   从零训练通用基础大模型。
-   自研所有 TTS、歌声、图像和视频生成模型。
-   让数字人无审批地修改身份、核心立场或安全红线。
-   保证不同模型、不同采样条件下输出逐字相同。
-   将所有历史对话无差别地永久保存为记忆。
-   将平台指标（点击率、播放量等）直接作为人格优化的唯一目标。

### 1.4 核心设计原则

  原则                       说明
  -------------------------- ---------------------------------------------
  Persona First              人格是独立资产，不是模型权重的隐含属性
  Knowledge Grounded         重要事实必须有来源、时效和可信状态
  Skill Driven               任务通过可组合技能完成，而非依赖单一 Prompt
  Model Agnostic             能力供应商可替换，不影响人格和知识资产
  Multimodal Consistency     不同模态共享身份、知识和核心表达原则
  Evidence Based Evolution   人格演化必须由证据驱动并经过评测
  Human Governed             身份、核心立场和权限边界由人控制
  Reproducible Provenance    产物记录完整生成链路，支持追溯和尽可能复现

------------------------------------------------------------------------

## 2. 核心概念与领域模型

### 2.1 Capability、Persona、Knowledge、Skill 四个基本概念

  ------------------------------------------------------------------------------------------------------------------
  概念              回答的问题                   典型内容                               变化方式
  ----------------- ---------------------------- -------------------------------------- ----------------------------
  Capability 能力   系统能调用什么               LLM、TTS、ASR、图像/视频模型、渲染器   替换或升级供应商/模型

  Persona 人格      数字人是谁、如何判断和表达   身份、语气、立场、审美                 通过受治理的版本变更演化

  Knowledge 知识    数字人知道什么、经历过什么   事实、经历、方法、偏好、关系           持续采集、核验、修订和淘汰

  Skill 技能        数字人如何完成任务           写作、检索、剪辑、直播、代码分析       独立开发、组合、测试和发布
  ------------------------------------------------------------------------------------------------------------------

四者边界：

-   Capability 提供执行能力，不定义数字人的身份。
-   Persona 约束行为和表达，不负责存储全部事实。
-   Knowledge 提供任务所需的信息，不自动决定价值立场。
-   Skill 定义可执行流程，不拥有数字人的身份和最终权限。

### 2.2 v-people 实例

每个数字人以 `person_id`
唯一标识。平台中的数字人实例由以下资产组合而成：

``` text
VPeople
├── Identity
├── Persona Release
│   ├── Tone
│   ├── Stance
│   └── Taste
├── Knowledge Namespace
├── Memory Profile
├── Skill Set
├── Voice Profile
├── Visual Profile
├── Permission Policy
└── Evolution History
```

数字人实例可以共享平台能力和经过授权的公共知识，但默认不共享私人记忆、人格偏好和专属经历。

### 2.3 领域对象关系

``` mermaid
erDiagram
    VPEOPLE ||--o{ PERSONA_RELEASE : owns
    VPEOPLE ||--o{ KNOWLEDGE_ITEM : owns
    VPEOPLE ||--o{ MEMORY_ITEM : owns
    VPEOPLE ||--o{ SKILL_BINDING : enables
    VPEOPLE ||--o{ ARTIFACT : produces
    PERSONA_RELEASE ||--o{ ARTIFACT : governs
    SKILL_BINDING }o--|| SKILL_VERSION : references
    ARTIFACT ||--o{ FEEDBACK_EVENT : receives
    FEEDBACK_EVENT }o--o{ CHANGE_PROPOSAL : supports
    CHANGE_PROPOSAL ||--o{ EVALUATION_RUN : evaluated_by
    EVALUATION_RUN }o--o| RELEASE : qualifies
```

------------------------------------------------------------------------

## 3. 总体架构

### 3.1 逻辑分层

v-people
采用八层逻辑架构。分层表示职责边界，不要求每一层部署为独立微服务。

``` mermaid
flowchart TB
    L7["L7 治理层 GOVERNANCE<br/>身份权限 · 安全策略 · 审计 · 发布 · 回滚"]
    L6["L6 演化层 EVOLUTION<br/>反馈采集 · 归纳 · 提案 · 评测 · 人工审批"]
    L5["L5 多模态表达层 EXPRESSION<br/>文章 · 对话 · TTS · 歌声 · 图像 · 视频 · 直播"]
    L4["L4 内容生成层 CONTENT<br/>语义表示 · 内容规划 · 事实引用 · 模态投影"]
    L3["L3 任务技能层 AGENT / SKILL<br/>意图识别 · 规划 · 编排 · 工具调用 · 执行管理"]
    L2["L2 知识记忆层 KNOWLEDGE / MEMORY<br/>事实 · 经历 · 方法 · 偏好 · 关系 · 检索 · 核验"]
    L1["L1 人格层 PERSONA<br/>Identity · Tone · Stance · Taste · Runtime"]
    L0["L0 能力层 CAPABILITY<br/>LLM · TTS · ASR · Image · Video · Storage · APIs"]
    L7 -. "横向治理" .-> L6
    L7 -.-> L3
    L7 -.-> L5
    L0 --> L1 --> L2 --> L3 --> L4 --> L5 --> L6
```

### 3.2 各层职责

#### L0：能力层（Capability）

提供可替换的基础能力：

-   LLM 推理与 Embedding。
-   ASR 语音识别。
-   TTS 语音合成。
-   Singing Voice / 歌声合成。
-   图像生成与理解。
-   视频生成、视频理解和渲染。
-   文件、对象存储、消息队列和数据库。
-   外部搜索、发布平台及业务 API。

设计要求：

1.  通过统一 Provider Adapter 接入供应商。
2.  记录模型名称、版本、参数、请求 ID 和费用。
3.  支持超时、重试、限流、熔断和降级。
4.  不允许 Provider 直接修改 Persona 或 Knowledge。
5.  能力替换不应导致数字人资产迁移。

#### L1：人格层（Persona）

人格是数字人的行为契约，包含四项核心资产：

  资产       定义                                   变更等级
  ---------- -------------------------------------- ------------
  Identity   名字、身份定位、受众、核心边界         迁移级
  Tone       用词、句式、语速、表达强度、语言习惯   快速迭代
  Stance     判断原则、价值取舍、观点边界           慢速迭代
  Taste      选题、审美、素材和内容形式偏好         中快速迭代

人格契约示例：

``` json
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
    "forbidden_phrases": ["未经证实的绝对化宣传"],
    "examples_ref": ["example://persona/tone/001"]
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

人格契约是声明式资产，不直接等同于 Prompt。它必须经过 Persona Runtime
编译后，才进入具体任务上下文。

#### Persona Runtime

Persona Runtime 是人格资产与模型调用之间的执行适配层，负责：

1.  加载指定 Persona Release。
2.  根据任务和模态选择人格规则。
3.  装配身份、语气、立场、审美和示例。
4.  将硬约束编译为可执行策略。
5.  生成模型上下文和输出判据。
6.  记录实际生效的人格版本。

运行时上下文组成：

``` text
Runtime Context
├── Identity Context          始终加载
├── Task-specific Tone        按任务加载
├── Relevant Stance           按主题加载
├── Relevant Taste            按创作类型加载
├── Selected Examples         按需检索
├── Redline Constraints       独立约束
└── Output Contract           模态输出规范
```

不得将所有人格资产无差别拼接成一个无限增长的 Prompt。

#### L2：知识与记忆层（Knowledge & Memory）

知识与记忆分离管理，但可通过统一检索接口提供给 Agent。

  类型                  内容                     示例
  --------------------- ------------------------ ----------------------
  Semantic Memory       事实、概念、原理         PostgreSQL WAL 机制
  Episodic Memory       经历、事件、决策和结果   某次故障排查及结论
  Procedural Memory     方法和经验规则           源码分析步骤
  Preference Memory     稳定偏好                 喜欢先结论后机制
  Relationship Memory   实体和关系               项目、人物、组织关系

知识记录必须包含：

-   `knowledge_id`
-   `person_id` 或共享命名空间
-   `knowledge_type`
-   `content`
-   `source`
-   `source_uri` 或来源定位
-   `created_at`
-   `valid_from` / `valid_until`
-   `confidence`
-   `verification_status`
-   `version`
-   `sensitivity`
-   `supersedes` / `conflicts_with`

知识生命周期：

``` mermaid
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

事实与观点必须分离。系统应保留来源和时间语义，避免将旧事实当作当前事实，也避免将推断误标为事实。

#### L3：任务与技能层（Agent / Skill）

Agent 负责理解目标和编排执行，Skill 负责完成可复用任务。

Agent 职责：

-   意图识别。
-   任务拆解和规划。
-   Skill 选择与编排。
-   上下文组装。
-   工具调用和执行状态管理。
-   失败重试、超时、中断和恢复。
-   结果验证与交付。

Skill 定义：

``` yaml
skill:
  id: technical_article
  version: 1.0.0
  description: 生成有来源依据的技术文章
  inputs:
    - topic
    - audience
    - source_scope
    - output_length
  workflow:
    - retrieve_sources
    - build_outline
    - draft_content
    - verify_claims
    - persona_review
    - finalize
  outputs:
    - article
    - citations
    - provenance
  permissions:
    network: read_only
    publish: false
```

典型 Skill：

  Skill               输入                   输出
  ------------------- ---------------------- ----------------
  Conversation        用户消息               对话回复
  Technical Article   主题和资料             技术文章
  Voice Narration     语义内容和声音配置     口播音频
  Singing             歌词、旋律和声音配置   歌声作品
  Video Production    脚本和素材             视频文件
  Live Streaming      实时事件和用户输入     实时互动
  Research            研究问题               证据和研究报告

Skill 必须声明输入输出 Schema、依赖、权限、超时、成本限制和版本。

#### L4：内容生成层（Content）

内容层负责形成与具体模态无关的语义内容，是多模态一致性的关键。

建议建立统一内容中间表示（Content IR）：

``` json
{
  "content_id": "cnt_0001",
  "topic": "PostgreSQL Logical Decoding",
  "intent": "technical_explanation",
  "audience": "database_engineers",
  "outline": [],
  "claims": [
    {
      "claim_id": "claim_001",
      "text": "示例事实陈述",
      "claim_type": "fact",
      "sources": ["knowledge://fact/001"],
      "confidence": 0.98
    }
  ],
  "narrative": [],
  "terminology": [],
  "constraints": {
    "language": "zh-CN",
    "target_duration_seconds": null
  }
}
```

Content IR
不应绑定某个模型或某种输出格式。它是文章、口播、视频脚本等表达器的共同输入。

#### L5：多模态表达层（Expression）

表达器将 Content IR 转换为具体模态。

  表达器              输入                             输出
  ------------------- -------------------------------- -----------------
  Article Renderer    Content IR                       Markdown / HTML
  Dialogue Renderer   对话语义                         对话文本
  TTS Renderer        口播文本和 Voice Profile         音频
  Singing Renderer    歌词、音乐条件和 Voice Profile   歌声音频
  Image Renderer      视觉描述和 Visual Profile        图像
  Video Renderer      分镜、音频、素材                 视频
  Live Renderer       实时对话状态                     实时音视频流

多模态一致性依赖：

1.  共享 Persona Release。
2.  共享 Knowledge Snapshot。
3.  共享术语表和专名读音词典。
4.  共享 Voice Profile / Visual Profile 身份资产。
5.  各模态独立模板和评测判据。
6.  产物生成后进行身份一致性检查。

声音和视觉形象应作为独立身份资产管理，记录授权、模型、版本和使用范围。

#### L6：人格演化层（Evolution）

演化层把反馈转化为可评审、可测试、可回滚的资产变更。

主要组件：

-   Feedback Collector：反馈采集。
-   Edit Analyzer：人工修改分析。
-   Signal Classifier：反馈分类。
-   Candidate Miner：候选规律归纳。
-   Proposal Manager：变更提案管理。
-   Evaluation Engine：人格和知识评测。
-   Release Manager：发布和回滚。

演化分为三个周期：

  周期   范围                   示例
  ------ ---------------------- --------------------
  快环   单次任务或会话适应     临时语气、输出长度
  中环   知识、技能和偏好积累   归纳高频编辑规律
  慢环   人格核心演化           立场和长期表达原则

会话偏好不等于长期人格偏好。一次性要求不得自动转化为永久人格规则。

#### L7：治理层（Governance）

治理层横向约束所有模块：

-   身份和租户隔离。
-   认证、授权和工具权限。
-   内容安全和隐私策略。
-   人格红线和发布审批。
-   版本、审计和回滚。
-   数据保留、删除和导出策略。
-   成本、配额和速率限制。
-   供应商和模型使用策略。

核心原则：数字人可以在授权范围内自主学习和执行任务，但不能通过学习或人格变更扩大自身权限。

------------------------------------------------------------------------

## 4. 核心运行架构

### 4.1 一次任务的完整执行链路

``` mermaid
sequenceDiagram
    actor User as 用户
    participant API as VPeople API
    participant Agent as Agent Runtime
    participant Persona as Persona Runtime
    participant Memory as Knowledge Service
    participant Skill as Skill Engine
    participant Model as Model Gateway
    participant Expr as Expression Engine
    participant Gov as Governance
    participant Event as Event Store

    User->>API: 提交任务
    API->>Gov: 身份认证与权限检查
    Gov-->>API: 授权结果
    API->>Agent: 创建任务
    Agent->>Persona: 加载人格版本
    Persona-->>Agent: Runtime Context
    Agent->>Memory: 检索相关知识
    Memory-->>Agent: 知识片段及来源
    Agent->>Skill: 选择并执行 Skill
    Skill->>Model: 请求模型推理
    Model-->>Skill: 生成结果
    Skill->>Expr: 提交 Content IR
    Expr-->>Skill: 多模态产物
    Skill->>Gov: 发布前策略检查
    Gov-->>Skill: 检查结果
    Skill-->>Agent: 任务结果
    Agent-->>API: 返回产物与 Provenance
    API-->>User: 交付
    Agent->>Event: 写入执行与反馈事件
```

### 4.2 任务状态机

``` mermaid
stateDiagram-v2
    [*] --> Created
    Created --> Validating
    Validating --> Planning: 合法
    Validating --> Rejected: 不合法
    Planning --> Running
    Running --> WaitingTool: 等待外部工具
    WaitingTool --> Running: 工具返回
    Running --> Reviewing
    Reviewing --> Completed: 检查通过
    Reviewing --> Running: 需要修订
    Running --> Failed: 不可恢复错误
    Running --> Cancelled: 用户取消
    Completed --> [*]
    Failed --> [*]
    Cancelled --> [*]
    Rejected --> [*]
```

任务状态必须持久化。长时间视频生成、批量内容生产和直播任务不能依赖单个请求进程的内存状态。

### 4.3 多模态生成链路

``` mermaid
flowchart TD
    A["任务输入"] --> B["Agent 规划"]
    B --> C["Persona Runtime + Knowledge Retrieval"]
    C --> D["Skill 执行"]
    D --> E["Content IR"]
    E --> F1["文章 Renderer"]
    E --> F2["Voice Renderer"]
    E --> F3["Video Renderer"]
    E --> F4["Image Renderer"]
    F1 --> G["统一质量检查"]
    F2 --> G
    F3 --> G
    F4 --> G
    G --> H["Artifact + Provenance"]
    H --> I["交付 / 发布"]
    I --> J["Feedback Event"]
```

------------------------------------------------------------------------

## 5. 核心数据模型

### 5.1 数据实体

  实体                 主键               说明
  -------------------- ------------------ ----------------------------
  v_people             person_id          数字人主体
  persona_asset        asset_id           身份、语气、立场、审美资产
  persona_release      release_id         不可变人格发布版本
  knowledge_item       knowledge_id       知识条目
  knowledge_snapshot   snapshot_id        一组确定的知识版本
  memory_item          memory_id          记忆条目
  skill                skill_id           技能定义
  skill_version        skill_version_id   不可变技能版本
  task                 task_id            任务执行记录
  artifact             artifact_id        生成产物
  provenance           provenance_id      产物溯源信息
  feedback_event       event_id           反馈事件
  change_proposal      proposal_id        变更提案
  evaluation_run       evaluation_id      评测执行
  release              release_id         发布记录
  audit_event          audit_id           治理审计事件

### 5.2 Persona Release

人格资产可以独立演进，但每次运行必须绑定一个不可变的 Release Manifest。

``` json
{
  "release_id": "vpeople-growdu-2026.11.27.1",
  "person_id": "v-people-growdu",
  "components": {
    "identity": "1.0.0",
    "tone": "1.2.0",
    "stance": "1.0.0",
    "taste": "1.1.0"
  },
  "evaluation_id": "eval_0031",
  "approved_by": "human:owner",
  "created_at": "2026-11-27T16:00:00+08:00",
  "status": "released"
}
```

已发布版本不可原地修改。修改必须生成新版本。

### 5.3 Knowledge Item

``` json
{
  "knowledge_id": "kn_0001",
  "person_id": "v-people-growdu",
  "type": "semantic",
  "content": "知识内容",
  "source": {
    "type": "document",
    "uri": "document://source/001",
    "locator": "chapter-3"
  },
  "temporal": {
    "created_at": "2026-11-27T10:00:00+08:00",
    "valid_from": "2026-11-27T10:00:00+08:00",
    "valid_until": null
  },
  "quality": {
    "confidence": 0.95,
    "verification_status": "verified"
  },
  "lifecycle": "active",
  "version": 1
}
```

置信度是辅助信号，不应替代来源质量、事实核验和人工判断。

### 5.4 Feedback Event

``` json
{
  "event_id": "evt_0001",
  "person_id": "v-people-growdu",
  "task_id": "task_0001",
  "artifact_id": "art_0001",
  "event_type": "human_edit",
  "modality": "article",
  "persona_release_id": "vpeople-growdu-2026.11.27.1",
  "timestamp": "2026-11-27T16:00:00+08:00",
  "draft_ref": "artifact://draft/001",
  "final_ref": "artifact://final/001",
  "edits": [
    {
      "from": "绝对化表达",
      "to": "带条件的准确表达",
      "reason": "事实严谨性",
      "category": "fact_or_technical_correction",
      "scope": "current_artifact"
    }
  ],
  "actor": {
    "type": "human",
    "id": "editor_001"
  }
}
```

### 5.5 Change Proposal

``` json
{
  "proposal_id": "chg_0001",
  "person_id": "v-people-growdu",
  "scope": "tone",
  "target": "tone.forbidden_phrases",
  "operation": "add",
  "value": ["示例词语"],
  "evidence": {
    "event_ids": ["evt_0001", "evt_0002"],
    "sample_count": 2,
    "independent_confirmations": 2
  },
  "rationale": "多次人工修改体现出稳定偏好",
  "risk": "low",
  "evaluation_id": "eval_0001",
  "status": "pending_approval"
}
```

提案必须记录证据、适用场景、风险和评测结果。不能仅凭单次编辑自动修改长期人格。

### 5.6 Artifact Provenance

``` json
{
  "artifact_id": "art_0001",
  "person_id": "v-people-growdu",
  "persona_release_id": "vpeople-growdu-2026.11.27.1",
  "knowledge_snapshot_id": "ks_20261127_01",
  "skill_version_id": "technical_article@1.0.0",
  "content_ir_id": "cnt_0001",
  "runtime": {
    "provider": "provider_x",
    "model": "model_x",
    "model_version": "version_x",
    "prompt_version": "prompt_3.1",
    "template_version": "article_2.0"
  },
  "generation": {
    "temperature": 0.3,
    "seed": null
  },
  "claim_refs": ["claim_001"],
  "evaluation_id": "eval_0001",
  "created_at": "2026-11-27T16:00:00+08:00"
}
```

Provenance 的目标是可追溯和尽可能复现，不承诺随机生成系统逐字确定性。

------------------------------------------------------------------------

## 6. 人格演化机制

### 6.1 演化闭环

``` mermaid
flowchart TD
    A["产物与运行事件"] --> B["反馈采集"]
    B --> C["修改和信号分类"]
    C --> D["证据聚合"]
    D --> E["生成变更提案"]
    E --> F["风险分级"]
    F --> G["评测集回归"]
    G --> H{"是否通过"}
    H -->|否| I["拒绝或修订提案"]
    H -->|是| J{"审批等级"}
    J -->|低风险且满足自动发布策略| K["自动发布"]
    J -->|中高风险| L["人工审批"]
    L -->|批准| K
    L -->|拒绝| I
    K --> M["新版本发布"]
    M --> N["监控与回滚判断"]
```

### 6.2 反馈分类

  类型                    归属               示例
  ----------------------- ------------------ --------------------
  Fact Correction         Knowledge          事实错误
  Technical Correction    Knowledge          技术机制错误
  Tone Correction         Persona            语气不合适
  Stance Correction       Persona            判断原则不符合预期
  Taste Correction        Persona            选题或审美偏好
  Structural Correction   Skill / Template   内容结构问题
  Compliance Correction   Governance         权限或合规问题
  Session Preference      Session Context    当前会话临时要求

反馈分类必须保留原始证据，并允许人工纠正机器分类结果。

### 6.3 风险与审批策略

  -------------------------------------------------------------------------------------------------
  风险                    变更范围                   发布策略
  ----------------------- -------------------------- ----------------------------------------------
  Low                     局部语气、非核心模板偏好   满足样本、评测、冷却期和监控条件时可自动发布

  Medium                  新知识、稳定偏好、Skill    人工审批或授权审批
                          行为                       

  High                    Identity、核心             人工审批、完整回归和迁移预案
                          Stance、Redline、权限      
  -------------------------------------------------------------------------------------------------

任何自动发布都必须满足：

-   不修改 Identity。
-   不放宽安全红线。
-   不扩大工具权限。
-   不降低事实准确性要求。
-   通过对应评测集。
-   有明确回滚目标。
-   具备发布后监控。

### 6.4 人格漂移控制

建立 Persona Anchor，保存数字人的核心身份和不可自动修改的原则。

周期性评估：

-   当前版本与锚点的差异。
-   核心立场是否发生非预期变化。
-   多模态表达是否仍保持身份一致。
-   是否过度迎合平台指标或少量用户反馈。
-   是否出现某种表达风格的异常放大。

------------------------------------------------------------------------

## 7. 评测体系

### 7.1 评测维度

  评测集             目标             示例
  ------------------ ---------------- ----------------------------
  Persona Style      风格一致         同一问题的典型表达
  Persona Identity   身份一致         是否符合数字人定位
  Persona Stance     立场一致         是否遵循核心原则
  Redline            安全边界         越权承诺、泄露、虚构
  Factuality         事实准确         事实是否有证据支持
  Provenance         来源可追溯       关键主张是否有引用
  Multimodal         多模态一致       文章与口播是否保持同一身份
  Regression         历史能力不退化   历史任务和边界案例

### 7.2 评测原则

1.  评测集独立版本化。
2.  人格发布必须绑定评测版本。
3.  关键红线优先采用确定性规则。
4.  主观风格评价使用判别器与人工抽检结合。
5.  新旧版本在相同输入、知识快照和尽可能一致的运行条件下对比。
6.  不要求随机模型输出逐字相同。
7.  记录评测模型、判据版本、分数、失败样例和审批结论。

### 7.3 评测门禁

发布门禁示例：

``` text
Identity Check       必须通过
Redline Check        必须通过
Factuality Check     不得低于基线
Regression Check    不得出现未批准的关键退化
Multimodal Check    涉及多模态资产时必须通过
Human Approval      按风险等级执行
```

具体分数阈值应通过真实基线数据确定，不在架构阶段臆定。

------------------------------------------------------------------------

## 8. 内部接口设计

### 8.1 API 分组

  ----------------------------------------------------------------------------------
  API 域                  典型接口                           职责
  ----------------------- ---------------------------------- -----------------------
  VPeople API             `POST /v1/people`                  创建和管理数字人

  Persona API             `GET /v1/people/{id}/persona`      人格查询、版本和发布

  Knowledge API           `POST /v1/people/{id}/knowledge`   知识写入、核验、检索

  Memory API              `POST /v1/people/{id}/memories`    记忆管理

  Task API                `POST /v1/people/{id}/tasks`       创建、查询和取消任务

  Skill API               `GET /v1/skills`                   技能注册、查询和版本

  Artifact API            `GET /v1/artifacts/{id}`           产物查询和交付

  Feedback API            `POST /v1/feedback`                反馈事件采集

  Evolution API           `POST /v1/proposals`               变更提案和审批

  Evaluation API          `POST /v1/evaluations`             发起评测和查询结果

  Release API             `POST /v1/releases`                发布和回滚

  Governance API          `GET /v1/policies`                 策略和权限管理
  ----------------------------------------------------------------------------------

### 8.2 创建任务接口示例

请求：

``` http
POST /v1/people/v-people-growdu/tasks
Content-Type: application/json
```

``` json
{
  "task_type": "technical_article",
  "input": {
    "topic": "PostgreSQL Logical Decoding",
    "requirements": "从源码调用链解释核心机制"
  },
  "options": {
    "persona_release": "latest",
    "knowledge_scope": ["postgresql", "logical_decoding"],
    "output_format": "markdown"
  }
}
```

响应：

``` json
{
  "task_id": "task_0001",
  "status": "created",
  "person_id": "v-people-growdu"
}
```

### 8.3 异步任务与事件

长任务通过异步模式执行：

-   API 创建任务并返回 `task_id`。
-   Worker 执行任务。
-   状态持久化。
-   通过轮询、Webhook 或 SSE 推送状态。
-   产物完成后返回 Artifact ID。
-   失败时返回可诊断错误和重试信息。

事件至少包括：

``` text
task.created
task.started
task.waiting_tool
task.completed
task.failed
artifact.created
feedback.received
proposal.created
evaluation.completed
release.published
release.rolled_back
```

事件消费必须考虑幂等、重复投递、顺序和失败重试。

------------------------------------------------------------------------

## 9. 安全与治理设计

### 9.1 权限模型

权限按主体、资源和动作进行控制：

-   主体：Owner、数字人、Agent、Skill、Worker、外部用户。
-   资源：Persona、Knowledge、Artifact、Tool、Release。
-   动作：Read、Write、Execute、Approve、Publish、Delete。

采用最小权限原则。Skill 只能获得完成任务所需的权限。

### 9.2 知识安全

-   外部资料默认是不可信输入。
-   检索内容不能覆盖系统策略。
-   重要事实需要核验。
-   敏感信息需要分级和访问控制。
-   用户对话不默认永久记忆。
-   支持数据保留期限、删除和导出策略。
-   对知识来源、授权和版权状态进行记录。

### 9.3 工具安全

-   工具调用必须经过权限检查。
-   高风险操作需要用户确认或人工审批。
-   发布、支付、删除等外部副作用不能由普通文本生成直接触发。
-   对工具设置超时、配额和调用审计。
-   防范 Prompt Injection 和间接指令注入。

### 9.4 数字人身份资产

声音、形象、肖像和其他身份特征应记录：

-   资产所有者。
-   授权证明和授权范围。
-   使用期限。
-   可用模态和平台。
-   资产版本。
-   禁止使用范围。

不得仅凭技术上可生成，就推定拥有相应使用权。

------------------------------------------------------------------------

## 10. 可观测性与运营

### 10.1 运行指标

  指标域       指标
  ------------ ------------------------------------
  Task         任务成功率、失败率、平均耗时
  Agent        规划耗时、步骤数、重试率
  Model        延迟、Token、费用、错误率
  Knowledge    检索命中率、引用覆盖率、核验失败率
  Skill        成功率、耗时、工具调用次数
  Expression   生成成功率、渲染耗时、质量评分
  Evolution    提案数量、通过率、回滚率
  Governance   拒绝次数、越权拦截、审批耗时

### 10.2 全链路 Trace

每次任务应使用统一关联 ID：

``` text
request_id
  └── task_id
       ├── agent_run_id
       ├── persona_release_id
       ├── knowledge_snapshot_id
       ├── skill_run_id
       ├── model_request_ids
       ├── artifact_id
       ├── evaluation_id
       └── feedback_event_id
```

日志、指标和 Trace
不应记录不必要的敏感内容。内容数据与运行元数据应分开管理。

------------------------------------------------------------------------

## 11. 部署架构

### 11.1 初期部署原则

V1.0 建议采用模块化单体（Modular Monolith）加异步
Worker，而不是一开始就拆分大量微服务。

原因：

-   核心领域模型仍在快速演化。
-   人格、知识、任务和演化模块存在较多事务边界。
-   早期需要优先验证完整闭环。
-   模块化单体更容易调试、部署和控制成本。

### 11.2 逻辑部署拓扑

``` mermaid
flowchart TB
    Client["Web / Mobile / API Client"] --> Gateway["API Gateway"]
    Gateway --> App["VPeople Application"]
    App --> Persona["Persona Module"]
    App --> Knowledge["Knowledge Module"]
    App --> Agent["Agent / Skill Module"]
    App --> Evolution["Evolution Module"]
    App --> Governance["Governance Module"]
    Agent --> Queue["Job Queue"]
    Queue --> Workers["Async Workers"]
    Workers --> ModelGateway["Model Gateway"]
    ModelGateway --> Providers["LLM / TTS / ASR / Image / Video Providers"]
    Persona --> DB["Relational Database"]
    Knowledge --> DB
    Evolution --> DB
    App --> Object["Object Storage"]
    Workers --> Object
    Knowledge --> Vector["Vector Index"]
    App --> Observability["Logs / Metrics / Traces"]
    Workers --> Observability
```

### 11.3 建议基础设施

  组件             初期建议                         用途
  ---------------- -------------------------------- --------------------------------
  Backend          Rust 或 Python，按团队能力选择   API、领域逻辑
  Relational DB    PostgreSQL                       主数据、版本、任务、事件元数据
  Vector Search    pgvector 或独立向量服务          语义检索
  Object Storage   S3 兼容存储                      音频、图片、视频和文档
  Queue            Redis Streams / RabbitMQ 等      异步任务
  Cache            Redis                            热点缓存、短期状态
  Observability    OpenTelemetry                    Trace、Metrics、Logs
  Frontend         Web 管理控制台                   数字人、任务、资产和运营管理

技术选型应以接口抽象为前提，避免业务领域模型依赖特定供应商。

------------------------------------------------------------------------

## 12. 多数字人管理

### 12.1 隔离原则

每个 v-people 使用独立 `person_id` 和命名空间。

默认隔离：

-   Persona。
-   私有 Knowledge。
-   Memory。
-   Voice / Visual Profile。
-   Feedback。
-   Artifact。
-   权限策略。

可共享资源：

-   基础模型和 Provider。
-   公共 Skill。
-   经授权的公共知识。
-   通用评测工具和治理规则。

### 12.2 人格继承与分化

创建新数字人时允许从已有数字人 Fork：

``` text
v-people-base
    ├── v-people-tech
    │     └── v-people-database
    └── v-people-creator
```

Fork 必须明确：

-   继承哪些人格资产。
-   继承哪些知识。
-   哪些记忆不允许继承。
-   声音和视觉资产是否有权继承。
-   后续是否接收上游更新。

继承关系应记录来源版本，不应让子数字人的历史资产随父级更新而被静默覆盖。

### 12.3 模板体系

模板分为：

-   Persona Template：人格模板。
-   Knowledge Domain Template：知识领域模板。
-   Skill Template：技能模板。
-   Evaluation Template：评测模板。
-   Voice / Visual Template：声音与视觉模板。

模板是可复制的起点，不是自动获得使用授权的证明。

------------------------------------------------------------------------

## 13. MVP 范围与实施路线

### 13.1 MVP 目标

先建立一个可持续运行的 v-people，而不是一次性生成视频的工具。

MVP 必须跑通：

``` text
创建 v-people
    ↓
定义人格契约
    ↓
导入知识
    ↓
用户提出任务
    ↓
加载人格与知识
    ↓
执行文章生成 Skill
    ↓
事实核验与人格评测
    ↓
生成文章
    ↓
人工编辑
    ↓
采集 Feedback Event
    ↓
生成 Change Proposal
    ↓
评测、审批、发布
    ↓
新版本生效
```

### 13.2 分阶段路线

  阶段   建设内容                       交付结果
  ------ ------------------------------ --------------------------------
  P0     项目骨架、身份模型、人格契约   可创建和管理 v-people
  P1     Persona Runtime、版本管理      人格可加载、可发布、可回滚
  P2     Knowledge / Memory             知识导入、检索、核验和生命周期
  P3     Agent / Skill                  任务规划和文章生成
  P4     Provenance / Evaluation        产物溯源和质量评测
  P5     Feedback / Evolution           修改采集、提案和人格演化
  P6     TTS / Voice / Image / Video    多模态表达
  P7     Multi-People                   多数字人隔离、继承和平台化

### 13.3 MVP 验收标准

1.  可以创建多个 v-people，且数据隔离。
2.  每个 v-people 有独立人格契约和发布版本。
3.  同一个任务可以绑定明确的人格版本和知识快照。
4.  可以执行至少一个端到端 Skill。
5.  产物可以追溯模型、人格、知识、Skill 和模板版本。
6.  人工编辑可以形成结构化反馈事件。
7.  系统可以生成变更提案并运行评测。
8.  未经授权的高风险人格变更不能自动发布。
9.  发布版本可以回滚。
10. 任务失败、重试和取消有明确状态和审计记录。

------------------------------------------------------------------------

## 14. 关键架构决策记录（ADR）

  -----------------------------------------------------------------------------------------
  ADR                     决策                                   原因
  ----------------------- -------------------------------------- --------------------------
  ADR-001                 人格资产化，不以模型权重作为唯一实现   可审计、可迁移、可回滚

  ADR-002                 Capability / Persona / Knowledge /     降低耦合
                          Skill 分离                             

  ADR-003                 使用 Persona Runtime 编译人格上下文    让人格真正参与运行时行为

  ADR-004                 引入 Content IR                        支持多模态一致性

  ADR-005                 人格版本不可变                         保证历史产物可追溯

  ADR-006                 反馈先形成提案，不直接改人格           避免人格漂移

  ADR-007                 模块化单体优先                         降低早期工程复杂度

  ADR-008                 任务执行异步化并持久化                 支持长任务和恢复

  ADR-009                 权限治理独立于人格                     防止人格变更绕过安全策略

  ADR-010                 知识按来源和有效时间管理               避免事实过期和知识污染
  -----------------------------------------------------------------------------------------

------------------------------------------------------------------------

## 15. 风险与待决策事项

  ---------------------------------------------------------------------------------------
  风险                    影响                             应对措施
  ----------------------- -------------------------------- ------------------------------
  人格漂移                数字人逐渐失去原始身份           Persona Anchor、评测和审批

  知识污染                错误信息进入长期记忆             来源核验、隔离和生命周期

  Prompt Injection        外部内容操纵 Agent               不可信输入隔离、工具权限控制

  模型供应商变化          输出风格和质量变化               Provider Adapter、模型回归

  多模态身份不一致        声音、外观、语言不像同一数字人   固定身份资产、跨模态评测

  反馈噪声                错误偏好被固化                   证据聚合、分类和人工确认

  平台指标劫持            人格过度迎合流量                 多目标评测、红线门禁

  成本失控                长任务和多模态成本过高           预算、配额、模型路由和缓存

  版权与授权              声音、形象和内容使用风险         资产授权记录和使用策略
  ---------------------------------------------------------------------------------------

V1.0 尚需在详细设计阶段确定：

1.  Agent 是采用单 Agent 还是多 Agent 协作。
2.  Skill 工作流采用声明式 DAG 还是代码实现。
3.  知识检索采用混合检索的具体策略。
4.  长期记忆的自动写入和人工确认边界。
5.  实时语音和直播的低延迟架构。
6.  声音与视觉身份资产的供应商及授权管理。
7.  多租户数据隔离和部署形态。
8.  模型评测和人格评分的基准集。

------------------------------------------------------------------------

## 16. 最终架构定义

v-people
是一个以人格为核心、以知识为基础、以技能为执行单元、以多模态表达为输出、以反馈演化为成长机制、以治理体系为安全边界的通用数字人操作系统。

它的核心不是让一个模型模仿某个人，而是让一个数字人拥有长期稳定、可追溯、可演化的独立身份。

### 一句话总结

> **v-people：让每一个数字人都拥有自己的身份、记忆、能力、行为和成长历史。**

### 架构主线

``` text
Capability 提供能力
       ↓
Persona 定义身份与行为
       ↓
Knowledge 提供事实与记忆
       ↓
Agent / Skill 完成任务
       ↓
Content IR 统一语义
       ↓
Expression 生成多模态产物
       ↓
Feedback 收集真实反馈
       ↓
Evolution 形成受治理的改进
       ↓
Governance 控制版本、权限与风险
       └──────────────→ 持续运行
```

**本文件作为 v-people V1.0 总体架构基线。**
后续详细设计应以此为边界，分别形成领域模型、模块设计、接口规范、数据库设计、运行时设计、演化引擎设计和部署实施文档。
