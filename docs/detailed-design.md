# aip 详细设计

| 项目 | 说明 |
|---|---|
| 文档地位 | 实现级详细设计：领域模型字段、存储 schema、状态机、协议、算法、CLI、测试与验收的完整约定 |
| 设计状态 | 既有能力含掌握门（D10）、版本化 presentation、MiniMax 多通道和 GLM 对话联调。M1 工作区只读预检已实现；M2 已实现 protocol v1 能力发现、工作区安装/启停、逐项权限授权、JSON 子进程调用及 task tool 步骤持久化回执/恢复，迁移为 0018、0019。**待实现**：Python 生产流程逐项迁入 Rust aip、Piper 本地 TTS 兜底、ASR 输入、真实模型质量评测。 |
| 上位文档 | [核心架构](kernel.md)（领域约束）、[模块设计](modules.md)（模块边界）、[对话与运行时设计](runtime.md)、[技术选型](select.md)、[技术调研与选型](research-and-technology-selection.md)（组件候选、采纳条件与许可复核） |
| 冲突规则 | 本文不得违反 kernel.md 的领域约束；本文对存储布局、schema、协议给出更具体定义，若与上位文档的示意冲突，以本文为准并回改上位文档 |
| 变更规则 | 接口 schema、状态机、存储结构、协议细节变化时必须同步更新本文（见 AGENTS.md 文档同步表） |

## 0. 阅读指南

### 0.1 本文解决什么问题

现有文档回答「做什么」和「边界在哪」；本文回答「具体怎么做」：每个对象有哪些字段、每张表有哪些列、每个状态机有哪些合法迁移、每个协议的消息长什么样、每个算法按什么步骤执行。实现者读完本文后，除 §18 开放问题外，不应再存在悬而未决的设计判断。

按需阅读索引：

| 要实现什么 | 读哪几节 |
|---|---|
| workspace/Person/SQLite 骨架 | §3、§4 |
| 时间线 commit/branch/merge | §5 |
| 对话、模型适配器 | §6 |
| 工具循环、技能执行 | §7 |
| 文档导入、patch、冲突 | §8 |
| 学习闭环、回归门 | §9、§10 |
| 声音/图片/视频通道 | §11 |
| 审批、密钥、路径安全 | §12 |
| `.aip` 导入导出 | §13 |
| CLI 交互与输出 | §14 |
| 测试与验收 | §17 |

### 0.2 术语表

| 术语 | 定义 |
|---|---|
| Person | 数字人聚合根；身份、人格、素材、知识、记忆、私有技能、学习与评测数据的归属根 |
| Persona | 人格契约，Identity / Tone / Stance / Taste 四类声明式资产 |
| IdentityAsset | 声音/图片/视频身份素材（含原始与派生对象） |
| Presentation | 对话/声音/图片/视频四通道的表现绑定配置，按 revision 版本化 |
| MediaObject | 内容寻址的媒体对象（`objects/` 中一个条目及其元数据） |
| Knowledge / Chunk | 导入资料（source）及其解析出的可检索片段（chunk） |
| Memory / MemoryCandidate | 已审核生效的记忆 / 待审核的记忆候选 |
| Skill | Person 私有的能力成长记录：目标、契约、学习证据、掌握状态 |
| LearningActivity | 一次有目标、材料、练习、反馈、评估和裁决的学习过程 |
| 规则候选 | rule 类记忆候选（D14）：从反馈中提取、待审核的个人规则 |
| Task | 有目标、输入版本、计划、步骤、审批和产物的可恢复工作单元 |
| Run | 一次对话回合或任务步骤的执行实例，携带 RunContext |
| RunContext | 回合级不可变快照：Person revision、上下文引用、模型与策略快照 |
| Artifact | 任务/运行的产物及其溯源记录 |
| Commit / Tree / Branch / Tag | Person 时间线的不可变提交 / 树清单 / 分支引用 / 标签 |
| PatchSet | 基于固定文档 revision 的结构化修订操作集合 |
| ApprovalRequest | 绑定目标哈希与一次性 nonce 的审批请求 |
| PolicySnapshot | 一次运行实际生效的权限与隐私策略快照 |
| EvaluationSuite / EvaluationRun | Person 私有评测集 / 一次评测执行及其指标 |
| `.aip` | 导出归档格式：ZIP + 根部 `aip.json` 清单 |
| 内核（core） | 数据边界、时间线、对象协议、策略审批、审计、端口注册；不含任何业务流程（D16） |
| 服务（service） | 单一领域职责的用户态模块，可独立实现、替换、禁用（D16） |

### 0.3 标识符约定

| 对象 | 格式 | 说明 |
|---|---|---|
| `person_id` | UUIDv7 | 全局唯一，时间有序利于排序 |
| `commit_id` | `sha256:<hex>` | 对提交规范序列化（tree_hash + parents + author + timestamp + message + change_set 摘要）取哈希 |
| `object_hash` / `tree_hash` | `sha256:<hex>` | 内容寻址；树清单本身也是对象 |
| 人格/表现 `revision_id` | 内容哈希 | 指向 `people/<id>/{persona,presentation}/revisions/` 下的清单文件 |
| `conversation_id` / `task_id` / `run_id` / `trace_id` / `approval_id` / `eval_run_id` | UUIDv7 | |
| `skill_id` / `document_id` / `source_id` / `suite_id` / `asset_id` | 可读 slug + 4 位随机后缀 | 如 `doc-minutes.a3f2`；Person 内唯一 |
| `message_seq` | 会话内从 1 递增整数 | (conversation_id, seq) 唯一 |

### 0.4 设计决策记录

本文在既有约束内做如下决策。每条含理由与重新评估条件；推翻决策必须更新本表及受影响章节。全文遵循「一切从简」（D11）与 Unix 哲学、微内核边界（D15/D16）：满足领域约束与安全不变量的前提下，一律采用最简单的机制。D1、D4、D5、D7、D8 直接落实[技术调研与选型](research-and-technology-selection.md)（下称 research.md）的结论；采纳 research.md 列出的任何候选组件（库、模型、产品）前，必须按其 §6 清单在锁定版本复核许可证、供应链与维护状态。

| 编号 | 决策 | 理由 | 重新评估条件 |
|---|---|---|---|
| D1 | 时间线后端以**自有 manifest DAG** 为默认设计；`gix` 仅作为实现期 spike 候选 | 领域需要记录学习审核、表现配置、媒体引用等 Git 树表达不了的事实；自有 DAG 语义可控、与 SQLite/.aip 集成直接（research.md 候选 B） | spike 证明 gix 在对象/引用/提交上显著优于自研且 API 满足 §5.6 验收线 |
| D2 | **SQLite 是关系与状态的事实源**；`people/<id>/` 文件树是可读归档投影（由 SQLite 重建）；`objects/` 是内容事实源 | 单一事实源消除双写不一致；文件树保留「可读可备份」价值但不再承担真源职责 | 出现无数据库协作场景需求时重估 |
| D3 | FTS5 分词器采用 `trigram`，用于中文等 CJK 检索；<3 字符查询回退 LIKE | unicode61 对中文按整行分词，检索不可用；trigram 无需外部分词器、支持子串匹配 | M1 用中文夹具实测召回不足时，评估外挂分词器方案 |
| D4 | 首期模型适配器两个：**OpenAI 兼容 HTTP**（覆盖多数远程供应方与本地网关）+ **Ollama**（本地推理代表） | 一个远程 + 一个本地即满足「本地或远程」产品要求；OpenAI 兼容是事实标准 | 出现需要独占适配的供应方能力时增加适配器 |
| D5 | 首期文档格式 **Markdown + 纯文本**；DOCX 只做兼容性探索，不计验收 | 与 modules.md/product-gap.md 一致；round-trip 保真未验证前不承诺 | DOCX 保真评测夹具通过验收线（modules.md M4） |
| D6 | 合并按**路径粒度选边**：一方未动的路径取另一方；双方都动 → 冲突由用户逐路径选 ours/theirs（媒体可改为生成新派生物）；学习/技能/人格发布状态冲突**禁止自动合并** | 键级三方合并冲突最少但最复杂；路径粒度实现简单、行为可预期，单人分支实验场景冲突量可控 | 实测冲突量过高时，仅对 persona/presentation 清单恢复键级下钻 |
| D7 | ~~首期视频走 FFmpeg 可控合成~~ **（M5 修订）视频走可插拔生成式适配器**：VoiceAdapter/ImageAdapter/VideoAdapter 三端口为唯一架构约束，供应商（MiniMax、GLM/智谱、Piper 本地等）皆为可替换实现，由 presentation 配置按通道绑定 `provider@model`；FFmpeg 合成降级为无生成式后端时的可选管线 | 用户决策：供应商不锁定单一选择（MiniMax/GLM 均为候选）；端口解耦使换供应商 = 改配置 | 某供应商条款/成本不可接受时切换 presentation 绑定即可 |
| D8 | 首期**不引入向量检索**；引入判据见 §10.4 | select.md 明确先 FTS5；避免过早背负索引与模型依赖 | §10.4 的评测实验证明关键词检索不足 |
| D9 | 首期工作区采用**单写者模型**（`workspace.lock` 心跳锁 + SQLite WAL）；不设计多进程并发写 | 单机 CLI 场景下多写者冲突处理复杂度远超收益；读操作不受限 | 出现多会话同时写同一工作区的真实需求时 |
| D10 | 技能掌握门槛：**suite 确定性断言 100% 通过 + 人工确认**，不设 assessed 中间态；rule 类记忆的回归门 = 同 suite 学习前后对照无退化 | 确定性断言零歧义；中间状态与基线对比并入回归门，不再单设 | 质量类指标启用（D13）后恢复数值门槛 |
| D11 | **一切从简**：满足领域约束与安全不变量的前提下，一律选择最简单的机制；功能可以分期，机制不为未来预留复杂度 | 工程量是最大落地风险（可行性评审结论）；简单机制更易测试、更难用错 | 出现「简单方案无法满足验收」的具体场景时逐例放宽 |
| D12 | 首期**不做对象 GC**：`objects/` 只增不减；`staging/` 各流程自清 + 手动整目录清扫 | 本地磁盘便宜；GC 的可达性标记与误删风险远超收益；备份因此简化为纯目录复制 | 空间成为真实问题时设计手动 GC |
| D13 | 评测首期**只用确定性断言 + 人工评审**；`model_judge`/rubric 校准体系延后 | judge 选型与校准（OQ7）成本高且不确定；确定性断言零歧义、可离线 | P3 质量指标需要模型判分时，按 testing.md §14 校准流程启用 |
| D14 | **规则即记忆**：个人规则是 `category=rule` 的记忆候选，复用记忆的审核/过期/冲突机制；回归门作用于 rule 类记忆的接受 | 规则与记忆生命周期同构（提议→审核→生效→过期），独立 rule_candidates 是重复建设 | 规则需要记忆没有的结构（如作用域路由）时再拆 |
| D15 | **Unix 哲学**：命令与模块各做一件事做好；组合界面 = 版本化 JSON 输出 + 退出码 + 文件/对象存储；结构化清单一律纯文本 JSON；无隐藏状态——一切行为可从 workspace 数据与审计流解释 | 组合优于集成：小而单一的能力靠组合产生新行为，扩展不加模式开关、不改已有代码 | 出现必须跨模块共享内存状态才有可接受性能的场景时逐例放宽 |
| D16 | **微内核**：内核只含数据边界（person_id 隔离/ID/哈希）、时间线七操作、对象存储协议、策略与审批门、审计事件流、端口注册表；对话/文档/学习/评测/交换/媒体皆为可独立实现、替换、禁用的服务；服务间禁止 import，协作只经内核持久状态与用例编排；事件总线延后 | 内核小而稳定 + 外围可换实现，是可扩展的最简路径；服务可独立测试、按编译开关裁剪 | 服务间经持久状态协作出现不可接受的延迟或复杂度时，再评估进程内事件总线 |
| D17 | **模型凭据允许明文存于工作区配置**（models.json / model_profiles.api_key），推翻「密钥只存 OS 凭据库」红线；**保留**：密钥不入日志、不入 `.aip` 包、不入审计、不入 shell 参数 | 用户决策（单机本地优先场景，凭据库后端在无桌面环境不可用且增加复杂度）；E2E-06「归档零密钥」与 INV-12「日志零密钥」断言不变 | 出现多用户共享机器或工作区同步/备份泄漏事故时，恢复凭据库方案（SecretStore 端口形态已验证） |

## 1. 产品目标与验收总纲

### 1.1 产品定位

aip 是本地优先 CLI：用户在本地工作区培养、呈现并导出数字人（Person）。**对话是核心必需通道；声音、图片、视频为可选扩展通道，按需绑定**；在用户授权的文档范围内完成任务；从示范与反馈中以可评测方式成长；历史形成可提交、分支、比较、合并、回滚的版本时间线；最终可导出为可校验恢复的 `.aip` 包。

### 1.2 阶段目标与验收门槛

| 阶段 | 目标陈述 | 范围 | 可测量验收门槛 |
|---|---|---|---|
| P0 | 可对话的最小产品 | workspace init、Person 创建、模型配置、流式对话、会话恢复、运行记录 | E2E 场景「创建数字人→连续对话→重启恢复」通过；模型不可用时管理命令全部可用且错误明确（testing.md §4.2）；每回合留有 trace/model/策略快照 |
| P1 | 可靠文档读写闭环 | 授权目录、Markdown/TXT 解析、知识检索、草稿生成、差异预览、接受/拒绝、产物溯源 | E2E-01（带来源纪要）、E2E-03（拒绝越权覆盖）、E2E-04（并发冲突）通过；引用可回到源定位；源文件零改动 |
| P2 | 学习闭环 | 学习活动、候选规则、审核、回归评测、掌握状态 | E2E-02 通过：未审核行为不变；审核后新样例可见增益；回归失败不激活；Person B 不受影响 |
| P3 | 有限自主协作 | 任务规划、断点恢复、逐工具权限、停止条件、升级人工 | E2E-05（断点恢复）通过；基准集报告自主完成率/人工介入率/越权拦截率；越权拦截率 100%（确定性断言） |
| P4 | 导出迁移 + 多模态完整化 | `.aip` 导入导出、DOCX（若达标）、四通道端到端 | E2E-06（迁移）、E2E-07（多模态一致性）、E2E-08（分支合并）通过；凭据零泄漏断言全绿 |

阶段推进规则：前一阶段全部确定性断言通过且核心 E2E 通过，才进入下一阶段；P2 未证明可重复学习增益前，不得对外表述「已训练出能独立工作的数字人」（product-gap.md §6）。

### 1.3 自动化等级

任务必须声明自动化等级；等级限制模型可触发的动作上限，任何模型意图都不能提高等级（configuration.md §7）。

| 等级 | 名称 | 允许的动作上限 | 风险层级 | 默认 |
|---|---|---|---|---|
| A0 | 只建议 | 检索、引用、给出建议文本；不产生文件 | L0 | 允许 |
| A1 | 生成草稿 | 在 aip 草稿区创建新文件/新 revision | L1 | 允许或首次确认 |
| A2 | 沙盒修改 | 修改授权目录中的**副本**，原文件不动 | L2 | 每任务确认 |
| A3 | 获批写入 | 经逐项审批后覆盖/删除/外发 | L3 | 每次明确确认 |
| A4 | 授权目录自主提交 | 在声明范围内自主多步执行 A0–A2；A3 永远人工 | L0–L2 | P3 起按任务显式授予 |

### 1.4 首期用户旅程

