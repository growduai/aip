# aip 模块划分与模块设计

| 项目 | 说明 |
|---|---|
| 文档地位 | 面向首个文档协作数字人产品的逻辑模块和接口设计 |
| 产品目标 | 通过 CLI 对话培养能在授权范围内处理文档协作任务，并从反馈中持续成长的 Person |
| 技术边界 | Rust + Tokio、clap、SQLite/sqlx、Serde/JSON、文件系统、FTS5、模型适配器 |
| 领域约束 | Person 是数据归属根；技能和学习成果私有；模型是运行依赖，不是 Person 技能 |

## 1. 模块设计原则

1. 模块按业务责任和数据所有权拆分，不按每个 Rust crate 拆分；首期可用单一 crate 的模块目录实现。
2. SQLite 与文件系统只通过仓储和资产服务访问；模型、解析器和外部工具只通过端口接口接入。
3. 模型负责理解、生成和提出动作；应用服务决定路由，策略层授权，领域服务执行状态变化。
4. Person 私有内容以 `person_id` 隔离。共享的是宿主软件能力（解析器、文档差异算法等），不是另一个 Person 的技能、学习状态、记忆或评测证据。
5. 任务输入快照、授权决定、文档版本、用户反馈和最终产物形成一条可追溯链。

## 2. 逻辑模块总览

```text
CLI / REPL
  └── Application Facade
      ├── Conversation & Intent Router
      ├── Task Orchestrator / Workflow Engine
      ├── Approval & Policy
      ├── Person Domain
      ├── Person Timeline (commit / branch / merge / revert)
      ├── Multimodal Presentation (dialogue / voice / image / video)
      ├── Media Asset & Derivation
      ├── Document Workspace
      ├── Knowledge & Memory
      ├── Personal Learning & Skill
      ├── Evaluation
      ├── Artifact & Provenance
      ├── Import / Export
      └── Infrastructure Ports
          ├── ChatModel adapters
          ├── Document parsers/renderers
          ├── SQLite + filesystem
          └── OS credential store
```

| 模块 | 主要职责 | 所有数据的归属 |
|---|---|---|
| CLI / REPL | 命令解析、自然语言输入、流式显示、确认交互 | 无业务事实数据 |
| 应用门面 | 将命令/对话意图转换为用例调用，统一错误与运行 ID | 运行状态引用 |
| 对话与模型编排 | 上下文选择、模型请求、工具循环、引用输出 | Conversation、Run |
| Person 与人格 | 身份、人格资产、发布版本、默认表现配置 | Person |
| 时间线与分支 | 不可变提交 DAG、分支/标签、差异、合并候选、回滚提交 | Person repository |
| 多模态表现 | 对话、语音、图片、视频通道编排及一致人格配置 | Person presentation revision + Run artifacts |
| 媒体资产 | 原始媒体、派生媒体、哈希、许可、生成参数和父资产关系 | Person asset objects |
| 文档工作区 | 授权根目录、文档版本、解析内容、修订差异和冲突 | Person 的 workspace binding 与文档资产 |
| 知识与记忆 | 来源导入、检索、记忆候选审核、有效期 | Person |
| 任务工作流 | 计划、步骤、状态机、断点恢复、交付 | Task |
| 策略与审批 | 工具权限、目录范围、风险分级、用户确认 | Workspace policy / audit |
| 个人学习与技能 | 学习活动、练习、反馈归因、技能成长状态 | Person |
| 评测 | 任务质量、学习前后回归、Person 私有基准集 | Person 的 evaluation records |
| 产物与溯源 | 版本化产物、来源映射、执行配置、撤销关联 | Person artifacts |
| 导入导出 | `.aip` 构建、验证、暂存和恢复 | Package / Person |
| 基础设施适配器 | SQLite、文件、模型、解析器、凭据 | 不拥有业务规则 |
| 能力注册与执行 | 发现可信能力、校验协议、维护工作区启用和权限授权、校验请求及产物 | Workspace capability registry；任务产物归对应 Task/Person |

## 3. 模块详细设计

