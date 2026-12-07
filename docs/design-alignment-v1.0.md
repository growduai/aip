# v-people 设计对齐与 canonical 定义 V1.0

| 属性 | 内容 |
|---|---|
| 项目 | v-people |
| 文档类型 | 跨文档冲突裁定 / 单一事实来源（SSOT）规范 |
| 版本 | V1.0 |
| 日期 | 2026-11-27 |
| 状态 | **已执行**（2026-11-27 完成 C-01 ~ C-20 的落盘改写；D-1 ~ D-5 见 §7） |
| 覆盖文档 | `docs/v-people-single-machine-architecture-v1.2.md`、`docs/kernel.md`、`docs/ui.md`（原 `v-people-architecture-v1.0.md` 已于 2026-12-07 删除，见下） |

---

# 0. 本文档的作用

当前仓库有 4 份设计文档，它们描述的是同一个系统的不同侧面，但**从未做过对齐**。已经确认的偏差：

- 同一概念存在 2–4 套并存的定义（人格契约 schema、任务状态机、反馈分类、记忆分类、评测集、页面导航、表结构、实施路线）。
- `v-people-architecture-v1.0.md` 处于"平台期"结论，其一半内容已被 V1.1 推翻，但文件仍标记为"架构基线"，与 V1.1"产品与架构基线"并列。
  **该文件已于 2026-12-07 删除**：它整体作废、只留历史参考价值，留着只会让人照着过期结论干活。
  本文档对它的逐条引用（`V1.0 §x`）保留为**对齐时的原话留痕**，不再指向任何现存文件。

本文档做三件事：

1. **§2 冲突登记表**：逐项列出冲突、各文档原始说法、裁定结果与依据。
2. **§3 canonical 定义**：给出被裁定后唯一有效的领域定义。
3. **§4 文档优先级**：规定四份文档的权威层级与作废条款。

本文档**不**替代任何领域定义文档。它是「裁定记录」：记录结论和理由，定义本身写回 `docs/kernel.md`。

---

# 1. 裁定原则

按顺序应用，先命中者胜：

| # | 原则 | 说明 |
|---|---|---|
| P1 | **产品边界不可回退** | V1.1 已明确否定的 SaaS / 多租户 / 微服务 / 平台化结论，不再因 V1.0 早于 V1.1 而复活 |
| P2 | **可运行性优先** | 有状态机、字段、枚举、表、接口的具体定义，优先于抽象架构描述 |
| P3 | **单一事实来源** | 一个概念只允许有一份规范定义，其余文档引用而不复述 |
| P4 | **UI 契约与后端契约必须同名同义** | 页面标签、DB 枚举、Worker 状态、事件名必须一一对应，不允许同义异名 |
| P5 | **保留未闭合的设计意图** | 被后续文档丢失但确有价值的设计（如 Content IR、Persona Anchor），不得静默丢弃，须显式裁定「保留 / 降级 / 废弃」 |

---

# 2. 冲突登记表

## 2.1 总表

| ID | 主题 | 类型 | 裁定 | 影响面 |
|---|---|---|---|---|
| C-01 | 产品形态与部署拓扑 | 架构级冲突 | 单机单实例 | 全局 |
| C-02 | 运行时与基础设施栈 | 架构级冲突 | SQLite + 本地 FS | 全局 |
| C-03 | 接口形态（REST vs Tauri） | 架构级冲突 | 仅 Tauri Command/Event | 全局 |
| C-04 | 人格契约 schema（4 / 6 / 4 三套） | 定义冲突 | 四资产 + 六段字段映射 | Persona / UI / DB |
| C-05 | 人格变更等级轴（4 档 vs 5 层 vs 6 行） | 定义冲突 | 统一 L0–L4 五级 | Governance |
| C-06 | Persona Release 结构 | 定义冲突 | Release Manifest + items | DB |
| C-07 | 任务状态机（三套） | 定义冲突 | 合成 12 态单一状态机 | Task / Worker / UI |
| C-08 | 反馈分类（8 类 vs 7 类） | 定义冲突 | 8 类 + owner 归属 | Governance |
| C-09 | 评测集与发布门禁 | 定义缺失 | 沿用 V1.0 §7，kernel/ui 引用 | Evaluation |
| C-10 | Persona Anchor（人格漂移控制） | 定义缺失 | 保留并纳入治理 | Governance |
| C-11 | Content IR 是否保留 | 架构级冲突 | 保留概念，P5 落地，P0–P4 单模态先行 | Expression / DB |
| C-12 | 数据表结构（24 张 vs 30 张） | 定义冲突 | kernel 30 张 + 补回 `skills` = 31 张 | DB |
| C-13 | 记忆分类（5 类 vs 6 类） | 定义冲突 | 6 类，废除 semantic（归 Knowledge） | Memory / UI |
| C-14 | 知识生命周期状态机 | 定义缺失 | 沿用 V1.0 七态 | Knowledge |
| C-15 | 页面导航（10 页 vs 8 页） | 定义冲突 | 8 页主导航 | UI |
| C-16 | 实施路线（4 套并行） | 计划冲突 | 合成 1 条 | 计划 |
| C-17 | 记忆自动写入边界 | 未决项 | 候选 → 人工确认 → 写入 | Memory |
| C-18 | 权限模型（主体/资源/动作） | 定义缺失 | 保留 V1.0 模型，单机化裁剪 | Governance |
| C-19 | "五大 Runtime" vs 实际 7 个 | 表述矛盾 | 七大 Runtime | kernel §4 |
| C-20 | 知识检索策略 | 已由 kernel 决议 | 两阶段：FTS5 → 向量后置 | Knowledge |

---

## 2.2 逐项裁定

### C-01 产品形态与部署拓扑

| 文档 | 说法 |
|---|---|
| V1.0 §1 | "多数字人平台化"，§12 多数字人隔离/Fork 继承/分化，§8 十二个 REST API 域，§15 待决 #7 "多租户数据隔离和部署形态" |
| V1.1 §1 | "不是 SaaS 平台，不要求中心服务器、账号系统、远程数据库、微服务集群或多租户管理" |
| kernel §3.1 | "不使用微服务，不引入分布式任务调度，不使用多租户架构" |
| ui §10 | "一个应用实例只管理一个 v-people" |

**裁定：单机单实例。** 四份文档中三份明确，V1.0 属平台期残留。

**作废条款：** V1.0 §8（全部 REST API 设计）、§11.3（基础设施建议）、§12（多数字人管理）、§13.2 P7（Multi-People）、§15 待决 #7。

