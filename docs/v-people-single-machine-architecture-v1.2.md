# v-people 单机应用总体架构设计 V1.2

> **产品名称：** v-people  
> **产品形态：** 单机桌面应用（Single-user Desktop Application）  
> **核心部署模型：** 一个应用实例对应一个 v-people  
> **数据策略：** 默认全部持久化在本机，SQLite + 本地文件系统  
> **文档版本：** V1.2  
> **状态：** 产品与架构约束基线

---

## 0. 文档定位

本文档规定 **产品边界与技术基线**：产品是什么、跑在哪、数据存在哪、首发交付什么。

它**不**定义领域语义——人格模型、运行时职责、状态机、数据表字段以 `docs/kernel.md` 为准；界面与交互以 `docs/ui.md` 为准。

| 文档 | 地位 |
|---|---|
| `docs/design-alignment-v1.0.md` | 裁定记录（改了什么、为什么） |
| `docs/kernel.md` | **领域模型与运行时的事实来源** |
| `docs/ui.md` | **界面与交互的事实来源** |
| 本文（V1.2） | **产品边界与技术基线的约束来源** |

冲突时按 `docs/kernel.md` > `docs/ui.md` > 本文 的顺序消解；本文与二者冲突时，以二者为准并回写本文。

**本次 V1.2 修订要点：** 一级导航由 10 页收敛为 8 页；核心表由 24 张扩充为 36 张；实施阶段与 `docs/kernel.md` §13 对齐；明确本文档不承担领域定义职责。

**目标平台的修订：** 首发平台由 macOS 改为 **Windows 与 Linux**（见 §13）。
macOS 的安装包要签名与公证，证书放不进仓库；Windows 与 Linux 的安装包
不签名也能装，把交付压在那条路上等于把交付押在本轮做不了的事上。

---

## 1. 产品定义

v-people 是一个可在个人电脑独立安装和运行的数字人应用。用户通过桌面界面创建、使用和培养一个数字人。每个应用实例只承载一个 v-people，拥有独立的人格、知识、记忆、技能配置、声音/视觉资产、任务记录和生成产物。

**一个实例 = 一个 v-people = 一份本地数据目录。**

本产品不是 SaaS 平台，不要求中心服务器、账号系统、远程数据库、微服务集群或多租户管理。多个数字人通过安装多个实例或创建多个独立数据目录实现隔离。

### 1.1 产品目标

用户能够：

1. 定义数字人的身份、语气、立场和审美。
2. 与数字人持续对话，并保留经筛选的长期记忆。
3. 导入文档、网页资料和本地文件，建立可检索的知识库。
4. 使用技能完成研究、写作、口播脚本、语音和视频等任务。
5. 将生成结果保存到本地，并追溯人格版本、知识来源和模型信息。
6. 对产物进行编辑和评价，让系统提出人格、知识或技能改进建议。
7. 审核、发布、回滚人格版本。
8. 备份、恢复和迁移整个 v-people。

### 1.2 非目标

V1 不建设：

- SaaS 多租户平台和中心化用户管理。
- 分布式微服务和 Kubernetes 部署。
- 自研通用大模型、TTS、图像或视频基础模型。
- 无审批地自动修改身份、核心立场、安全边界。
- 默认将所有聊天内容自动写入长期记忆。
- 默认把用户的本地资料上传到云端。

### 1.3 本文档范围内的边界裁定

| 事项 | 裁定 | 依据 |
|---|---|---|
| 多租户 / 平台化 | **不建设** | §1、§1.2 |
| 多数字人继承与分化 | **不建设** | 单实例模型，见 §5.2 |
| HTTP / REST 接口面 | **不建设**，仅 Tauri Command / Event | `docs/kernel.md` §9 |
| 直播的实时音视频架构 | **V1 不承诺**，仅保留 Studio 入口 | `docs/design-alignment-v1.0.md` G-03 |
| Content IR | **P5 引入**，P0–P4 单模态先行 | `docs/kernel.md` §2.10 |

---

## 2. 核心产品交付物

最终交付应是一个可安装、可启动、可操作、可升级、可备份的桌面软件，而不是一组脚本或只有架构图的技术方案。