### 3.1 CLI / REPL

**职责**：提供 `aip chat` 自然语言入口及确定性管理命令；显示流式回答、来源、任务进度、差异预览和待确认动作。REPL 本地控制指令不得送入模型。

**输入/输出**：输入文本或命令；输出文本块、来源引用、Task/Run ID、状态和 Approval Request。CLI 不组装提示词、不访问 SQL。

**核心命令**：`workspace init/status`、`person create/list/show`、`chat`、`document add/list/show/diff`、`task show/resume/cancel`、`learn review`、`model configure/test`、`person export/import`。

**限制**：命令与对话共用应用用例。高风险动作由 CLI 呈现明确确认信息，确认 token/请求 ID 交回策略服务校验。

### 3.1a 外部能力注册与调用

协议 v1 清单由 `aip capability discover` 只读扫描；安装记录、启用状态和逐项 permission grant 存在 aip.sqlite。安装默认 disabled，卸载时同时清除授权记录。`invoke` 前要求能力已安装、enabled、清单摘要未漂移且全部声明权限已授权。子进程以任务临时目录为 cwd，通过 stdin/stdout 交换单个 JSON；输入和产物路径必须留在任务目录，摘要与请求编号由宿主核验。首版能力必须可信，permission grant 是 aip 调用门，不提供操作系统沙箱。

### 3.2 应用门面与用例模块

**职责**：将 CLI 和对话动作转为用例，不包含模型 prompt 和 SQL 细节。主要用例：`ChatTurn`、`CreateTask`、`AdvanceTask`、`IngestDocument`、`ApplyRevision`、`ReviewLearningCandidate`、`ExportPerson`、`ImportPerson`。

每个用例有 `actor`、`person_id`、`request_id`、取消令牌和超时。写操作返回 `ApprovalRequired` 或待处理任务，而不是偷偷执行。所有副作用操作用幂等键，支持查询运行状态。

### 3.3 对话与模型编排模块

**职责**：管理 Conversation、构造本轮上下文、请求模型、解析结构化动作建议、调用应用工具并续接响应。它不拥有工具授权或领域状态变更权限。

核心端口：

```rust
trait ChatModel {
    async fn complete(&self, request: ModelRequest) -> Result<ModelStream, ModelError>;
    fn capabilities(&self) -> ModelCapabilities;
}

trait ContextProvider {
    async fn build(&self, input: ContextRequest) -> Result<RunContext, ContextError>;
}

trait ToolCatalog {
    fn describe_allowed(&self, context: &RunContext) -> Vec<ToolDescription>;
    async fn invoke(&self, call: ToolCall, context: &RunContext) -> Result<ToolResult, ToolError>;
}
```

模型请求必须带超时、上下文预算、Person 版本和隐私策略快照。工具调用由宿主 schema 校验并转发给具体应用用例；模型返回的任意路径、shell 命令或 SQL 都不是可执行工具。

### 3.4 Person 与人格模块

**职责**：管理 Person 稳定 ID、显示信息、生命周期、配置版本、persona 的 Identity/Tone/Stance/Taste 资产和发布提案。

**接口**：`create_person`、`get_person_snapshot`、`propose_persona_change`、`publish_persona_revision`。对话上下文只能读取已发布快照；变更通过提案、评估和发布流程。

**数据**：`people/<id>/person.json`、`persona/revisions/<revision>/`。数据库只索引稳定 ID、当前版本、状态和时间。

### 3.4a Person 时间线模块

**模型**：`Commit(id, person_id, parents[], tree_hash, message, author, timestamp, change_set, evaluation_refs[])`；`Branch(name, head_commit)`；`Tag(name, commit_id)`。提交不可变，分支头可前移，标签固定。Person 的时间线是应用级 DAG，不依赖 Git CLI。

**操作**：commit 创建快照；branch 从指定提交分叉；diff 比较两个树；merge 用共同祖先生成候选合并树；revert 从历史树创建一个新提交。提交可包含人格、技能状态、记忆、Presentation 和媒体资产引用。二进制媒体用哈希对象引用，合并时选定引用而非文本合并。学习和技能记录保存分支来源，跨 Person 合并一律拒绝。