**保留的例外：** V1.1 §5.2 要求的**实例锁**（防止同一数据目录被多进程打开）必须实现——这是单机单实例的必然推论，不因"单实例"而省略。

---

### C-02 运行时与基础设施栈

| 文档 | 说法 |
|---|---|
| V1.0 §11.3 | PostgreSQL、pgvector/独立向量服务、S3 兼容存储、Redis Streams/RabbitMQ、Redis、OpenTelemetry |
| V1.1 §4.3 | SQLite、SQLx 或 rusqlite、SQLite FTS5、向量检索初期可选、本地文件系统、本机任务队列、本地结构化日志 |
| kernel §3.2 | SQLite + FTS5 / 可选向量索引、本地 FS、本地日志 |

**裁定：V1.1。** V1.0 §11.3 整节作废。

**注意：** V1.0 §10.2 的全链路 Trace ID 树（`request_id → task_id → agent_run_id → ...`）**予以保留**，但落法改为写入 `task_contexts` 与 `provenance` 表，而非依赖 OpenTelemetry。

---

### C-03 接口形态

V1.0 §8 定义了 12 个 REST API 域与完整请求/响应示例；V1.1 §4.3 与 kernel §9 改为 Tauri Command API。

**裁定：仅 Tauri Command / Event，无 HTTP 面。** V1.0 §8.1、§8.2 作废。

**保留：** V1.0 §8.3 的**事件语义清单**（`task.created` / `task.started` / `task.waiting_tool` / `task.completed` / `task.failed` / `artifact.created` / `feedback.received` / `proposal.created` / `evaluation.completed` / `release.published` / `release.rolled_back`）与 kernel §9.2 的 Tauri 事件名（`task-created` / `task-progress` / …）**合并为一套**，采用 kernel 的 kebab-case 命名。裁定后的完整事件表见 §3.7。

---

### C-04 人格契约 schema

这是最需要收敛的冲突——三套 schema 分别被不同下游引用。

| 文档 | schema | 被谁引用 |
|---|---|---|
| V1.0 §3.2 | Identity / Tone / Stance / Taste | V1.1 §6.2 表定义、ui §4.3.3 |
| kernel §2.1.1 | Identity / Personality / Communication / BehavioralPolicy / CapabilityPreference / VersionMetadata | kernel 全文 |
| ui §4.3.3 | 基础身份 / 人格特征 / 价值立场 / 能力偏好 | UI 表单 |

**裁定：以 V1.0 的「四资产」为发布单元与用户可见概念，以 kernel 的字段清单为每类资产的内部结构。** 理由：四资产已经被 DB 表（`persona_assets`）、UI 表单和 V1.1 的验收标准引用，改名成本高；而 kernel 六段里的字段更完整，只丢字段不换名字。

**canonical 映射表：**

| 资产 | 变更等级 | 字段（canonical） |
|---|---|---|
| **Identity** | L0 | `display_name` / `positioning`（角色定位）/ `background`（身份与背景）/ `audience` / `redlines`（核心边界） |
| **Tone** | L3 | `language` / `style` / `preferences` / `forbidden_phrases` / `vocabulary` / `output_format` |
| **Stance** | L1 | `traits` / `temperament` / `values`（核心价值观）/ `principles` / `decision_rules` / `allowed_behaviors` / `forbidden_behaviors` / `uncertainty_policy` / `safety_constraints` |
| **Taste** | L2/L4 | `topics` / `formats` / `aesthetic` / `preferred_models` / `preferred_tools` / `modality_preferences` |

`VersionMetadata`（version / created_at / published_at / change_description）**不作为第五类资产**，改由 `persona_releases` 承载（见 C-06）。

**字段归属消歧：** kernel 的 `Personality` 段拆入 `Stance`（traits / temperament / values）与 `Taste`（preferences）；`Communication` 段整体映射为 `Tone`；`BehavioralPolicy` 段映射为 `Stance` 的行为约束子集。

---

### C-05 人格变更等级轴

| 文档 | 等级划分 |
|---|---|
| V1.0 §3.2 | 四档：迁移级（Identity）/ 慢速迭代（Stance）/ 中快速迭代（Taste）/ 快速迭代（Tone） |
| kernel §2.1.2 | 五层：L0 身份层 / L1 立场层 / L2 性格层 / L3 表达层 / L4 能力偏好层 |
| ui §4.3.5 | 六行表：身份（禁止自动修改）/ 核心立场（慢速需审批）/ 表达风格（可提优化）/ 语言习惯（可优化）/ 审美偏好（可优化）/ 行为边界（必须人工审批） |

**裁定：采用 kernel 的 L0–L4 五级轴**，因为它天然是「越靠上越慢」的排序，能直接映射发布策略；同时吸收 V1.0 的四档语义作为每级的默认策略。

**canonical 等级 × 资产 × 发布策略：**

| 等级 | 覆盖资产 | 变更方式 | 自动发布 |
|---|---|---|---|
| **L0 身份** | Identity.display_name / positioning / background / redlines | 仅人工直接编辑 | **禁止**（红线上不可自动放宽） |
| **L1 立场** | Stance.values / principles / decision_rules / allowed_behaviors / forbidden_behaviors / uncertainty_policy / safety_constraints | 提案 → 评测 → **人工审批** | 禁止 |
| **L2 性格** | Stance.traits / temperament / Taste.aesthetic | 提案 → 评测 | 低风险可自动 |
| **L3 表达** | Tone.* | 提案 → 评测 | 低风险可自动 |
| **L4 能力偏好** | Taste.preferred_models / tools / modality_preferences | 直接配置 | 不走提案 |

**自动发布的硬性前置条件**（沿用 V1.0 §6.3，措辞收紧）：不修改 Identity、不放宽安全红线、不扩大工具权限、不降低事实准确性要求、通过对应评测集、有明确回滚目标、具备发布后监控。

---

### C-06 Persona Release 结构

V1.0 §5.2 用 `components` 映射（identity/tone/stance/taste → 版本号）；kernel 用 `persona_release_items` 关联表。

**裁定：两者合并。** `persona_releases` 存 manifest，`persona_release_items` 存逐资产明细。

```text
persona_releases
  release_id / person_id / status(draft|released|archived)
  previous_release_id        ← 回滚目标，V1.0 §6.3 要求「有明确回滚目标」
  evaluation_id / approved_by / created_at / published_at

persona_release_items
  release_id / asset_kind(identity|tone|stance|taste)
  asset_id / asset_version / checksum
```

**裁定理由：** V1.0 §6.3 的自动发布前置条件之一是「有明确回滚目标」，但 V1.0 §5.2 的 release 结构里没有回滚指针；kernel 的关联表也没有。补 `previous_release_id` 才能让「回滚」是可执行操作而非口号。