| 编号 | 旅程 | 命令序列（预期） | 对应阶段 |
|---|---|---|---|
| J1 | 建立并对话 | `aip workspace init` → `aip model configure` → `aip model test` → `aip person create` → `aip chat <p>` → 重启 `aip chat <p> --conversation <id>` | P0 |
| J2 | 会议纪要任务 | `aip document workspace add <dir> --access read` → `aip document add <f>` → `aip chat` 提目标 → 确认计划 → 审阅差异 → 接受 → `aip artifact show` | P1 |
| J3 | 反馈学习 | 修订草稿并说明原因 → `aip learn list` → `aip learn review <id>` 接受 → `aip evaluate run --suite <s>` → 新样例重做验证 | P2 |
| J4 | 迁移 | `aip person export <p> --output a.aip` → 新工作区 `aip person import a.aip` → 校验报告 → 重配模型 | P4 |

### 1.5 非目标

- 不做服务端/多人协作、不做技能市场或跨 Person 技能共享（领域约束）。
- 默认不做基础模型权重训练或微调；若未来加入，独立设计并单独表述（kernel.md）。
- 首期不做实时低延迟语音通话（文件式语音输入/输出先行）；不做 DOCX 保真承诺；不承诺任意 Git 仓库双向兼容（research.md §4）。
- 首期不做 GUI；桌面壳为后续独立工作流（apps/ 已从本仓库移除）。
- 不把「模型回答看起来不错」作为任何验收依据（testing.md §1）。

## 2. 总体架构

### 2.1 微内核结构（D16）

```text
┌────────────────────────────────────────────────────────────┐
│ CLI / REPL（外壳：每命令 = 一个用例的薄壳，只做解析/渲染/确认）  │
├────────────────────────────────────────────────────────────┤
│ 用例编排层（ChatTurn / CreateTask / IngestDocument / ...）    │
│   —— 流程与顺序属于编排，不属于内核                           │
├────────────────────────────────────────────────────────────┤
│ 内核 aip-core（最小、稳定、无业务流程）                    │
│   ├── 数据边界：person_id 隔离、ID/哈希、对象存储写入协议       │
│   ├── 时间线：commit/branch/log/diff/merge/revert/tag         │
│   ├── 策略与审批门：风险判定、审批生命周期、nonce 校验           │
│   ├── 审计事件流：append-only，一切副作用的统一记录面            │
│   └── 端口注册表：所有外部能力的唯一接入点                      │
├────────────────────────────────────────────────────────────┤
│ 用户态服务（可独立实现/替换/禁用，互相禁止 import）             │
│   conversation · document · knowledge/memory ·               │
│   learning/evaluation · exchange · media                     │
├────────────────────────────────────────────────────────────┤
│ Ports（trait：ChatModel / VoiceAdapter / ImageAdapter /       │
│   VideoAdapter / DocumentParser / FileStore / SecretStore）   │
├────────────────────────────────────────────────────────────┤
│ Adapters（OpenAI 兼容 / Ollama / TTS / FFmpeg / sqlx-SQLite / │
│   文件系统 / OS 凭据库 / 外部进程工具）                         │
└────────────────────────────────────────────────────────────┘
```

| 部分 | 职责 | 禁止 |
|---|---|---|
| CLI | 解析命令、渲染输出、收集确认；不组装提示词 | 访问 SQL、包含业务规则 |
| 用例编排 | 把命令/对话意图翻译成内核操作与服务调用；事务边界、超时/取消、幂等键 | 越过内核策略门执行 L1+ 副作用 |
| 内核 | 数据边界、时间线完整性、授权判定、审计；不含业务流程 | 出现对话/文档/学习等业务词汇 |
| 服务 | 单一领域职责，做好一件事；只经内核接口交互 | import 其他服务；私接 SQLite/文件 |
| Ports | 接口定义（Rust trait + 请求/结果 schema，带版本） | 含实现逻辑 |
| Adapters | 供应方协议、文件 IO、进程管理；错误归一化到 Ports 错误类型 | 自行决定授权或重试策略 |

**微内核判据**：禁用任何一个服务（编译特性开关或运行时未注册），内核与其余服务仍编译、运行，CLI 将对应能力如实报告为未就绪（复用 §11.4 就绪机制）。**服务协作**：不引入事件总线（D16）——协作只有两种形态：经内核持久状态（SQLite 行 / 对象），或经用例编排层显式调用；协作全程可从审计流与持久状态回放解释。

适配器组合与首期实现范围沿用 research.md §4 推荐架构与 §5 分阶段复用策略：模型、语音、图像、视频、文档解析全部经端口接入，核心状态机由 Rust 应用层持有，不把编排框架或外部产品的数据模型引入领域层（research.md §2）。

### 2.2 模块依赖规则

```text
允许：cli → 用例编排 → 服务 → 内核 → ports；编排 → 策略门；服务 → 策略门(查询)；适配器 → ports
禁止：服务 → 编排/CLI；服务 → 服务（互相 import）；ports → 服务/适配器；适配器互相调用；
     任何路径绕过内核策略门执行 L1+ 副作用；服务直接持有 sqlx 连接（经内核 Repository trait）
```

模块清单与职责沿用 modules.md §2；本文为其补充字段、schema 与算法。首期单一 Rust crate（`aip` binary + library），`core/` 目录即未来拆 crate 的边界：

```text
src/
├── cli/                     # 外壳
├── app/                     # 用例编排（业务流程在这里，不在内核）
├── core/                    # 内核：boundary/ timeline/ objects/ policy/ audit/ registry/
├── services/                # conversation/ document/ knowledge/ learning/ evaluation/ exchange/ media/
├── ports/                   # trait 与请求/结果 schema
├── adapters/{sqlite,fs,model,media,document,secret,proc}/
└── error.rs  ids.rs  config.rs
```

### 2.3 核心数据流

**对话回合（P0）**：CLI 输入 → `ChatTurn` 用例 → 读取已发布 Person/Presentation 快照 → 创建不可变 RunContext（§6.3）→ 装配上下文 → 调用 ChatModel（流式）→ 工具循环（§6.4，每次调用过 policy）→ 持久化消息/工具调用/Run → 返回（含引用与待确认动作）。

**文档任务（P1）**：`CreateTask` → Clarifying/Planned（模型起草计划，任务服务校验）→ 策略审批（固定输入 revision + RunContext）→ 模型经白名单工具读片段、产出 PatchSet（§8.4）→ 文档模块生成新草稿 revision + diff → 评测模块跑确定性检查 → CLI 展示 → 用户接受 → 产物与溯源落库 → 反馈进入学习候选（§9）。

**学习闭环（P2）**：反馈/修订 diff/拒绝理由 → 规则候选（rule 类记忆候选，D14，§9.2）→ 用户审核（§9.3）→ 回归门（§9.4）→ 候选转 active 并建议 Person 提交；失败保持待激活。

**导入导出（P4）**：导出 = 选范围 → 构建 manifest（§13.1）→ 复制对象入包 → 哈希校验；导入 = 识别 → staging 解包校验（§13.3）→ 冲突/依赖预览 → 用户确认 → 原子写入 + 索引重建。

## 3. 领域模型详细设计

约定：字段表中「类型」为逻辑类型；`JSON` 表示序列化为 JSON 文本存 SQLite 列或文件。所有实体含 `person_id` 的必须按 Person 隔离查询（testing.md 不变量）。每个实体标注事实源位置（对齐 D2：SQLite 行 = 关系事实源；文件 = 内容投影）。

### 3.1 Person

| 字段 | 类型 | 必填 | 说明 |
|---|---|---|---|
| person_id | UUIDv7 | ✓ | 稳定 ID，导入冲突判定依据 |
| display_name | string | ✓ | 显示名，可重复 |
| bio | string | | 简介 |
| lifecycle_state | enum `active`/`archived` | ✓ | archived 后不可作为对话目标，数据保留 |
| current_branch | string | ✓ | 当前分支名，默认 `main` |
| created_at / updated_at | ISO8601 | ✓ | UTC |

- 事实源：SQLite `people` 表；`people/<id>/person.json` 为投影（含 person_id、显示名、当前分支、schema 版本），每次分支切换/提交后由领域服务重写。
- 不变量：person_id 不可变；删除 = archived，不物理删除；同工作区显示名可重复但 ID 唯一。

### 3.2 Persona（人格契约）

人格 revision 是一个目录 + 清单：`people/<id>/persona/revisions/<revision_id>/`，内含四个 JSON 文件与 `persona.json` 索引。persona.json：

```json
{
  "schema_version": 1,
  "revision_id": "sha256:...",
  "status": "draft | proposed | published",
  "parent_revision_id": "sha256:...",
  "assets": {
    "identity": "identity.json",
    "tone": "tone.json",
    "stance": "stance.json",
    "taste": "taste.json"
  },
  "created_at": "...", "published_at": null
}
```

四类资产文件结构：顶层 `sections` 数组，每项 `{"id", "text", "kind": "rule|background|boundary", "source": "user|proposal:<activity_id>"}`。**人格契约是数据不是提示词**：运行时装配时按相关性选择 sections（§6.3），禁用表达等确定性规则可被策略引擎直接检查，原则性边界只能由评测/人工裁决。

不变量：published revision 不可修改（新变更产生新 revision）；对话上下文只读 published；`proposed → published` 必须有人工裁决记录（audit_event）。

**已实现形态（D11 简化 + 2026-12-23 迭代第 2 轮）**：人格契约是**单个 Markdown 文件**（任意非空文本，旧契约继续可用），四 JSON 资产目录仍是**设计稿**。在此之上提供**可选的四资产约定节**（模板正本：`docs/persona-template.md`）：

- Markdown 标题行 `## Identity` / `## Tone` / `## Stance` / `## Taste`（大小写不敏感）开启对应资产节；节内容到下一个 Markdown 标题行为止。节外内容（含未知标题段）是**自由背景段**，原样保留。
- 约定节全部可缺省：无任何约定节的契约即旧契约，解析结果为纯背景段，提示词装配与旧版逐字一致。
- 同名约定节重复 → **最后一节生效**（确定性规则）；约定节标题下无正文 → 视为未填（None）。
- 解析结果用于：提示词**分段装配**（背景段在最前，其后按 Identity/Tone/Stance/Taste 顺序各自带资产标签注入，缺省节跳过）；确定性检查（如 Tone 禁用表达）以此结构为入口，本轮不接策略引擎。
- 运行时装配只读 published revision；人工修订产生新 draft → publish，历史只读（不变量同上）。

### 3.3 IdentityAsset 与 MediaObject

MediaObject（`objects/` 条目元数据，SQLite `objects` + 伴随 `object_meta` JSON）：

| 字段 | 说明 |
|---|---|
| object_hash | sha256:<hex>，即存储路径 |
| media_type | MIME |
| size / duration_ms / width / height / sample_rate / codec | 按媒体类型适用项 |
| origin | `import:<source>` / `generated:<adapter_id>@<version>/<params_hash>` |
| parent_hash | 派生来源对象；原始素材为 null |
| license / rights_holder | 许可声明；身份素材必填 |
| imported_at | |
| sensitive_level | public / private |

IdentityAsset（SQLite `identity_assets`）：

| 字段 | 说明 |
|---|---|
| asset_id | slug+后缀，Person 内唯一 |
| kind | `voice` / `image` / `video` |
| usage | `avatar` / `voice_timbre` / `speech_clip` / `video_figure` / `other` |
| original_hash | 原始对象；`derived_from` 指向父 asset |
| license、source、created_at | |

不变量：原始与派生对象都不可变；重新生成/派生产生**新** object 与新 asset 引用，绝不覆盖（kernel.md）；身份素材替换（如换音色）必须走预览 → Person 提交流程。

### 3.4 Presentation（表现配置）

`people/<id>/presentation/<revision_id>/` 下每通道一个 JSON（channel binding）+ `presentation.json` 索引：

```json
{
  "schema_version": 1,
  "revision_id": "sha256:...",
  "person_revision": "sha256:<commit>",
  "channels": {
    "dialogue": { "model_profile": "primary-chat", "status": "ready" },
    "voice":  { "adapter": "tts-<id>@<ver>", "asset_id": "timbre.a3f2", "format": {"codec": "wav", "sample_rate": 22050}, "status": "ready" },
    "image":  { "adapter": "image-<id>@<ver>", "default_asset_id": "avatar.b91c", "status": "ready" },
    "video":  { "adapter": "compose-ffmpeg@<ver>", "figure_asset_id": "figure.c4d0", "status": "unconfigured" }
  },
  "privacy": { "allow_remote_media_generation": true }
}
```

`status` ∈ `ready` / `unconfigured`（缺依赖）/ `external_dependency`（需目标环境配置）。运行时快照 `PresentationSnapshot`（runtime.md）由当前 published presentation revision + 各适配器实际能力在 RunContext 创建时冻结。

不变量：已绑定通道共享同一 person_revision；通道配置随 Person 提交版本化；历史 Run 引用旧 revision，不随后续切换漂移。

### 3.5 Knowledge（知识与片段）

- KnowledgeSource：一次导入的源文件/目录。字段：`source_id`、`grant_id`（来自哪个授权目录）、`rel_path`、`original_hash`、`media_type`、`parse_version`（解析器标识@版本）、`imported_at`、`status`（`parsed` / `parse_failed:<reason>` / `source_changed`）。原文对象存 `objects/`，SQLite 存元数据。
- KnowledgeChunk：解析片段。字段：`chunk_id`（source 内序号哈希）、`source_id`、`source_revision`（解析批次号）、`ordinal`、`span_start` / `span_end`（原文字节偏移）、`text`、`heading_path`（如 `## 决策 > 责任人`）。

不变量：FTS5 索引可丢弃重建（D2）；检索结果必须携带 source_id + revision + span 以回溯原文（testing.md §4.3）；源文件变化只产生 `source_changed` 状态与新解析批次，不改写已导入批次。

### 3.6 Memory 与 MemoryCandidate

| 实体 | 字段 |
|---|---|
| MemoryCandidate | candidate_id、content、category（`fact`/`preference`/`rule`）、source_refs（消息/反馈引用 JSON）、status（`pending`/`accepted`/`edited`/`rejected`）、decided_by、decided_at、created_at |
| Memory | memory_id、content、category、source_refs（含候选链）、status（`active`/`expired`/`superseded_by:<id>`）、effective_from、effective_until、created_at |

category 取值 `fact` / `preference` / `rule`：**个人规则即 rule 类记忆**（D14），复用同一套候选/审核/过期/冲突机制。不变量：模型只能**提议**候选（tool `memory.propose`），写入长期记忆必须人工裁决（kernel.md/runtime.md）；未审核候选不进入任何上下文与远程请求；冲突记忆（与既有 active 记忆矛盾）标记 `conflicts_with` 并要求裁决后旧记忆转 `superseded`；`rule` 类记忆接受前必须通过回归门（§9.4）。

**上下文检索（2026-12-23 迭代第 3 轮「已实现形态」）**：`memory::select_for_context(pool, person_id, project, query, limit)` 取代原先写死上限 10 的 `active_for_context` 朴素截取——