| 交付物 | 具体内容 | 验收方式 |
|---|---|---|
| 桌面安装包 | Windows（NSIS `.exe`）与 Linux（`.deb`）安装包；macOS 不在本轮范围 | 安装、启动、卸载正常 |
| v-people 桌面应用 | 聊天、人格、知识、技能、产物、成长和设置界面 | 可独立完成核心工作流 |
| 本地运行核心 | Persona Runtime、Agent Runtime、Skill Engine、任务调度 | 断网时基础管理和本地数据访问可用 |
| SQLite 数据库 | 结构化数据、版本、任务、事件、元数据 | 数据库可迁移、可备份、可恢复 |
| 本地资产目录 | 文档、图片、音频、视频、模型缓存和产物 | 文件可定位、可导出 |
| AI Provider 适配器 | LLM、Embedding、ASR、TTS、图像/视频服务适配 | 可配置、可替换、可诊断 |
| 初始技能包 | 对话、资料整理、技术研究、文章写作等 | 每个技能有输入输出和测试 |
| 默认人格模板 | 可直接创建首个 v-people 的模板 | 创建后可编辑和发布 |
| 导入/导出与备份 | 完整数据包、恢复和迁移工具 | 在另一台机器恢复成功 |
| 用户文档 | 安装、配置、使用、隐私、备份、故障排查（`docs/user-guide.md`） | 用户可独立完成操作 |
| 测试与发布材料 | 自动化测试、版本说明、校验和 | 发布包可验证 |

---

## 3. 产品信息架构与界面

桌面应用采用左侧主导航、中央工作区、右侧上下文面板的布局。界面细节以 `docs/ui.md` 为准，本节只规定信息架构边界。

### 3.1 一级导航（8 页）

其中 1 个主界面 + 1 个会话视图 + 6 个详情页。

| 页面 | 主要功能 |
|---|---|
| 主界面 Main | 枢纽：派活、提问、批提案；左栏技能与历史，右栏详情面板 |
| 对话 Chat | 与 v-people 对话、连续会话、引用知识 |
| 人格 Persona | 身份、语气、立场、审美、示例、版本管理 |
| 知识 Knowledge | 导入、分类、检索、来源核验、知识状态 |
| 记忆 Memory | 经历、偏好、方法记忆；查看、确认、修订和删除 |
| 创作工坊 Studio | 文章、脚本、语音、图像、视频任务；我的作品 |
| 进化 Evolution | 反馈、修改差异、变更提案、评测、发布和回滚 |
| 设置 Settings | 模型供应商、本地路径、隐私、技能、备份、日志和更新 |

**技能与作品不设独立页面：**

| 能力 | 落点 |
|---|---|
| 技能 Skills | 创作工坊能力卡片 + 设置页「技能管理」分组 |
| 作品 Artifacts | 创作工坊「我的作品」区块 + 顶栏全局作品抽屉 |

### 3.2 核心页面说明

**主界面：** 显示当前 v-people 名称、人格版本、知识库规模、最近活动和任务状态；左栏是「它会什么」（技能）与「历史」，右栏是详情面板（只读快照 + 去编辑）。

**人格页：** 人格四项资产（身份 `identity` / 语气 `tone` / 立场 `stance` / 审美与能力偏好 `taste`）分开编辑，每项独立版本化。编辑中的草稿不直接影响正在运行的已发布版本。用户可以比较版本差异、运行评测并发布。

**知识页：** 支持文件拖入、目录导入、元数据查看、全文检索、来源定位、重复检测和知识状态管理。

**对话页：** 支持普通聊天、基于知识库回答、将对话内容提议为记忆、查看回答引用来源。

**创作页：** 以任务形式生成文章、脚本、音频或视频。长任务显示进度、日志、取消和重试入口。

**成长页：** 展示人工编辑 diff、用户评价、自动判据和候选变更。所有长期人格变更先形成提案。

---

## 4. 单机总体架构

### 4.1 架构图

