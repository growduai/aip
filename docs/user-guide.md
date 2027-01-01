# AIP 用户手册

先看[数字人制作与交付](studio.md)或[人物形象训练实操](portrait.md)。需要对话、文档、学习、备份和排错时查阅下文。当前安装支持的选项以 aip --help 为准。

## 1. aip 能做什么

aip 帮助你在本地培养并呈现一个有身份、人格、知识、记忆和私有学习成果的数字人（Person）。**对话是核心必需通道**（CLI 对话与文档产出是主能力）；**声音、图片、视频是可选扩展通道**，按需绑定，未绑定不影响就绪度。在授权范围内处理文档协作任务，并从示范与反馈中以可评测的方式成长。历史是一条可提交、分支、比较、合并、回滚的版本时间线；最终可导出为 `.aip` 包迁移到其他机器。

适合的任务：根据会议记录起草带来源的纪要、依据团队规范改写文档、汇总多份资料并附引用、把修订意见沉淀为 Person 的规则。高影响内容与事实判断由你把关；aip 保留来源、差异与任务记录供复核。

| 概念 | 你可以把它理解为 |
|---|---|
| Workspace | 本机一个目录：管理 Person、配置、任务与文件 |
| Person | 一个有独立人格、知识、记忆和成长记录的数字人 |
| Persona | 人格契约：身份/语气/立场/品味四类声明，发布后约束对话 |
| Conversation | 你与某个 Person 的持续对话 |
| Document Workspace | 你明确授权它读取/写入的目录与权限等级 |
| Task | 有步骤、有审批门、可断点恢复的工作 |
| Artifact | 任务产物，带完整溯源链 |
| Skill | 该 Person 通过学习形成、有评测证据的**私有**能力记录 |

## 2. 快速上手（约 5 分钟）