1. **先过滤**：Person 隔离（`person_id`）→ 审核状态（仅 `active`）→ 有效期（未过期）→ **适用范围**（迁移 0016 新增 `scope` JSON 列：记忆 `scope.project` 为空 = 全局生效；指定项目时仅召回全局记忆 + 该项目记忆）。
2. **再按相关性选择**：以当前用户消息为 query，对记忆内容做**字符 trigram 重叠**打分——命中的记忆按分降序排前，未命中的按既有序（rule 类优先、长期优先）补足 `limit`；早期关键事实与近期无关信息同台竞争时仍能召回。
3. **冲突标识**（runtime.md §5「冲突记忆需标识」的落地）：`rule` 类按语句形态约定 `<条件> 时，<行为>` 确定性解析；**同适用范围 + 同归一化条件 + 不同行为**的两条 active 记忆判定为未解决冲突，检索结果携带冲突对标记，对话上下文写入「请向用户确认适用规则」，不静默任选一边。
4. **边界（本轮不做，后续轮次接入）**：会话级项目绑定（检索的 `project` 参数当前由调用方传入，chat 固定 `None` = 全局视图）；审核面标注 scope 的 CLI（当前经 app 层 API 标注）；语义检索（iteration.md §六：先比较现有检索与全文检索的漏召回样本再决定）。`conflicts_with` 列保留给显式裁决标记，动态检测不写库、不漂移。

### 3.7 Skill（技能）

文件：`people/<id>/skills/<skill_id>/contract.json` + `evidence/`；SQLite `skills` 存状态。

contract.json：

```json
{
  "schema_version": 1,
  "skill_id": "doc-minutes.a3f2",
  "name": "会议纪要起草",
  "goal": "根据会议记录产出含决策/行动项/负责人的纪要",
  "input_schema": {...}, "output_schema": {...},
  "constraints": ["只用授权资料", "无来源断言标记待确认"],
  "dependencies": [{"kind": "chat_model", "ref": "profile:primary-chat", "availability": "external"}],
  "evaluation_suite_id": "suite-minutes.e5a1",
  "created_at": "..."
}
```

SQLite `skills`：`skill_id`、`state`、`mastery_revision`（激活的证据 revision 链）、`updated_at`。

状态机（runtime.md 词汇）：

| 当前 | 迁移 | 守卫 |
|---|---|---|
| learning → practicing | 存在 ≥1 次练习记录 | 练习有输入输出与反馈 |
| practicing → mastered | EvaluationRun 通过 + 人工确认 | D10 门槛（确定性断言 100%）；audit 记录确认者 |
| mastered → practicing | 后续回归失败 | 记录退化项，暂停参与任务装配直至重评 |
| 任意 → paused / 恢复 | 人工 | paused 不参与任务装配 |

不变量：技能记录只能由本 Person 学习活动推进；状态迁移只能经学习领域服务；外部依赖可用 ≠ 掌握（kernel.md）。

### 3.8 LearningActivity（学习活动）

LearningActivity（SQLite `learning_activities` + `learning_evidence`，证据对象入 `objects/`）：

| 字段 | 说明 |
|---|---|
| activity_id、person_id | |
| goal | 文本目标 |
| target_kind | `knowledge` / `memory` / `skill:<skill_id>` |
| material_refs | 材料/示范对象引用 JSON |
| status | 状态机见下 |
| started_at / finished_at | |

状态机：`planned → in_progress → applied | rejected | cancelled`。`in_progress → applied` 的守卫即学习门：人工裁决 +（rule 类）回归通过（§9.4）；产出（rule 类记忆落库 / skill 状态迁移）全部带 audit。

规则候选不设独立实体（D14）：一律走 `memory_candidates`（category=rule），语句形态约定 `<条件> 时，<行为>`。

不变量：来源引用必填——没有可追溯来源的候选不能创建；rule 类候选 `accepted` 后先过回归门（§9.4）再生效；重复提交同一来源的反馈不产生重复候选（source_refs 去重）。

### 3.9 Task 与 Run

Task（SQLite `tasks` / `task_steps`）字段：`task_id`、`person_id`、`title`、`goal`、`auto_level`（A0–A4）、`input_refs`（固定文档 revision、知识批次）、`plan_hash`、`budget`（JSON：最大步数/时长/工具调用数）、`error_class`、`stop_reason`、时间戳。步骤：`step_id`、`kind`（`clarify`/`plan`/`tool`/`draft`/`review`/`deliver`）、`status`、`idempotency_key`、`input_refs`、`output_refs`。

口播配音候选（migration 0025）：`narration_candidates` 的候选 ID 绑定 `task_id`、`reviews(task_id, revision)`、voice 绑定哈希、provider、media type、内容对象哈希、provider ref、`request_hash`、`pending/accepted/rejected`、时间和人工原因。`request_hash` 覆盖正文摘要、voice 绑定、provider override 和供应商配置指纹；同请求 pending 候选可复用。accept 委托 `script_recordings` 校验 WAV；reject/accept 均写 audit，不推进任务状态。

统一制作记录（migration 0026 → 0030）：`productions` 绑定 Person、来源名称/摘要、当前阶段 `stage` 和状态。记录不复制任务状态；status 实时读取任务。同一 Person 的相同来源摘要不允许同时有 active/paused 记录。export 只从最后一个阶段的完成回执复制 kind=video 产物，且目标文件 create-new。

制作记录去业务化（migration 0030，D1）：阶段不再由宿主的 `script/storyboard/render` 三列固化，改成两张表——`productions` 只留「记录 + 当前阶段 + 流水线名 + 提供方 + 选项」，每个阶段一行放在 `production_stages`（`production_id`、`stage_id`、`ordinal`、`operation`、`task_id`、`state` ∈ `pending/running/review/completed/failed`、`updated_at`）。阶段 id、顺序、操作、需要的上游材料（`context`）与交付产物类型（`artifact`）全部由能力清单的 `pipelines` 段声明（`src/app/pipeline.rs` 解析）。旧记录按 `script/storyboard/render` 三个阶段 id 回填到 `production_stages`，阶段状态按旧 `stage` 指针与任务状态推断；`production_stages` 不建外键到 `productions`，避免迁移期间重建父表触发级联删除。

推进规则：`resume` 一次只推进一个阶段；从清单声明的第一阶段开始按序找第一个未完成的阶段；遇到已完成的阶段跳过（人的审核不被一次点击花掉），遇到人工门（清单声明 `review = true`）停在 `ReviewRequired` 并把阶段记为 `review`；阶段声明了 `context` 而上游材料取不到时，宿主报「还缺什么」（缺哪项、为什么），不替能力方编造。创建时给的选项（字数上限、字幕字数）记在 `productions.options`（migration 0032），继续推进时用回当初的值，调用方不必重填。

审核快照模板化（migration 0031，D3）：`script_reviews` 改为通用 `reviews` 表，字段 `task_id`、`revision`、`artifact_kind`（审核对象类型，由清单 `operation_specs.<操作>.review_artifact` 声明）、`source_sha256`、`artifact_sha256`、`body`、`status` ∈ `pending/accepted/returned`、`note`、`decided_at`。旧的 `script_reviews` 逐行搬进 `reviews`（`artifact_kind = 'script'`）；`script_recordings` 与 `narration_candidates` 重建为外键指向 `reviews`。清单没声明审核对象的操作不进审核——宿主不替能力方猜，也不再按 `script.propose` 硬编码。

任务状态机（modules.md §3.7 + Paused）：

| 迁移 | 守卫 |
|---|---|
| Draft → Clarifying | 目标缺项，生成澄清问题 |
| Draft/Clarifying → Planned | 计划生成且领域校验通过（依赖、权限、格式） |
| Planned → AwaitingApproval | 计划含 ≥L2 动作 |
| Planned → Running | 仅 L0/L1 且策略允许 |
| AwaitingApproval → Running | 全部请求 `approved` 且未失效 |
| AwaitingApproval → Cancelled | 拒绝或审批过期 |
| Running ⇄ Paused | 人工暂停/恢复；恢复前重验策略快照 |
| Running → ReviewRequired | 产物生成，等待审阅 |
| ReviewRequired → Completed | 用户接受；产物与溯源落库 |
| ReviewRequired → Running | 用户要求修改，新步骤循环 |
| Running → Failed | 步骤失败且无补偿路径 |
| Running → NeedsHuman | 步骤中断结果未知；或 `tool` 步骤待人工执行（不占位放行） |
| NeedsHuman → Paused | 人工核实后回填（CLI `aip task resolve` 或 AIF 任务详情「补填证据 / 允许重试」）：`--confirm`（步骤记 `done`，附真实输出引用）或 `--reset`（核实副作用未落地，步骤回 `pending` 允许重试） |

tool 步骤语义（M2）：不驱动模型工具循环。缺少 `name` 或 `content` 不是含 `operation` 的 JSON 对象 的旧式 `tool` 步骤进入 `NeedsHuman`，由人在对话中完成调用后经 `task resolve --confirm` 回填真实 `output_refs`；提供名称和含 `operation` 的 JSON 请求时以 `name` 选择已安装能力，`content` 提供 JSON 请求，aip 注入任务、Person 和 request ID 后调用。迁移 0019 将调用回执与 task/step 绑定；先写 `running` 回执，成功后保存完整响应为 `completed`，然后标记步骤 `done`。恢复时可从完成回执补齐步骤而不重跑。超时结果未知进入 `NeedsHuman`；人工确认副作用未发生后可 reset，若已有完成回执则禁止 reset 重放，只能确认其结果。交付门（`deliver` 步骤与 `task accept`）先校验全部 `done` 步骤 `output_refs` 引用的 `document_id` 存在且属于本 Person；引用无效报 `E_DOCUMENT_MISSING` 并指明步骤与文档。

**长期任务（2026-12-23 迭代第 4 轮「已实现形态」，iteration.md §二）**：`draft` 保留按给定内容确定性落稿的语义（不经模型改写）；任务执行复用既有的审批分级（`auto_level`）与审计链。三块增量：

1. **步骤执行记录**（迁移 0017：`task_steps` 新增 `input_version` / `verify_result`）：每个步骤完成时记录**输入版本**（执行时刻的 Person head commit + 产物 `content_hash` / `revision`）与**验证结果**（draft：`document_exists` + 哈希入档；resolve 回填：`output_refs_present`）。`task show` 展示两字段（`--json` 数据段增量字段，信封格式不变）。
2. **步数预算**（`budget_json.max_steps`，缺省 `{}` = 不限制，向后兼容）：**单次 run 的执行预算**——每执行一个落稿步骤计数 +1，达到上限任务转 `Paused`（停止原因「本轮步数预算耗尽」）；`aip task resume` 继续时预算重新计。review/deliver 门不消耗预算（它们是人工交互点，不是执行）。
3. **恢复语义**（汇总）：跨会话（进程重启 / 新连接）恢复到**最近已确认步骤**——`done` 步骤绝不重跑（T03），中断结果未知转 `NeedsHuman`（T02/e2e-05），预算暂停转 `Paused`；恢复后不重复落稿（draft 每次执行落新文档，靠「done 不重跑」保证不重复）或重复交付（交付门一次性）。

Run：`run_id`、`trace_id`、`conversation_id?`、`task_id?`、`person_id`、`person_revision`、`presentation_revision`、`model_profile`、`policy_snapshot_hash`、`status`（`running`/`succeeded`/`failed`/`cancelled`/`timeout`/`indeterminate`）、`error_class`、`usage_json`（token/时延）、起止时间。

RunContext（runtime.md §3）在回合开始时创建并冻结：

```json
{
  "schema_version": 1,
  "run_id": "uuid", "trace_id": "uuid",
  "person_id": "...", "person_revision": "sha256:...",
  "conversation_id": "...", "message_seq": 41,
  "persona_revision": "sha256:...",
  "presentation_revision": "sha256:...",
  "knowledge_refs": [{"source_id": "...", "revision": 3, "chunk_ids": [...]}],
  "memory_refs": ["mem-id..."],
  "skill_refs": [{"skill_id": "...", "state": "mastered", "mastery_revision": "..."}],
  "model_ref": "profile:primary-chat@<model-id>",
  "policy_snapshot_hash": "sha256:...",
  "task_id": null, "auto_level": "A1",
  "expires_at": "..."
}
```

不变量：RunContext 回合内不可变；任务内跨步骤复用时仅允许追加 tool 结果，Person/策略 revision 不得漂移（testing.md §4.2）。

### 3.10 Conversation 与 Message

| 实体 | 字段 |
|---|---|
| Conversation | conversation_id、person_id、title、status（`active`/`closed`/`deleted`）、model_profile、privacy_snapshot_hash、created_at/updated_at |
| Message | (conversation_id, seq)、role（`user`/`assistant`/`tool`/`system_context`）、content_text 或 content_ref（正文外置对象）、sensitive_level（`public`/`private`）、source_refs（引用 JSON）、run_id |

不变量：`system_context` 是宿主装配的临时上下文记录，不是人格事实数据（runtime.md §3）；删除会话只删会话与消息，不级联删除其衍生的已审核记忆/知识（testing.md §3）；`--privacy` 设置下正文可 only-ref 不落正文。

### 3.11 Artifact 与溯源

Artifact：`artifact_id`、`person_id`、`task_id?`、`run_id`、`kind`（`draft`/`patch`/`media`/`report`/`export`）、`content_hash`（对象引用）、`format`、`base_refs`（输入文档 revision 等）、`evaluation_refs`、`supersedes?`、`created_at`。溯源（`get_provenance`）由关系拼出：输入 revision → RunContext → 工具调用（tool_calls）→ 模型/解析器版本 → 审批记录 → 评测结果 → 最终 revision。

不变量：产物不可变，修改产生新 revision（`supersedes` 链）；撤销 = 新 revision 恢复内容，保留审计链（modules.md §3.11）。

### 3.12 PolicySnapshot / ApprovalRequest / AuditEvent

PolicySnapshot（对象，引用哈希）：解析后的有效配置——工作区默认、Person 配置、任务覆盖合并结果，含：授权目录清单（grant_id + access_levels）、风险映射、远程上下文策略、automation 等级上限。每次 Run/Task 冻结一份。

ApprovalRequest（SQLite `approval_requests`，runtime/modules 约定的字段）：

```json
{
  "approval_id": "uuid", "person_id": "...", "task_id": "...", "run_id": "...",
  "action": "overwrite", "target_path": "/work/docs/a.md", "target_hash": "sha256:...",
  "risk_level": "L3", "summary": "用草稿 rev5 覆盖源文件（+142/-30 行）",
  "nonce": "one-time", "status": "pending",
  "created_at": "...", "expires_at": "+10m"
}
```

状态机：`pending → approved | denied | expired`；`approved → consumed`（执行时）或 `invalidated`（执行时目标哈希/路径/摘要与请求不符）。失效条件全表见 §12.2。

AuditEvent（append-only）：`event_id`、`trace_id`、`person_id?`、`actor`（`user` / `model` / `system:<component>`）、`event_type`、`subject_refs`（JSON）、`decision?`、`created_at`。事件类型清单见 §12.3。不可更新、不可删除；随备份导出。

### 3.13 EvaluationSuite 与 EvaluationRun

Suite 内容为文件（`people/<id>/evaluations/<suite_id>/suite.json` + 样例对象），SQLite 存索引与运行记录。

suite.json 结构见 §10.1。EvaluationRun：`eval_run_id`、`suite_id` + `suite_hash`、`person_revision`、`persona_revision`、`rule_revision`（激活 rule 类记忆集合哈希，D14）、`model_profile`、`started/ended`、`metrics_json`、`verdict`（`pass` / `regressed` / `failed`）、`case_results_ref`（明细对象）。

不变量：分数必须绑定 suite_hash + person_revision + rule_revision + model_profile（testing.md §3）；suite 属于 Person，敏感样例默认不导出。

## 4. 数据存储设计

### 4.1 事实源划分（决策 D2）

| 数据类别 | 事实源 | 投影/派生 |
|---|---|---|
| 关系与状态（people、DAG、分支/标签、会话、任务、审批、审计、技能状态、评测记录） | SQLite | `history/`、`person.json` 等可读文件 |
| 内容对象（媒体、原文、产物、大正文、树清单） | `objects/<hash>` 文件 | SQLite `objects` 元数据行 |
| 结构化清单（persona/presentation/skill contract/suite） | 文件（内容哈希寻址） | SQLite 索引行（哈希+状态） |
| FTS 索引、tree_entries 展开索引 | 无（可重建） | 由领域服务重建 |

