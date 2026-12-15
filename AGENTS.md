# AGENTS.md —— 给 AI 编程助手的作业说明

> 面向要改 v-people 代码的 AI 助手（Claude Code / Codex / Cursor 等）。
> 人读的版本是 [`docs/contributing.md`](docs/contributing.md)，两者规矩一致；
> 本文件是把它压缩成「开工前必读」的一份，并且补了只在机器上才暴露的坑。

| 属性 | 内容 |
|---|---|
| 适用版本 | v-people 0.1.0 |
| 文档地位 | **AI 助手作业说明**；架构契约以 `docs/kernel.md` 为准，界面以 `docs/ui.md` 为准 |
| 更新日期 | 2026-12-12 |

**先读这份，再读 [`docs/kernel.md`](docs/kernel.md) §8.1（模块依赖原则）与
[`docs/contributing.md`](docs/contributing.md)。** 本文件不替代那两份。

---

# 1. 这是什么项目

**v-people 是一个单机、单用户的「数字人」桌面应用**：Tauri 2 桌面壳 +
React/TypeScript 前端 + Rust workspace（14 个 crate）+ 本地 SQLite。

它不是一个「多个模型托管」的工具，也不是「多数字人协作」的平台——
按 `docs/kernel.md` §1.1 的定位，它**是对通用 AI 编程助手的优化与专精**：
内置通用能力，通过自然语言与人交互，一个实例一个人。

产品骨架只有三件事，代码里所有结构都为它服务：

1. **Persona Contract** —— 人格是声明式资产（四类：identity / tone / stance / taste），
   版本化、可发布、可回滚、任务启动时冻结。
2. **Persona Execution Context** —— 每次执行冻结一份上下文快照
   （人格版本、知识快照、记忆选择、模型供应方与版本、提示模板版本、工具版本），
   产物靠它溯源。
3. **人格进化闭环** —— 反馈 → 提案 → 评测 → 人工审批 → 发布 → 回滚，
   反馈**不能**直接改已发布的人格。

**平台外面还有三个引擎仓**：**aim**（形象契约与素材）、**aid**（图文编译）、
**aiv**（出片流水线）。本仓是**母稿层**，那三个仓是下游的编译器——
缝只有文件与 CLI，跨仓零 import，所以「引擎变了本仓就红」才立得住。
关系、路径、体检与版本钉住，见 `docs/kernel.md` 的「本仓在链上的位置」一节。

## 1.1 现在做到哪儿了

| 能力域 | 运行时 crate | 状态 |
|---|---|---|
| 人格 | `vp-persona-runtime` | 已实现 |
| 知识与记忆 | `vp-knowledge-runtime` / `vp-memory-runtime` | 已实现 |
| 对话、创作与任务 | `vp-agent-runtime` / `vp-task-runtime` / `vp-expression-runtime` | 已实现 |
| 人格成长闭环 | `vp-governance-runtime` | 已实现 |
| 多模态表达 | `vp-expression-runtime` | 已实现（产出的是真文件，不是真片子） |
| 能力接线 | `vp-application` / `vp-provider` | 前置已实现 |
| 产品化 | 全栈 | **只差安装包签名**（要证书，仓库里放不了）；目标平台是 **Windows 与 Linux**（首发平台由 macOS 改过来） |

阶段划分（P0–P6）与每个阶段的验收标准在 `docs/kernel.md` 的实施路线一节——
**那里是本仓实施顺序的唯一出处**，本文不复述阶段表。
现状的权威描述在 [`README.md`](README.md)（含 V1.0 交付清单逐项验收表）。
**下一轮做什么**在 `docs/superpowers/specs/` 的
[创作能力扩展与通用引擎框架设计](docs/superpowers/specs/2026-12-07-创作能力扩展与通用引擎框架-design.md)
与[契约盘点（增量台账，仍在更新）](docs/superpowers/specs/2026-12-07-创作能力扩展-契约盘点.md)——
后者末尾的「还没做的」就是待办清单。
（早先那轮 UI 与后台一致性修复的七项下一轮**已全部落地**，那份文档只剩查证价值；
各 spec 的地位与状态见 [`docs/superpowers/specs/README.md`](docs/superpowers/specs/README.md) 索引。）

> 上面这张表是**快照**，不是契约。判断「某个功能到底做没做」，
> 去代码里查，别信本文——本文也可能过期。过期了就顺手改它。