不愿本地编译的，从 [GitHub Release](https://github.com/growduai/aip/releases) 下载预编译包（linux x86_64 / macOS，含校验和与溯源信息；无 Windows 版，见 §14），解包即用。

```bash
cargo build
export AIP=target/debug/aip

# ① 工作区：初始化（不联网、不建 Person、不读密钥）
$AIP --workspace ~/aip workspace init
$AIP --workspace ~/aip workspace status

# ② 创建数字人（交互输入；或 --name/--bio 非交互）
$AIP --workspace ~/aip person create --name Alice

# ③ 配置对话模型（OpenAI 兼容端点；api_key 明文存于工作区配置，决策 D17）
$AIP --workspace ~/aip model configure --id glm --provider openai-compatible \
    --endpoint https://open.bigmodel.cn/api/paas/v4 --model glm-4.6 --api-key sk-xxx \
    --extra-json '{"thinking":{"type":"disabled"}}'
$AIP --workspace ~/aip model test glm

# ④ 对话（注意：--model 缺省是 mock，真对话必须指定 profile）
$AIP --workspace ~/aip chat Alice --model glm --message "用一句话介绍你自己"
```

之后按需推进：授权文档（§5）→ 文档协作（§6）→ 媒体表现（§7）→ 人格契约（§8）→ 学习成长（§9）。

## 3. 配置模型

```bash
aip model configure   # 交互；或全部 --flags 非交互（见快速上手）
aip model list
aip model test <profile>   # 连通性测试，不代表质量评测
```

- 模型是运行依赖，不是数字人本身；换模型不改变 Person。
- 支持本地（Ollama）与 OpenAI 兼容远程端点，另有离线 mock 供测试。
- 凭据明文存于工作区配置（决策 D17）；不要把密钥粘贴到聊天或文档里，日志与导出包不含密钥。

## 4. 日常对话

```bash
aip chat Alice --model glm                 # 进入 REPL
aip chat Alice --model glm --message "…"   # 单轮模式（脚本化）
aip chat Alice --conversation <id>         # 恢复指定会话
```

REPL 里直接输入内容即对话回合；本地控制指令由 CLI 处理、不发送给模型：

| 指令 | 用途 |
|---|---|
| `:help` | 查看可用指令 |
| `:new` | 开始新会话 |
| `:resume <会话ID>` | 恢复指定会话 |
| `:quit`（或 `:exit`） | 退出对话 |

会话管理：

```bash
aip conversation list --person Alice
aip conversation show <id>
aip conversation delete <id>   # 软删；不影响已审核记忆与知识
```

对话发言建议说清：目标、资料范围、期望格式、缺少信息时的处理方式（「先提问，不要推断」）。模型不可用时对话会停止并显示原因；工作区、时间线、备份等确定性功能不受影响。

## 5. 授权文档与资料

先从最小权限开始：

```bash
# 授权目录：等级逗号分隔，按需给
aip document workspace add ~/docs --access read
aip document workspace add ~/docs --access read,draft,edit-copy

# 导入文档（必须在授权目录内；默认只收 md,txt，可用 --formats 扩展）
aip document add ~/docs/meeting.md --person Alice
aip document list --person Alice
aip document show --person Alice <doc-id>   # 查看解析后的块结构
aip document diff --person Alice <doc-id> <rev-a> <rev-b>
```

- 授权某目录不等于允许它覆盖文件；`--access` 的完整等级词汇：`read,draft,edit-copy,overwrite,external-send,delete`。
- 导入保留来源与版本；回答中的引用可追溯到具体文档与 revision。
- 无法解析的文件会明确报错，不静默丢弃内容。

## 6. 文档协作闭环与任务

### 6.1 草稿与修订（不触碰原文件）

```bash
aip document draft --person Alice --name 纪要草稿 --from 内容.md   # 草稿区新建文档（L1，不触碰外部目录）
aip document patch --person Alice --base <REV> --ops ops.json <doc-id>   # 提交 PatchSet 提案，输出预览（不生效）
aip document apply --person Alice --patch-file patches.json <doc-id>     # 应用已确认的 PatchSet；base 漂移即冲突报错
aip document sync --person Alice <doc-id>                                # 检测源文件被外部修改的情况
```

### 6.2 覆盖原文件（最高风险，单独审批）

```bash
aip document overwrite --person Alice --patch-file patches.json <doc-id>
# L3：审批卡片确认；目标哈希漂移即失效，不会盖错版本
```

### 6.3 多步任务

**语义**：`draft` 步骤是确定性的——把步骤 JSON 里的 `content` **原样**落为草稿文档（内容由你或上游对话产出）；`tool` 步骤是占位（需在对话中执行，任务内跳过）；`review` 是人审门。**模型驱动的生成不走 task**——用 `chat` 让数字人产出并通过 `draft.create` 提交草稿，再用 task 做「落稿 → review → deliver」的簿记。

```bash
# ① 模型生成：对话中让数字人起草，经 draft.create 落为草稿
aip chat Alice --model glm --message "按会议记录起草决策纪要，每条事实标注来源；完成后 draft.create 提交"

# ② 任务簿记：把已写好的内容落稿，过 review 门后交付
cat > steps.json <<'EOF'
[{"kind":"draft","name":"纪要","content":"<已确认的纪要全文，或留空由 deliver 引用上游草稿>"},{"kind":"review"},{"kind":"deliver"}]
EOF
aip task create --person Alice --title "会议纪要" --goal "产出带来源的决策纪要" --steps steps.json
aip task run <task-id>      # 运行到 review 门（停）
aip task show <task-id>     # 查看产物
aip task accept <task-id>   # 审阅接受
aip task pause / resume / cancel <task-id>
```

- 写操作先出计划与审批需求，你确认后才执行；审批用 nonce + 目标哈希绑定，复制粘贴旧确认无效。
- 任务中断先 `task show` 查状态，确认无未完成副作用再 `resume`；不要盲目重跑。

## 7. 媒体表现（可选：声音 / 图片 / 视频）

### 7.1 配置媒体供应商

```bash
# 内置：minimax | glm | piper（编译期适配器）
aip media provider add --provider minimax \
    --endpoint https://api.minimaxi.com --api-key eyJ... \
    --models '{"tts":"speech-2.5-hd-preview","image":"image-01","video":"MiniMax-Hailuo-02"}'
aip media provider list

# 外部供应商：任意可执行文件 + 文件信封（进程协议）
aip media provider add --provider my-tts --endpoint http://localhost \
    --scope external --command /path/to/my-tts
```

### 7.2 生成语音 / 图片 / 视频

```bash
aip speak Alice "你好，我是 Alice" --provider minimax-media
aip image Alice "数字人形象插画" --provider minimax-media
aip video Alice "数字人对镜头挥手" --provider minimax-media   # 异步任务，--timeout 控制等待上限
aip video-poll Alice <task_id>   # 超时/中断后恢复等待已提交的视频任务
```

每次生成都创建带来源的新产物，不覆盖身份源素材。

### 7.2a 已审口播的配音候选

口播任务完成且 voice 通道已绑定后，可以让产品生成配音候选。外部或远程 TTS 必须加 `--allow-remote`。相同正文、音色和供应商的 pending 候选会复用，避免重复调用；拒绝候选后可用 `--force` 重新发起。

```bash
candidate=$(aip --json narration generate --person Alice --task "$TASK" --allow-remote | jq -er .data.candidate_id)
aip narration preview --person Alice --task "$TASK" "$candidate" --output take-01.wav
# 试听并核对内容后，accept 或 reject。
aip narration accept --person Alice --task "$TASK" "$candidate"
```

accept 后 `task recording` 会读取同一版本录音。MP3 等 audio 类型会在接受时转换成 16 位 PCM WAV；转换依赖本机 FFmpeg。

### 7.3 绑定通道与登记素材

```bash
aip presentation configure Alice --channel voice --provider minimax-media
aip presentation show Alice        # 查看 dialogue/voice/image/video 当前绑定；绑定后生成命令可省 --provider
aip asset add ./voice-sample.mp3 --person Alice   # 身份素材入对象库；同 (person, 哈希) 幂等
aip asset list / show Alice
aip asset remove <asset-id> --yes        # 只删登记，不删对象库内容
```

表现绑定随 `person commit` 进入版本快照：回滚时间线会一并回滚绑定。

## 8. 人格契约

### 7.4 统一制作记录

已配置人物、文档来源和 aiv 后，可用 production 串联制作记录：

```bash
production=$(aip --json production create --person Alice --source lesson.md | jq -er .data.production_id)
aip production status --person Alice "$production"
```

AIF 配音审核预览读取已接受的稿件与当前声音绑定。生成前重新核对人物、任务、稿件版本、音色和服务配置，发生变化时需重新打开审核页确认。

阶段顺序由 aiv 清单的 `pipelines` 段声明，命令按声明推进：create 走到第一个人工门（口播审稿）。审稿并确认配音候选后，`resume` 创建分镜；再次 `resume` 创建渲染。每次 `resume` 只推进一个阶段，已经完成的阶段会自动跳过；某个阶段要的上游材料还没备齐时，命令会报出缺哪项并停在原地。成片完成并人工复核后，用 `export --output final.mp4` 导出，不会覆盖已有文件。production 记录人物隔离、来源摘要和任务绑定，但不会自动批准任何审稿、配音或发布。

若工作区装了多个声明了流水线的能力，用 `--pipeline <名字>` 指定走哪一条；工作区一条都没有时报「工作区没有可用流水线」。

```bash
aip persona edit --person Alice --from persona.md        # 契约为任意非空 Markdown；编辑产生新 draft 修订
aip persona publish --person Alice <revision-id>         # 发布（同一时刻仅一份 published）
aip persona show --person Alice                          # 发布契约 + 修订历史
aip persona export --person Alice --output persona.md    # 导出 published 正本给外部程序
```

发布后对话自动读取契约（身份/红线/风格直接约束回答）；旧发布降级为历史，可追溯。没有发布契约就对话，Person 以默认设定回答。

契约可选四资产约定节（`## Identity` / `## Tone` / `## Stance` / `## Taste`，全部可缺省）：
对话提示词按资产分段装配，身份、判断原则、表达偏好可分别核对；不用约定节的纯自由文本契约同样有效（旧契约兼容）。
模板与写法见 [persona-template.md](persona-template.md)；重复约定节以最后一节为准，空节视为未填。

## 9. 学习与技能

### 9.1 从反馈到规则

```bash
aip learn start Alice --skill minutes-writing        # 开始学习活动（技能以 learning 态创建）
aip learn list Alice                                 # 列出待审候选（规则即记忆）
aip learn review --person Alice <candidate-id>       # accept / edit / reject / expire
```

学习不会在后台自动生效：候选规则经你审核才进入该 Person；给出反馈时说明具体差异和原因（例：「决策与讨论事项分开；没有负责人的写『待确认』」）。

### 9.2 技能成长与评测

```bash
aip skill list / show Alice
aip skill practice <person> <skill-id>          # 记录练习（learning → practicing）
aip skill evaluate <person> <skill-id>          # 运行评测（不改状态）
aip skill master <person> <skill-id>            # 人工确认掌握；必须引用一次 pass 评测（D10 掌握门）
aip skill regression <person> <skill-id>        # 回归检查；mastered 技能回归失败自动降级 practicing
```

### 9.3 评测自动化

```bash
aip evaluate run Alice --suite suite-minutes --artifact <doc-id>   # 确定性断言（suite 相对产物文档）
aip eval-auto Alice --suite suite-minutes --model glm              # 全自动：真实执行 → 草稿 → 断言 → 指标报告
```

「学习成功」指这位 Person 在可重复任务中更稳定地遵循已审核的规则（实测案例见 [reports/pg-kernel-training.md](../reports/pg-kernel-training.md)），不代表基础模型权重被训练。技能与学习成果是 Person 私有的：不提供搜索、安装或跨 Person 复制。

## 10. 版本时间线

```bash
aip person commit Alice -m "更新声音和欢迎语"   # 提交不可变快照
aip person history Alice
aip person branch create Alice experiment --from <revision>   # create / checkout / list
aip person diff Alice <rev-a> <rev-b>
aip person merge Alice experiment    # 冲突须 --decision <路径>=ours|theirs 逐条裁决，不静默合并
aip person revert Alice <commit>     # 回滚生成新提交，不删历史
aip person tag Alice v1 <commit>     # 标记发布快照
aip person fsck                      # 完整性自检
```

- 分支用于尝试不同人格、媒体表现和学习路径；分支有共同祖先。
- 合并先展示差异；声音/图片/视频等资产按引用选边，不做自动混合；记忆、学习状态和人格发布冲突必须显式裁决。
- 技能状态不随分支转移到另一 Person。

## 11. 产物溯源

```bash
aip artifact list Alice
aip artifact show <artifact-id> --person Alice   # 溯源链：Run → 工具调用 → base_refs
```

无法提供来源的内容应视为未核实。复核一条纪要时，从 `artifact show` 能一路看到：输入文档 revision、引用片段、模型配置、每次工具调用与最终审核记录。

## 12. 导出、导入与备份恢复

### 12.1 迁移（`.aip` 包）

```bash
aip person export Alice --output alice.aip
aip person import alice.aip    # 校验通过才写入；同 ID 冲突转新副本
```

导出含清单与 Person 数据（人格、素材、知识/记忆、技能记录等）；不含密钥、不含原机器授权。导入后需在目标机器自行配置模型后端、重新授权文档目录。

### 12.2 本地备份与恢复

```bash
aip workspace backup              # SQLite 一致副本 + 文件树 + 哈希清单，存 <ws>/backups/
aip workspace restore <backup-dir>  # 哈希全量校验 → 预览 → 确认换入
```

恢复前当前数据自动移入 `backups/pre-restore-*` 安全区。备份包含配置目录（D17：api_key 明文），请妥善保护备份文件。

## 13. 运维与排错

- **体检**：`aip doctor`（`--person <id>` 聚焦单个数字人）——逐项报告迁移进度、库完整性、published 人格、对话通道（必需）与媒体通道（可选）绑定、模型与媒体供应商配置、授权目录与对象库。只报告，不修改。
- **迁移预检**：`aip workspace preflight --legacy-config <旧工作区>/workspace.toml`——只读检查新工作区、旧配置、身份与 Person revision 绑定、任务和进度格式；加 `--json` 输出结构化检查结果。它不复制或导入旧数据，迁移前请自行备份并在副本上操作。
- **能力目录**：`aip capabilities --json`——机器可读的「aip 能做什么」，每条能力带契约四格（inputs / outputs / idempotency / approval）。
- **结构化输出**：任何命令加 `--json` 得到版本化 JSON 信封；错误信封含 `error` 段与 `E_*` 错误码。
- **退出码八档**：`0` 成功 / `2` 用法错误 / `3` 输入校验失败 / `4` 策略拒绝 / `5` 依赖不可用 / `6` 超时或结果不确定 / `7` 冲突 / `1` 其他内部错误。脚本按退出码分支，不要解析界面文案。
- 引用缺失：检查源文件是否移动、是否已 `document add` 导入。
- 通道未就绪：先 `doctor` 看绑定与供应商配置；`speak/image/video` 不会伪称成功。
- 超时类错误（退出码 6）返回操作标识：视频用 `video-poll`，任务用 `task show`，先查再动。

## 14. 已知限制

以下是当前**未实现**或**受限**的部分，使用时请避开：

| 项 | 现状 |
|---|---|
| `chat --offline` | 本地离线对话后端未实现，调用会报错；离线场景用 mock 或等后续版本 |
| REPL 指令 `:model` / `:privacy` | 未实现；切换模型请退出后用 `--model` 重进 |
| `presentation preview` | 未实现；通道就绪状态用 `presentation show` 与 `doctor` 查看 |
| 内置适配器 ASR | 内置三家（minimax/glm/piper）暂无语音转写；`chat --audio` 需外部声音适配器提供 `voice.transcribe`（配置 `"asr"` 模型） |
| Piper 本地 TTS 兜底 | 适配器已注册，真机链路待验证 |
| 文档格式 | 默认只收 `md,txt`；DOCX 等复杂格式未支持 |
| Windows | 单写者锁已用 LockFileEx 接入，写操作不再直接报 Busy。AIP 自身的发布包只有 Linux 与 macOS；Windows 制品由 mrep 原生包提供（核心包与标准包）。能力入口是 .py 脚本时宿主无法直接启动，目标流的自动生成尚未适配 |
| 模型质量评测 | `eval-auto` 提供确定性断言；「模型是否适合你的任务」请用自己的验收集检查 |
| 多机并发 | 工作区按单机单用户设计；请勿多进程同时写同一工作区 |

## 15. 相关文档

- [墨白培养全流程](mowhite-walkthrough.md)：编译 → 配置 → 训练 → 应用的实测复现教程（学习闭环照它做即可）
- [网文写手培养全流程](shuangwen-writer-walkthrough.md)：大猫小猫32只（爽文写手）的实测教程，含章节评测集设计
- [产品手册](product-manual.md)：能力矩阵、培养流程、质量证据与已知边界
- [配置手册](configuration.md)：配置字段、优先级与凭据约定
- [CLI 命令设计](cli.md)：目标命令面（含未实现部分的规划）
- [详细设计](detailed-design.md)：schema、状态机、协议与验收细化
- [测试手册](testing.md)：测试策略与验收标准
- 联调与训练实测：`reports/baseline-2026-12.md`、`reports/pg-kernel-training.md`

## 数字人生产交接

先用 person history 确认提交，再按 [CLI](cli.md) 的 handoff 读取指定文档。feedback 生成候选后仍须人工 review。不要将敏感信息填入命令行意见。

## MiniMax 对话绑定

chat 优先采用显式 --model，其次采用当前数字人的 dialogue 绑定，未绑定则使用 mock。macOS 可将 --api-key 设为 keychain:MINIMAX_API_KEY，运行时按当前用户读取同名钥匙串条目，仅用于 https://api.minimaxi.com/v1 或 https://api.minimax.cn/v1。配置命令通用的明文提示在此模式下指引用名。可用 model test 检查连接，再在空白工作区绑定 dialogue，省略 --model 发起单轮测试。

## 数字人制作（源码版）

首次制作品牌视频前创建并保存数字人。后续可重新调优和提交。 参见[操作指南](studio.md)。

## 配置中心与初始化向导

首次制作可按[初始化向导](studio.md)交互完成六步。中断后重新执行 init，输入 p 查看已有候选。

在 AIF 带分镜的写时复制实验详情中可核对讲解稿和已绑定的 MiniMax 音色。确认后由 AIP 生成分段音频，并交给 experiment 0.3 制作待审视频。配音失败请核对服务额度和身份配置，重新确认时可复用本人物已完成的同配置片段。

## 对话与工作追溯

在 AIF 最近对话中打开原需求，展开“本次对话的工作”中的执行与审核记录。点击任务可检查产物并按权限审核。独立工作表单创建的会话不包含虚构的聊天消息。
样片授权前显示当前绑定的品牌、人物素材版本与讲解总字符数。配置变更后重新核对方案。

### 口播制作的 Auto 模式

AIF 的 Auto 开关按人物保存到工作区，以最后一条用户设置事件为准，默认关闭。开启时确认语音服务，后续新建口播视频允许由该服务计费合成。仅校验初稿版本、来源摘要及 600 字以内的顺序摘录，录音校验沿用同稿、音色及音频格式检查。自动审核不评判事实准确性和听感。后续只连续推进无需人工审核、无外部影响及账号需求的阶段，交付前保留成片复核。CLI 的单步推进方式保持不变。

AIF 对话中的显式视频制作请求携带文档编号、版本、流程和所见 Auto 状态。AIP 校验人物权限与版本后直接进入制作流程，无需向对话模型转发正文。首个任务绑定会话运行，后续任务继承来源。只有渲染任务完成并通过交付检查后才返回成片提示。

普通对话可用“请把《文章标题》制作成视频”。模型只提议标题，AIP 在当前用户消息和该人物的知识库中核验标题、唯一版本与已加载的视频流程。存在歧义时使用选稿入口。沿用该人物的 Auto 配置和交付检查。

在同一会话里明确要求撰写或修改文章并制作视频时，模型可用 production.compose 提议完整正文和标题。宿主先保存独立草稿，再用返回的文档编号和版本制作，保留此前版本。相同内容命中去重时不再次合成。修改依据是最近的会话内容，不会自动更新长期记忆。