```mermaid
flowchart TB
    UI["Desktop UI<br/>Chat / Persona / Knowledge / Studio"]
    APP["Application Core<br/>本地应用服务"]
    AGENT["Agent Runtime"]
    PERSONA["Persona Runtime"]
    KNOW["Knowledge & Memory"]
    SKILL["Skill Engine"]
    CONTENT["Content IR / Content Engine<br/>P5 引入"]
    MEDIA["Multimodal Engine"]
    EVOLVE["Evolution & Evaluation"]
    POLICY["Local Governance / Permission"]
    DB[("SQLite Database")]
    FS[("Local File System")]
    MODEL["Provider Adapters"]
    CLOUD["Optional Cloud AI APIs"]
    LOCAL["Optional Local Models"]

    UI --> APP
    APP --> AGENT
    APP --> PERSONA
    APP --> KNOW
    APP --> EVOLVE
    AGENT --> SKILL
    SKILL --> CONTENT
    CONTENT --> MEDIA
    PERSONA --> POLICY
    AGENT --> POLICY
    SKILL --> POLICY
    MEDIA --> POLICY
    PERSONA --> DB
    KNOW --> DB
    AGENT --> DB
    SKILL --> DB
    EVOLVE --> DB
    APP --> FS
    KNOW --> FS
    MEDIA --> FS
    MODEL --> CLOUD
    MODEL --> LOCAL
    AGENT --> MODEL
    MEDIA --> MODEL
```

### 4.2 部署原则

- UI、应用核心和数据服务运行在用户本机。
- 初期采用模块化单体，不拆分微服务。
- 长时间任务由本机后台 Worker 执行。
- SQLite 是结构化数据的主存储。
- 本地文件系统是大文件和二进制资产的主存储。
- 外部模型 API 是可选能力，不是数据主存储。
- 不需要互联网时，应用仍可查看、编辑和管理已有数据；AI 推理是否可用取决于配置了本地模型还是远程 Provider。

### 4.3 推荐技术基线

| 层 | 推荐方案 | 说明 |
|---|---|---|
| Desktop Shell | Tauri 2 | 桌面窗口、安装包和系统集成 |
| UI | React + TypeScript | 管理界面、编辑器和任务视图 |
| Application Core | Rust | 本地业务服务、文件操作、任务控制 |
| Database | SQLite | 单机结构化持久化 |
| SQLite Access | SQLx 或 rusqlite（二选一） | 统一迁移和事务访问 |
| Full-text Search | SQLite FTS5 | 文档和知识全文检索 |
| Vector Search | 初期可选 | 先评估数据规模；避免把向量扩展设为启动硬依赖 |
| Asset Storage | 本地文件系统 | 文档、图片、音视频、产物 |
| Background Jobs | 本机任务队列 | SQLite 持久化任务状态 + Worker |
| AI Integration | Provider Adapter | 对接远程 API 或本地模型服务 |
| Observability | 本地结构化日志 | 日志轮转、任务 Trace 和错误报告 |

技术选型允许在详细设计阶段调整，但不能改变单机、本地持久化和单实例隔离这三个产品约束。

---

## 5. 实例与本地数据目录

### 5.1 实例模型

每个 v-people 实例有独立的 `instance_id` 和数据根目录。数据库中只有一个主要 `person_id`，即该实例对应的数字人。

```text
v-people-instance/
├── app/                         # 应用程序（可由安装器管理）
├── data/
│   ├── vpeople.sqlite           # SQLite 主数据库
│   ├── vpeople.sqlite-wal       # SQLite WAL（运行时文件）
│   ├── vpeople.sqlite-shm       # SQLite SHM（运行时文件）
│   ├── works/                   # 作品根：母稿树、身份契约、期节目录
│   ├── assets/
│   │   ├── imports/             # 导入原始资料
│   │   ├── knowledge/           # 解析后的知识文件
│   │   ├── voices/              # 声音配置和授权资料
│   │   ├── visuals/             # 视觉身份资产
│   │   ├── images/
│   │   ├── audio/
│   │   ├── video/
│   │   └── artifacts/           # 最终产物
│   ├── models/                  # 可选本地模型或模型缓存
│   ├── logs/
│   ├── backups/
│   └── temp/
└── config/
    ├── app.toml
    └── providers.toml
```

实际安装时，程序文件和用户数据应分开。卸载应用默认不删除用户数据，删除数据必须由用户明确确认。