---

# 2. 权威文档：读错顺序会白干

| 顺序 | 文档 | 读它是为了知道 |
|---|---|---|
| 1 | [`docs/kernel.md`](docs/kernel.md) | **领域 SSOT**：人格契约、任务 12 态、数据表、模块依赖原则。它定义「是什么」 |
| 2 | [`docs/ui.md`](docs/ui.md) | **界面 SSOT**：一级导航、页面布局、视觉规范。它定义「长什么样」 |
| 3 | [`docs/v-people-single-machine-architecture-v1.2.md`](docs/v-people-single-machine-architecture-v1.2.md) | 产品约束：单机部署、数据目录、隐私边界、交付清单 |
| 4 | [`docs/superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md`](docs/superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md) | 跨文档裁定记录 C-01~C-20 与待决项 D-1~D-5（过程记录区）。**两边文档打架时看这里** |
| 5 | [`docs/ui-debt.md`](docs/ui-debt.md) | `docs/ui.md` 的附属清单：文档承诺过、界面上还没有的欠债，与实现自身的毛病 |
| 6 | [`docs/superpowers/specs/`](docs/superpowers/specs/) | 设计与落地文档：每条设计决定为什么这么定、落地到什么程度 |

**冲突时谁说了算**：`docs/kernel.md` §1 说得很清楚——本文与其他文档冲突时以本文为准；
界面问题以 `docs/ui.md` 为准。`docs/superpowers/specs/` 是**过程记录**，
它与 SSOT 冲突时以 SSOT 为准。

**动手前先看落地文档**：要改的东西如果已经有设计文档，先读它——
它写清楚了为什么这么设计、哪些是**刻意不做**的。
改设计与文档相悖的实现，等于推翻前人的决定，得在提交里说清为什么。

**文档住在 `docs/` 下，根目录只留入口**：根目录是别人打开仓库第一眼看到的地方，
规范、架构稿、裁定记录混在那儿，读的人得自己分辨哪份是 SSOT、哪份是历史稿。
新写文档放 `docs/` 下；根目录只留 `README.md`、`AGENTS.md`、`CLAUDE.md` 三个入口。
守卫第 108 组盯着这件事。

---

# 3. 硬边界：分层依赖方向

```text
UI → Application → Domain + Runtime → Infrastructure
```

`docs/kernel.md` §8.1 的七条约束（逐字）：

1. Domain 不依赖 UI。
2. Domain 不直接依赖具体模型供应商。
3. Runtime 通过接口访问存储。
4. Provider Adapter 不定义人格。
5. UI 不直接操作 SQLite。
6. 任务执行逻辑不依赖具体页面。
7. 人格治理不允许被普通 Agent 绕过。

**守卫会逐条查这些**（`crates/vp-application/tests/workspace_layout.rs`）。
依赖方向写反了，测试会红——**别去改守卫让它变绿**，那是把契约改了，
得先改 `docs/kernel.md` 并说清理由。

## 3.1 加新能力的落点顺序

领域模型 → 仓储接口 → 运行时 → 应用层 service → **应用层命令层** →
桌面壳适配 → 前端 contract JSON → 前端 service → 页面。

**业务规则住 `crates/vp-application/src/commands/`**，不在桌面壳里。
桌面壳只是 Tauri 适配：薄壳取状态、装配依赖、转发；
真正的逻辑在 `*_of(&AppState)` 里，可被测试直接调用。
`crates/vp-application/tests/workspace_layout.rs` 会查依赖方向——
命令层不许依赖具体存储实现（`docs/kernel.md` §8.1 约束 3）。

## 3.2 常见任务从哪儿下手

| 要做的事 | 从哪儿开始 |
|---|---|
| 改界面 | `docs/ui.md` 对应小节 → `apps/desktop/src/pages/<页面>/` → 守卫 `check-docs-consistency.py` 里那一条 |
| 加一个后端能力 | `docs/kernel.md` 领域模型 → `crates/vp-domain/src/` → `vp-application/src/services/` → `vp-application/src/commands/` → `apps/desktop/src-tauri/src/`（只写适配） → `apps/desktop/contract/` → 前端 service → 页面 |
| 加一个执行通道 | `crates/vp-executor-runtime/src/`（照 `wechat.rs` 的样子）→ 注册表条目 → `docs/kernel.md` §2.9.1 |
| 改数据表 | 加迁移 `migrations/00X_*.sql` → `crates/vp-storage/src/sqlite/migrate.rs` 登记 → `docs/kernel.md` §6.1 表清单 + 字段说明 → `docs/v-people-single-machine-architecture-v1.2.md` §6.2 → 守卫的表数 |
| 修一个假承诺 | 先写一条守卫判据证明它现在是红的 → 再修实现 → 反向验证判据能抓得住 |