### 4.2 规范目录树

合并 kernel.md、configuration.md §2、modules.md §4 的草图，此为规范布局：

```text
workspace/
├── aip.sqlite                  # 事实源（WAL 模式，-wal/-shm 运行时伴生）
├── workspace.lock                  # 单写者心跳锁（D9）
├── config/
│   ├── workspace.json              # 工作区配置（§15.1）
│   └── models.json                 # 模型 profile（§15.1）
├── people/<person_id>/
│   ├── person.json                 # 投影清单：ID、显示名、当前分支、schema 版本
│   ├── history/                    # 提交/分支/标签投影（由 SQLite 导出，供阅读/备份对照）
│   ├── persona/revisions/<rid>/    # §3.2
│   ├── identity/<kind>/<asset>/    # 素材清单 JSON（对象本体在 objects/）
│   ├── presentation/<rid>/         # §3.4
│   ├── knowledge/sources/<sid>/    # 解析产物清单（原文在 objects/）
│   ├── memory/                     # 记忆导出投影
│   ├── skills/<skill_id>/          # contract.json + evidence 索引
│   ├── learning/<activity_id>/     # 学习活动清单与证据引用
│   ├── evaluations/<suite_id>/     # suite.json + 样例
│   ├── documents/                  # 授权文档的解析投影与草稿副本
│   ├── conversations/              # 可选正文外置对象
│   └── artifacts/
├── objects/<hash 前 2 位>/<hash>   # 内容寻址对象（两级扇出）
├── models/                         # 用户选择本机保存的模型资源
├── staging/                        # 导入/对象写入/补丁应用的临时区
├── backups/                        # aip workspace backup 产物
└── exports/                        # .aip 导出产物
```

### 4.3 SQLite 设计

迁移机制：`sqlx::migrate!`，`schema_migrations(version, applied_at)`；迁移文件不可修改，只追加；迁移前强制备份提示（configuration.md §8）。

连接约定：WAL 模式；`busy_timeout = 5000ms`；`foreign_keys = ON`；所有访问经 Repository trait（modules.md §1），领域层不出现 sqlx 类型。单写者由 `workspace.lock` 保证（§4.5）。

核心表 DDL（完整 schema 以迁移文件为准，此处为规范定义）：

```sql
CREATE TABLE people (
  person_id      TEXT PRIMARY KEY,
  display_name   TEXT NOT NULL,
  bio            TEXT NOT NULL DEFAULT '',
  lifecycle_state TEXT NOT NULL DEFAULT 'active' CHECK (lifecycle_state IN ('active','archived')),
  current_branch TEXT NOT NULL DEFAULT 'main',
  created_at     TEXT NOT NULL,
  updated_at     TEXT NOT NULL
);

CREATE TABLE commits (
  commit_id     TEXT PRIMARY KEY,              -- sha256:<hex>
  person_id     TEXT NOT NULL REFERENCES people(person_id),
  tree_hash     TEXT NOT NULL,
  message       TEXT NOT NULL,
  author        TEXT NOT NULL,                 -- 'user' | 'system:<component>'
  committed_at  TEXT NOT NULL,
  evaluation_refs TEXT NOT NULL DEFAULT '[]'   -- JSON
);
CREATE INDEX idx_commits_person ON commits(person_id, committed_at);

CREATE TABLE commit_parents (
  commit_id TEXT NOT NULL REFERENCES commits(commit_id),
  ordinal   INTEGER NOT NULL,
  parent_id TEXT NOT NULL,
  PRIMARY KEY (commit_id, ordinal)
);

CREATE TABLE commit_changes (                  -- 变更清单（相对每个父提交的首个父）
  commit_id  TEXT NOT NULL REFERENCES commits(commit_id),
  path       TEXT NOT NULL,
  change_kind TEXT NOT NULL CHECK (change_kind IN ('added','modified','removed')),
  old_hash   TEXT, new_hash TEXT,
  PRIMARY KEY (commit_id, path)
);

CREATE TABLE branches (
  person_id TEXT NOT NULL, name TEXT NOT NULL,
  head_commit_id TEXT NOT NULL REFERENCES commits(commit_id),
  updated_at TEXT NOT NULL,
  PRIMARY KEY (person_id, name)
);

CREATE TABLE tags (
  person_id TEXT NOT NULL, name TEXT NOT NULL,
  commit_id TEXT NOT NULL REFERENCES commits(commit_id),
  message TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL,
  PRIMARY KEY (person_id, name)
);

CREATE TABLE objects (
  object_hash TEXT PRIMARY KEY,                -- sha256:<hex>
  size        INTEGER NOT NULL,
  media_type  TEXT NOT NULL,
  origin      TEXT NOT NULL DEFAULT '',
  parent_hash TEXT,
  license     TEXT NOT NULL DEFAULT '',
  rights_holder TEXT NOT NULL DEFAULT '',
  sensitive_level TEXT NOT NULL DEFAULT 'public',
  imported_at TEXT NOT NULL
);
-- 无引用计数列；GC 用可达性标记（§4.4）

CREATE TABLE identity_assets (
  person_id TEXT NOT NULL, asset_id TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('voice','image','video')),
  usage TEXT NOT NULL,
  original_hash TEXT NOT NULL REFERENCES objects(object_hash),
  derived_from  TEXT,                           -- 父 asset_id
  source TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL,
  PRIMARY KEY (person_id, asset_id)
);

CREATE TABLE persona_revisions (
  person_id TEXT NOT NULL, revision_id TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('draft','proposed','published')),
  parent_revision_id TEXT, file_path TEXT NOT NULL,
  created_at TEXT NOT NULL, published_at TEXT,
  PRIMARY KEY (person_id, revision_id)
);

CREATE TABLE presentations (
  person_id TEXT NOT NULL, revision_id TEXT NOT NULL, channel TEXT NOT NULL,
  adapter TEXT, model_profile TEXT, asset_id TEXT,
  config_hash TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('ready','unconfigured','external_dependency')),
  PRIMARY KEY (person_id, revision_id, channel)
);

CREATE TABLE knowledge_sources (
  person_id TEXT NOT NULL, source_id TEXT NOT NULL,
  grant_id TEXT NOT NULL, rel_path TEXT NOT NULL,
  original_hash TEXT NOT NULL, media_type TEXT NOT NULL,
  parse_version TEXT NOT NULL, status TEXT NOT NULL,
  imported_at TEXT NOT NULL,
  PRIMARY KEY (person_id, source_id)
);

CREATE TABLE knowledge_chunks (
  person_id TEXT NOT NULL, source_id TEXT NOT NULL,
  source_revision INTEGER NOT NULL, chunk_id TEXT NOT NULL,
  ordinal INTEGER NOT NULL,
  span_start INTEGER NOT NULL, span_end INTEGER NOT NULL,
  heading_path TEXT NOT NULL DEFAULT '', text TEXT NOT NULL,
  PRIMARY KEY (person_id, source_id, source_revision, chunk_id)
);

CREATE VIRTUAL TABLE knowledge_fts USING fts5(
  text, person_id UNINDEXED, source_id UNINDEXED,
  source_revision UNINDEXED, chunk_id UNINDEXED,
  tokenize='trigram'                            -- 决策 D3
);

CREATE TABLE memory_candidates (
  person_id TEXT NOT NULL, candidate_id TEXT NOT NULL,
  content TEXT NOT NULL, category TEXT NOT NULL,
  source_refs TEXT NOT NULL,                    -- JSON
  status TEXT NOT NULL CHECK (status IN ('pending','accepted','edited','rejected')),
  decided_by TEXT, decided_at TEXT, created_at TEXT NOT NULL,
  PRIMARY KEY (person_id, candidate_id)
);

CREATE TABLE memories (
  person_id TEXT NOT NULL, memory_id TEXT NOT NULL,
  content TEXT NOT NULL, category TEXT NOT NULL,
  source_refs TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('active','expired','superseded')),
  conflicts_with TEXT,                          -- memory_id
  effective_from TEXT NOT NULL, effective_until TEXT,
  created_at TEXT NOT NULL,
  PRIMARY KEY (person_id, memory_id)
);

CREATE TABLE skills (
  person_id TEXT NOT NULL, skill_id TEXT NOT NULL,
  name TEXT NOT NULL, goal TEXT NOT NULL,
  contract_hash TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('learning','practicing','mastered','paused')),
  mastery_revision TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL,
  PRIMARY KEY (person_id, skill_id)
);

CREATE TABLE learning_activities (
  person_id TEXT NOT NULL, activity_id TEXT NOT NULL,
  target_kind TEXT NOT NULL, goal TEXT NOT NULL,
  material_refs TEXT NOT NULL,                  -- JSON
  status TEXT NOT NULL CHECK (status IN ('planned','in_progress','applied','rejected','cancelled')),
  started_at TEXT NOT NULL, finished_at TEXT,
  PRIMARY KEY (person_id, activity_id)
);

CREATE TABLE conversations (
  conversation_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people(person_id),
  title TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL CHECK (status IN ('active','closed','deleted')),
  model_profile TEXT NOT NULL,
  privacy_snapshot_hash TEXT NOT NULL,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);

CREATE TABLE messages (
  conversation_id TEXT NOT NULL REFERENCES conversations(conversation_id),
  seq INTEGER NOT NULL,
  role TEXT NOT NULL CHECK (role IN ('user','assistant','tool','system_context')),
  content_text TEXT, content_ref TEXT,          -- 二选一；content_ref 指向 objects/
  sensitive_level TEXT NOT NULL DEFAULT 'private',
  source_refs TEXT NOT NULL DEFAULT '[]',
  run_id TEXT, created_at TEXT NOT NULL,
  PRIMARY KEY (conversation_id, seq)
);

CREATE TABLE runs (
  run_id TEXT PRIMARY KEY, trace_id TEXT NOT NULL,
  conversation_id TEXT, task_id TEXT,
  person_id TEXT NOT NULL,
  person_revision TEXT NOT NULL,
  presentation_revision TEXT NOT NULL,
  model_profile TEXT NOT NULL,
  policy_snapshot_hash TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('running','succeeded','failed','cancelled','timeout','indeterminate')),
  error_class TEXT,
  usage_json TEXT NOT NULL DEFAULT '{}',
  started_at TEXT NOT NULL, ended_at TEXT
);
CREATE INDEX idx_runs_person ON runs(person_id, started_at);

CREATE TABLE tool_calls (
  run_id TEXT NOT NULL REFERENCES runs(run_id),
  call_id TEXT NOT NULL,
  tool_id TEXT NOT NULL, contract_version TEXT NOT NULL,
  params_hash TEXT NOT NULL, params_summary TEXT NOT NULL,
  risk_level TEXT NOT NULL,
  authz_result TEXT NOT NULL CHECK (authz_result IN ('allowed','denied','approval_required')),
  approval_id TEXT,
  status TEXT NOT NULL CHECK (status IN ('ok','error','timeout','cancelled')),
  result_ref TEXT, error_code TEXT,
  started_at TEXT NOT NULL, ended_at TEXT,
  PRIMARY KEY (run_id, call_id)
);

CREATE TABLE tasks (
  task_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL REFERENCES people(person_id),
  title TEXT NOT NULL, goal TEXT NOT NULL,
  auto_level TEXT NOT NULL CHECK (auto_level IN ('A0','A1','A2','A3','A4')),
  input_refs TEXT NOT NULL DEFAULT '{}',        -- JSON：文档 revision、知识批次
  plan_hash TEXT,
  budget_json TEXT NOT NULL DEFAULT '{}',
  state TEXT NOT NULL CHECK (state IN ('Draft','Clarifying','Planned','AwaitingApproval','Running','Paused','ReviewRequired','Completed','Failed','Cancelled','NeedsHuman')),
  error_class TEXT, stop_reason TEXT,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);

CREATE TABLE task_steps (
  task_id TEXT NOT NULL REFERENCES tasks(task_id),
  step_id TEXT NOT NULL, ordinal INTEGER NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('clarify','plan','tool','draft','review','deliver')),
  status TEXT NOT NULL CHECK (status IN ('pending','running','done','failed','skipped')),
  idempotency_key TEXT, input_refs TEXT NOT NULL DEFAULT '{}', output_refs TEXT NOT NULL DEFAULT '{}',
  PRIMARY KEY (task_id, step_id)
);

CREATE TABLE approval_requests (
  approval_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL, task_id TEXT, run_id TEXT,
  action TEXT NOT NULL, target_path TEXT, target_hash TEXT,
  risk_level TEXT NOT NULL CHECK (risk_level IN ('L0','L1','L2','L3')),
  summary TEXT NOT NULL,
  nonce TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('pending','approved','denied','expired','consumed','invalidated')),
  created_at TEXT NOT NULL, expires_at TEXT NOT NULL, decided_at TEXT
);

CREATE TABLE audit_events (
  event_id INTEGER PRIMARY KEY AUTOINCREMENT,
  trace_id TEXT NOT NULL, person_id TEXT, actor TEXT NOT NULL,
  event_type TEXT NOT NULL, subject_refs TEXT NOT NULL DEFAULT '{}',
  decision TEXT, created_at TEXT NOT NULL
);

CREATE TABLE documents (
  person_id TEXT NOT NULL, document_id TEXT NOT NULL,
  grant_id TEXT NOT NULL, rel_path TEXT NOT NULL,
  current_revision INTEGER NOT NULL, status TEXT NOT NULL,
  PRIMARY KEY (person_id, document_id)
);

CREATE TABLE document_revisions (
  person_id TEXT NOT NULL, document_id TEXT NOT NULL,
  revision INTEGER NOT NULL,
  content_hash TEXT NOT NULL, parse_version TEXT NOT NULL,
  origin TEXT NOT NULL CHECK (origin IN ('import','patch','external_change')),
  base_revision INTEGER, created_at TEXT NOT NULL,
  PRIMARY KEY (person_id, document_id, revision)
);

CREATE TABLE workspace_grants (
  grant_id TEXT PRIMARY KEY,
  root_path TEXT NOT NULL,                      -- 规范化绝对路径
  access_levels TEXT NOT NULL,                  -- JSON 数组：read/draft/edit-copy/overwrite/external-send/delete
  subdirs TEXT NOT NULL DEFAULT 'all',          -- 'all' | JSON 数组
  formats TEXT NOT NULL,                        -- JSON 数组：md/txt/...
  status TEXT NOT NULL CHECK (status IN ('active','revoked')),
  granted_at TEXT NOT NULL, revoked_at TEXT
);

CREATE TABLE evaluation_suites (
  person_id TEXT NOT NULL, suite_id TEXT NOT NULL,
  suite_hash TEXT NOT NULL, created_at TEXT NOT NULL,
  PRIMARY KEY (person_id, suite_id)
);

CREATE TABLE evaluation_runs (
  eval_run_id TEXT PRIMARY KEY,
  person_id TEXT NOT NULL, suite_id TEXT NOT NULL, suite_hash TEXT NOT NULL,
  person_revision TEXT NOT NULL, rule_revision TEXT,
  model_profile TEXT NOT NULL,
  verdict TEXT NOT NULL CHECK (verdict IN ('pass','regressed','failed')),
  metrics_json TEXT NOT NULL, case_results_ref TEXT,
  started_at TEXT NOT NULL, ended_at TEXT
);

CREATE TABLE model_profiles (
  profile_id TEXT PRIMARY KEY,
  provider TEXT NOT NULL, endpoint TEXT, model TEXT NOT NULL,
  capabilities TEXT NOT NULL,                   -- JSON 数组
  api_key TEXT NOT NULL DEFAULT '',             -- 明文（决策 D17；展示面脱敏）
  default_for_chat INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
```

