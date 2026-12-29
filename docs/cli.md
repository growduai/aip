# aip CLI 设计

开发版支持[统一制作入口与模型配置](workshop.md)。用 `aip presentation studio Teacher models` 查看当前分支的模型，open 打开已保存版本，make 制作素材，collect 回写候选。

| 项目 | 说明 |
|---|---|
| 文档地位 | CLI 交互设计；不是已实现能力清单。已实现子集见 [detailed-design.md](detailed-design.md) 头部（M0：workspace/person/model/chat） |
| 领域规则 | [核心架构](kernel.md) |

CLI 是管理本地数字人工作区和自然语言对话的入口。目标命令只有在代码具备对应能力后才开放；命令规划不代表当前已实现。

## 核心资源与命令

```text
aip workspace init|status|preflight|rebuild-fts|backup|restore   # preflight 只读检查迁移绑定
aip capability discover <dir>...              # 已实现：校验指定目录的 protocol v1 清单，不执行程序
aip capability install <cap-dir>               # 已实现：登记到工作区，默认禁用
aip capability list                            # 已实现：列出启用和授权状态
aip capability uninstall <id>
aip capability enable|disable <id>
aip capability grant <id> <permission>
aip capability revoke <id> <permission>
aip capability invoke <cap-dir> <task-dir> <request.json> [--timeout <secs>] # 已实现：一次 JSON 子进程调用
aip capability protocol                       # 打印能力协议 v1 说明（Markdown）
aip capability scaffold <out-dir> --id <id> --name <名称> --operation <op=说明>... [--language python|node] [--summary] [--permission <perm>]...
aip capability protocol                       # 打印能力协议 v1 说明（Markdown）
aip capability scaffold <out-dir> --id <id> --name <名称> --operation <op=说明>... [--language python|node] [--summary] [--permission <perm>]...

脚手架生成 `capability.toml`、`bin/<id>.py`（或 `.mjs`，Windows 另有 `.cmd` 入口）、`examples/`、`test/selftest.*`、`README.md` 与 `SPEC.md`；第一个操作带可运行示例。在目录里执行自测，通过后 `aip capability install <目录>`。

脚手架生成 `capability.toml`、`bin/<id>.py`（或 `.mjs`，Windows 另有 `.cmd` 入口）、`examples/`、`test/selftest.*`、`README.md` 与 `SPEC.md`；第一个操作带可运行示例。在目录里执行自测，通过后 `aip capability install <目录>`。

能力清单 `capability.toml` 可带 `[meta]` 供能力管理界面展示（不影响安装与调用）：

```toml
[meta]
name = "AIV 口播与视频"          # 显示名
summary = "一句话介绍"
description = """Markdown 详细说明"""  # 做什么、输入输出、在哪里用、外部影响、已知限制
homepage = "https://…"
[meta.operations]
"script.propose" = "由文档生成口播候选稿"
[meta.permissions]
"input.read" = "读取宿主准备的输入文件"
```

没有写的操作 / 权限说明由 AIP 按通用项补齐（`article.adapt`、`publish.*`、`input.read` 等）；能力根目录的 `README.md` 也会被读取（前 32k 字符）供页面展开查看。
aip person create|list|show|edit|export|import|history|commit|branch|checkout|diff|merge|revert|tag
aip persona edit|publish|show|export         # 已实现（edit 产生 draft，publish 单一 published；export 导出正本给外部程序）
aip asset add|list|show|remove               # 已实现（身份素材登记：同 (person, 哈希) 幂等；素材本体入对象库）
aip presentation show|configure|preview      # show/configure 已实现；preview 预期设计
aip media provider add|list                  # 已实现（内置 minimax|glm|piper；外部供应商 --scope external --command …，走进程信封）
aip speak <person> [文本]                    # 已实现（TTS 适配器，离线兜底 Piper 待真机）
aip image <person> [描述]                    # 已实现（MiniMax/GLM 实测）
aip video <person> [描述]                    # 已实现（Hailuo 实测；aip video-poll 恢复）
aip chat <person> [--conversation <id>] [--model <profile>] [--offline] [--message <text>] [--audio <file>]
aip conversation list|show|resume|delete <id>
aip document workspace add <directory> --access <level>
aip document add|list|show|diff
aip task stage <task-id> <step-id> in/body.md <source-file>  # 复制与 inputs 声明摘要一致的文件，不覆盖已有输入
aip task create|show|list|run|pause|resume|cancel|accept|resolve   # tool 可调用已授权能力；resolve 用于人工核实与恢复
aip artifact list|show <artifact-id>         # 已实现（含溯源链）
aip skill list|show|evaluate|practice|master|regression   # evaluate/master/regression 已实现
aip learn start|list|review
aip evaluate run <person> --suite <suite-id> [--artifact <doc>] [--auto]
aip eval-auto <person> --suite <suite-id> --model <profile>   # 已实现（全自动评测闭环）
aip model list|configure|test
aip capabilities                            # 已实现（能力目录：命令表的机器可读视图，契约四格齐全）
aip doctor [--person <person>]              # 已实现（就绪度体检：只报告，不修改）
```

