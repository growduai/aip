# aip 用户手册（预期产品流程）

> 本手册描述 aip 的使用方式。命令示例中的大部分已实现（实现清单见 [detailed-design.md](detailed-design.md) 头部）；标注「预期」的小节仍属设计。快速上手：`cargo build` 后从 §3 开始。

## 1. aip 能做什么

aip 帮助你培养并呈现一个有身份、知识、记忆和个人学习成果的数字人（Person）。完整对外表现必须包括**对话、声音、图片和视频**，四种通道共享人格与版本时间线。Person 可在授权范围内完成文档协作任务，并从团队规范和反馈中学习。历史支持提交、分支、比较、合并与回滚；模型和媒体工具是依赖，不是私有技能。

适合的任务包括：根据会议记录起草纪要、依据团队规范改写文档、汇总多份资料并附来源、审阅修改意见、生成报告草稿。你应检查高影响内容和事实判断；aip 会保留来源、差异和任务记录以便复核。

## 2. 概念速览

| 名称 | 你可以把它理解为 |
|---|---|
| Workspace | 本机管理 Person、配置、任务与文件的工作区 |
| Person | 一个有独立人格、知识、记忆和成长记录的数字人 |
| Conversation | 你与某个 Person 的持续对话 |
| Document Workspace | 你明确授权它读取/写入的一组目录和文档 |
| Task | 一项有目标、输入版本、步骤、审核和产物的工作 |
| Learning Activity | 用示范、练习和反馈帮助某个 Person 成长的记录 |
| Skill | 该 Person 通过学习形成、并有评估证据的私有能力记录 |
| Artifact | 任务生成的文档、修订、报告或其他结果及其来源 |

## 3. 首次开始

### 3.1 创建工作区

```text
aip workspace init
aip workspace status
```

初始化只创建本地数据目录，不自动联网、不创建数字人，也不授予任何文档目录访问权。检查工作区路径和备份状态后再继续。

### 3.2 配置模型

```text
aip model configure
aip model test <profile>
```

选择本地或远程模型后端。凭据通过系统安全存储录入；不要把密钥粘贴到命令参数、文档或聊天中。若使用远程模型，先设置允许发送的上下文范围；若需要完全离线，配置本地模型并在对话时使用 `--offline`。

模型连通性测试仅确认服务可用，不代表该模型适合你的文档任务。后续应使用自己的验收任务检查准确性和格式质量。

### 3.3 创建数字人

```text
aip person create
aip person list
aip person show <person>
```

为 Person 设置易识别的名称、简介、身份定位、语言和表达偏好。可以补充团队规范、受众、术语和明确红线。人格变化先形成提案，经你审阅后发布；普通对话不会静默改变已发布人格。

### 3.4 配置对话、声音、图片和视频

```text
aip presentation configure <person>
aip presentation preview <person>
```

分别为对话、声音生成/播放、图片生成/默认形象、视频生成/口播形象配置适配器和媒体资产。媒体身份素材预览后提交为新版本；重生成创建新产物，不覆盖源素材。未配置的通道应明确显示未就绪。

## 4. 日常对话

```text
aip chat <person>
```

进入对话后，直接说明目标、背景、期望格式和限制，例如：

> 根据本次会议记录起草决策纪要。只使用已授权的会议材料；列出决策、负责人和截止日期。缺少信息时先提问，不要推断。

可以继续补充说明、纠正结果、要求解释来源或提出修改。CLI 会显示任务进度、引用和待确认操作。以下本地控制指令只由 CLI 处理，不发送给数字人：

| 指令 | 用途 |
|---|---|
| `:help` | 查看可用控制指令 |
| `:new` | 开始新会话 |
| `:resume <id>` | 恢复指定会话 |
| `:model` | 查看/切换会话模型配置 |
| `:privacy` | 查看当前上下文发送策略 |
| `:quit` | 退出对话 |

如模型不可用，对话会停止并显示原因；Person 查询、工作区备份等确定性管理功能仍可使用。

## 5. 授权文档并准备资料

先从只读权限开始：

```text
aip document workspace add <directory> --access read
aip document add <path>
aip document list
```

授权某目录不等于允许它覆盖文件。检查路径、子目录范围和权限级别；不要授权包含无关隐私资料的宽泛目录。导入的知识会保留来源和文档版本，可在回答中追溯。

首期设计优先从 Markdown 与纯文本开始；DOCX 等复杂格式需等产品声明支持范围后再依赖其格式保真能力。无法解析的文件应明确报错，不应静默丢弃表格、批注或修订信息。

## 6. 完成一项文档协作任务

推荐把任务说清楚：目标、资料范围、读写权限、输出位置、格式、截止时间和不确定时的处理方式。系统会先生成计划和权限需求；你确认后才执行写操作。

典型流程：

1. Person 检索授权资料并给出引用。
2. 对目标含糊或事实缺失之处向你提问。
3. 在草稿区创建新版本，不覆盖原文件。
4. 执行来源、结构和权限检查，展示差异。
5. 你接受、修改或拒绝草稿；拒绝时可以说明原因。
6. 产物记录输入版本、引用、执行配置和最终审核结果。

高风险操作（覆盖原件、批量修改、外发、删除）需要单独确认。任务超时或连接中断时，记录 Task/Run ID；先查询状态，不要盲目重复可能产生副作用的操作。