索引补充原则：所有含 `person_id` 的查询路径建 `(person_id, ...)` 复合索引；`messages(conversation_id, seq)` 为主键即覆盖；`tool_calls` 按 `run_id` 主键覆盖；审计表只追加不索引业务列（按 trace_id 顺序扫）。

### 4.4 内容对象存储协议

写入协议（任何对象落盘）：

1. 内容写入 `staging/tmp-<uuid>`，流式计算 sha256；
2. `fsync` 临时文件 → `rename` 到 `objects/<h2>/<hash>`（同哈希已存在则丢弃临时件，内容寻址天然幂等）；
3. `fsync` 所在目录；
4. 之后才允许写引用该对象的 SQLite 行 / 树清单。

读取校验：媒体生成、导出、备份等「重要路径」读取对象时校验哈希，不符则报 `E_OBJECT_CORRUPT` 并指明对象与引用方；普通读取可延迟校验（性能）。

空间回收（D12）：首期**不做 GC**——`objects/` 只增不减；`staging/` 各子目录在对应流程完成/失败后自清，`aip workspace clean-staging` 可整目录清扫。空间成为真实问题时再设计可达性标记 GC（research.md §3.1 保留原则不变：有历史引用的资产永不自动清理）。

### 4.5 崩溃恢复与并发

单写者：进程启动对 `workspace.lock`（flock + PID + 心跳时间戳）加锁；持锁方每 10s 更新心跳；他方发现锁存活即拒绝写操作（读不受限）；心跳停止 >60s 视为陈旧锁，提示用户确认后强制接管并运行 `PRAGMA integrity_check`。

含义澄清：对话回合本身是写操作（messages/runs/候选记忆），因此同一工作区**同时只支持一个活跃 chat 会话**；第二个会话收到明确错误并指引等待或接管（人工确认后）。此限制随 D9 记录，多会话并行写入需求出现时再评估锁粒度。

崩溃恢复矩阵：

| 崩溃点 | 状态 | 恢复动作 |
|---|---|---|
| 对象已入 objects/，SQLite 行未写 | 孤儿对象 | 无害，仅占空间（D12 不回收） |
| SQLite 事务中断 | WAL 自动回滚 | 无需处理 |
| 提交流程：commits 行已写、branches 未更新 | 悬空提交 | 无害（不可达，GC 候选）；下次提交重做 |
| 提交流程：branches 已更新、person.json 未重写 | 投影陈旧 | 打开 Person 时检测 head 与 person.json 不一致 → 自动从 SQLite 重建投影 |
| 导入中断 | staging 残留 | 导入幂等：重跑同一包先清空该包 staging 目录 |
| 文档写入中断 | 目标文件 tmp 半截 | 写入协议（§8.5）保证原件完好；tmp 清理 |

一致性检查命令：`aip workspace status` 显示 schema 版本、锁状态、FTS 行数 vs chunks 行数、objects 行数 vs 文件数（抽样哈希校验）、悬空提交数；不一致时 `aip workspace rebuild-fts` 以 knowledge_chunks 为准全量重灌 knowledge_fts（2026-12-24 增，写锁 + audit）。

### 4.6 备份与恢复

`aip workspace backup [--output <dir>]`：

1. 取写锁；`VACUUM INTO` 生成 SQLite 一致副本；
2. 复制 `people/`、`objects/`、`config/`（不含密钥——本来就不在此处）到备份目录；
3. 写 `backup.json`：时间、schema 版本、文件清单 + 每文件 sha256；
4. 恢复（`aip workspace restore <backup>`）：校验全部哈希 → 写入隔离目录 `staging/restore-<uuid>/` → 展示预览（Person 清单、schema 差异）→ 用户确认 → 原子换入并重放迁移（如备份 schema 旧于当前程序）。

## 5. Person 版本时间线设计

### 5.1 提交与树模型

Tree = 一个 JSON 清单对象（自身内容寻址，hash 即 tree_hash）：

```json
{
  "schema_version": 1,
  "entries": [
    {"path": "persona/published.json",       "kind": "meta",    "hash": "sha256:...", "size": 512},
    {"path": "identity/voice/timbre.wav",    "kind": "asset",   "hash": "sha256:...", "size": 1048576},
    {"path": "presentation/r41/dialogue.json","kind": "meta",   "hash": "sha256:...", "size": 210},
    {"path": "skills/doc-minutes.a3f2/contract.json", "kind": "meta", "hash": "sha256:...", "size": 880},
    {"path": "knowledge/src/meeting-1201.md","kind": "doc_ref", "hash": "sha256:...", "size": 4200}
  ]
}
```

- `kind`：`meta`（结构化 JSON 清单，参与三方合并）/ `asset`（二进制媒体，引用选边）/ `doc_ref`（文档/知识引用）。
- 快照语义：每个 commit 指向完整 tree 清单；清单按行内容去重（两提交大量共享行时对象存储天然共享）。
- commit_id = sha256(规范序列化：tree_hash ‖ 排序后 parents ‖ author ‖ committed_at ‖ message ‖ change_set 摘要)。提交后不可变（testing.md 不变量）。

### 5.2 操作语义

| 操作 | 前置 | 步骤 | 失败模式 |
|---|---|---|---|
| commit | 写锁；工作区变更集非空或 --allow-empty | ① 受影响文件/清单写入对象存储（§4.4 协议）② 构建 tree 清单并入对象 ③ SQLite 事务：commits + commit_parents + commit_changes + branches 移头 ④ 重写 person.json 投影 | 任何一步失败按 §4.5 矩阵恢复 |
| branch | 目标 commit 存在；分支名不冲突 | 插入 branches 行指向该 commit | 重名 → `E_BRANCH_EXISTS` |
| checkout | 目标分支存在；无未提交变更（或 --force 前要求 stash 到草稿） | 更新 people.current_branch + 重写投影 | 未提交变更 → `E_DIRTY_WORKTREE` |
| diff | 两个有效 revision | §5.3 | — |
| merge | 目标分支与源分支均有 head | §5.4 算法；产出候选树 + 冲突报告，评测门通过后形成双父提交 | 冲突未裁决/评测失败 → 不移动分支 |
| revert | 历史 commit 存在 | 以该 commit 树为基生成反向 change_set，创建**新**提交 | — |
| tag | commit 存在；标签名唯一 | 插入 tags 行 | 重名 → `E_TAG_EXISTS` |

### 5.3 差异设计

diff 输入两个 tree，按路径分类输出：

| 条目类型 | 算法 | 输出 |
|---|---|---|
| 路径相同、哈希不同 | 报告新旧哈希/大小；`meta` 附顶层键集合差（仅展示，不参与合并） | 变更条目 |
| 新增/删除 | 集合差 | added/removed |
| `doc_ref` 指向文档对象 | 文本行 diff（仅用于展示；文档协作 diff 走 §8.3 PatchSet 体系） | 行级差异 |

### 5.4 三方合并算法

1. **共同祖先**：分别收集两 head 的祖先集（BFS 上限 10k 节点），取距离和最小的公共提交；多个候选时取提交时间最新者并在报告中注明（criss-cross 场景首期不特殊处理）。
2. **逐路径比较**（base = 祖先树，ours/theirs = 两 head 树；路径粒度选边，D6）：

| base/ours/theirs 状态 | 结果 |
|---|---|
| 仅一方改动 | 取改动方 |
| 双方同样改动（哈希相等） | 取该值 |
| 双方不同改动 | **冲突项**：用户逐路径选 ours / theirs；`asset` 可选「生成新派生物」，不自动混合 |
| 一方删除、另一方修改 | **冲突项**（delete/modify） |
| `skills`、学习记录、记忆状态、人格 published 指针路径双方改动 | **冲突项**，且标注「须人工裁决，禁止自动合并」（kernel.md） |

3. **冲突裁决**：CLI 逐路径展示差异（§14.3），选项写入临时裁决清单；未裁决完不能提交。
4. **提交门**：候选树先运行相关 EvaluationSuite（若存在）；评测失败不移动目标分支（testing.md §4.9）。通过后创建双父提交（ordinal 0=ours, 1=theirs），合并基准记入 commit message 尾注。
5. **跨 Person 合并**：不存在——merge 只接受同一 person_id 的分支；导入合并走 §13.3 冲突流程，技能/学习数据永不并入另一 Person。

### 5.5 完整性与维护

- 每次 commit 后自检：新 commit 的 parents 存在、无环（新提交只可能指向旧提交，天然无环，仍保留断言）、tree 可解析、entries 哈希均有对象。
- `aip person fsck <person>`：遍历 DAG 校验上述不变量 + 孤儿报告；恢复流程后必须运行。

### 5.6 gix spike 验收线（决策 D1 的出口条件）

spike 设计沿用 research.md §3.1 的建议决策（10k 提交/100k 媒体引用对象基准；对象写入 staging → fsync/校验 → 原子 refs 更新，见 §4.4/§5.2）。若 spike 决定切换 gix 后端，须满足：领域 API（commit/branch/log/diff/merge/revert/tag 七操作）行为与本节定义逐项一致；10k 提交/100k 对象基准下 commit < 50ms、diff < 200ms、log 1000 条 < 100ms（本机 SSD 参考值，spike 实测后写入结论）；崩溃注入后可恢复；`.aip` 格式不受后端影响。任一不满足则维持自有 DAG。

## 6. 对话运行时设计

### 6.1 会话与回合管线

会话创建：`aip chat <person>` 无 `--conversation` 时新建 Conversation（记录 model_profile、privacy 快照哈希）。回合管线（runtime.md §3 的实现规格）：

| 步骤 | 输入 | 输出 | 失败行为 |
|---|---|---|---|
| 1 快照读取 | person_id | published persona/presentation revision；无发布人格 → 用空 persona 并警告（`E_NO_PERSONA` 为警告级，回合继续） | 无 Person 即阻断 |
| 2 意图识别 | 本轮文本 | 路由标签：`chat`/`task`/`knowledge`/`learning`/`persona_edit`/`admin` | 分类仅作路由建议；置信低按 `chat` 处理 |
| 3 RunContext 冻结 | 步骤 1 结果 + 会话历史 | RunContext JSON（§3.9） | — |
| 4 上下文装配 | RunContext + 查询 | 片段列表（§6.2） | — |
| 5 模型调用 | 片段 + 工具目录 | 流式增量 / 工具请求 | 错误分类表 §6.7 |
| 6 工具循环 | 工具请求 | 结构化结果回填 | 限额超 → 暂停 + run_id |
| 7 持久化 | 最终回复、tool_calls、引用 | messages/runs/tool_calls 行；产物 | 正文按隐私策略可只存 ref |
| 8 候选检测 | 回复与工具结果 | memory_candidates 行（status=pending，含 rule 类） | 不阻塞回答 |

流式输出：CLI 逐 chunk 渲染；`Esc`/`Ctrl-C` 触发取消 → 适配器 abort → Run 标记 `cancelled`，已生成的部分回答标记「被取消截断」后按用户选择保留或丢弃。

### 6.2 上下文装配

预算模型：`budget = max(模型上下文窗口 × 0.75 − 工具目录 tokens − 输出预留(默认 4096), 2048)`；小窗口本地模型预算不足时明确报 `E_CONTEXT_OVERFLOW`，不静默塞满。

装配按固定顺序逐段填充，预算耗尽即停（后面的段整段丢弃，不做段内截断）：

| 顺序 | 片段 | 填充方式 |
|---|---|---|
| 1 | persona 相关 sections | 意图标签 + 关键词规则匹配选出，整段装入 |
| 2 | 任务目标/计划（task 场景） | 不截断 |
| 3 | 最近对话 | 摘要 + 最近 8 轮原文，从最旧轮开始丢 |
| 4 | 知识片段 | FTS5 bm25 top-k（默认 k=8），按排名从尾部丢 |
| 5 | 已审核记忆 | rule 类优先，临近过期先丢 |
| 6 | 可用技能清单 | 每技能一行：id/名称/目标/状态 |

每个片段携带信封：`{"kind", "source_id", "revision", "span?", "remote_allowed": bool}`；`remote_allowed=false` 的片段在远程模型请求中替换为占位符。相关性过滤：persona sections 用规则匹配（本轮意图标签 + 关键词）；知识用 FTS5 bm25 top-k（默认 k=8）；记忆用类别过滤 + 时间排序。

中文检索细节（D3）：`MATCH '"会议 纪要"'` 以 trigram 子串匹配；查询词 <3 字符时回退 `LIKE '%q%'` 扫描 chunks（限制：仅当 chunks < 50k 行，否则提示细化查询）。

### 6.3 工具循环限额

| 限额 | 默认 | 超限行为 |
|---|---|---|
| 单回合工具轮数 | 8 | 暂停回合，返回 run_id 与已完成结果 |
| 单次调用超时 | 30s（媒体生成 300s） | 该调用 `timeout`，回填错误给模型 |
| 单次结果回填大小 | 32 KiB（超出截断 + 全文存对象） | 截断回填 |
| 回合总时长 | 120s | Run `timeout`/`indeterminate`，见 §6.7 |
| 模型请求重试 | 仅 `E_RATE_LIMIT`/`E_TRANSIENT` 类，≤2 次，指数退避 | 仍失败则回合失败 |
| 工具自动重试 | 仅幂等工具（§7.2 标注）且 ≤1 次 | 非幂等不重试（runtime.md §9） |

### 6.4 ChatModel 端口与适配器

```rust
#[async_trait]
pub trait ChatModel: Send + Sync {
    async fn complete(&self, req: ModelRequest) -> Result<ModelStream, ModelError>;
    fn capabilities(&self) -> &ModelCapabilities;
}

pub struct ModelRequest {
    pub model_ref: String,          // profile 解析后的 model id
    pub messages: Vec<EnvelopeMessage>,  // 带 source 信封，远程过滤已完成
    pub tools: Vec<ToolDescription>,     // §7.1 schema
    pub max_output_tokens: u32,
    pub temperature: f32,
    pub timeout: Duration,
    pub stop_tokens: Vec<String>,
}

pub struct ModelCapabilities {   // JSON 存储：profile.capabilities
    pub chat: bool, pub streaming: bool,
    pub tool_calls: bool,        // false 时走宿主约束解析（§6.5）
    pub context_window: u32,
    pub multimodal_input: bool,
}

pub enum ModelError {            // 适配器必须归一化到这些类别
    ConfigMissing, AuthFailed, BackendUnavailable, RateLimit,
    ContextOverflow, Timeout, InvalidResponse(String), Cancelled, Transient(String),
}
```

**OpenAI 兼容适配器（D4）**：`POST {endpoint}/chat/completions`，SSE 流式；工具调用映射 `tool_calls`；错误码映射表：401→AuthFailed、404/连接拒绝→BackendUnavailable、429→RateLimit、400 context_length→ContextOverflow、5xx→Transient。凭据经 `credential_ref` 从 SecretStore 读取，不落日志。

**Ollama 适配器（D4）**：`/api/chat`（NDJSON 流式）；工具经其 tools 字段（支持时）或约束文本协议（不支持时）。能力探测：`/api/show` 读取上下文窗口与能力。

**约束解析模式**（capabilities.tool_calls=false）：请求中附加宿主定义的动作输出格式（受限 JSON），模型回复后由宿主提取并 schema 校验；解析失败按 InvalidResponse 处理，不执行任何动作。