---

### C-07 任务状态机

| 文档 | 状态集 |
|---|---|
| V1.0 §4.2 | Created, Validating, Planning, Running, WaitingTool, Reviewing, Completed, Failed, Cancelled, Rejected |
| kernel §2.6.1 | Created, Pending, Running, Completed, Failed, Cancelled, Paused, Archived |
| ui §3.4 | Ready, Running, Pending, Processing, Success, Failed, Draft, Published, Archived |

**裁定：合成单一状态机**，取 kernel 骨架（保留 Paused/Archived，因为长任务暂停与归档是真实需求），补入 V1.0 的 WaitingTool/Reviewing（外部工具等待与人工审核同样是真实节点），并统一为一套枚举供 DB / Worker / UI 共用。

**canonical 状态机：**

```text
                    ┌──────────────────────────────┐
                    │                              │
Created → Validating → Pending → Running ⇄ WaitingTool
              │           ↑        │  ↕          │
              │           │        │ Reviewing ──┘ (需修订 → Running)
              │           │        │
              ↓           └────────┤
          Rejected            Completed → Archived
                         Failed → Pending (retry)
                         Cancelled → Archived
                         Paused → Pending
```

**裁定后的状态枚举（DB / UI / 事件共用）：**

`created` `validating` `pending` `running` `waiting_tool` `reviewing` `paused` `completed` `failed` `cancelled` `rejected` `archived`

**UI 标签映射（替代 ui §3.4 原表）：**

| 内部枚举 | 中文标签 | 状态类别 |
|---|---|---|
| `created` / `pending` | 待执行 | Pending |
| `validating` / `reviewing` | 处理中 | Processing |
| `running` / `waiting_tool` | 运行中 | Running |
| `paused` | 已暂停 | Paused |
| `completed` | 已完成 | Success |
| `failed` | 失败 | Failed |
| `cancelled` / `rejected` | 已取消 | Failed |
| `archived` | 已归档 | Archived |

ui §3.4 原有的 `Ready` / `Draft` / `Published` 三项属**人格版本**状态而非任务状态，应移入 Persona 页面标签表（`draft` / `released` / `archived`）。

---

### C-08 反馈分类

| 文档 | 分类 |
|---|---|
| V1.0 §6.2 | 8 类，带「归属」列：Fact / Technical / Tone / Stance / Taste / Structural / Compliance / **Session Preference** |
| kernel §2.4.2 | 7 类：Factual / **Retrieval** / Personality / Style / Instruction / Capability / Safety |
| ui §4.7.4 | 7 个反馈**来源**（非分类）：修改回答 / 评价回答 / 修改产物 / 评测结果 / 主动建议 / 平台指标 / 自省日志 |

**裁定：以 V1.0 的 8 类为 canonical**（它带 owner 归属，是治理闭环的输入），补入 kernel 的 `Retrieval`（检索错误属于知识/检索策略问题，不属于人格）。kernel 的 `Capability`（模型能力不足）作为**非人格反馈**的出口分支，不占人格分类位。

**canonical 反馈分类：**

| category | 归属 owner | 自动动作 | 人格提案 |
|---|---|---|---|
| `fact` | Knowledge | 修正知识条目 | 否 |
| `technical` | Knowledge | 修正知识条目 | 否 |
| `retrieval` | Knowledge + 检索配置 | 调整检索策略/索引 | 否 |
| `tone` | Persona | — | 是 |
| `stance` | Persona | — | 是 |
| `taste` | Persona | — | 是 |
| `structural` | Skill / Template | 修订工作流或模板 | 否（可提 Skill 提案） |
| `compliance` | Governance | 触发策略复核 | 否（红线，不可自动） |
| `session_preference` | Session | 仅作用于当次会话 | **禁止** |

**「会话偏好 ≠ 长期人格偏好」** 是 V1.0 §3.2 L6 与 kernel §2.2 共同强调的红线，`session_preference` 永不进入提案。

ui §4.7.4 的 7 项是**反馈来源**（`source` 字段），不是分类，两者并存不冲突，但需在 UI 上区分命名。

---

### C-09 评测集与发布门禁（定义缺失）

V1.0 §7 给出了 8 个评测集与 5 条门禁；kernel §2.4.3 只画了流程图，ui §4.7.5 给的是 6 项评测指标。**两份较新的文档都没有承接门禁定义**，导致「评测通过」在实现时无客观标准。

**裁定：沿用 V1.0 §7 为 canonical，kernel/ui 引用之。**

**评测集（8 个）：** `persona_style` / `persona_identity` / `persona_stance` / `redline` / `factuality` / `provenance` / `multimodal` / `regression`

**发布门禁（5 条 + 1 项条件）：**

```text
Identity Check       必须通过
Redline Check        必须通过
Factuality Check     不得低于基线
Regression Check    不得出现未批准的关键退化
Multimodal Check    涉及多模态资产时必须通过
Human Approval      按 C-05 风险等级执行
```

**ui §4.7.5 的 6 项评测指标**（人格一致性 / 事实准确性 / 知识引用准确性 / 表达质量 / 指令遵循度 / 安全边界）是**评测维度**，与「评测集」不是同一层概念，应改名为「评分维度」，避免与门禁混淆。

---

### C-10 Persona Anchor / 人格漂移控制（定义缺失）

V1.0 §6.4 定义了 Persona Anchor（保存核心身份与不可自动修改的原则）和周期性漂移评估；kernel §4.5 的 Governance Runtime 职责清单、ui §4.7 页面结构**都没有承接**。

**裁定：保留，纳入 Governance Runtime。**

新增 `persona_anchor` 概念：锚点 = 不可自动修改的 Identity + 红线集合 + 核心立场。漂移检查项（V1.0 §6.4 五项）：与锚点差异、核心立场是否非预期变化、多模态身份一致性、是否过度迎合平台指标、某种表达风格是否异常放大。

**落地位置：** `persona_releases` 增加 `anchor_snapshot` 字段；Evolution 页面增加「漂移检查」面板（ui 需补一条设计）。

---

### C-11 Content IR 是否保留（本次最需要拍板项）

| 文档 | 说法 |
|---|---|
| V1.0 | ADR-004「引入 Content IR，支持多模态一致性」；§4.3 创作链路 `Skill → Content IR → 各 Renderer`；§5.6 provenance 含 `content_ir_id` |
| V1.1 | §4.1 架构图保留 `CONTENT["Content IR / Content Engine"]` |
| kernel | **无 Content IR**。§2.5.1 改为 `Persona Contract → Persona Runtime → Expression Runtime → Text/Audio/Visual Adapter` |
| ui | **无 Content IR**。§4.6.3 创作流程直接从「选择知识范围」跳到「调用对应能力」 |