**提交门**：未审核的记忆/学习候选不进入正式提交；人格发布、媒体身份替换和技能状态升级需相应评估/批准。合并遇到语义冲突必须人工裁决并记录决策。

### 3.4b 多模态表现与媒体资产模块

Presentation revision 将同一 Person 的对话模型、TTS/语音资产、图像生成器/默认视觉资产、视频生成或剪辑器绑定起来。运行结果封装为关联媒体集：文本转录、音频、图片/视频、字幕/来源和每项依赖版本。媒体资产模块保存原始/派生关系、哈希、许可和生成参数；重生成创建新对象，不覆盖源资产。适配器缺失时明确报告通道未配置。

已审口播的配音候选由 narration 编排：请求绑定口播 revision、正文摘要、voice 绑定和供应商；同请求 pending 候选可复用；预览只读取对象库；accept 委托 recording 校验并写入口播录音；reject 记录人工原因。生成必须显式授权远程调用，候选不自动成为任务证据。

production 是薄编排层：记录来源摘要与当前阶段，阶段序列由能力清单的 `pipelines` 段声明，宿主按声明推进并复用已有的审核、narration、任务调度和渲染回执。它不拥有业务状态机，只保存阶段指针与阶段行（`production_stages`）；所有风险操作仍由原工作流确认。阶段需要的上游材料（`context`：上游已接受的产物、同稿录音、人物素材）按声明取用，取不到就报缺什么，不替能力方编造。

### 3.5 文档工作区模块

**职责**：授权文档根目录；导入、解析、版本化文档；生成修订方案；检测外部修改；呈现差异；提交新版本或撤销。

**首期格式边界**：先支持 Markdown 和纯文本；DOCX 进入第二步，确保段落、标题、表格、超链接、批注与修订保真度达到明确验收线后再承诺。解析器是宿主依赖，不是 Person 技能。

**内部对象**：`Document`、`DocumentRevision`、`DocumentBlock`、`SourceSpan`、`PatchSet`、`ReviewComment`。PatchSet 使用基于输入修订的定位，不直接让模型覆盖文件。保存前检查原文件哈希；哈希变化则进入冲突流程。

**接口**：`ingest(root, path)`、`read_revision(document_id, revision)`、`propose_patch(task_id, base_revision, ops)`、`preview_patch(patch_id)`、`commit_patch(patch_id, approval)`、`revert(revision_id)`。

**安全边界**：规范化路径并验证位于授权根目录；拒绝符号链接越界；默认写入新副本/草稿目录；覆盖、删除和外发需要更高审批级别。提交前原子写入，保存前后哈希和备份引用。

### 3.6 知识与记忆模块

**知识职责**：从授权资料建立可引用片段，保存源文件、解析器版本、片段定位、索引状态。FTS5 是可重建索引，不能代替原始来源。

**记忆职责**：把会话或反馈中的候选事实/偏好提交审核，支持确认、编辑、拒绝、过期和冲突处理。记忆不自动由模型写入。

**接口**：`ingest_source`、`search(person_id, query)`、`propose_memory`、`review_memory`、`expire_memory`。检索结果含 source ID、revision、定位和摘要，便于引用回原文。

### 3.7 任务工作流模块

**职责**：将“根据会议记录写纪要”等目标变为可恢复的任务状态机：

```text
Draft -> Clarifying -> Planned -> AwaitingApproval -> Running
      -> ReviewRequired -> Completed
      -> Failed / Cancelled / NeedsHuman
```

任务记录输入文档版本、目标、计划步骤、依赖、权限、预算、已完成步骤、产物、错误和停止原因。工具副作用步骤以幂等键记录；恢复时从持久化步骤状态继续，不重复执行不确定副作用。

**接口**：`create_task`、`clarify`、`approve_plan`、`run_next_step`、`pause`、`resume`、`cancel`、`deliver`。模型可起草计划，任务服务校验依赖和权限。