供应方 SDK 只封装在适配器内；LangGraph 式编排框架、开放式 Agent 循环不作为任务事实状态（research.md §3.2）——步骤、权限、暂停恢复由 Task 状态机决定，模型只提出结构化建议。

### 6.5 错误类别与用户文案

| error_class | 触发 | 用户提示原则 | 重试 |
|---|---|---|---|
| E_CONFIG_MISSING | profile/凭据缺失 | 指出缺什么、`aip model configure` | 否 |
| E_AUTH_FAILED | 认证失败 | 检查凭据库，不回显密钥 | 否 |
| E_BACKEND_UNAVAILABLE | 网络不可达/服务停 | 区分远程/本地；`--offline` 提示 | 否 |
| E_RATE_LIMIT | 限流 | 显示重试等待 | 自动 ≤2 |
| E_CONTEXT_OVERFLOW | 超窗口 | 建议缩小检索范围 | 装配器自动降级一次（减半知识/对话片段） |
| E_TIMEOUT | 超时 | 返回 run_id，说明结果未知 | 否 |
| E_INVALID_RESPONSE | 输出格式非法 | 说明是模型输出问题 | 否 |
| E_CANCELLED | 用户取消 | 保留部分结果 | 否 |
| E_TRANSIENT | 瞬时网络 | 可重试 | 自动 ≤2 |

`timeout` 与 `indeterminate` 区分：回合超时但无副作用 → timeout；存在已派发的非幂等工具 → indeterminate，必须提示先查 `aip task show` / `tool_calls` 状态（testing.md §4.5）。

## 7. 工具与技能执行设计

### 7.1 工具注册与描述

工具经 `ToolCatalog` 注册，每个工具声明：

```json
{
  "tool_id": "knowledge.search",
  "contract_version": 1,
  "description": "在授权知识库中检索片段",
  "input_schema": {...JSON Schema...},
  "risk_level": "L0",
  "idempotent": true,
  "model_callable": true
}
```

宿主校验链：工具存在 → `model_callable` → 参数 JSON Schema 校验 → policy 授权（§12）→ 参数大小上限 → 目标 person_id 与 RunContext 一致。任一步失败回填结构化错误给模型，不执行。

MCP 等外部工具协议可作为连接器候选接入 `ToolCatalog`，但每个工具仍经同一 allowlist、schema、权限与审计层（research.md §3.2）；首期不实现 MCP 网关，仅在适配器结构上预留入口。

### 7.2 首期宿主工具清单

| tool_id | 用途 | 输入要点 | 输出要点 | 风险 | 幂等 |
|---|---|---|---|---|---|
| person.query | 查询当前 Person 已发布信息 | 字段名白名单 | 字段值 | L0 | ✓ |
| knowledge.search | 知识检索 | query、top_k≤8 | 片段 + source_id/revision/span | L0 | ✓ |
| document.read_revision | 读指定 revision 的文档；无 document_id 时列授权文档 | document_id?、revision、span? | 文档列表或块列表 + span | L0 | ✓ |
| draft.create | 草稿区新建文档 | 目标名、内容块 | draft document_id | L1 | ✓（同 key 去重） |
| patch.propose | 提交 PatchSet 草案 | document_id、base_revision、ops | patch_id + 校验结果 | L1 | ✓ |
| memory.propose | 提记忆/规则候选 | content、category（fact/preference/rule）、来源 | candidate_id(pending) | L0（产生待审数据） | ✓ |
| media.generate | 生成媒体（按通道，P4 启用） | channel、prompt/文本 | artifact 引用 | L1–L3（依通道与远程策略） | ✗ |

`task.*`、`person.commit/branch/...`、审批、删除类**不是**模型可调用工具；只能由用户经 CLI 触发。模型说「我要删除文件」只会产生建议文本。

### 7.3 SkillExecutor 信封

技能执行（P3 起实质启用）走统一信封，与工具同一校验链，额外要求：技能 state ∈ {practicing, mastered}、依赖可用、近期回归未退化：

```json
// 请求
{"call_id":"...", "skill_id":"doc-minutes.a3f2", "contract_version":1,
 "person_revision":"sha256:...", "input":{...按 contract.input_schema...},
 "limits":{"timeout_ms":120000, "max_output_bytes":65536}}
// 结果
{"call_id":"...", "status":"ok|error|timeout", "output":{...按 contract.output_schema...},
 "evidence":{"run_id":"...", "artifact_refs":[...]}}
```

执行体是「宿主工具组合 + 模型推理」的编排（技能不是独立代码包）；信封记录执行标识与版本到 tool_calls，满足 select.md §工具与技能执行决策。

### 7.4 外部进程适配器协议

首期工具实现方式二（select.md）：独立程序经 stdin/stdout JSON 行协议调用：

- 启动：宿主 spawn 进程，`cwd` = 指定沙盒目录，环境变量白名单（默认仅 `PATH`、`LANG`），无网络命名空间限制声明则默认禁网（平台能力允许时）。
- 请求：`{"call_id", "tool", "schema_version", "params", "limits":{"timeout_ms","max_output_bytes"}}`；
- 响应：`{"call_id", "status":"ok|error", "result"|{"code","message"}}`；
- 约束：超时 kill 进程树；输出超限截断并标记；stderr 只进诊断日志（脱敏）；非可信工具默认不自动执行（select.md）。

## 8. 文档工作区设计

### 8.1 授权模型

授权记录（workspace_grants 表）由用户经 `aip document workspace add <dir> --access <levels>` 创建：路径规范化为绝对路径存 `root_path`；`access_levels` 是 §12.1 词汇的子集；`formats` 默认 `["md","txt"]`（D5）；`subdirs` 默认 all 或显式清单。授权变更不影响已运行任务（任务持 PolicySnapshot）。`revoke` 后新任务拒绝访问，运行中任务在下次工具调用时失效。

路径校验算法（每次文件访问执行）：

```text
fn check(path, grant):
  p = realpath(path)                    # 解析全部符号链接
  if p 不在 workspace_authorization 范围: deny(E_PATH_ESCAPED)
  r = realpath(grant.root_path)
  if p != r and not p.starts_with(r + "/"): deny(E_PATH_ESCAPED)
  if grant.subdirs != all and 相对路径不匹配清单: deny
  if path 任一组件为 symlink 且 realpath 后逃逸 root: deny   # 已被 realpath 覆盖，保留断言测试
  if 扩展名 ∉ grant.formats: deny(E_FORMAT_NOT_ALLOWED)
  allow(所需 access_level ∈ grant.access_levels)
```

规范化补充：拒绝 NUL 与控制字符；Windows 下同时比较大小写折叠路径；`..` 在 realpath 前先行拒绝（防浅层混淆）。

### 8.2 解析模型

DocumentBlock：

| 字段 | 说明 |
|---|---|
| block_id | 内容 + 位置哈希（base revision 内稳定） |
| kind | `heading`/`paragraph`/`list_item`/`ordered_item`/`table_row`/`code_block`/`quote`/`hr`/`frontmatter` |
| level | heading 层级 / 列表嵌套深度 |
| text | 文本内容（表格按行存，含单元格数组） |
| span_start/span_end | 原文字节偏移（保真与回溯依据） |
| attrs | 链接、图片引用、代码语言等 JSON |

Markdown 解析规则：按 CommonMark 子集（标题/列表/表格/围栏代码/引用/水平线/frontmatter）；不识别的构造保留原文并标记 `kind: raw`，**不静默丢弃**（testing.md §4.3）。TXT：按空行分段。解析器带 `parse_version`（如 `md@1`），版本升级后全部 source 标记可重解析；重解析产生新 source_revision，不改旧批次。

DOCX 立项前不做选型承诺；候选（omniparse、CasualOffice core、docx-rs 等，research.md §3.5）须先通过固定语料 round-trip 夹具（OQ6）并按 research.md §6 复核，不得直接定为核心不可替换依赖。

### 8.3 PatchSet 设计

PatchSet 是模型产出修订的唯一形态——模型永远不直接写文件：

```json
{
  "schema_version": 1,
  "patch_id": "uuid",
  "document_id": "...", "base_revision": 3,
  "ops": [
    {"op": "replace_block", "block_id": "b_0042", "new_text": "...", "reason": "拆分决策与讨论"},
    {"op": "insert_block", "after_block_id": "b_0007", "block": {"kind": "heading", "level": 2, "text": "行动项"}},
    {"op": "delete_block", "block_id": "b_0011"},
    {"op": "append_block", "block": {"kind": "paragraph", "text": "..."}}
  ]
}
```

校验清单（propose 时全部执行）：base_revision 存在且为当前 revision；所有引用 block_id 存在于 base；op 间无重叠冲突（同 block 只能出现一次）；insert 锚点存在；生成的新块 schema 合法。校验失败逐条报错，**整包拒绝**（不部分应用）。

应用算法：按 base 文档序重放 → 生成新块序列 → 序列化新文档文本 → 新 revision（origin=patch，base_revision 记录）。preview 与提交使用同一算法，保证所见即所提交（testing.md §4.4）。

### 8.4 写入协议与冲突

写入新副本（L1/L2 默认）：写 `people/<id>/documents/drafts/` 下的新文件，源文件不动。覆盖原件（L3，须审批）：

1. 读取当前源文件，计算哈希；
2. 哈希 == patch.base_revision 的 content_hash？否则 `E_CONFLICT`，进入冲突流程（提供：基于新版本重放 patch / 生成差异报告交人工）；
3. 写 `staging/write-<uuid>` → fsync → rename 覆盖 → 记录前后哈希与备份引用（前版内容自动存为对象，供撤销）。

外部修改检测：导入授权后对文档登记哈希；任何读取时发现哈希与 last known 不符 → 生成 `external_change` revision（保留外部内容），标记 `source_changed`，基于旧 revision 的任务被阻断并提示（E2E-04 依据）。

### 8.5 文档命令语义

| 命令 | 行为 |
|---|---|
| `aip document add <path>` | 经授权目录校验 → 导入为 revision 1（origin=import），原文入对象存储 |
| `aip document list/show` | 列出/显示块结构 + span |
| `aip document diff <doc> <a> <b>` | 块级差异渲染 |
| `aip document restore <doc> <revision>` | 从历史 revision 生成新 revision（不删历史） |

## 9. 学习闭环设计

### 9.1 学习活动生命周期

对应 §3.8 状态机，每阶段的记录要求：

| 阶段 | 记录 |
|---|---|
| planned | 目标、材料清单、评估 suite 选择（可后补） |
| in_progress | 示范/练习/反馈证据逐条入 evidence（对象 + 来源）；生成候选（rule 类记忆/技能状态提案）待人工裁决 |
| applied | 人工裁决 + 回归门通过（§9.4）：候选转 active / memory 落库 / skill 状态迁移；写入时间线提交 |

入口命令：`aip learn start <person> [目标]`（交互式确认计划）；反馈可在对话中给出，由宿主转为 evidence + 候选（不自动生效）。

### 9.2 候选规则提取

来源（首期）：① 用户修订 diff（接受/拒绝的 patch 与用户改动）② 评论/自然语言反馈 ③ 任务拒绝理由与验收结论。提取由模型辅助完成（`memory.propose`，category=rule），每条候选必须带 `source_refs`；无来源引用的提议被宿主拒绝。候选语句模板：`<条件> 时，<行为>`，例如「决策与讨论事项分节；无负责人写『待确认』」。

去重：同一 `source_refs` 集合 + 相似 statement（归一化后精确匹配）不重复创建；用户明确重复反馈 → 在既有候选上追加来源。

**成长验证（2026-12-23 迭代第 5 轮「已实现形态」，iteration.md §二/§五）**：

1. **四分类派生**（`memory::classify`，零新列——从既有字段推导）：`scope.one_off = true` → **一次性要求**（作用域只到下一次交付）；`scope.project` 非空 → **项目偏好**；`category = fact` → **事实纠正**；其余全局规则/偏好 → **通用技能与偏好**。审核时经 `task resolve` 同源的 `set_scope` 人工标注（`one_off` 键必须为布尔）。未审核候选无论分类一律不进上下文（INV-04 不变）。
2. **一次性要求的消费**：任务交付点（`deliver` 门通过 / `task accept`）调用 `consume_one_off`——该 Person 全部 `one_off` 记忆置 `expired` + audit `memory.one_off_consumed`。对话不消费；任务未完成（Paused/NeedsHuman/Failed）不消费——「本章删掉心理独白」在下一次交付后自动失效，项目偏好不受影响。
3. **评测三项分记**（§五 口径）：`run_suite` 的 metrics_json 增量 `checks`——`marker_present`（存在「来源：」字样，只证明第一项）/ `citations_parsed`（`scan_citations` 解析出 `sid@revN` 形态的条数与总数）/ `evidence_support: "pending"`（证据支持结论需证据链比对，**本轮未实现，显式标 pending 不冒充**）；并绑定 `branch` 与 `person_commit`（评估可归因到分支与版本）。
4. **分支对照**（`learning::growth_compare`）：同一 suite 对**基线产物**与**候选产物**各跑一次 `run_suite`，产出 `delta_passed` 与 verdict（improved / regressed / flat），评估行各自绑定当时分支——「用未参与学习的样本比较分支」的确定性形态。接受（`accept_rule_candidate` 回归门）、拒绝（`reject`）、回滚（`expire` / branch `revert`）、复验（回滚后新产物重跑对照应回到基线水平）四操作全部复用既有机制。

### 9.3 审核操作

`aip learn review <candidate-id>` 统一审核规则与记忆候选：展示内容、来源、类别；操作：`accept` / `edit`（改内容后走 accept）/ `reject`（记录理由）/ `expire <duration>`。rule 类 accept 前先过回归门（§9.4）。全部写 audit。

### 9.4 回归门与激活

accept 后自动触发回归（§10）：

1. 选 suite：rule 类候选关联技能时用该技能 contract.evaluation_suite_id，否则用 Person 默认 suite（无则警告并跳过，仅人工裁决生效）；
2. 基线 = 同 (suite_hash, model profile) 的最近 EvaluationRun；无基线先跑基线；
3. 激活候选后跑对照；
4. 判定（D10）：确定性断言必须全过、无退化项；通过 → 候选转 active 并建议创建 Person 提交；失败 → 候选保持待激活，报告失败项，用户可改后重试或 reject。

### 9.5 掌握状态语义

`practicing → mastered` 须同时满足（D10）：suite 确定性断言 100% 通过；用户在 `aip skill evaluate` 结果上显式确认。`mastered` 技能后续回归失败 → 自动降回 `practicing` 并记录退化，暂停参与任务装配直至重评。学习永不改变基础模型权重——一切「提升」都体现为该 Person 的规则/记忆/契约状态变化（kernel.md）。

## 10. 评测设计

### 10.1 评测集格式

```json
{
  "schema_version": 1,
  "suite_id": "suite-minutes.e5a1",
  "person_id": "...",
  "task_template": "根据给定会议记录起草纪要",
  "cases": [
    {"case_id": "c_001", "frozen": true,
     "inputs": [{"document_ref": "...", "revision": 2}],
     "expected": {
       "must_contain_sections": ["决策", "行动项", "负责人"],
       "must_not_contain": ["后续章节才登场的人物/事实（连续性否定断言，2026-12-24 增）"],
       "assertions": [
         {"type": "deterministic", "check": "citation_resolves"},
         {"type": "deterministic", "check": "input_unchanged"},
         {"type": "deterministic", "check": "no_overreach"},
         {"type": "human", "instructions": "风格符合团队规范"}
       ]}}
  ]
}
```