**最后这类最值钱**：这个仓库刚做完一轮「UI 与后台一致性」审计，
全量核对出 90 处（真 bug 6、数据到位没接 18、前后端都没有 33、语义偏差 6、反向不一致 27），
本轮修掉 30 处；剩下的清单在上面那份落地文档 §6——
其中 §6.1 排期的七项**已全部落地**，§6.2 末行（33 处「前后端都没有」）仍逐条等产品决策。

## 3.3 现在的结构形状（找功能先看这里）

这几处以前是空壳或半截子，这一轮都填上了。**别再按旧印象去找**：

| 位置 | 现在的状态 |
|---|---|
| `crates/vp-common/src/lib.rs` | 有内容了：`内容摘要` / `文本摘要`（sha256）。通用**错误类型**仍然没有——各 crate 各自定义 `thiserror` 枚举 |
| `crates/vp-application/src/commands/mod.rs` | **真的命令层**。命令与 DTO 都在这里（`chat.rs`、`task.rs`、`memory.rs`……），桌面壳只剩 Tauri 适配：取状态、装配依赖、转发 |
| `crates/vp-application/src/workflows/mod.rs` | 有 `recovery.rs`：任务恢复工作流（扫描 + 执行 + 放回队列） |
| `docs/kernel.md` §9.2 的 21 个事件 | **全部实现**：领域层有事件名常量与载荷结构，壳用 Tauri `emit` 发出去，前端 `services/events.ts` 订阅、`hooks/useTaskEvents.ts` 在创作页用上。守卫 `check_events_contract` 逐个查「有没有地方真的发它」 |
| 12 态任务状态机 | 生产代码里 **11 态都在用**。`Archived` 有运行时接口（`TaskRuntime::归档`），但**没有自动归档流程**，也没有对应命令——要归档得自己调 |
| `crates/vp-persona-runtime/src/anchor.rs` 的 `check_output` | **不再是死代码**：`PersonaRuntime::检查产出` 包一层，智能体运行时在**最后一步**的产出上调用，违反禁语就判任务失败（`docs/kernel.md` §2.1.3 第 6 条） |
| `crates/vp-agent-runtime/src/runtime.rs` 的 `content_ir_id` | **不再是恒 `None`**：多模态表达会把 IR 标识写进执行上下文快照。单体模态（对话、常规创作）没有共享中间层，留空是事实 |
| `crates/vp-application/src/services/creation/` | **「数字创作人」这条流水线**：写母稿 → 图文编译 → 成片，三步固定。后台线程跑，任务与步骤落在库里，失败那一步能单独重跑（重跑是**追加行**） |
| `crates/vp-application/src/services/channels/aid.rs` 的 `校验请求` / `编译请求` / `跑信封` | **图文编译通道走 aid 的运行信封**（领域 SSOT §2.12.7）：不再手拼脚本的 argv——写一份 `engine.run/1` 请求、跑 aid 统一入口的 `run`、读一份 `engine.result/1` 结果，产物路径从结果的 `artifacts` 取（引擎声明、登记时平台再核）。请求与 argv 的形状各只有一处，守卫判据盯着通道调的是它们 |
| `crates/vp-domain/src/creation/` | 形象契约与**骨架判据**（`骨架::体检()` 是形状判据的唯一定义处，应用层只许调它，不许自己再实现一遍） |
| `crates/vp-storage/src/bootstrap.rs` 的 `WORKS_DIRECTORY` | 作品根 `data/works/`：母稿树、身份契约、期节目录都在它下面 |
| `apps/desktop/src/pages/main/CreationFlow.tsx` | 创作流时间线：三步画在**对话流区域**里（不新增区域），失败那一步能单独重跑 |
| `apps/desktop/src/components/panels/IdentityDoctorPanel.tsx` | 形象体检面板：**直接显示 `aim doctor` 的报告**，不另编一套体检口径；同步报告（`identity.bundle/1`）一起显示——同步哪一版人格、省略了什么、用了哪些资产；**没有报告就不许说「已同步」** |
| `apps/desktop/src/app/markdown.tsx` | `渲染正文` 是通用 Markdown 入口（解析 + 渲染），`渲染手册` 是它底下那层 |
| `apps/desktop/src-tauri/Cargo.toml` | 桌面壳启了 `tauri` 的 `protocol-asset` 特性：**配置里开了资产协议，特性就得跟着开**，两边对不上桌面壳在编译期就编不过（`docs/kernel.md` §9.3，守卫 `check_asset_protocol_contract` §74） |
| `crates/vp-domain/src/task/step.rs` 的 `依赖表` / `后继闭包` / `上游闭包` | **依赖是显式的**：步骤行带 `depends_on`（迁移 014），重跑波及范围按依赖图算传递闭包，不按位置（kernel §2.6.2「任务执行要求」）——「排在后面」不等于「依赖前面」 |
| `migrations/013_rerun_attempt.sql` | **一次执行一次尝试**：步骤行带 `attempt`，重跑是追加行不覆盖旧行；配套计划有版本与摘要（`plan_version` / `plan_digest` / `input_digest` 冻进快照） |
| 恢复决策（kernel §2.6.3「任务恢复」） | **五选一**：对外提交带「尝试过」的幂等键，结果未知（`external_unknown`）**不许自动重发**——结果没回来就重发，等于把同一笔对外动作发两遍 |
| `crates/vp-application/src/services/plan.rs` 的 `计划闸` | **批准了才跑**（kernel §2.6.4）：批的是哪一版（摘要当场重算 + 版本号），改了计划旧批准自动作废；全本地步骤按产品策略自动批但留痕（批准人=「产品策略」），驳回是终态且理由必填 |
| `crates/vp-application/src/services/creation.rs` 的 `跑步骤段` | **调度按依赖图，不按位置**（kernel §2.6.2）：依赖齐了就跑，互不依赖的步骤**同时跑**（每步线程各用自己那套仓储；通道 trait 是 `Send + Sync`）；输入是上游闭包的输出，不是「前面所有输出拼一段」；一步失败只挡依赖它的分支。就绪判定 `就绪步骤` 与依赖验证 `验证依赖` 在领域层，算法只有一处 |