### 5.2 多实例

多数字人不通过一个数据库里的多租户表实现，而是使用不同数据目录：

```text
~/VPeople/
├── growdu/
│   └── data/vpeople.sqlite
├── researcher/
│   └── data/vpeople.sqlite
└── creator/
    └── data/vpeople.sqlite
```

每个目录可由一个独立应用进程打开。应用应使用实例锁，防止同一数据目录被多个进程以不安全方式同时操作。

---

## 6. SQLite 数据设计

### 6.1 数据库原则

1. SQLite 是本实例唯一的结构化数据主库。
2. 大型二进制文件不直接存入 SQLite，数据库保存路径、哈希、大小和元数据。
3. 启用外键约束。
4. 使用 WAL 模式改善本机读写并发；定期 checkpoint。
5. 使用 schema migration 管理升级。
6. 任务、反馈、审计和版本记录需要持久化。
7. 备份时使用 SQLite Backup API 或一致性快照流程，不能只在数据库运行时随意复制主 `.sqlite` 文件而忽略 WAL。

### 6.2 核心表（36 张）

字段级定义以 `docs/kernel.md` §6.1 为准，本节只规定表清单。

| 组 | 表 |
|---|---|
| **A. 实例和人格** | `app_meta` `v_people` `persona_assets` `persona_releases` `persona_release_items` |
| **B. 知识** | `knowledge_items` `knowledge_chunks` `knowledge_sources` `knowledge_snapshots` `knowledge_indexes` `verification_layer_records` |
| **C. 记忆** | `memory_items` `memory_events` `memory_snapshots` `memory_sources` |
| **D. 任务与表达** | `tasks` `task_steps` `task_contexts` `conversations` `messages` `artifacts` `provenance` |
| **E. 治理和反馈** | `feedback_events` `change_proposals` `evaluations` `releases` `audit_events` |
| **F. 能力和配置** | `provider_configs` `model_profiles` `skills` `skill_versions` `capability_configs` `tools` `tool_versions` `user_tools` `executor_approvals` |

### 6.3 核心表关系

```mermaid
erDiagram
    V_PEOPLE ||--o{ PERSONA_ASSETS : owns
    V_PEOPLE ||--o{ PERSONA_RELEASES : has
    PERSONA_RELEASES ||--o{ PERSONA_RELEASE_ITEMS : contains
    V_PEOPLE ||--o{ KNOWLEDGE_ITEMS : owns
    KNOWLEDGE_ITEMS ||--o{ KNOWLEDGE_CHUNKS : splits
    KNOWLEDGE_ITEMS ||--o{ KNOWLEDGE_SOURCES : cites
    KNOWLEDGE_SNAPSHOTS ||--o{ KNOWLEDGE_ITEMS : references
    V_PEOPLE ||--o{ MEMORY_ITEMS : owns
    MEMORY_ITEMS ||--o{ MEMORY_EVENTS : changes
    V_PEOPLE ||--o{ TASKS : executes
    TASKS ||--o{ TASK_STEPS : contains
    TASKS ||--|| TASK_CONTEXTS : uses
    TASKS ||--o{ ARTIFACTS : produces
    ARTIFACTS ||--|| PROVENANCE : traces
    ARTIFACTS ||--o{ FEEDBACK_EVENTS : receives
    FEEDBACK_EVENTS }o--o{ CHANGE_PROPOSALS : supports
    CHANGE_PROPOSALS ||--o{ EVALUATIONS : tested_by
    SKILLS ||--o{ SKILL_VERSIONS : versions
```

### 6.4 文件引用规范

数据库中的文件引用使用相对于数据根目录的受控路径，例如：

```text
assets/artifacts/2026/11/article-001.md
assets/audio/2026/11/narration-001.wav
assets/video/2026/11/video-001.mp4
```

避免在数据库中写入不可迁移的绝对路径。导入时计算 SHA-256，便于去重、完整性校验和备份核验。

---

## 7. 本地 AI 能力与隐私边界

“数据保存在本地”与“模型在本地运行”是两个不同概念，必须在产品中明确区分。

### 7.1 两种运行模式