```text
aip task list
aip task show <task-id>
aip task resume <task-id>
aip document diff <document> <revision-a> <revision-b>
```

## 7. 让数字人从反馈中学习

给出反馈时尽量说明具体差异和原因：例如“将决策与讨论事项分开；没有明确负责人的项目写‘待确认’，不要猜测”。系统可以从修订差异、评论、拒绝原因和验收结果提出学习候选。

学习不会在后台自动生效。你可以查看候选规则及来源，选择接受、编辑、拒绝或设置有效期。接受后，产品应对该 Person 的评测任务集进行学习前后比较；若质量退化，可不激活或回滚。另一个 Person 不会继承这项技能、记忆或学习证据。

```text
aip learn list <person>
aip learn review <candidate-id>
aip skill show <person> <skill-id>
aip evaluate run <person> --suite <suite-id>
```

“学习成功”指这位 Person 在可重复任务中更稳定地遵循已审核的规则，不代表基础模型权重已被训练。若产品将来提供模型微调，会作为单独且明确的能力说明。

## 7.5 人格契约（编辑/发布）

```text
aip persona edit 墨白 --from persona.md      # 契约为 Markdown；编辑产生新 draft 修订
aip persona publish --person 墨白 <revision-id>  # 发布（同一时刻仅一份 published）
aip persona show --person 墨白               # 发布契约 + 修订历史
```

发布后对话自动读取契约（身份/红线/风格直接约束回答）；旧发布降级为历史，可追。

## 7.6 产物溯源

```text
aip artifact list 墨白
aip artifact show <artifact-id> --person 墨白    # 含溯源链：Run → 工具调用 → base_refs
```

## 7.7 评测自动化

```text
aip eval-auto 墨白 --suite suite-minutes --model minimax
```

一条命令完成任务真实执行（模型+工具循环）→ 草稿捕获 → 确定性断言 → 指标报告，绑定四元组落库。

## 7.8 备份与恢复

```text
aip workspace backup                          # 备份到 <ws>/backups/backup-<时间戳>
aip workspace restore <backup-dir>            # 全量哈希校验 → 预览 → 确认换入
```

恢复前数据自动移入 `backups/pre-restore-*` 安全区；备份含配置目录（决策 D17：api_key 明文），请妥善保护。

## 8. 查看来源、版本和成长

当你需要复核结果时，查看产物来源：任务输入版本、引用片段、Person/人格版本、模型配置标识、工具调用、用户确认和评估结果。无法提供来源的内容应视为未核实。

```text
aip artifact show <artifact-id>
aip task show <task-id> --provenance
aip person history <person>
```

会话历史、长期记忆、知识资料和产物分别管理。删除会话不会自动删除已确认的记忆；删除来源前，系统应提示依赖关系。

## 9. Person 版本时间线

```text
aip person history <person>
aip person commit <person> -m "更新声音和欢迎语"
aip person branch create <person> experiment --from <revision>
aip person diff <person> <revision-a> <revision-b>
aip person merge <person> experiment --into main
aip person revert <person> <revision>
```

提交是不可变快照；分支用于尝试不同人格、媒体表现和学习路径。合并先展示差异；声音/图片/视频资产由你选择保留哪一项或生成新派生物；记忆、学习状态和人格发布冲突需显式裁决。回滚创建新提交，不删除历史。技能状态不跨 Person 转移。

## 10. 导出、导入和迁移

`.aip` 是包含清单和 Person 数据的 ZIP 归档。导出前选择是否包含知识原文、已审核记忆、学习证据、评测集、会话和产物。默认不包含会话全文、模型权重、OS 凭据或外部文档目录权限。

```text
aip person export <person> --output <file.aip>
aip person import <file.aip>
```

导入先校验格式版本、路径、哈希、兼容性和依赖，再展示 Person ID 冲突及缺失依赖。确认恢复范围后才写入。导入不会自动执行任何模型/外部工具，也不会携带原机器的密钥；目标机器需自行配置模型后端和重新授权文档目录。

## 11. 日常维护与排错

- 接入或排查环境时先跑 `aip doctor`（加 `--person <id>` 聚焦单个数字人）：它逐项报告迁移进度、库完整性、published 人格、四通道绑定、模型与媒体供应商配置、授权目录与对象库——**只报告，不修改**；`--json` 时结果在信封 data 里，逐条带 `ok` 与 `detail`。
- 要看「aip 能做什么」跑 `aip capabilities --json`：能力目录是命令表的机器可读视图，每条能力带契约四格（inputs / outputs / idempotency / approval）。
- 定期运行 `aip workspace backup`，并确认备份包含 SQLite 与 Person 文件的一致快照。
- 模型认证失败时检查 profile 和系统凭据库，不要在日志中粘贴密钥。
- 引用缺失时检查源文件是否移动、解析是否完成和索引状态。
- 结果格式异常时保留输入 revision 和产物，提交具体差异作为反馈。
- 任务卡住时先查看状态和 Run ID，明确是否存在未完成的外部副作用后再恢复。
- 文档访问被拒时检查授权目录和权限；不要通过扩大路径范围绕过安全检查。
- 多模态通道未就绪时检查对应 profile、资产引用和隐私授权。
- 分支合并前查看共同祖先和差异；不要手工复制目录拼接历史。

## 12. 相关文档

- [配置手册](configuration.md)
- [CLI 命令设计](cli.md)
- [模块设计](modules.md)
- [产品化差距评估](product-gap.md)