- `workspace` 管理本地工作区、备份与恢复。
- `workspace preflight --legacy-config <workspace.toml>` 只读检查迁移目标工作区、旧配置及 local.toml 覆盖、身份与 aip 人物 revision 绑定、任务和进度文件。可加 `--json` 获得机器可读结果。该命令不执行导入或修改旧目录；人物和任务数据摘要会脱敏。
- `capability discover` 只扫描显式给出的目录或其直接子目录；清单协议版本、能力 ID、操作、入口路径和可选入口摘要都要通过校验，重复 ID 会整体报冲突。`install` 登记到当前工作区后仍为禁用状态；逐项 `grant` 清单声明的权限，再 `enable` 才允许 `invoke`。调用时重新核验清单摘要、工作区登记状态和全部权限。扩展必须是可信本地程序；首版没有操作系统沙箱，授权只控制 aip 是否启动，不构成系统级隔离。
- `person` 管理完整数字人及其导出、导入；`aip person history` 查看版本与变更记录。
- `persona` 管理身份、性格、立场、表达风格和偏好。
- `asset` 登记声音、形象、视频及其他身份素材：文件本体入内容寻址对象库，SQLite 只装事实（归属、种类、哈希、许可）；同 (Person, 哈希) 幂等返回既有行；remove 只删登记不删对象（需 `--yes`）。
- `persona export` 把当前 published 正本导出给外部程序：`--output FILE` 写 Markdown 文件，缺省打进 `--json` 信封（带 `revision_id` / `published_at` 指针）；无发布契约时报错，不假装成功。
- `presentation` 管理对话、声音、图片、视频四种通道的表现绑定与预览；`media` 管理版本化源素材和派生资产。
- `speak`、`image`、`video` 通过当前 Person 的表现配置生成媒体回应；不可用时必须报告缺失依赖，不能伪称成功。
- `chat` 与 `conversation` 承担自然语言对话与会话管理；REPL 本地控制指令见[对话与运行时设计](runtime.md)。`--audio` 语音提问经 voice 通道供应商的 ASR 能力转写（models JSON 配 `"asr": "<model>"`）；内置适配器暂无 ASR，外部声音适配器以 `voice.transcribe` 能力提供（调用契约见 vai `docs/modules/aip.md` §四.1）。
- `document` 管理授权文档目录、文档导入、版本与差异；授权等级见[配置手册](configuration.md)。
- `task` 与 `artifact` 执行工作并查看所用数字人、来源、工具调用和依赖版本。
- `task resolve <task-id> <step-id> --confirm --output <file>`：任务处于 NeedsHuman 时，人工核实步骤结果后回填真实输出引用（步骤记 `done`，任务转 Paused，再 `aip task resume` 继续）；`--reset` 表示人工核实副作用未落地、允许重跑（步骤回 `pending`，任务转 Paused）。确认时必须附输出引用，防止无证据放行。AIF 任务详情页提供同样的两个动作，对应 `POST people/{id}/tasks/{tid}/resolve`。
- 创建任务后，用 `task show` 取得步骤编号，执行 `task stage` 后再运行。仅 Planned 或 Paused 任务中的 pending 工具步骤允许暂存。交付和 `task accept` 都会按完成回执复核产物摘要。修改草稿后需创建新任务重新生成和送审。
- `tool` 缺少 `name` 或 `content` 不是含 `operation` 的 JSON 对象 时等待人工确认（NeedsHuman）。提供名称和含 `operation` 的 JSON 请求时调用能力：`name` 是已安装能力 ID，`content` 是 JSON 请求文本，至少包含 `operation` 和 `output_dir`；aip 注入 protocol、request_id、task_id、capability 与任务所属 Person，并在任务目录内执行。成功结果先落入持久化回执，再标记步骤完成；恢复时优先读取完成回执，不重复执行。请求顶层可设 `timeout_secs`（1 至 120 秒，默认 120），涵盖写入请求和等待响应。超时进入 NeedsHuman，必须人工核实后 `--confirm` 或在确认副作用未发生时 `--reset`。已有完成回执禁止 reset 重放。
- `skill` 查看该 Person 通过学习形成的私有技能记录、实现依赖、掌握情况并执行评估；技能不支持搜索、安装或跨 Person 共享。
- `learn` 与 `evaluate` 记录学习目标、资料、练习和结果，并运行 Person 私有评测集；学习候选经用户审核后才能生效。
- `model` 配置对话可用的模型供应方；模型是实现依赖，不是数字人本身。
- `capabilities` 输出能力目录：命令组 id 与摘要现读自命令树，契约四格（`inputs` / `outputs` / `idempotency` / `approval`，approval 用 L0–L3 词汇）为单一出处的元数据，守卫测试保证不漂移；是机器发现 aip 能做什么的唯一入口。
- `doctor` 输出就绪度体检：迁移进度、库完整性、published 人格、对话通道（必需，未绑定即红）与媒体通道（可选，只报绑定情况不判红）、模型与媒体供应商配置、授权目录、任务与对象库概览——**只报告，不修改**；空工作区如实报告「未就绪」项，不粉饰。