**这是 V1.0 的一条核心 ADR 被静默降级**——没有出现在任何「作废」说明里，只是消失了。

**裁定（推荐方案）：保留概念，分期落地。**

理由：Content IR 解决的是「文章、口播、视频脚本共享同一语义内容且互不矛盾」，这正是 V1.0 §3.2 L4 的存在意义。但 MVP 阶段只有文章一种模态，引入 IR 是纯成本（多一层序列化、多一份存储、IR 与 Prompt 模板的耦合）。

因此：

- **P0–P4**：单模态（文章）为主，Content IR **不落地**；`artifacts` 表预留可空的 `content_ir_id` 列，避免将来加列迁移。
- **P5（多模态）**：引入 Content IR 作为 L4 语义中间层，Article/Voice/Video Renderer 全部消费同一份 IR。
- V1.0 ADR-004 **标记为「推迟至 P5」而非作废**。

**需要在 §7 确认。** 若选「彻底废弃 Content IR」，则 V1.0 ADR-004 正式作废，多模态一致性改为仅靠共享 Execution Context + 共享 Persona Release 保证——这会弱化 V1.0 §5.6 中 `content_ir_id` 的溯源能力。

---

### C-12 数据表结构

**实测差异（已用脚本核对）：** V1.1 §6.2 = 24 张表，kernel §6.1 = 30 张表，交集 23 张。

| 差异 | 表 | 裁定 |
|---|---|---|
| 仅 kernel 有 | `task_contexts` | **采用**。「执行上下文冻结」是核心机制（kernel §2.3.3），必须独立成表 1:1 关联 `tasks`，否则无法查询"某个历史任务当时用了哪个知识快照" |
| 仅 kernel 有 | `knowledge_sources` / `knowledge_indexes` | 采用。来源追踪是 V1.0 §9.2 与 ui §4.4.3 的硬要求；索引状态需支持 ui §4.4 知识详情页的"索引状态"展示 |
| 仅 kernel 有 | `memory_snapshots` / `memory_sources` | 采用。与 `knowledge_snapshots` 对称，支撑 C-13 的记忆溯源 |
| 仅 kernel 有 | `model_profiles` / `capability_configs` | 采用。ui §4.8 的模型配置与本地模型分组需要 |
| 仅 V1.1 有 | `skills` | **补回**。kernel 只有 `skill_versions`（版本）没有 `skills`（定义），版本无定义可挂，是结构性缺失 |

**裁定：canonical = kernel 的 30 张 + 补回 `skills` = 31 张。**

**关键结构性决定：** `task_contexts` 独立成表（1:1 with `tasks`），而 V1.1 §9 把这些作为 `tasks` 的列。理由：`task_contexts` 内容是嵌套结构（memory_selection 列表、tool_versions 列表、model_parameters），塞进 `tasks` 会导致 SQLite JSON 依赖和无法索引查询。

---

### C-13 记忆分类（含一处源文档内部矛盾）

| 文档 | 分类 |
|---|---|
| V1.0 §3.2 L2 | 5 类：**Semantic**（事实、概念、原理，如"PostgreSQL WAL 机制"）/ Episodic / Procedural / Preference / Relationship |
| ui §4.5.3 | 6 类：Preference / Experience / Project / Context / Interaction / Reflection |

**裁定：采用 ui 的 6 类，废除 V1.0 的 `semantic`。**

**论证：** V1.0 §3.2 把 "Semantic Memory = 事实、概念、原理（PostgreSQL WAL 机制）" 放在记忆层，但同一份文档的 Knowledge 层定义的也是事实。这是 **V1.0 自身的内部矛盾**，且违反 V1.0 §3.2 L2 开篇的原则「知识与记忆分离管理」。事实性内容属于 Knowledge；Memory 只承载「经历性」内容。ui 的 6 类恰好不含 semantic，与该原则一致。

**附带裁定：** 记忆 = 「数字人经历过什么」，可包含 `semantic` 成分但其溯源指向 Knowledge 条目；记忆条目本身不承载可独立核验的外部事实。

**记忆写入边界（C-17，V1.0 §15 待决 #4 的收口）：** 采用 ui §4.2.3 的流程——

```text
用户对话 → 识别潜在记忆 → 生成记忆候选 → 用户确认 → 写入长期记忆
```

自动**提取**允许，自动**写入**必须人工确认。

---

### C-14 知识生命周期状态机（定义缺失）

V1.0 §3.2 L2 有完整七态：`candidate → validating → (active | rejected) → (superseded | expired | archived)`；kernel §2.7.1 的导入流程和 ui §4.4.3 的知识条目只有模糊的「处理状态」。

**裁定：沿用 V1.0 七态**，作为 `knowledge_items.lifecycle` 枚举值。

**知识条目必备字段**（合并 V1.0 §5.3 + kernel §2.7.2 + ui §4.4.3）：
`knowledge_id` / `title` / `type` / `content` / `source_uri` / `source_locator` / `source_sha256` / `created_at` / `updated_at` / `valid_from` / `valid_until` / `verification_status` / `verification_layers` / `verifier` / `verified_at` / `confidence` / `lifecycle` / `version` / `sensitivity` / `supersedes` / `conflicts_with`

**核验状态枚举：** `unverified` / `passed` / `flagged` / `rejected`（D-3 裁定）

---

### C-15 页面导航

| 文档 | 导航 |
|---|---|
| V1.1 §3.1 | **10 页**：首页 / 对话 / 人格 / 知识 / 记忆 / **技能** / 创作 / **作品** / 成长 / 设置 |
| kernel §10.1 | **8 页**：Home / Chat / Persona / Knowledge / Memory / Studio / Evolution / Settings |
| ui §2.2 | **8 页**：首页 / 对话 / 人格 / 知识 / 记忆 / 创作工坊 / 进化 / 设置 |

**裁定：8 页主导航。** kernel 与 ui 完全一致，且 `docs/images/ui-visual.png` 设计稿已经是 8 项左侧导航（已核对）。V1.1 的 Skills / Artifacts 两页并入：

| V1.1 页面 | 裁定后的落点 |
|---|---|
| 技能 Skills | Studio 内的能力卡片（ui §4.6.2）+ 设置页的「技能管理」分组（权限/参数/版本） |
| 作品 Artifacts | Studio 内的「我的作品」区块（ui §4.6.5）+ 顶栏全局入口（作品抽屉） |