| 模式 | 数据存储 | 推理位置 | 网络要求 |
|---|---|---|---|
| 本地模型模式 | 本地 | 本机模型 | 可离线运行，取决于模型和硬件 |
| 云端 Provider 模式 | 本地 | 外部服务 | 需要网络，任务上下文会按调用范围发送给服务商 |

### 7.2 产品必须提供的隐私控制

- Provider 连接状态和数据发送说明。
- 允许发送的上下文范围。
- 是否允许发送导入文档片段。
- 是否允许发送历史对话和长期记忆。
- API Key 使用系统凭据存储，不以明文写入普通配置文件。
- 一键断开远程 Provider。
- 本地文件访问范围可配置。
- 任务完成后保留哪些临时文件可配置。

默认策略：不因“学习”而自动上传整个本地知识库；远程模型只接收完成当前任务所需的最小上下文。

---

## 8. 核心运行流程

### 8.1 用户对话

```mermaid
sequenceDiagram
    actor User as 用户
    participant UI as Desktop UI
    participant Core as Local Core
    participant P as Persona Runtime
    participant K as Knowledge / Memory
    participant A as Agent Runtime
    participant M as Model Provider
    participant DB as SQLite

    User->>UI: 输入消息
    UI->>Core: 创建对话任务
    Core->>DB: 保存用户消息和任务
    Core->>P: 加载当前 Persona Release
    P-->>Core: 人格运行上下文
    Core->>K: 检索相关知识和记忆
    K-->>Core: 相关内容及来源
    Core->>A: 组装任务上下文
    A->>M: 请求推理
    M-->>A: 返回回答
    A->>Core: 输出与引用
    Core->>DB: 保存回答、模型信息和溯源
    Core-->>UI: 展示回答
    UI-->>User: 完成
```

### 8.2 人格成长

```mermaid
flowchart TD
    A["用户编辑产物 / 评价结果"] --> B["写入 Feedback Event"]
    B --> C["分类：事实、语气、立场、审美、技能"]
    C --> D["形成候选改进"]
    D --> E["生成 Change Proposal"]
    E --> F["对比评测集"]
    F --> G{"是否通过"}
    G -->|否| H["保留记录，不发布"]
    G -->|是| I{"是否属于低风险自动发布范围"}
    I -->|是| J["按策略自动发布"]
    I -->|否| K["等待用户审批"]
    K -->|批准| J
    K -->|拒绝| H
    J --> L["新 Persona Release"]
    L --> M["可监控、可回滚"]
```

---

## 9. 本地任务执行与恢复

所有可能超过几秒的工作都应作为持久化任务运行，例如资料导入、长文研究、音频合成和视频生成。

任务记录至少包含：

- task_id、task_type、status。
- 输入参数和输入文件引用。
- 当前步骤和进度。
- 使用的 Persona Release、Knowledge Snapshot 和 Skill Version。
- Provider 请求 ID 和错误信息。
- 输出 Artifact ID。
- 创建、开始、结束时间。
- 重试次数和取消状态。

**任务状态枚举以 `docs/kernel.md` §2.6.1 的 12 个状态为准**，UI 标签以 `docs/ui.md` §3.4 为准，三者必须一致。

应用关闭或系统重启后，启动时扫描未完成任务：

- 可安全恢复的任务进入恢复队列。
- 不可恢复的外部生成任务标记为 `interrupted` / `failed`，允许用户重试。
- 对有外部副作用的步骤必须使用幂等键，避免重复发布或重复执行。

---

## 10. 备份、恢复和升级

### 10.1 备份

提供 UI 一键备份，备份包至少包括：

```text
vpeople-backup.zip
├── manifest.json
├── database/vpeople.sqlite
├── assets/
├── config/
└── checksums.sha256
```

备份时使用 SQLite 一致性备份机制，并对资产文件生成校验和。

### 10.2 恢复

恢复流程：

1. 校验备份包格式和校验和。
2. 检查应用与数据库 schema 兼容性。
3. 将数据恢复到新的数据目录。
4. 执行必要的数据库迁移。
5. 检查文件引用完整性。
6. 加载数字人并显示恢复结果。

### 10.3 升级