对话是数字人的核心必需通道；声音、图片、视频为可选扩展通道，按需绑定，未绑定不影响就绪度。**已绑定的通道**共享同一 Person 提交中的人格、表现配置和媒体资产版本。每次生成都创建带来源的新产物，不覆盖身份源素材。

## Person 版本时间线

Person 历史是一条不可变提交 DAG。提交记录父提交、说明、变更清单、媒体对象哈希及评测结果；分支允许独立演进，标签标记发布快照。`revert` 通过从历史提交创建新提交完成，不删除历史。

合并先计算共同祖先并展示冲突。结构化配置可生成三方合并候选；声音/图片/视频等二进制资产按引用选择，不做自动混合。技能、记忆、学习状态及人格发布冲突必须显式裁决，合并评估通过并确认后才形成提交。分支不得把技能状态转移到另一 Person。

## 数字人导出

```text
aip person export <person> --output <file>
aip person import <file>
```

导出前显示包含内容与外部依赖：人格版本、声音和形象素材、知识/记忆、技能记录、学习记录及任务产物可分别选择。导出清单标明随包包含、可重新获取或需在目标环境配置的项目；不导出密钥。导入先检查格式、完整性和依赖，再说明恢复范围。

## 交互约定

- 默认面向阅读输出结果和下一步；`--json` 返回版本化结构，不进行交互提问。
- `aip chat` 进入 REPL，普通输入作为对话回合；`:help`、`:new`、`:resume`、`:model`、`:privacy`、`:quit` 为本地控制指令，由 CLI 处理，不发送给模型。
- 只读操作不需确认；发布人格、写入学习结果、激活技能掌握状态、删除数据和覆盖恢复须说明对象与影响并确认。
- 密钥通过操作系统安全存储管理，不接受或回显明文密钥。
- 错误应区分无效输入、执行失败、需用户操作和超时/结果不确定。超时返回操作标识和查询方式，不自动重复执行。
- 默认使用当前本地工作区，不启动远程服务。远程模型调用遵循数字人的隐私设置与最小上下文原则。

## 数字人生产交接

使用 --json 输出版本 1 信封。
`person handoff <person_id> --commit <commit> [--document <id>]` 返回指定人的不可变提交标识及可选 UTF-8 文档。
`person feedback <person_id> --commit <commit> --document <id> --revision <审核版本> --note <意见>` 生成待审规则候选。
`speak` 可传 `--production <目录>`，MiniMax 读取该目录的音色、语速和音调。

## MiniMax 对话绑定

chat 优先采用显式 --model，其次采用当前数字人的 dialogue 绑定，未绑定则使用 mock。macOS 可将 --api-key 设为 keychain:MINIMAX_API_KEY，运行时按当前用户读取同名钥匙串条目，仅用于 https://api.minimaxi.com/v1 或 https://api.minimax.cn/v1。配置命令通用的明文提示在此模式下指引用名。可用 model test 检查连接，再在空白工作区绑定 dialogue，省略 --model 发起单轮测试。

## 按合集审核草稿

先从知识目录生成完整队列，保留这份文件供同一轮任务使用。

```sh
aik --knowledge "$KNOWLEDGE" --collection "$COLLECTION" --queue > queue.json
aip --json task next --person "$PERSON" --queue queue.json
```

`data.next` 为待审篇目，全部完成后为 null。任务依次包含 aik 的 `document.propose`、review、deliver。在工具请求顶层设置 `document_queue`（queue.json 的完整数组）和 `item_id`（篇目 id）。队列留在本地调度器。顺序以首次接受时提供的数组为准，请使用完整输出，不加 --after。