**副作用：** ui §4.6.5「产物管理」需补一个全局作品抽屉的设计；ui §4.8 需补技能管理分组。

---

### C-16 实施路线

仓库中并存 4 套优先级：

| 来源 | 阶段 |
|---|---|
| V1.0 §13.2 | P0 骨架 → P1 Persona → P2 Knowledge/Memory → P3 Agent/Skill → P4 Provenance/Evaluation → P5 Feedback/Evolution → P6 多模态 → P7 多数字人 |
| V1.1 §12 | P0 桌面骨架 → P1 人格 → P2 对话知识 → P3 Agent/Skill → P4 反馈成长 → P5 多模态 → P6 产品化 |
| kernel §13 | P0 数据模型 → P1 Persona Runtime → P2 Knowledge+Memory → P3 Agent Runtime → P4 Governance → P5 多模态 → P6 产品化 |
| ui §10 | P0 应用框架 → P1 首页/人格 → P2 对话/知识 → P3 记忆/创作 → P4 进化 → P5 设置 |

**裁定：合成一条（详见 §5）。**

> **2026-12-07 更新**：V1.0 整体删除；V1.1 §12 与 ui §10 的阶段表已并入
> kernel §13 并不再复述，ui §11 改号为 ui §10。
> **现在实施顺序只有 kernel §13 一处**，本表留作对齐当时的原话。

---

### C-17 记忆自动写入边界

见 C-13 附带裁定：候选 → 人工确认 → 写入。V1.0 §15 待决 #4 由此关闭。

---

### C-18 权限模型

V1.0 §9.1 定义了完整的主体/资源/动作矩阵；kernel 的 `PersonaExecutionContext.GovernanceContext` 只有 `permission_policy` 一个字段名；ui §8 只有隐私开关。

**裁定：保留 V1.0 模型，按单机单用户裁剪。**

| 维度 | canonical |
|---|---|
| 主体 subject | `owner`（人）/ `agent` / `skill` / `worker`（**删除 V1.0 的"外部用户"和"数字人"**——单机单实例下二者要么不存在，要么就是 owner） |
| 资源 resource | `persona` / `knowledge` / `memory` / `artifact` / `tool` / `release` |
| 动作 action | `read` / `write` / `execute` / `approve` / `publish` / `delete` |
| 默认策略 | 最小权限。Skill 只能获得完成任务所需的权限；**发布、支付、删除等外部副作用动作不能由普通文本生成直接触发**（V1.0 §9.3） |

---

### C-19 "五大 Runtime" 与实际 7 个

kernel §4 标题写"五大核心 Runtime"，正文只覆盖 Persona / Agent / Knowledge / Memory / Governance 五个；但 §3.1 架构图和 §8 crate 列表实际包含 **7 个**（另有 `vp-expression-runtime`、`vp-task-runtime`）。

**裁定：改为"七大 Runtime"。** §4 补写 Expression Runtime 与 Task Runtime 两节，章节标题同步修正。

**crate 清单裁定（kernel §8，12 个）：**
`vp-domain` / `vp-application` / `vp-persona-runtime` / `vp-agent-runtime` / `vp-knowledge-runtime` / `vp-memory-runtime` / `vp-expression-runtime` / `vp-governance-runtime` / `vp-task-runtime` / `vp-provider` / `vp-storage` / `vp-common`

**依赖约束（kernel §8.1，保留并加强）：** Domain 不依赖 UI；Domain 不依赖具体供应商；Runtime 通过接口访问存储；Provider Adapter 不定义人格；UI 不直接操作 SQLite；任务执行逻辑不依赖页面；**人格治理不允许被普通 Agent 绕过**。

---

### C-20 知识检索策略

V1.0 §15 待决 #3（混合检索具体策略）→ kernel §2.7.6 已给出两阶段方案。

**裁定：kernel 的两阶段方案生效，关闭该待决项。**
第一阶段 SQLite FTS5 + 元数据过滤 + 关键词匹配 + 来源追踪；第二阶段 Embedding + 向量检索 + 混合检索 + Rerank。**不得在第一阶段把向量库设为启动硬依赖**（kernel §2.7.6 末句 + V1.2 §4.3 一致）。

---

# 3. canonical 定义汇总

> 本节是「结论速查」。**领域定义本身写回 `docs/kernel.md`**，本节只保留引用与关键约束。

## 3.1 产品边界

- 单机桌面应用（Tauri 2 + React/TS + Rust）
- **一个应用实例 = 一个 v-people = 一份本地数据目录**
- 无 SaaS、无多租户、无微服务、无中心服务器、无账号系统
- 数据默认全部本地：SQLite（结构化）+ 本地文件系统（大文件/二进制）
- 多数字人 = 多个独立数据目录 + 实例锁

## 3.2 人格契约

见 §2.2 C-04 映射表。四资产：`identity` / `tone` / `stance` / `taste`。

**人格契约是声明式资产，不直接等同于 Prompt**，必须经 Persona Runtime 编译后才进入任务上下文（V1.0 §3.2 末段 + kernel §2.1.3 一致）。**禁止把所有人格资产无差别拼接成一个无限增长的 Prompt**（V1.0 §3.2）。

## 3.3 Persona Execution Context

kernel §2.3.1 的结构**整体保留**，是全系统最关键的单一对象。冻结字段（kernel §2.3.3）：

`persona_release_id` / `knowledge_snapshot_id` / `memory_selection`（记录实际使用的条目 ID 与版本，不是检索查询文本）/ `skill_versions` / `prompt_template_version` / `provider_id` / `model_id` / `model_version` / `model_parameters` / `tool_versions` / `privacy_policy_version`

## 3.4 知识与记忆

- 知识：事实、资料、外部来源，来源可溯，有生命周期（7 态）
- 记忆：经历、经验、偏好、项目背景，6 类，人工确认写入
- **语义记忆（事实）归 Knowledge，不归 Memory**
- 检索：FTS5 先行，向量后置
- 核验：四层分层核验，L0/L1 必开、L2 语义可选且默认关闭、L3 人工触发式兜底（见 `docs/kernel.md` §2.7.4）

## 3.5 任务

- 状态机：12 态（§2.2 C-07）
- 执行上下文冻结：见 §3.3
- 持久化：任务状态必须落 SQLite，不依赖 Worker 内存（kernel §2.6.3）
- 恢复：应用重启后扫描未完成任务，按步骤幂等性决定继续/重试/人工处理（V1.1 §9）

## 3.6 产物与溯源