- 应用程序版本与数据库 schema 版本独立管理。
- 升级前自动创建数据库备份。
- 迁移脚本必须可重复测试。
- 迁移失败时保留原数据库并提供恢复路径。
- 不允许应用升级静默删除用户数据。

---

## 11. 安全与可靠性

- 本地数据目录默认仅当前操作系统用户可访问。
- API Key 使用系统 Keychain / Credential Manager 等安全凭据设施。
- SQLite 启用外键约束和合理事务边界。
- 文件写入采用临时文件 + 原子重命名。
- 关键操作写入审计事件。
- 删除知识、记忆和产物提供明确确认。
- 对导入文档、网页内容和模型输出均视为不可信数据。
- Skill 工具权限默认最小化；文件访问限制在授权目录。
- 外部发布、删除等有副作用的动作必须二次确认。
- 日志避免记录 API Key、完整私人文档和不必要的对话内容。

---

## 12. 分阶段实施与验收

阶段定义与验收标准以 `docs/kernel.md` §13 为准，本节给出单机应用视角的落地重点。

### P0：领域模型与骨架

**交付：** Persona Contract 四资产、Persona Release、Knowledge / Memory / Task 数据模型、Task Context Snapshot；Cargo workspace、SQLite schema（31 表）与 migration、本地数据目录、Tauri 窗口与 8 页路由骨架。

验收：

- 能安装、启动和退出。
- 首次启动创建一个 v-people。
- 数据库和数据目录自动初始化。
- 重启后数据仍在。
- 能完整定义一个数字人，并保存其人格版本和任务执行上下文。

### P1：人格管理

**交付：** Persona Runtime、Persona 编辑器、四类人格资产、版本比较、发布和回滚、Persona Anchor。

验收：

- 可编辑身份、语气、立场、审美与能力偏好。
- 草稿不影响当前发布版本。
- 可发布新版本并恢复旧版本。
- 不同任务可指定人格版本，且执行期间版本不变。

### P2：对话与知识

**交付：** Chat、文档导入、全文检索、来源引用、知识七态生命周期、分层核验（L0 确定性 / L1 结构 / L2 语义（可选，默认关闭）/ L3 人工复核）、记忆管理与人工确认。

验收：

- 可以导入本地文档并检索。
- 回答能够显示引用来源。
- 知识条目显示核验状态与逐层核验记录；未启用语义核验时置信度显示为「未核验」而非数字。
- 待人工复核队列可用，裁决结果写入核验记录。
- 用户可以确认或拒绝候选长期记忆。
- 数字人能够明确区分知识与记忆。

### P3：Agent 与 Skill

**交付：** 任务管理、12 态状态机、技能注册、文章和研究技能、任务恢复、Artifact 与 Provenance、Text 模态适配器。

验收：

- 可以创建和执行异步任务。
- 可以查看步骤、错误和产物。
- 应用重启后任务状态可恢复。
- 产物可追溯模型、人格、知识、Skill 和模板版本。

### P4：反馈与人格成长

**交付：** 编辑 diff、反馈事件与九类分类、变更提案、八评测集与发布门禁、审批、发布和回滚、漂移检查。

验收：

- 人工修改能够形成反馈事件。
- 系统能生成带证据的提案。
- 高风险变更必须人工批准。
- 可比较新旧版本评测结果。

### P5：多模态表达

**交付：** Expression Runtime 全模态适配、Text / TTS / Image / Video Adapter、Content IR、声音与视觉身份资产。

内容中间层的结构见 `docs/kernel.md` §2.10，声音与视觉身份资产的字段与授权规则见 `docs/kernel.md` §2.11。两者都是文件，都不新增表。

验收：

- 多模态产物关联同一人格版本、知识快照和 Content IR。
- 可追溯模型、模板和声音/视觉资产版本。
- 生成文件保存在本地资产目录。
- 身份资产授权过期、超范围或未获准该模态时，一律不出活。

### P6：产品化

**交付：** 备份恢复、升级、设置、诊断、安装包签名、首次启动向导与用户文档。

验收：

- 可以完整备份并恢复到另一台机器。
- 应用升级不破坏用户数据。
- 用户可以查看和管理所有本地数据。