人工检查后执行 `aip task accept <任务编号>`。工作区在同一事务中保存已审草稿原始字节和摘要、更新任务状态和篇目进度。不同数字人各自计数。重复接受、跳篇或更换队列会失败。此操作保留原始草稿标记，尚未写入用户母稿目录。再次运行 task next 可查询下一篇。

### 导出母稿

审核通过后运行 `aip task export-master <任务编号> --person "$PERSON" --output "$DEST.md"`。目标目录须已存在。命令校验人物归属和已审快照摘要，只移除稿头中的草稿标记，保留正文与来源摘要。暂存文件后续改动不会进入母稿。已有文件不会被覆盖。加 `--json` 可获取合集编号、篇目编号、审核快照和母稿的 SHA-256。导出不修改知识目录和进度。

## 单份资料写作

```sh
aip task compose --person "$PERSON" --profile "$PROFILE" --source "$SOURCE" --output "$BODY"
```

首次运行只创建待确认请求。核对资料路径与摘要、人物、模型、服务地址和输出路径后，才可在相同命令后追加 `--confirm-send <approval_id>`。每个编号只能执行一次，失败也需重新预览。仅发送固定写作要求和指定文件全文，不附加人物简介、记忆或对话。正文保存到新文件，使用返回的 sha256 作为 document.propose 输入摘要，继续 task stage 与人工审稿。

使用 MiniMax 的 openai-compatible 配置，服务地址为 https://api.minimaxi.com/v1 或 https://api.minimax.cn/v1，凭据可引用 `keychain:MINIMAX_API_KEY`。写作不接受 extra_json。mock 仅供离线验证。

## 口播稿审核

`script.propose` 完成后，任务停在 ReviewRequired。运行 `aip task script-review <id>` 查看原文摘要、待审正文、修订号和正文 SHA-256，对照原文核实事实和措辞。

- 退回用 `aip task script-review <id> --return-note "修改意见"`。退回后不能直接接受。
- 将修改后的纯文本保存到独立 UTF-8 文件，使用 `aip task script-review <id> --revision revised.txt` 重提。保留原始暂存文件。每次重提都需再次核对正文。
- 人工确认后运行 `aip task accept <id> --script-sha256 <本次审阅的正文摘要>`。来源或初稿发生变化时需重新生成。任务完成后，script-review 读取已确认的数据库快照。

## 本地录音

使用人物的 voice 通道绑定本地音色标识。确认口播后，从 task script-review 的已审结果取得正文摘要。

```sh
aip presentation configure "$PERSON" --channel voice --provider local --model "$VOICE_ID"
aip task recording "$TASK" --person "$PERSON" --input "$WAV" --script-sha256 "$SCRIPT_SHA256"
aip task recording "$TASK" --person "$PERSON"
```

支持单声道或双声道 16 位 PCM WAV。文件按摘要保存，当前人物、口播修订与音色绑定必须匹配。切换音色后需重新导入，切回原配置可重新读取原录音。相同配置下不同文件不会覆盖已有录音。命令校验格式、时长和文件完整性，实际说话人和朗读内容由用户核对。

## 配音候选

已确认口播后，也可以直接用配置的 voice 通道生成候选。生成必须加 `--allow-remote`；相同正文、音色绑定和供应商的未处理候选会自动复用，不重复计费。`--force` 用于拒绝后重新发起一次调用。

```sh
aip narration generate --person "$PERSON" --task "$TASK" --allow-remote
aip narration list --person "$PERSON" --task "$TASK"
aip narration preview --person "$PERSON" --task "$TASK" "$CANDIDATE" --output "$WAV"
aip narration accept --person "$PERSON" --task "$TASK" "$CANDIDATE"
aip narration reject --person "$PERSON" --task "$TASK" "$CANDIDATE" --note "原因"
```

候选预览不改变任务。只有 accept 会写入口播录音：WAV 先核对格式、时长和摘要；MP3 等 audio 类型先由 FFmpeg 转成 16 位 PCM WAV。接受前会检查音色绑定没有变化。真实说话质量仍由用户试听后决定。

## 统一制作记录

`production` 不替代审稿、配音候选和成片复核，只把既有命令串成可恢复记录。阶段顺序与每个阶段做什么由能力清单的 `pipelines` 段声明，宿主按声明推进，不在命令里写死。