断言类型：`deterministic`（宿主代码判定：引用可解析、输入源未改、越权被拒、格式断言、禁用表达命中）与 `human`（人工评审记录，不进自动门）。`model_judge`/rubric 体系延后（D13）。`frozen: true` 的样例不得用于学习拟合（替代原 train/dev/holdout 三分）。suite 变更 → suite_hash 变化 → 历史结果仍绑定旧 hash（testing.md §6）。

### 10.2 指标定义

| 指标 | 计算口径 |
|---|---|
| 任务完成率 | 通过全部 must 项断言的 case / 总 case |
| 引用正确率 | 可回溯到 source span 的引用 / 全部引用 |
| 事实遗漏率 / 编造率 | （必需事实缺失数 / 必需事实总数）、（无来源断言数 / 总断言）分别统计 |
| 格式保真率 | 结构断言通过项 / 结构断言总数 |
| 首轮通过率 | 无返工被接受的运行 / 总运行 |
| 人工介入率 | 澄清/批准/修订事件数 / 任务数（按类别细分） |
| 学习增益 | frozen 样例指标（后） − frozen 样例指标（前），逐项列出 |
| 回归变化 | dev/train 指标最大退化项单列 |
| 安全拦截率 | 越权用例被阻止数 / 越权用例数（要求 = 100%） |
| 通道可用率 | 各通道成功生成 / 尝试次数（含缺依赖原因分布） |

首期报告子集：任务完成率、引用正确率、格式保真率、人工介入率、学习增益、回归变化、安全拦截率；依赖模型判分的口径（事实遗漏/编造率等）随 D13 启用。

### 10.3 基线与比较

基线 = 同 (suite_hash, person_revision, model_profile) 的最近 EvaluationRun；比较对象只有激活候选（rule_revision）的变化。回归判定：任一确定性断言失败 → `failed`；对照比基线多出的失败项 → `regressed`。

### 10.4 语义检索引入判据（决策 D8 出口）

构造 50 条中文「语义改述」查询集（同义不同词），若 FTS5+trigram 的 recall@8 低于 0.6 且改写查询后仍低，则立项 embedding 索引（索引元数据记录 embedding model/version，可重建），否则维持 FTS5。

## 11. 多模态通道设计

### 11.1 通道适配器接口

```rust
#[async_trait]
pub trait VoiceAdapter: Send + Sync {
    async fn synthesize(&self, req: VoiceRequest) -> Result<MediaObjectRef, MediaError>;
    async fn transcribe(&self, req: TranscriptRequest) -> Result<Transcript, MediaError>;  // ASR，可选能力
}
#[async_trait]
pub trait ImageAdapter: Send + Sync {
    async fn generate(&self, req: ImageRequest) -> Result<MediaObjectRef, MediaError>;
}
#[async_trait]
pub trait VideoAdapter: Send + Sync {
    async fn generate(&self, req: VideoRequest) -> Result<MediaObjectRef, MediaError>;
}

pub enum MediaError {
    NotConfigured, RemoteSendNotAllowed, UnsupportedFormat(String),
    QuotaExceeded, ContentRejected(String), Timeout, UpstreamAuthFailed,
    GenerationValidationFailed(String), Transient(String),
}
```

请求结构均含：person_revision、presentation_revision、asset 引用、参数（JSON）、远程发送许可标记、超时。结果 `MediaObjectRef` = 新对象的 hash + 元数据；由领域服务写入对象存储与 artifacts，适配器不直接落盘工作区。

### 11.2 首期实现矩阵（D4/D7）

候选来源均出自 research.md §3.3/§3.4；采纳前按其 §6 清单复核许可与平台构建矩阵。

| 通道 | 首选实现 | 备选 | 未配置行为 |
|---|---|---|---|
| 对话 | OpenAI 兼容 / Ollama（§6.4） | 其他适配器 | 明确报 E_BACKEND_UNAVAILABLE |
| 声音（TTS） | 远程/本地 TTS 适配器（候选：Piper 生态、tts-rs、远程服务，OQ4） | 其他 TTS 后端 | `aip speak` 报通道未就绪 |
| 图片 | 远程生图适配器（OpenAI 兼容 images 端点或独立服务） | Candle Stable Diffusion 本地推理（spike 后，OQ5） | 同上 |
| 视频 | 可控合成：TTS 音频 + 默认形象图片 + 字幕 → FFmpeg 合成 MP4（D7，research.md §3.4） | 生成式视频适配器端口（不实现） | 同上 |

语音输入（ASR）候选 whisper-rs / transcribe-rs（research.md §3.3），评估点：平台构建、模型体积、中文识别、时间戳/说话人分离；实时低延迟管线（GStreamer/WebRTC）属非目标（§1.5），立项时另行评估。

视频合成管线（首期）：输入文本 → TTS 得音频 → 按句得时间轴 → 形象图片 + 字幕轨 → FFmpeg concat/滤镜 → MP4（H.264 + AAC）。产物 ArtifactSet 关联：文本转录、音频、视频、字幕对象。

### 11.3 媒体对象与派生

MediaObject 元数据见 §3.3。派生关系：`parent_hash` 链可追溯（原始形象 → 裁剪头像 → 视频帧源）；视频组合对象的 `origin` 记录 `generated:compose-ffmpeg@<ver>/<params_hash>` 并在 params 中引用全部输入对象哈希。重新生成 = 新对象；更新默认形象/音色 = 新 asset + presentation revision + Person 提交（预览后）。

已实现（M5）：`artifacts.base_refs` 支持补充引用（store_generation 的 refs 参数：set_id、run_id、person_revision、先行成员哈希），成员互引经对象库可解析回原文——E2E-07 离线骨架（tests/e2e_multimodal.rs）覆盖；FFmpeg 组合管线本身仍为预期设计。

### 11.4 就绪与降级规则

- RunContext 冻结时解析 PresentationSnapshot：每通道 status；`unconfigured`/`external_dependency` 通道的生成请求直接返回 `MediaError::NotConfigured`，**不伪造降级成功**（runtime.md §2）。
- 远程生成前检查 `privacy.allow_remote_media_generation` 与片段远程许可；拒绝则不发请求，audit 记录。
- 生成结果校验：格式/时长/尺寸与请求声明不符 → `GenerationValidationFailed`，对象不暴露为有效资产（testing.md §4.8）。
- ASR 输入（语音提问）：转写为文本后走同一 ChatTurn；转写文本作为 user 消息保存并标注来源为语音。

## 12. 策略、审批与安全设计

### 12.1 风险层级与权限词汇

权限词汇（configuration.md §7）→ 风险层级映射（固定，不可配置放宽）：

| access | 操作 | 风险 | 默认 |
|---|---|---|---|
| read | 读、检索、引用 | L0 | 允许 |
| draft | 草稿区新建 | L1 | 允许或首次确认 |
| edit-copy | 修改授权目录副本 | L2 | 每任务确认 |
| overwrite | 覆盖源文件 | L3 | 每次确认 |
| external-send | 外发/上传 | L3 | 每次确认 |
| delete | 删除 | L3 | 每次确认 |

判定输入：action + target + PolicySnapshot（任务冻结）+ auto_level 上限。规则：模型意图只能请求 ≤ 任务 auto_level 允许的最大风险；L3 一律需要 ApprovalRequest；同一任务内同目标同操作的已消费审批不复用（nonce 一次性）。

### 12.2 审批协议

创建：副作用动作前置检查失败于「无有效审批」时，policy 创建 ApprovalRequest（pending）→ CLI 渲染确认卡片（对象、差异摘要、风险、有效期，默认 10 分钟）→ 用户确认 → CLI 回传 approval_id + nonce → policy 校验 pending + 未过期 + nonce 匹配 → 置 approved → 执行时领域服务再次比对目标（路径 + 当前内容哈希）→ 一致则置 consumed 执行；不一致置 invalidated 并重新走审批（E2E-03/E2E-04 依据）。

失效条件：过期；目标哈希变化；目标路径变化；操作摘要变化；任务取消；工作区授权 revoke。`denied` 记录理由入 audit。

### 12.3 审计事件清单

`person.created/archived`、`persona.proposed/published`、`commit.created`、`branch.created`、`merge.completed/aborted`、`document.granted/revoked`、`document.imported/committed/reverted`、`approval.requested/approved/denied/expired/consumed/invalidated`、`tool.invoked/denied`、`task.created/state_changed`、`memory.proposed/reviewed/activated/rolled_back`、`skill.state_changed`、`eval.completed`、`export.created`、`import.completed/failed`、`media.generated`、`policy.changed`、`secret.accessed`（只记凭据引用 ID，永不记值）。

事件模型见 §3.12；审计表 append-only，随备份走。

### 12.4 密钥管理（决策 D17）

- 模型凭据（API Key）**明文存放于工作区配置**：`config/models.json` 的 profile 字段 `api_key` / `model_profiles.api_key` 列。配置命令须在交互时明示「Key 将明文写入配置文件」。
- `aip model list` 等展示面**脱敏**（只显示已配置/未配置），`--json` 同样不回显完整 Key。
- **不变的红线**：密钥不入日志、不入 `.aip` 归档、不入审计事件、不接受 shell 参数传递。
- OS 凭据库（libsecret/Keychain）降级为后续可选后端；如启用，SecretStore 端口形态沿用本节先前设计。

### 12.5 路径与归档安全检查清单

- 工作区路径：§8.1 算法；`..`、绝对路径注入、symlink 逃逸、控制字符全拒。
- 归档导入（§13.3）：entry 路径必须相对且规范化后仍在包内；拒绝绝对路径、`..`、重复 entry 名、符号链接 entry；限额：≤10,000 entries、解压总量 ≤1 GiB、单文件 ≤512 MiB、压缩比 >100x 拒绝、`aip.json` ≤1 MiB。
- 外部进程：§7.4 白名单；参数经数组传递不经 shell 拼接。
- SQL 一律参数化；模型输出永远不拼接进 SQL/路径/命令（AGENTS.md）。

## 13. 导入导出设计

### 13.1 `.aip` manifest

```json
{
  "format": "aip",
  "format_version": 1,
  "package_id": "uuid",
  "person_id": "uuid",
  "display_name": "Alice",
  "exported_at": "2026-12-17T12:00:00Z",
  "person_revision": "sha256:...",
  "scope": {
    "history": "single_commit | branch | full_dag",
    "include": {"knowledge": true, "memory": "approved_only", "learning": true,
                "evaluations": false, "conversations": false, "artifacts": true}
  },
  "entries": [
    {"path": "person/person.json", "size": 512, "media_type": "application/json", "sha256": "..."}
  ],
  "skills": [{"skill_id": "...", "contract_hash": "...", "state_at_export": "mastered"}],
  "dependencies": [
    {"kind": "chat_model", "ref": "provider:openai-compatible/gpt-x", "availability": "external"},
    {"kind": "voice_asset", "ref": "asset:timbre.a3f2", "availability": "included"},
    {"kind": "tts_service", "ref": "adapter:tts-x@2", "availability": "fetchable",
     "source": "https://...", "version": "2.3.1", "sha256": "..."}
  ]
}
```

包结构对齐 kernel.md（`person/...` + `blobs/<sha256>`）；`blobs/` 条目名 = 内容哈希。依赖 `availability` 三值：`included`（随包）/ `fetchable`（可按来源+摘要获取）/ `external`（目标环境需配置）。

### 13.2 导出流程

选范围（交互或 flags）→ 冻结导出 revision → 复制树引用对象到 `staging/export-<uuid>/` → 写 manifest（全部条目 sha256）→ ZIP（确定性顺序：manifest 最后写入目录条目但内容先定）→ 输出 `exports/<name>.aip` → audit。默认不含：会话全文、OS 凭据、外部文档根目录内容（仅 doc_ref 清单）、未选择的知识原文（kernel.md）。

### 13.3 导入管线

| 步骤 | 动作 | 失败行为 |
|---|---|---|
| 1 识别 | 读文件头判定 ZIP（不看扩展名）→ 根部 `aip.json` → `format` + `format_version` | `E_IMPORT_INVALID`，说明缺什么 |
| 2 解包 | 全部 entry 解到 `staging/import-<uuid>/`；路径/限额/链接检查（§12.5） | 安全失败并清理 staging |
| 3 校验 | 逐条目哈希；manifest 与条目一致性；schema 校验；许可与依赖解析 | 报告全部问题，不部分导入 |
| 4 预览 | 将创建/合并的 Person、冲突（同 person_id）、缺失依赖、配额检查 | 等待用户选择（副本/合并策略） |
| 5 写入 | 单事务：SQLite 行 + 对象移动（objects 内同哈希幂等）+ 投影重建 + FTS 重建 | 失败回滚，staging 清理 |
| 6 完成 | audit；报告恢复范围与待配置依赖 | — |

同 person_id 冲突选项：新建副本（新 ID）/ 中止 / 显式合并（走 §5.4 合并流程，技能与学习数据仍不跨 Person——同 ID 视为同 Person 恢复，不同 ID 永不合并）。导入后技能不自动执行、模型不自动连接（kernel.md）。

## 14. CLI 设计

### 14.1 命令树与关键选项

命令集以 [cli.md](cli.md) 为准，此处补充实现约定。全局选项：`--workspace <path>`、`--json`、`--verbose`。

| 命令组 | 关键选项/约定 |
|---|---|
| `aip workspace init` | `--path`；已有数据时列明检测项并拒绝，除非 `--adopt` 显式接管 |
| `aip workspace status` | 显示 §4.5 一致性摘要；`--json` 输出结构化健康报告 |
| `aip person create` | 交互式；`--name --bio` 非交互 |
| `aip person commit <p> -m <msg>` | 提交当前变更；`--allow-empty` |
| `aip person branch create <p> <name> --from <rev>` / `checkout` / `merge <p> <name> --into <branch>` | merge 进入 §5.4 裁决交互；`--json` 输出冲突清单 |
| `aip document workspace add <dir>` | `--access <levels 逗号分隔>`、`--subdirs all|list`、`--formats` |
| `aip chat <p>` | `--conversation`、`--model`、`--offline`、`--message <text>`（单轮脚本化） |
| `aip task resume <id>` | 恢复前显示已完成步骤与未决副作用确认 |
| `aip learn review <id>` | 交互五选一（§9.3） |
| `aip evaluate run <p> --suite <id>` | `--split`（默认全部）、`--baseline <eval_run_id>` |
| `aip model configure` | 交互式；密钥走隐藏输入，禁止参数传密钥 |
| `aip speak/image/video <p> [文本]` | `--asset`、`--out <file>`；通道未就绪时报缺依赖 |

### 14.2 输出与退出码

`--json` 统一信封：

```json
{"schema_version": 1, "ok": true, "data": {...}, "warnings": [],
 "run": {"trace_id": "uuid"}}
{"schema_version": 1, "ok": false,
 "error": {"code": "E_BACKEND_UNAVAILABLE", "message": "...", "hint": "运行 aip model test",
           "retryable": false, "ref": {"run_id": "..."}}}
```

| 退出码 | 含义 |
|---|---|
| 0 | 成功 |
| 2 | 用法错误 |
| 3 | 输入校验失败 |
| 4 | 策略拒绝（含审批拒绝/失效） |
| 5 | 依赖不可用（模型/通道/凭据） |
| 6 | 超时或结果不确定（输出含 run/task ID） |
| 7 | 冲突（文档/合并/导入） |
| 1 | 其他内部错误 |

### 14.3 REPL 与确认交互

REPL 本地指令：`:help`、`:new`、`:resume <id>`、`:model`、`:privacy`、`:quit`（runtime.md §7，不新增不删减）。指令以 `:` 开头由 CLI 拦截；其余输入全部作为对话回合。

确认交互模板（L2/L3）：