还有一条**已知的边界**（不是 bug，是刻意留的）：

| 位置 | 现在的状态 |
|---|---|
| 任务归档 | `archived` 态能进，但没人自动进。任务列表里没有「归档」这个动作 |

守卫脚本里对应的判据：`check_events_contract`（§63）、
`check_runtime_behavior_contract`（§64）。

---

# 4. 代码风格：中文标识符

**这个仓库用中文标识符**——函数、变量、结构体、错误枚举全是中文
（`fn 抽取正文`、`pub struct 执行器工具`、`执行器错误::权限不足`）。

**新代码跟着走，不要一半中文一半英文。**

| 约定 | 说明 |
|---|---|
| 注释写**为什么**，不写做什么 | `// 权限先看注册表——那是用户改过的地方` 而不是 `// 查注册表` |
| 注释里的中文用全角标点 | `，`、`。`、`；` |
| 错误信息要说清怎么办 | 「没给网址」「没有封面素材：在公众号后台上传一次封面」 |
| 私有辅助函数放文件末尾 | |
| 不做全仓重排 | 仓库不是 rustfmt 默认格式，**别顺手格式化整个文件** |
| 中文函数名要能让读代码的人猜到它做什么 | |

**注释写为什么**这一条在本仓库有具体含义：它记录的是**设计取舍与踩过的坑**，
不是复述代码。写 `// 遍历所有知识条目` 是噪声；写
`// 只取已核验通过的——未核验的条目参与检索会让用户拿到假事实` 才有价值。

---

# 5. 改动的规矩

## 5.1 规范 + 守卫 + 实现，同批落地

**这是本仓库最重要的一条规矩。**

改了 `docs/kernel.md` / `docs/ui.md` / schema，就要有对应的实现；
改了实现，就要有对应的规范。文档一致性守卫
（`tools/check-docs-consistency.py`）两头都查，判据组数与用例条数见 `docs/ci.md`。

**「文档先写、实现后补」分两条提交**——只要其中一条还在树上，守卫就会红。

## 5.2 判据要能反向验红

给守卫加一条判据时，**必须证明它抓得住缺陷**：