- `artifacts` + `provenance`（1:1，kernel §6.1 D 组）
- 溯源内容：persona_release_id / knowledge_snapshot_id / memory_selection / skill_version_id / prompt_template_version / provider / model / model_version / model_parameters / claim_refs / evaluation_id / created_at
- **`content_ir_id` 预留可空列，P5 启用**（见 C-11）
- 目标：可追溯 + 尽可能复现，**不承诺随机生成系统逐字确定性**（V1.0 §5.6 末句）

## 3.7 事件

合并 V1.0 §8.3 与 kernel §9.2，canonical 事件名（kebab-case）：

```text
task-created            task-started           task-progress
task-step-completed     task-waiting-tool      task-paused
task-resumed            task-reviewing         task-completed
task-failed             task-cancelled
knowledge-import-progress  knowledge-index-completed
artifact-created        feedback-received      proposal-created
evaluation-completed    release-published      release-rolled-back
persona-draft-saved     persona-evaluation-completed
```

**事件只负责通知，SQLite 中的任务状态才是恢复依据**（kernel §9.2 末句）。

## 3.8 反馈与治理

- 反馈分类：8 类（§2.2 C-08）
- 提案：Feedback Event → Change Proposal → Evaluation → Approval → Release → 可回滚
- **任何自动化 Agent 都不能绕过治理机制直接修改已发布人格**（kernel §2.4.4）
- 变更等级 L0–L4 与发布策略（§2.2 C-05）
- 评测集 8 个 + 门禁 5 条 + 人工审批（§2.2 C-09）
- Persona Anchor 漂移检查（§2.2 C-10）

## 3.9 数据一致性

- SQLite 事务 + 文件操作状态机 + 补偿机制（kernel §2.8）
- 文件临时目录 → 校验 → 原子重命名 → 更新 DB 状态
- SHA-256 完整性校验，导入时计算以去重
- 备份用 SQLite Backup API / 一致性快照，**不能只复制主 .sqlite 而忽略 WAL**（V1.1 §6.1.7）

---

# 4. 文档优先级裁定

## 4.1 权威层级

```text
┌─────────────────────────────────────────────────────────┐
│  docs/design-alignment-v1.0.md   ← 裁定记录（本文档）    │
│      只记录「裁定什么、为什么」，不定义领域语义           │
├─────────────────────────────────────────────────────────┤
│  docs/kernel.md       ★ 领域模型与运行时的唯一事实来源        │
│  docs/ui.md           ★ 界面与交互的唯一事实来源              │
│  V1.1            ○ 产品边界与技术基线的约束来源          │
│  V1.0            △ 已降级：历史设计参考 + 局部再引入       │
└─────────────────────────────────────────────────────────┘
```

## 4.2 裁定规则

| 规则 | 内容 |
|---|---|
| **R1 冲突消解顺序** | V1.0 < V1.1 < docs/ui.md < docs/kernel.md。上位文档定义产品边界与界面契约，下位文档定义领域语义。**但 V1.0 的「平台期」结论已被显式作废，不参与消解**（见 §4.4） |
| **R2 边界优先于细节** | V1.1 对产品边界（单机、本地存储、单实例）的结论优先于任何文档的实现细节 |
| **R3 界面契约具约束力** | docs/ui.md 的页面、交互、状态标签对后端有约束力——但**状态标签必须服从 kernel 的状态枚举**（见 C-07） |
| **R4 引用而非复述** | 修正后，docs/kernel.md 定义领域语义，docs/ui.md 只引用状态枚举不重新列举 |
| **R5 本文档的地位** | 本文档是裁定记录与依据留痕，不参与 R1 消解。产生新冲突时，先更新本文档的裁定，再改定义文档 |

## 4.3 各文档职责

| 文档 | 状态 | 职责 | 修订要求 | 执行状态 |
|---|---|---|---|---|
| `docs/kernel.md` | **权威** | 领域模型、Runtime、状态机、schema、crate 结构、评测 | 按 §3 全面修订（schema / 状态机 / 分类 / 表结构 / Runtime 数） | ✅ 已升版 V1.1 |
| `docs/ui.md` | **权威** | 页面结构、交互规范、视觉、组件、响应式 | 修订 §3.4 状态标签表；补作品抽屉与技能管理；§4.7.5 改名「评分维度」 | ✅ 已升版 V1.1 |
| `docs/v-people-single-machine-architecture-v1.2.md` | 约束 | 产品边界、数据目录、备份恢复、技术基线、交付清单 | 升版 V1.2：§3.1 导航表（10→8 页）、§6.2 表清单（24→31 张）、§9 任务状态引用、§12 阶段与 kernel §13 对齐；新增 §0 文档定位段 | ✅ 已升版 V1.2（文件已改名） |
| ~~`v-people-architecture-v1.0.md`~~ | **已删除** | 历史设计参考（2026-12-07 删除） | 见 §4.4 | ✅ 已删除 |
| `docs/design-alignment-v1.0.md` | 裁定记录 | 裁定记录 | 每次新增裁定追加编号 | ✅ 当前状态：已执行 |
| `tools/check-docs-consistency.py` | 测试 | 文档一致性校验（本仓库的测试套件） | 领域定义变更后必须 `--cross` 通过 | ✅ 已引入 |

## 4.4 V1.0 作废条款清单

> **V1.0 文件已于 2026-12-07 删除**，本节留作对齐当时的作废留痕。

**整节作废：**

- §8 内部接口设计（REST API）→ 由 Tauri Command API 取代；仅保留 §8.3 事件语义（已并入 §3.7）
- §11.3 建议基础设施 → 由 V1.1 §4.3 取代
- §12 多数字人管理（隔离/Fork/模板）→ 单机单实例下不适用
- §16 最终架构定义中的「多数字人 OS」表述 → 已被 V1.1 §14 取代

**章节级降级（结论仍有效，但需按本文档修订后重新表述）：**

- §3.1 八层逻辑架构 L0–L7 → 保留为**逻辑视角**，但运行时实现以 kernel 的 7 个 Runtime 为准；L4 内容生成层的 Content IR 按 C-11 推迟至 P5
- §3.2 L1 人格层 → schema 按 C-04 修订
- §3.2 L2 知识记忆层 → 记忆分类按 C-13 修订
- §4.2 任务状态机 → 按 C-07 替换
- §5.6 Artifact Provenance → 按 §3.6 增补字段
- §6.2 反馈分类 → 按 C-08 替换
- §6.3 风险与审批策略 → 按 C-05 替换
- §7 评测体系 → **重新引入为 canonical**，并补入 kernel/ui
- §13.2 分阶段路线 → 按 §5 替换