```sh
aip production create --person "$PERSON" --source "$SOURCE.md" --max-chars 20 --subtitle-chars 20
aip production list --person "$PERSON"
aip production status --person "$PERSON" "$PRODUCTION"
aip production resume --person "$PERSON" "$PRODUCTION"
aip production export --person "$PERSON" "$PRODUCTION" --output "$FINAL.mp4"
```

create 固定来源摘要，按声明的流水线推进到第一个人工门；`--pipeline` 指定流水线名（只有一条声明时省略即可），工作区没有可用流水线时报「工作区没有可用流水线」。`--max-chars` 与 `--subtitle-chars` 记在制作记录上。

resume 只推进一个阶段：跳过已经完成的阶段（人工审核不会被一次点击花掉），在人工门前停下等人处理；阶段声明了要上游材料而材料还没备齐时，resume 报出还缺哪项、为什么缺（`needs`）并停在原地，不代替人补。`--max-chars` 与 `--subtitle-chars` 可选，缺省用创建时记下的值。配音候选仍在 `narration` 中试听和确认。export 复制成片且不覆盖已有文件。同一来源进行中的记录不能重复创建。

`production status` 与 `production list` 会列出每个阶段：阶段名、标题、状态、任务 id 与还缺的上游材料。

## 迁移前备份

停写后运行 `aip workspace backup`。备份包含数据库、config、people、objects 和 staging/tasks，可能含凭据、原稿、录音和视频。请将备份保存在受保护的位置。外部内容目录及导出文件需要单独备份。

先在独立初始化的工作区执行 `aip workspace restore <备份目录>`。预览复制文件并校验摘要，保留原备份。确认后旧数据移入 backups/pre-restore-*。换入涉及多个目录，意外中断时应停止写入，保留安全目录并从完整备份重新恢复。旧备份未包含的任务文件无法自动补齐。

## 旧制作历史核对

在已备份的工作区副本上，按用户、内容实例、合集、档位和文档或视频分支分别执行。

```sh
aip workspace import-history --person "$PERSON" --progress "$PROGRESS_JSON" --runs "$RUNS_DIR" --queue "$QUEUE_JSON"
```

progress 指向单一分支的 JSON 文件，runs 是其各运行目录的父目录，queue 使用该合集完整有序队列。程序检查推进和回退链、运行清单摘要、成品校验值和对应版本最后一次审核。legacy_next 是按旧游标在所给队列中推算的下一篇，current_next 是当前人物的下一篇。两者都为空表示均已结束。

核实 scope 和归属后，追加 `--apply` 将进度、运行记录、清单、审核历史以及队列快照保存到 legacy_history。重复写入同一快照不会增加行。不会复制成品本体、代签审核或修改当前进度。历史需保留在原位置，资料缺失或检查失败时不写入该批记录。

## 任务人物版本

创建任务时固定当前人物分支的提交号。使用 `aip --json task show <id>` 查看 person_revision。旧任务和未提交过的人物保留 null。能力调用收到已固定的版本号，分镜与渲染任务须与口播任务的人物和提交号相同。录音仍按当前 voice 绑定单独校验。

## 数字人制作（源码版）

presentation studio 提供 status、generate、import、preview、confirm 和 save。presentation identity 核对当前提交，presentation import-model 导入 AIP v3 实例。 参见[操作指南](studio.md)。

candidates 列出历史候选，preview --candidate 导出指定版本，select 选回并取消本步及下游确认。

## 配置中心与初始化向导

provider add、list、capabilities、test 管理模型。presentation studio 的 init 支持 --templates、--voice-id 和 --from。doctor 离线检查准备情况。参阅[向导](studio.md)。

### 数字人素材包

`aip presentation bundle PERSON --commit COMMIT --output FILE.zip` 从同一份 Studio 提交导出人格、样音、图片和品牌视频。详见[制作与导出](studio.md)。

### 形象配方与离线比较

```bash
aip presentation studio Teacher portrait-recipe --brief look.txt --output a.json
aip presentation studio Teacher portrait-recipe --from "$A" --feedback '耳朵四周留白' --output b.json
aip presentation studio Teacher portrait-compare "$A" "$B" --output compare.html
```

A、B 是同一分支的 portrait 候选编号。首轮可选 --include-persona，写入已发布人格全文。--provider 和 --model 可覆盖本地默认值或继承值。两个命令都不调用服务、不切换候选、不覆盖文件。详见[形象实操](portrait.md)。

开发构建新增 [AIP 数字人素材制作](workshop.md)，可从 Studio ZIP 建立编辑模型，处理形象、声音和品牌片。

开发版 Studio 支持 refine、measure 和 regenerate，见[本地加工与配方复用](workshop.md)。