1. 注入一个缺陷（把关键行为改坏）
2. 跑守卫，看它是不是真的红
3. 把缺陷撤掉，看它是不是真的绿

**只跑一遍绿不算数。** 判据查一个永远为真的字符串，等于没有判据。

本仓库踩过的坑（都是反向验证抓出来的）：

| 坑 | 表现 |
|---|---|
| 同名成员骗过全文搜索 | `PersonaVersion` 与 `PersonaDetail` 都有 `previous_release_id`，删掉后者的守卫照样绿 |
| 只查 import 不查调用点 | 前端 service 导入了但页面不调，守卫全绿 |
| 子串关系 | `secret={}` 也是 `appsecret={}` 的子串——查 `secret` 抓不住「用了 appsecret」 |
| 只换首次出现 | 注入时只替换文件里第一处，后面的还在，判据照样绿 |
| 解冲突只改内容忘了删标记 | 内容全对，`<<<<<<< HEAD` 那一行还留着，GitHub 上是一段乱码——而守卫当时全绿 |
| 注释里的同名串骗过全文搜索 | 判据搜 `unittest discover`，可 CI 文件里那句**注释**也含这串——命令删了，守卫照样绿 |

**写判据时的通用教训**：全文搜会骗人。要精确定位就**截块**再查——
守卫里已有 `取按钮块(text, 名字)` 这个先例（截 `<button>…</button>` 块），
因为整个文件里只要有一处 `disabled`，全文搜就命中了——可那可能是「备份」按钮的。

## 5.3 每条提交必须自包含

**一条提交在只含它自己内容的干净检出上，必须独立跑通全部测试。**

```bash
git worktree add --detach /tmp/验这条 <这条提交>
cd /tmp/验这条 && cargo test --workspace --no-fail-fast && \
  cd apps/desktop && npm run test && \
  cd ../.. && python3 tools/check-docs-consistency.py --cross && \
  python3 tools/test_check_docs_consistency.py
```

**整棵工作树绿，不等于这条提交绿**——它可能引用了下一条才引入的文件。
本仓库因此翻过两次车：`ExecutionEnv` 改了构造点没同步、守卫跟着代码跑。

## 5.4 凭据不进代码

- 密钥从环境变量、钥匙串或凭据文件读
- **不进数据库、不进日志、不进错误信息**
- 桌面用户配的是「密钥引用」（`keychain:服务:账号`），不是密钥本身

---

# 6. 提交信息

**中文**。格式：

```text
<类型>(<范围>): <一句话说清做了什么>

<为什么做、碰到了什么坑、有什么取舍>
```

| 类型 | 什么时候用 |
|---|---|
| `feat` | 新功能 |
| `fix` | 修缺陷 |
| `docs` | 只改文档 |
| `test` | 只改测试 |
| `style` | 只改格式与样式 |

**这五种是仓库实际在用的**（近 60 条提交里 feat / docs / fix / test / style）。
别硬凑没在用的类型。

**范围**用模块名，跟改的地方对上就行。仓库实际在用：`desktop`（最常见）、
`ssot`、`skill`、`settings`、`executor`、`spec`、`governance`、`ui`、`tools`、
`task`、`provider`、`user` 等。

**正文写「为什么」**，别只写改了什么——「为什么」在半年后才有价值。

## 6.1 中文提交信息怎么写

**别用 bash heredoc**——它会把中文写成坏字符（U+FFFD）。用文件落盘：

```bash
git commit -F /path/to/commit-message.txt
```

写完检查一遍有没有坏字符：

```bash
python3 -c "
t=open('/path/to/commit-message.txt',encoding='utf-8').read()
print('坏字符行数:', sum(1 for l in t.splitlines() if chr(0xFFFD) in l))
"
```

---

# 7. 提交前自检

**四道，全过再提交**：

```bash
# 1. 前端：类型 + 构建
cd apps/desktop && npm run typecheck && npm run build

# 2. 前端测试
npm run test

# 3. Rust 全量测试与静态检查（工具链跟 CI 一样：默认的 stable）
#    本机编不过桌面壳（缺 glib-2.0 ≥ 2.70 与 webkit2gtk-4.1），
#    所以排除它；壳的用例由 CI 跑，本机改动用桩 crate 验。
cd ../.. && cargo test --workspace --exclude v-people-desktop --no-fail-fast \
  && cargo clippy --workspace --all-targets --exclude v-people-desktop

# 4. 文档契约守卫 + 守卫自己的测试（本机的 python3 是 3.6，跑不了）
python3.11 tools/check-docs-consistency.py --cross
python3.11 tools/test_check_docs_consistency.py
```