### 3.8 策略与审批模块

**职责**：对每个工具调用和文件操作应用用户授权、Person 隐私设置、风险级别和工作区边界。

风险层级建议：L0 只读；L1 生成新草稿；L2 修改授权目录中的副本；L3 覆盖原件/批量修改/外发/删除。默认允许 L0，L1 需配置，L2/L3 逐次展示影响并确认。任何模型意图都不能提高授权等级。具体授权等级（`read`/`draft`/`edit-copy`/`overwrite`/`external-send`/`delete`）及其到风险层级的映射见[配置手册](configuration.md)。

审批请求绑定 `request_id`、Person、Task、目标资源哈希、操作摘要、有效期和一次性 nonce，避免确认后目标改变。策略决策和用户裁决进入审计事件。

### 3.9 个人学习与技能模块

**职责**：将显式示范、文档差异、评论、拒绝理由和验收评价整理成该 Person 私有的学习活动与候选规则。学习活动流程：目标 -> 示例 -> 练习 -> 反馈 -> 候选提取 -> 人工审核 -> 回归评测 -> 生效或驳回。

**技能不是插件包**。技能记录说明 Person 对某类任务的目标、流程理解、限制、证据和当前掌握状态。文档解析、diff、文件读写是宿主工具。所有 Person 可调用同一组宿主工具，但每个 Person 对如何运用工具的学习记录不可互换。

**接口**：`start_learning`、`record_demonstration`、`record_feedback`、`propose_candidate`（规则与记忆统一候选，detailed-design D14）、`review_candidate`、`evaluate_change`、`activate_learning_revision`。新规则先进入候选，只有通过用户审核及回归策略后，才进入后续上下文。

### 3.10 评测模块

**职责**：在训练/学习更新前后运行固定任务与断言，检查任务结果、来源、格式、权限和回归。

评测至少组合确定性检查（文件格式、引用可解析、未修改输入源、越权被拒）和人工/模型辅助判分（内容完整性、风格符合度）。评测集归属 Person；敏感样例不默认导出。分数必须绑定评测集版本、模型配置、Person revision 和规则版本。

### 3.11 产物与溯源模块

**职责**：保存文档草稿/修订、引用映射、任务运行上下文、模型与解析器版本、评估结果及前后哈希。产物默认不可变，新一轮修改产生新 revision。

**接口**：`create_artifact`、`link_sources`、`record_revision`、`get_provenance`、`revert_artifact`。撤销通过新版本恢复内容，保留审计链。

### 3.12 导入导出模块

**职责**：按 `.aip` manifest 构造/识别和验证包，支持数据选择、迁移、哈希校验和依赖报告。模型凭据永不进入包。技能与学习证据作为 Person 私有数据随包选择性携带。

导入先暂存并验证 schema、路径、哈希和资源配额，再做冲突预览和原子提交。导出的文档工作区连接只含 URI/授权说明，不带系统凭据；外部源重新连接需用户操作。

## 4. 数据与代码边界

```text
src/
├── cli/                 # clap 命令、REPL、终端展示
├── app/                 # 用例门面和任务协调
├── conversation/        # 会话、上下文装配、模型编排
├── domain/
│   ├── person/ persona/ skill/ learning/
│   ├── document/ task/ memory/ artifact/
├── policy/              # 权限、审批、审计策略
├── evaluation/          # 评测接口和报告模型
├── exchange/            # aip manifest、导入导出
├── ports/               # ChatModel、DocumentParser、FileStore 等 trait
└── adapters/
    ├── sqlite/ filesystem/ model/ document/ secret_store/
```

本节只列出文档协作相关目录；工作区根目录与 Person 子目录的完整边界以[核心架构](kernel.md)为准。

首期可以一个 Rust binary + 一个 library crate；当某模块需要独立发布或隔离依赖时再拆 crate。领域模块不能互相直接访问对方存储表，只通过应用服务或稳定领域接口交互。

工作区建议补充：