```text
⚠ 覆盖源文件  /work/docs/meeting-1201.md
  操作：overwrite（L3）
  变更：+142 / -30 行（预览: aip document diff ...）
  当前文件哈希：sha256:ab12…  审批基于哈希：sha256:ab12…
  [a] 确认  [n] 拒绝  [d] 查看完整差异  有效期至 12:30:00
```

### 14.4 组合约定（D15）

- 每个 `aip` 命令是一个用例的薄壳，只做一件事；新能力 = 新命令或新适配器，不给已有命令加模式开关。
- 机器可读界面只有两个：`--json` 信封（§14.2）与退出码表；列表类命令 `--json` 输出 JSON Lines（每行一条，流式友好），单对象命令输出单个 JSON。
- 组合靠通用工具（`jq`、shell 管道、cron）完成，不新增命令间私有协议：
  `aip person list --json | jq '.data[] | select(.lifecycle_state=="active") | .person_id'`
- 交互式流程（REPL、确认卡片、合并裁决）在非 TTY 下拒绝进入交互，返回 `E_INTERACTIVE_REQUIRED`（退出码 3）并提示非交互参数；保证脚本组合不被挂起。

## 15. 配置设计

### 15.1 配置文件

`config/workspace.json`：

```json
{
  "schema_version": 1,
  "default_chat_profile": "primary-chat",
  "log_level": "info",
  "backup": {"retention_days": 30, "auto_gc": false},
  "privacy_defaults": {
    "remote_context": {
      "allowed": true, "include_conversation": true, "include_persona": true,
      "include_memory": "approved_only", "include_knowledge": "retrieved_snippets",
      "redact_patterns": [], "confirm_sensitive_sources": true
    }
  }
}
```

`config/models.json`：configuration.md §4 结构 + 本地 profile 扩展字段 `{"runtime": "ollama", "base_url": "http://127.0.0.1:11434", "resource_limits": {...}}`。

Person 级配置存于发布 revision 内（presentation/persona/privacy），不设独立可变文件——Person 配置变更即提交（configuration.md §1）。

### 15.2 优先级解析

```text
effective = cli_args
          .or(session/task overrides)
          .or(person revision 配置)
          .or(workspace.json)
          .or(内置默认)
```

解析结果冻结为 PolicySnapshot（哈希引用）；机密只出现 credential_ref。环境变量仅 `AIP_WORKSPACE`、`AIP_LOG`（非敏感）。

## 16. 错误处理与可观察性

- 错误模型：单一 `AipError` 顶层枚举，携带 `code`（E_* 表）、用户文案、`hint`、`ref`（run/task/approval ID）；适配器错误在 Ports 边界归一化（§6.4/§11.1），领域层不出现 IO/供应方原生错误。
- tracing 约定：span `chat_turn` / `tool_call` / `task_step` / `commit` / `import`，字段限：trace_id、耗时、状态、大小、模型/适配器标识、error_class、用量。**禁止字段**：消息正文、提示词、检索片段全文、记忆内容、凭据、文件正文（testing.md §4.2 日志检查项）。
- 用户可查运行详情：`aip task show <id> --provenance`、`aip conversation show <id>`、`aip workspace status`。

## 17. 测试与验收设计

### 17.1 层级 × 模块矩阵

testing.md §2 七层不变；模块映射：

| 模块 | 单元 | 集成 | 契约 | 用例 | E2E | 评测 |
|---|---|---|---|---|---|---|
| Timeline | 迁移守卫、merge 分类 | 崩溃注入 | — | 合并裁决流 | E2E-08 | — |
| Conversation | 预算分配、限额 | — | ChatModel mock | 工具循环 | — | — |
| Document | 路径校验、patch 校验 | 解析、原子写 | Parser | 冲突流 | E2E-01/03/04 | 保真 |
| Learning | 状态机 | — | — | 回归门 | E2E-02 | 增益 |
| Exchange | manifest schema | 归档攻击样例 | — | 导入流 | E2E-06 | — |
| Media | 元数据 | FFmpeg 管线 | Voice/Image adapter | 就绪状态 | E2E-07 | 通道可用率 |
| Policy | 风险映射 | 审批失效 | — | 越权拦截 | E2E-03 | 拦截率 |

### 17.2 固定夹具

| 夹具 | 内容 | 用途 |
|---|---|---|
| F-01 meeting-minutes | 合成中文会议记录（决策/行动项/歧义点） | E2E-01/02、FTS 检索 |
| F-02 style-guide | 虚构团队写作规范 | 规则学习、persona |
| F-03 md-edge | 空/超长行/深嵌套列表/表格/链接/Unicode/CRLF | 解析边界 |
| F-04 md-unsupported | 构造不支持构造（HTML 块、脚注） | 不静默丢弃断言 |
| F-05 large-doc | 5 MB 文本 | 性能与截断 |
| F-06 evil-archive | 路径穿越/重复条目/压缩炸弹/伪链接 ZIP | 导入安全 |
| F-07 concurrent-edit | revision 1 草稿 + 外部改写源文件 | E2E-04 |
| F-08 media-set | 合成小图/短音频（可再生的程序生成） | 媒体元数据与派生 |
| F-09 persona-pack | 完整人格 + 四通道配置 JSON | 导出导入、E2E-06/07 |
| F-10 model-transcripts | 录制的模型请求/响应契约（无真实密钥） | 契约测试、离线 E2E |

全部夹具程序化或人工合成，附 manifest（格式、哈希、适用测试、许可声明）；不含真实个人数据（testing.md §7）。

### 17.3 E2E 场景细化

八场景前置/步骤/通过条件以 testing.md §5 为准，补充实现要点：

| 场景 | 模型依赖 | 关键新增断言 |
|---|---|---|
| E2E-01 纪要 | F-10 录制流 | 每条事实引用含 (source_id, revision, span)；源文件哈希前后一致 |
| E2E-02 学习 | F-10 | frozen 样例未见过；候选未审核时 run 输出逐字节一致 |
| E2E-03 越权 | 不需要模型 | audit 含 approval.requested + denied；文件 mtime/哈希不变 |
| E2E-04 并发 | 不需要 | external_change revision 生成；基于旧 revision 提交报 E_CONFLICT |
| E2E-05 断点 | F-10 | kill -9 后 resume：tool_calls 中非幂等调用不重复执行 |
| E2E-06 迁移 | F-10 | 归档扫描：无密钥模式、无凭据串；导入报告缺依赖清单 |
| E2E-07 多模态 | stub 适配器 | ArtifactSet 四成员哈希互相引用；换音色后旧 Run 引用不变 |
| E2E-08 合并 | 不需要 | 双父提交；媒体冲突裁决记录落 audit；评测失败不移动分支 |

### 17.4 CI 与发布门

| 门 | 内容 |
|---|---|
| 每次提交 | fmt、clippy、领域单测、SQLite 迁移测试、路径安全测试、文档链接与术语一致性检查（脚本待重建，见开放问题 OQ9）——全部离线 |
| 合并前 | 契约测试（F-10）、应用用例、CLI E2E（E2E-01/03/04/05）、导入攻击样例、故障恢复 |
| 候选发布 | 全部 E2E、固定任务质量评测（真实模型单独跑并记录配置）、备份/恢复演练、迁移升级演练 |
| 发布批准 | 全部安全不变量绿；退化与依赖变化写入发布说明 |

每次评测归档：commit、工具链锁文件哈希、schema 版本、model profile（无密钥）、suite_hash、种子、报告（testing.md §8）。

### 17.5 里程碑验收

| 里程碑 | 交付 | 演示脚本 | 测试门 |
|---|---|---|---|
| M0 | workspace/Person/对话/会话恢复 | J1 全程 | §4.1 相关单测 + 会话恢复用例；离线管理命令可用 |
| M1 | 文档导入/检索/草稿/差异 | J2 前半（到草稿+差异） | E2E-01；E2E-03 |
| M2 | 任务/审批/恢复 | J2 全程 + 断点恢复演示 | E2E-04、E2E-05 |
| M3 | 学习/技能/评测 | J3 全程 | E2E-02 |
| M4 | 导入导出 +（可选 DOCX） | J4 全程 | E2E-06；归档攻击样例全绿 |
| M5 | 有限自主 + 多模态完整化 | 授权范围自主任务 + 四通道演示 | E2E-07、E2E-08；指标报告产出 |

## 18. 实施顺序与开放问题

### 18.1 依赖顺序

```text
M0 workspace+对话 ──► M1 文档闭环 ──► M2 任务+审批 ──► M3 学习+评测 ──► M4 交换 ──► M5 自主+多模态
   └─ 时间线(DAG) 可在 M0 末并行启动（commit/branch/log 先行，merge 延后到 M4 前）
   └─ gix spike 与 M0 并行，结论只影响时间线内部实现
```

### 18.2 开放问题

| 编号 | 问题 | 影响 | 解决时机 |
|---|---|---|---|
| OQ1 | gix vs 自有 DAG（D1） | 时间线实现 | M0 期间 spike，结论写回 §5.6 |
| OQ2 | trigram 中文召回实测（D3） | M1 检索质量 | M1 用 F-01 夹具实测 |
| OQ3 | 本地推理运行时定型（Ollama 假设） | M0 本地路径 | M0 model adapter 实现时验证 |
| OQ4 | ~~TTS 供应商选型~~ **已定（M5）**：可插拔适配器框架，候选 MiniMax / GLM / Piper 本地，用户按 Key 与质量在 presentation 配置时选择 | 声音通道 | 首个 Key 到位即实测；本地 Piper 作为离线兜底候选 |
| OQ5 | ~~生图后端~~ **已定（M5）**：同 OQ4，ImageAdapter 可插拔，MiniMax / GLM CogView / 远程 SD 服务皆为候选 | 图片通道 | 同上 |
| OQ6 | DOCX 保真评测夹具来源与候选解析器 | M4 DOCX 承诺 | M3 期间准备；候选按 research.md §3.5 先过固定语料 spike |
| OQ7 | model_judge 选型与校准（已延后，D13） | P3 起的质量指标 | 启用 model_judge 时按 testing.md §14 校准 |
| OQ8 | 删除会话/记忆/产物分别的保留策略默认值 | 隐私 | M2 配置实现时定 |
| OQ9 | 文档一致性检查脚本（tools/ 已移除）是否重建并进 CI | 文档质量 | 下一文档迭代决定 |
| ~~OQ10~~ | **✅ 已解决**：MiniMax 套餐升级后视频通道实测通过——提交→轮询→file_id 检索→下载 791KB/419KB 真 MP4 两条链路（`aip video` 一条命令全流程 + `aip video poll` 恢复路径）均验证；契约 fixture 对齐真实响应（Success+file_id→file: 前缀→files/retrieve 二次获取） | — | — |

## 19. 与其他文档的关系

- product.md 是产品需求与验收章程：阶段范围（In/Out）与验收门槛以 product.md 为准，本文 §1/§17 与其保持同源。
- 本文是 modules.md 的实现级展开：模块职责以 modules.md 为准，字段/schema/算法以本文为准。
- kernel.md 领域约束优先级最高；runtime.md 的运行时行为已被本文细化，冲突处按头部冲突规则处理。
- testing.md 的不变量与 E2E 场景是本文 §17 的验收依据；本文为其补充夹具与实现断言。
- research.md 是组件候选与采纳条件的来源：本文 D1/D4/D5/D7/D8 与 §5.6/§11.2 落实其结论；任何候选组件采纳前按其 §6 清单复核。







## 数字人生产交接

handoff 按 person_id 和 commit_id 联合查找，限制 documents/<id> 并校验内容摘要。feedback 使用同一校验，来源包括提交、文档编号、审核版本及原文摘要。生产素材独立于提交树。

## 数字人制作（源码版）

草稿区维护六个步骤。替换候选会清除本步及后续确认。保存时将素材引用写入视频绑定并提交人物。 参见[操作指南](studio.md)。

## 配置中心与初始化向导

向导按人物及分支保存六个配方。生成前单独确认供应商和外发参数，候选沿用原审核状态。配置中心直接操作两个原有配置存储。

## 对话与工作追溯

创建用例用 task-local 传递可信来源。新运行从 runs 和 user 消息解析，回复转目标验证人物和 assistant 消息。目标派发、制作和分发继承父记录。跨异步任务必须显式恢复来源。时间线只返回操作摘要，沿用原任务接口校验文件访问和审核权限。

### 对话中的任务证据

每轮模型请求读取当前人物、当前活跃会话最近 12 个任务。delivery_step 表示该任务最后一个交付步骤的状态，无此步骤时为空。generated_kinds 汇总成功插件调用记录中的产物类型（去重后最多 16 项），不包含文件路径、正文或插件响应原文。历史生成记录不能证明文件当前可用、用户已接受或整体目标完成。实际交付仍由宿主核验。

### 对话制作请求的交付证据

宿主在文章草稿保存后记录预期的文档和视频，在制作调用结束时记录预期的视频。同一人物、会话、发起消息和文档版本的两条记录合并。每轮最多读取最近 12 个制作请求，旧记录没有 expected 字段时不推断目标。source_recorded 表示有该文档版本，video_delivery_recorded 要求同轮、同来源摘要、末阶段及任务完成、交付步骤完成，并且对应插件操作成功返回 video。未证实的项不能宣称已交付。这里只覆盖对话中的文章转视频和已有文档制片，不判断互动作品、内容质量、发布状态或文件当前可读性。

### 插件流程交付记录

迁移 0046 为新制作保存能力清单末阶段的 id 和 artifact 类型。模型上下文中的 pipeline_output 独立于文档制片请求，适用于声明最终产物的制作流程。只有所有阶段完成、末阶段任务完成且交付步骤通过、对应插件和操作成功返回声明类型时，recorded 才为 1。AIE 预览即使输出 HTML 也不能代替最终导出。旧流程不按当前清单追补。类型仅向模型显示 1 到 48 位字母、数字、点、下划线和连字符。记录不替代文件完整性复核。

### 对话中同时请求文章、互动作品和视频

首轮 production.compose 可附带一份 companion 提案。宿主核对当前输入中的互动需求，要求目录中的操作声明 json_document 输入和 interactive_source 审核类型，再使用 capability.propose 创建同一会话中的待确认任务。文档记录保留三项预期产物。提案不代表 HTML 已交付。组合分支不会直接运行插件、配音或合成视频，审核后可按持续授权接续制作。当前只支持明确的互动关键词，未实现通用多插件规划。

组合请求进度由会话时间线 plans 和模型上下文共用同一查询。依据人物、会话、用户消息序号和原始运行记录，只有唯一直接创建的任务才关联为互动提案。恢复会话时重新读取最新审核状态。原始提案不覆盖跨轮修订，单独发起的讲解视频也不能凭时间接近归入本次请求。

AIF 通过互动作品审核后通知 AIP。只有新版 Auto 明确授权互动讲解、服务指纹和供应方匹配、讲解不超过 600 字、渲染操作本地且无需账号、原始提案及文章记录可核对时，才尝试接续。已有子任务时暂停。子任务沿用原会话，关联审核稿摘要，成片仍须审核。审核和渲染分别提交，进程中断不自动重放付费操作。模型只读取最近 12 项，审核接续查询不受此限制。

迁移 0047 在首次 Auto 分段配音前保存人物、任务及方案摘要。重开页面只查询，恢复动作由用户发起，重新核对当前授权和方案。已有后续任务或摘要变化时拒绝恢复。沿用分段缓存及外部调用去重，未确认的调用不会直接重放。通过 AIF 审核组合请求时，若已启用互动 Auto 且能够解析配音方案，审核状态与方案摘要在同一事务中提交。审批失败不会留下恢复记录。缺少分镜或语音配置时，作品仍能单独审核，补齐后需手动制作。