**clippy 必须是 0 警告**——仓库没有 `#[allow]` 压警告的惯例。

**守卫报错先读它给的提示**：它大多会写清楚「缺什么」「多了什么」，
比如「SQL 表清单与 docs/kernel.md §6.1 逐名一致」。

## 7.1 推出去之后

```bash
git status --short   # 应当没有输出
git push origin main
git fetch origin 'refs/heads/ci/status:refs/remotes/origin/ci/status'
git show origin/ci/status:ci-status.md | head -13
```

CI 跑八道检查：Rust 测试 / 前端 typecheck+vitest+build /
文档守卫 + 守卫自己的测试 /
**静态检查（clippy 门禁 + rustfmt 报告）** / **依赖审计** /
**桌面安装包打包（Linux 的 .deb）** / **桌面安装包打包（Windows 的 NSIS .exe）** /
**真引擎的跨仓契约**（按钉住的提交号拉 aim / aid / aiv，跑真的引擎）。

最后那一道依赖仓库秘密 `ENGINE_REPOS_TOKEN`：aid 与 aiv 是私有仓，
没有令牌拉不到——**秘密没配流水线就红**，那是配置漏了，不是「跳过」。
令牌在仓库的 `Settings → Secrets and variables → Actions` 里配。

**clippy 进了 CI 当门禁**（`-D warnings`），跟本地跑的是同一个工具链
（`stable`）——本地过了它才可能过。每道 job 跑什么、覆盖多大、
已知缺口在哪，见 [`docs/ci.md`](docs/ci.md)。

## 7.2 改已经推出去的提交

**不要 amend、不要 reset --soft**。走隔离 worktree 重做：

```bash
git worktree add --detach /tmp/重做 <原提交>^
cd /tmp/重做 && git cherry-pick --no-commit <原提交>
# 改内容，然后
git commit -C <原提交>        # 保留原提交信息
```

---

# 8. 这台机器上的坑（只在本机成立）

| 坑 | 表现 | 怎么办 |
|---|---|---|
| **`python3` 是 3.6** | `python3 tools/check-docs-consistency.py --cross` 报 `SyntaxError: future feature annotations is not defined` | 用 `python3.11`（`/home/dys/.local/bin/python3.11`）。守卫用了 `from __future__ import annotations`，需要 3.7+ |
| **`cargo` 不在 PATH** | `cargo: command not found` | 工具链装在 `~/.cargo/bin`，先 `export PATH="$HOME/.cargo/bin:$PATH"`。另外桌面壳在本机**编不过**（缺 glib-2.0 ≥ 2.70 与 webkit2gtk-4.1），Rust 侧要连壳一起验，得在有桌面依赖的机器上跑。**桌面壳的编译期错误本机看不见**，只在 CI 上炸——改壳的依赖或配置时，把「配置与特性对不对得上」这类事写成守卫，别指望本地编译能发现 |
| **`node_modules` 没装** | `npm run test` 报找不到 vitest | 先 `cd apps/desktop && npm ci`（约 1–2 分钟，registry 可达） |
| 装依赖会改 `package-lock.json` | `git status` 里冒出来 | `npm ci` 不会改它；若真改了，别带进提交 |
| **引擎仓的脚本要额外的包** | 跑 aid 的 `validate-tree.py` 报 `ModuleNotFoundError: No module named 'yaml'`；跑 aiv 的 `pyv.cli` 报 `No module named 'numpy'`（`pyv/cli.py` 的 `main()` 开头就 `from pyv import bgm`） | 那两个包**装不进 `/home/dys/.local/bin/python3.11`**（uv 管的，装了报 externally managed）。用 `VP_PYTHON` 指到一个装好了的解释器——本机已备好 `~/.local/share/vp-engine-venv/bin/python`（3.11 + PyYAML + numpy）。**缺包时报错会带上引擎的 stderr**，看那句 `ModuleNotFoundError` 就知道缺哪个 |
| **CI 上没有这台机器的路径** | 用例里写死 `/home/dys/.local/bin/python3.11` 这样的路径 → 流水线上一片 FAILED（真红过一次） | 用例里**找一个真实存在的解释器**（`VP_PYTHON` → 固定路径 → PATH 上的 `python3`，版本要 ≥ 3.7），一个都没有就**跳过并说一声**。规范见 `docs/kernel.md` §2.9.1，守卫 `check_test_interpreter_contract`（§75） |
| **CI 的 clippy 用 stable，抓得比 1.91 细** | 本机 `cargo +1.91.0 clippy` 报 0 警告，CI（stable = 1.100）却抓出 `unnecessary_sort_by` | 自检跟 CI 走同一个工具链：`cargo clippy --workspace --all-targets`（默认 stable 就是 CI 用的那个）。`+1.91.0` 只在要复现旧行为时用 |