```text
workspace/
├── aip.sqlite
├── people/<person_id>/
│   ├── documents/ revisions/ sources/
│   ├── skills/ learning/ evaluations/
│   └── artifacts/ conversations/
├── staging/                 # 导入、修订提交临时区
├── backups/
└── config/
```

## 5. 核心调用序列：完成并学习文档任务

1. 用户在 `aip chat <person>` 提出目标；CLI 调用 `ChatTurn`。
2. 对话编排读取 Person 已发布快照，检索授权文档和知识，创建 Task 草案。
3. 任务模块检查目标是否缺信息；必要时通过对话澄清，生成计划和所需权限。
4. 策略模块审查计划，要求批准读写范围；批准后固定输入文档 revision 和 RunContext。
5. 模型通过白名单工具读取文档片段、生成结构化 PatchSet；文档模块校验定位和 schema。
6. 文档模块生成新草稿与差异，评测模块执行来源、格式和权限检查；CLI 展示结果。
7. 用户接受、修改或拒绝；产物模块记录反馈与最终 revision。
8. 学习模块从差异和反馈提出个人规则候选；用户审核后运行该 Person 回归集。
9. 通过策略后激活学习 revision，后续同类任务上下文可使用它；所有步骤保留来源和版本。

## 6. 首期实现顺序与模块验收

| 次序 | 模块范围 | 验收结果 |
|---|---|---|
| M0 | workspace、Person、model adapter、Conversation、Run | CLI 可创建 Person、对话、恢复会话，运行记录可追溯 |
| M1 | Document Workspace、Knowledge、Artifact | 导入 Markdown/TXT，检索可引用，生成新草稿与差异，不覆盖原文件 |
| M2 | Task、Policy、Approval、恢复 | 多步任务可暂停/恢复；路径越权和覆盖动作被拦截；失败可查 |
| M3 | Learning、Skill、Evaluation | 记录示范反馈，审核个人规则，学习前后评测并可回滚 |
| M4 | DOCX fidelity、协作状态、aip exchange | 通过格式保真评测；导入导出保留 Person 私有成长数据 |
| M5 | 有限自主执行 | 在明确自动化等级内完成任务；不确定/冲突时升级人工 |

每个模块开始实现前补充接口 schema、错误类型、数据库迁移、隐私保留策略和验收场景。是否拆分 Rust crate 以依赖隔离和发布需求为准，不把目录结构误当成模块边界。

## 7. 与现有文档的关系

- `kernel.md` 定义领域对象、数据归属和交换边界。
- `select.md` 定义当前技术选择与不选方案。
- `runtime.md` 详细规定对话、模型编排和会话生命周期。
- 本文将领域对象映射为可实现模块和调用关系。
- `product-gap.md` 定义从模块能力到产品目标的差距和验收路线。
- `cli.md` 只记录用户可见命令，不重复模块内部设计。

## 数字人制作（源码版）

app/studio 管理候选与确认，app/identity 校验人物提交并为 AIV 准备素材。供应商经现有媒体和对话适配器调用。 参见[操作指南](studio.md)。

## 配置中心与初始化向导

app/providers 汇总工作区配置及检查结果。cli/provider 负责注册交互，cli/wizard 编排现有 studio 动作，确认和保存仍由 studio 执行。

应用层 app::speech 负责分段人物配音的计划确认和片段复用。复用 identity、providers、media 与对象库，工作台和渲染插件无需处理语音密钥。接口约束见 runtime.md 的「已实现的分段人物配音」。

extension_tasks 根据清单开放对话提案。narrated 连接审核快照、人物配音和已授权的本地渲染器。模型决定文档内容及分镜，插件校验领域数据，宿主校验归属、能力、确认摘要与执行状态。

## 对话与工作追溯

app::work_thread 解析运行、回复、父目标及父任务的来源，并在创建事务中写入。AIF 展示记录和收集授权，模型提出计划，插件只执行获准的步骤。模型与插件均无权指定会话归属。
work_view 汇总工作队列并提供任务显示状态和操作清单。Returned 只用于展示，不改变任务状态机。写入时仍需校验授权与版本。