---

## 13. V1.0 最终交付清单

V1.0 是否完成，以以下实际软件产物为准：

- [x] Windows 桌面安装包（NSIS）
- [x] Linux 桌面安装包（deb）
- [x] v-people 桌面应用源代码和可构建工程
- [x] 首次启动向导和单实例初始化
- [x] SQLite schema 与 migration
- [x] 本地文件资产管理模块
- [x] Persona 编辑、版本发布和回滚
- [x] Chat 与本地会话历史
- [x] 文档导入、知识检索和来源展示
- [x] 长期记忆查看、确认、修订和删除
- [x] Agent Runtime 与至少两个可用 Skill
- [x] 任务列表、进度、取消、重试和恢复
- [x] Artifact 管理和 Provenance
- [x] Feedback Event 与 Change Proposal
- [x] 基础评测和人工审批
- [x] Provider 配置和隐私控制
- [x] 完整备份、恢复和迁移
- [x] 自动化测试、安装说明和用户手册（`docs/user-guide.md`）

> **本轮的目标平台是 Windows 与 Linux。** 首发平台原先定的是 macOS，
> 现在改掉——理由是 macOS 的安装包要签名与公证，证书放不进仓库，
> 而 Windows 与 Linux 的安装包**不签名也能装**（只是用户会看到系统告警）。
> 把交付压在「要证书才能出包」的那条路上，等于把交付押在一件本轮做不了的事上。
>
> 因此清单里有两条：Windows 桌面安装包（NSIS）与 Linux 桌面安装包（deb）。
> 两条都由 CI 打出来（`.github/workflows/ci.yml` 的两个打包任务：
> `release` 与 `release-windows`），打包配置在
> `apps/desktop/src-tauri/tauri.conf.json` 的 bundle targets，
> 打包与签名的说明在 `docs/ui-debugging-guide.md` §3.3。
>
> **清单项按证据勾**：Linux 的 `.deb` 每次流水线都真打出来，勾上了；
> Windows 的 NSIS 包**也打出来过了**：流水线运行 `47648772192`
> （提交 `e7451f9`）在 `windows-latest` 上真的打出了
> `target/release/bundle/nsis/v-people_0.1.0_x64-setup.exe`，
> 那个 job 还在 Windows 上把桌面壳的用例跑了一遍（success）——
> 「任务写好了」不算证据，**产物与那一轮绿**才算。
>
> **签名仍然是欠着的**：Windows 的 Authenticode 签名同样要证书，
> 仓库里放不了——所以清单里认的是「打出安装包」，不是「打出已签名的安装包」。
> 其余 16 项已逐项核验，验收方式与证据见 README 的「V1.0 交付清单验收」。
>
> **流水线里还有一道「真引擎的跨仓契约」**（不在上面那份清单里）：
> 平台与 aim / aid / aiv 三个仓之间是文件与 CLI 的缝，仓里的假通道与假引擎仓
> 证明不了缝还对得上——引擎挪了入口、改了退出码，假的一律照旧绿。
> 那道任务按**钉住的提交号**拉三个真仓跑一遍（`docs/kernel.md` §2.12.6），
> 引擎变了本仓就红。清单里不列它，是因为它核的是**缝**，
> 不是用户拿到的产物。
>
> macOS 不在本轮范围：打包配置对它照样成立（bundle targets 是 `all`），
> 但流水线里没有 macOS runner，也就没有产物可交。将来要上，
> 补一个 `macos-latest` 的打包任务，并把签名与公证的说明补齐。

---

## 14. 最终产品定义

**v-people 是一个本地优先、独立运行、一个实例对应一个数字人的桌面应用。**

它以 SQLite 管理人格、知识、记忆、任务、反馈和版本，以本地文件系统管理文档和多媒体资产，以可替换的 AI Provider 提供推理与生成能力。

产品真正的核心交付不是“能生成一个数字人视频”，而是：

> 用户拥有一个长期运行在自己电脑上的数字人。它有稳定的人格、有自己的知识和记忆，能够完成工作，能够说话和创作，并且能够在用户监督下持续成长。所有核心资产都由用户本地保存、管理、备份和迁移。