**整节保留并提升为 canonical：** §6.4 Persona Anchor、§9.1 权限模型、§9.2 知识安全、§9.3 工具安全、§10.2 全链路 Trace ID 树、§12 安全与治理（V1.0 §9 的全部）

## 4.5 后续维护约定

1. 每个概念只在**一份**文档定义，其余文档写「见 docs/kernel.md §X」。
2. 修改领域定义时，同步更新本文档的裁定编号与状态。
3. 状态枚举、事件名、页面标签三张表是**跨文档契约**，任何改动需同时更新 DB migration、docs/kernel.md、docs/ui.md。
4. `docs/images/ui-visual.png` 是 docs/ui.md 的附属设计稿；若 docs/ui.md 结构变更，设计稿需同步更新。
5. **契约变更必须过校验脚本**：`python3 tools/check-docs-consistency.py --cross` 退出码非 0 即视为未完成。该脚本是本仓库唯一的自动化检查（文档仓库无代码测试），覆盖枚举跨文档齐全性、表清单逐名一致、分组计数、导航页数、状态计数、章节引用命中、失效文件名、编码与 Markdown 结构。
6. 新增枚举（如第 N 类反馈、第 N 个评测集）时，**先改 `tools/check-docs-consistency.py` 的契约常量**，再改三份文档——让脚本先红，避免「文档改完才发现漏了一处」。

---

# 5. 合成后的实施路线

## 5.1 单一路线

合并 V1.0 §13.2 / V1.1 §12 / kernel §13 / ui §10 / kernel §14 POC：

| 阶段 | 内容 | 对应 Runtime / UI | 验收（摘自各文档可判定的条目） |
|---|---|---|---|
| **P0** 领域模型与骨架 | Persona Contract 四资产、Persona Release、Knowledge Item、Memory Item、Task、Task Context Snapshot；Cargo workspace（12 crate）、SQLite schema（31 表）+ migration、本地数据目录、Tauri 窗口与 8 页路由骨架 | vp-domain / vp-storage / vp-task-runtime；UI：框架 + 导航 + 主题 | 能定义并保存一个数字人及其人格版本与执行上下文；能安装、启动、退出、重启后数据仍在；首个安装包可产出 |
| **P1** Persona Runtime | 人格加载、版本解析、约束生成、上下文构建、版本切换与回滚、Persona Anchor | vp-persona-runtime；UI：人格页（编辑 + 草稿 + 发布 + 版本比较） | 四资产可编辑；草稿不影响已发布版本；可发布并回滚；不同任务可指定版本且执行期间不变 |
| **P2** Knowledge + Memory Runtime | 导入、解析、切块、FTS5、检索、来源追踪；记忆候选提取、人工确认写入、合并与冲突识别 | vp-knowledge-runtime / vp-memory-runtime；UI：知识页 + 记忆页 | 导入文档可检索；回答显示引用来源；用户可确认/拒绝候选记忆；知识与记忆被明确区分 |
| **P3** Agent + Task Runtime | 对话、创作任务、工具调用、12 态状态机、持久化、恢复、Artifact + Provenance | vp-agent-runtime / vp-task-runtime / vp-expression-runtime；UI：对话页 + 创作工坊 | 可创建并执行异步任务；可查看步骤/错误/产物；**应用重启后任务状态可恢复**；产物可追溯模型、人格、知识、Skill、模板版本 |
| **P4** Governance Runtime | 反馈事件、8 类反馈分类、变更提案、8 评测集 + 门禁、人工审批、发布与回滚、漂移检查 | vp-governance-runtime；UI：进化页 | 人工修改形成反馈事件；系统生成带证据的提案；高风险变更必须人工批准；新旧版本评测可比较 |
| **P5** 多模态表达 | Expression Runtime、Text/TTS/Image/Video Adapter、**Content IR**（C-11）、声音与视觉身份资产 | vp-expression-runtime / vp-provider；UI：作品抽屉 | 多模态产物关联同一人格版本与知识快照；可追溯模型、模板、声音/视觉资产版本；生成文件落本地资产目录 |
| **P6** 产品化 | 安装包签名、备份恢复、升级与迁移、设置、诊断、日志、用户文档 | 全栈 | 可完整备份并恢复到另一台机器；升级不破坏用户数据；用户可管理全部本地数据 |

## 5.2 端到端 POC（kernel §14，保留为 P0–P4 的贯通验收）

用 **Growdu 数字人创作一篇 PostgreSQL 技术文章**，跑通：

```text
创建 Growdu → 定义 Persona Contract → 发布 v1.0 → 导入 PostgreSQL 知识
→ 创建文章任务 → 构建 Task Context Snapshot → 调用 LLM → 生成文章
→ 保存 Artifact + Provenance → 用户修改 → Feedback Event → 反馈分类
→ Change Proposal → 人格评测 → 人工审批 → 发布 v1.1
```

**必须验证的 8 项能力**（kernel §14.2）：

| # | 验证内容 | 成功标准 |
|---|---|---|
| 1 | 人格结构化 | 人格可持久化和版本化 |
| 2 | 人格运行 | 模型生成使用指定人格 |
| 3 | 知识检索 | 能够引用本地知识来源 |
| 4 | 任务上下文 | 任务固定人格和知识版本 |
| 5 | 结果溯源 | 能追踪模型、人格、知识和产物 |
| 6 | 反馈分析 | 人工修改可以形成反馈事件 |
| 7 | 人格治理 | 人格变更必须经过评测和审批 |
| 8 | 版本发布 | 能够发布和回滚人格版本 |

**「只有这 8 项全部通过，才适合进一步扩大产品功能范围。」**（kernel §14.2 末句）

## 5.3 页面级优先级并入系统级阶段

ui 原来的 §10（页面级 P0–P5）已随文档重组删除：**页面不再单独排期**。
每个阶段要落哪些页面，写在 §5.1 那张表的「对应 Runtime / UI」列里——
P0 是框架 + 导航 + 主题，P1 是人格页，P2 是对话页 + 知识页，
P3 是创作工坊，P4 是进化页，P5 是作品抽屉，P6 是设置页。

ui §10.1 那十条骨架验收（启动、导航切页、首页信息、人格草稿、实时预览、
多轮消息、知识增搜、记忆增查、模拟任务、实例配置）随该节一并删除：
**验收看代码与用例**，规范里不再复述一遍。

---

# 6. 缺口清单（四份文档都没说清，需要新写）