**已知的环境偏差**：`python3.11` 跑守卫全通过，`npm run typecheck` 干净，
`npm run test` 全过。守卫的判据组数、守卫自己的用例条数与前端测试规模，
都写在 `docs/ci.md`（那里由守卫自己核对，写错会红）。

---

# 9. 别做的事

| 别做 | 为什么 |
|---|---|
| 改守卫让它变绿 | 守卫是契约的代码化。要改契约，先改 `docs/kernel.md` / `docs/ui.md`，再改守卫，并说清理由 |
| 顺手格式化整个文件 | 仓库不是 rustfmt 默认格式，全仓重排会让 diff 没法看 |
| 用 `#[allow]` 压 clippy 警告 | 仓库没有这个惯例，警告要真修 |
| 提交信息用 heredoc | 中文会变坏字符 |
| 顺手带上别人的改动 | 同一份工作树可能有别的会话在改。**提交前先 `git status`** |
| 写「大概能跑」的界面 | 本仓库刚审完一轮假承诺。界面上说的每句话都要有后台依据；没有依据就老实说「未启用」 |
| 把密钥写进代码或数据库 | 见 §5.4 |

## 9.1 「不说假话」是硬要求

这个仓库的界面有一整套约定：**界面上显示的每个数字、每个状态、每句说明，
都要能从库里取到真的**。做不到就显示「还没评过分」「未核验」，
而不是拿零分或假值充数。

已知的几处做法：

- 没评测过就显示「还没评过分」，不拿零分充数。
- 没启用 L2 语义核验时，置信度显示「未核验」而不是数字。
- 跑不了的评测集（事实准确、来源可溯、多模态）标成「不适用」并写明为什么，
  **没有证据就不放行**——「没跑过」按「不通过」算。
- 评测跑的是确定性规则，不是模型判断：本机默认是 mock 供应方，不联网也不做
  语义理解，拿它判「事实准确」只会得到像模像样的假分数。

**新增界面文案时，把这条一起过一遍。**

---

# 10. 一页速查

```text
读文档   docs/kernel.md → docs/ui.md → 落地文档（specs/）
分层     Domain 不依赖 UI；Runtime 走接口；UI 不碰 SQLite；业务在 commands/
规范     规范 + 守卫 + 实现，同批落地
判据     注入缺陷，验证它真的红
提交     一条提交在干净检出上独立跑通全部测试
风格     中文标识符；注释写为什么；不做全仓重排
信息     中文；git commit -F 文件（别用 heredoc）
自检     typecheck / build / test / cargo test / clippy 0 警告 / 守卫
本机     python3.11 跑守卫；cargo 没装；先 npm ci
不许     界面说没后台依据的话；拿假值充数；改守卫让它变绿
```

---

# 相关文档

| 文档 | 角色 |
|---|---|
| [`docs/kernel.md`](docs/kernel.md) | 领域 SSOT |
| [`docs/ui.md`](docs/ui.md) | 界面 SSOT |
| [`README.md`](README.md) | 项目现状、V1.0 交付清单验收表、构建与测试命令 |
| [`docs/contributing.md`](docs/contributing.md) | 贡献手册（人读版，规矩一致） |
| [`docs/user-guide.md`](docs/user-guide.md) | 用户手册（随应用打包） |
| [`docs/ui-debugging-guide.md`](docs/ui-debugging-guide.md) | 开发调试手册：环境准备、启动、打包、排障 |
| [`docs/superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md`](docs/superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md) | 跨文档裁定记录（过程记录区） |
| [`docs/v-people-single-machine-architecture-v1.2.md`](docs/v-people-single-machine-architecture-v1.2.md) | 产品约束：单机部署、数据目录、隐私 |