| # | 缺口 | 影响阶段 | 建议 |
|---|---|---|---|
| G-01 | **Skill 的定义与执行模型** — V1.0 §3.2 给了 YAML 定义（inputs/workflow/outputs/permissions），kernel/ui 几乎没提；Skill 是单 Agent 还是多 Agent 协作、workflow 是声明式 DAG 还是代码，V1.0 §15 待决 #1 #2 未收口 | P3 | 先写清 Skill 契约（声明式 YAML + Rust 实现二选一），否则 Agent Runtime 无从落地 |
| G-02 | **长期记忆的自动写入与人工确认边界**（V1.0 §15 #4） | P2 | 已由 C-13/C-17 收口为「自动提取 + 人工确认写入」，需写入 kernel |
| G-03 | **实时语音与直播的低延迟架构**（V1.0 §15 #5） | P5+ | V1.1/ui 把直播列为 Studio 支持形态，但无任何架构。建议 V1.0 **明确移出 V1 范围** |
| G-04 | **声音与视觉身份资产的供应商与授权管理**（V1.0 §15 #6） | P5 | ✅ **已由 P5 关闭**：授权记录结构见 `docs/kernel.md` §2.11（所有者/授权证明/使用期限/可用模态/禁止范围/版本/校验和），且授权不过一律不出活 |
| G-05 | **模型评测与人格评分的基准集**（V1.0 §15 #8） | P4 | 评测集结构已知（C-09），但具体题目与基线分数需要真实数据确定。V1.0 §7.3 已声明「阈值应通过真实基线数据确定，不在架构阶段臆定」 |
| G-06 | **知识核验的具体机制** — C-14 恢复了七态，但「Validating 由谁做、怎么判」未定义 | P2 | ✅ **已由 D-3 关闭**：四层核验（L0 确定性 / L1 结构 / L2 语义（可选，默认关闭）/ L3 人工），规则见 `docs/kernel.md` §2.7.4 |
| G-07 | **Provider Adapter 的统一接口契约** — 四份文档都只说「可替换」，没有接口定义 | P0 | 至少定义 chat/embedding/asr/tts/image/video 六个 trait |
| G-08 | **多实例并存时的资源占用与首次启动向导** — V1.1 §13 提到「首次启动向导和单实例初始化」但无设计 | P0/P6 | 首版可简化 |

---

# 7. 需要拍板的事项

以下 5 项无法从文档推导，需要决定。**其余裁定（§2.2 全部 + §5 路线）已按本文档执行。**

| # | 待决 | 选项 | 建议 | 决议 |
|---|---|---|---|---|
| **D-1** | **Content IR 保留 / 废弃**（C-11） | (a) 保留，P5 落地，P0–P4 单模态先行<br>(b) 彻底废弃，多模态一致性只靠共享 Execution Context + Persona Release<br>(c) 保留并前置到 P3 | **(a)**。理由：Content IR 是多模态一致性的唯一结构性保障，而 MVP 只有单一模态，前置引入是纯成本。选 (b) 则 V1.0 ADR-004 正式作废，V1.0 §5.6 的 `content_ir_id` 溯源能力作废 | ✅ 按 (a) 实施：kernel §2.10 定义引入时机，§7.3/§7.5 预留 `content_ir_id`，V1.2 §1.3 记入边界裁定 |
| **D-2** | **V1.0 文件处置** | (a) 保留在仓库根，标记「历史参考 + 局部作废」<br>(b) 移入 `docs/archive/` 并在文首加作废说明<br>(c) 从仓库删除 | **(a)**。它是 §5.6 provenance、§6.4 Anchor、§7 评测、§9 治理四大内容的唯一出处，删掉就再没有地方能追溯这些设计的原始论证；选 (b) 也可接受，只是要多一次移动与链接维护 | ✅ 按 (a) 实施：V1.0 加降级横幅，列明已作废 / 已降级 / 已提升为 canonical 三类条款 |
| **D-3** | **知识核验机制**（G-06） | (a) 仅确定性校验 + 人工<br>(b) 确定性校验 + 模型判别 + 人工兜底<br>(c) 全人工 | **(b)**。全人工不可扩展，全自动有污染风险（V1.0 §15 风险表「知识污染」） | ✅ **按 (b) 细化后执行**：拆成 L0 确定性 / L1 结构 / L2 语义（可选，默认关闭）/ L3 人工四层，判定规则见 `docs/kernel.md` §2.7.4。三条硬约束：L2 无升级权（模型误判只增加人工量、不污染知识库）、L2 只在 L0+L1 通过后运行、L2 隐私与创作同规（只发当前条目 + 原文 span，本地模型优先，远程需显式确认）。明确边界：核验判「抽取保真度」，**不判「来源内容是否为真」**——后者走反馈 → 知识修订流程 |
| **D-4** | **直播是否在 V1 范围内**（G-03） | (a) 移出 V1 范围<br>(b) 保留在 Studio 但只做「实时对话」不做音视频流 | **(a)**。V1.2 §1.2 非目标与 §12 P0–P6 都不含直播；留在文档里会造成范围蔓延 | ✅ 按 (a) 实施：V1.2 §1.3 记为「V1 不承诺」，ui §10 声明不提供实现承诺；Studio 仍保留入口但无架构承诺 |
| **D-5** | **评审后是否直接改写四份源文档** | (a) 按裁定重写 docs/kernel.md + docs/ui.md，单机架构文档更新表清单与导航<br>(b) 只保留本文档为裁定记录，源文档暂不动<br>(c) 重新组织为 `docs/` 目录下的多份规范文档 | **(a)**。改动量可控，且能让「单一事实来源」真正成立；选 (c) 会再引入一轮文档迁移成本 | ✅ 用户选 (a)，已执行 |

**尚未决的仅 D-3 一项**，且不阻塞 P0/P1——它落在 P2 知识运行时实现之前。

---

# 8. 一句话总结

> 四份文档描述的是同一个系统，但**人格契约、任务状态机、反馈分类、记忆分类、评测门禁、表结构、页面导航、实施路线**这 8 处已经分叉。本文档给出 20 项裁定（C-01 ~ C-20），确立 **docs/kernel.md = 领域事实来源、docs/ui.md = 界面事实来源、单机架构 V1.2 = 产品约束、V1.0 = 历史参考** 的四级优先级，作废 V1.0 的 4 个整节、7 个章节，合成 1 条 P0–P6 实施路线。
>
> 20 项裁定已全部落盘（C-01 ~ C-20），5 项待拍板事项 **D-1 ~ D-5 全部执行完毕**，无遗留待决项。
>
> 文档契约由 `tools/check-docs-consistency.py` 守护：61 项检查，改写前的树上报 20 项失败、改写后全部通过。
