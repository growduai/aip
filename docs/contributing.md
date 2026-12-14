# v-people 参与贡献手册

> 面向要改 v-people 代码的人：规矩、流程、自检清单。
> 只想用这个软件，看 [`user-guide.md`](user-guide.md)。
> 想跑起来看效果，看 [`ui-debugging-guide.md`](ui-debugging-guide.md)。

| 属性 | 内容 |
|---|---|
| 适用版本 | v-people 0.1.0 |
| 文档地位 | 开发者入口与贡献流程；领域契约以 `docs/kernel.md` 为准，界面以 `docs/ui.md` 为准 |
| 更新日期 | 2026-12-10 |

## 快速导航

| 你要做什么 | 从这里开始 |
|---|---|
| 改领域模型、运行时、数据表或命令 | 先读 `docs/kernel.md`，再读对应 crate 与落地设计 |
| 改桌面页面和交互 | 先读 `docs/ui.md`，再读页面源码与相关一致性守卫 |
| 改 aim / aid / aiv 接缝 | 读 `docs/kernel.md` 的「本仓在链上的位置」与「引擎的获取与体检」两节，以及对应引擎 `3rd/<引擎>/AGENTS.md` / REPOS.md |
| 跑桌面应用、查环境和排障 | 看 [`ui-debugging-guide.md`](ui-debugging-guide.md) |
| 理解创作引擎总体/产品化设计 | 看 `docs/superpowers/specs/2026-12-07-创作能力扩展*`；多数已部分落地（状态见 specs/README），SSOT 优先 |
| 只想使用软件 | 看 [`user-guide.md`](user-guide.md) |

**建议阅读路径**：本文 → `docs/kernel.md` 的「模块依赖原则」→ 落地设计 → 源码。`AGENTS.md` 是机器协作速查，不替代 SSOT。

---

# 1. 先读哪几份文档

**读错顺序会白干**：

| 顺序 | 文档 | 读它是为了知道 |
|---|---|---|
| 1 | [`docs/kernel.md`](kernel.md) | **领域 SSOT**：人格契约、任务状态机、数据表、模块依赖原则。它定义「是什么」 |
| 2 | [`docs/ui.md`](ui.md) | **界面 SSOT**：一级导航、页面布局、视觉规范。它定义「长什么样」 |
| 3 | [`docs/v-people-single-machine-architecture-v1.2.md`](v-people-single-machine-architecture-v1.2.md) | 产品约束：单机部署、数据目录、隐私边界、交付清单 |
| 4 | [`docs/superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md`](superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md) | 跨文档裁定记录 C-01~C-20 与待决项 D-1~D-5（过程记录区）。**两边文档打架时看这里** |
| 5 | [`docs/superpowers/specs/`](superpowers/specs/) | 设计与落地文档：每条设计决定为什么这么定、落地到什么程度 |

还有几份手册，用到时再读：用户手册 [`user-guide.md`](user-guide.md)、
开发调试手册 [`ui-debugging-guide.md`](ui-debugging-guide.md)、
流水线说明 [`ci.md`](ci.md)。

**本仓在整条链上的位置**（平台外面还有 aim / aid / aiv 三个引擎仓、
缝只有文件与 CLI）写在 `docs/kernel.md` 的「本仓在链上的位置」一节——
第一次接触这个仓库，先看那一节。

**冲突时谁说了算**：领域语义以 `docs/kernel.md` 为准，界面与交互以 `docs/ui.md` 为准，
产品边界以 `docs/v-people-single-machine-architecture-v1.2.md` 为准。落地文档（`docs/superpowers/specs/`）是**过程记录**，
它与 SSOT 冲突时以 SSOT 为准。

**让 AI 助手来改代码的**，看 [`../AGENTS.md`](../AGENTS.md)——
它是本文的压缩版，另加了几条只在机器上才暴露的坑（守卫要用 `python3.11` 跑、
本机没装 Rust 工具链等）。

**新文档放 `docs/` 下**：根目录是别人打开仓库第一眼看到的地方，
规范、架构稿、裁定记录混在那儿，读的人得自己分辨哪份是 SSOT、哪份是历史稿。
根目录只留 `README.md`、`AGENTS.md`、`CLAUDE.md` 三个入口，其余文档一律在 `docs/` 下。
守卫第 108 组盯着这件事。

## 1.1 模块依赖原则

`docs/kernel.md` §8.1 的七条约束是硬边界，改代码前先记住：

```text
UI → Application → Domain + Runtime → Infrastructure
```

1. Domain 不依赖 UI。
2. Domain 不直接依赖具体模型供应商。
3. Runtime 通过接口访问存储。
4. Provider Adapter 不定义人格。
5. UI 不直接操作 SQLite。
6. 任务执行逻辑不依赖具体页面。
7. 人格治理不允许被普通 Agent 绕过。

**分层守卫**（`crates/vp-application/tests/workspace_layout.rs`）会逐条查这些——
依赖方向写反了，测试会红。

---

# 2. 动手之前

## 2.1 先把环境跑起来

```bash
cargo install tauri-cli --version "^2"
npm --prefix apps/desktop install
npm --prefix apps/desktop run tauri:dev
```

每一步的环境要求、变量、凭据配置见 [`ui-debugging-guide.md`](ui-debugging-guide.md) §2–§3。

## 2.2 先看落地文档

要改的东西如果已经有设计文档（`docs/superpowers/specs/`），**先读它**——
它写清楚了为什么这么设计、落地到什么程度、哪些是刻意不做的。
改设计与文档相悖的实现，等于把前人的决定推翻，得说清为什么。

## 2.3 别在别人的活上动手

同一份工作树可能同时有别的会话在改。**提交前先 `git status`**：
看到不属于自己的改动，不要顺手带进自己的提交。

---

# 3. 改动的规矩

## 3.1 规范 + 守卫 + 实现，同批落地

这是本仓库最重要的一条规矩。

**改了 `docs/kernel.md` / `docs/ui.md` / schema，就要有对应的实现；改了实现，就要有对应的规范。**
文档一致性守卫（`tools/check-docs-consistency.py`）会两头都查：

- 表清单与 `docs/kernel.md` §6.1 逐名一致
- 界面契约（导航表、布局表）与 `docs/ui.md` 逐字一致
- README 的能力与实现状态表与实际落地一致

**「文档先写、实现后补」分两条提交**——只要其中一条还在树上，守卫就会红。

## 3.2 判据要能反向验红

给守卫加一条判据时，**必须证明它抓得住缺陷**：

1. 注入一个缺陷（把关键行为改坏）
2. 跑守卫，看它是不是真的红
3. 把缺陷撤掉，看它是不是真的绿

**只跑一遍绿不算数**。判据查一个永远为真的字符串，等于没有判据。

本仓库踩过的坑（都是反向验证抓出来的）：

| 坑 | 表现 |
|---|---|
| 同名成员骗过全文搜索 | `PersonaVersion` 与 `PersonaDetail` 都有 `previous_release_id`，删掉后者的守卫照样绿 |
| 只查 import 不查调用点 | 前端 service 导入了但页面不调，守卫全绿 |
| 子串关系 | `secret={}` 也是 `appsecret={}` 的子串——查 `secret` 抓不住「用了 appsecret」 |
| 只换首次出现 | 注入时只替换文件里第一处，后面的还在，判据照样绿 |
| 解冲突只改内容忘了删标记 | 内容全对，冲突标记那一行还留着，GitHub 上是一段乱码——而守卫当时全绿 |
| 注释里的同名串骗过全文搜索 | 判据搜 `unittest discover`，可 CI 文件里那句**注释**也含这串——命令删了，守卫照样绿 |

**解完冲突要把标记删干净。** 内容解对了不等于收工了：标记行留在文件里，
在 GitHub 上是肉眼可见的乱码，而代码、测试、守卫全都看不出问题。
守卫 [84]「仓库不许有残留的合并冲突标记」逐个文件查这件事；
它认得冲突头尾，也认得解到一半孤零零留下的那行等号，
但不会误伤 Markdown 的 setext 下划线（标题下面紧挨着的那行等号）。

## 3.3 每条提交必须自包含

**一条提交在只含它自己内容的干净检出上，必须独立跑通全部测试。**

```bash
# 干净检出上验这一条
git worktree add --detach /tmp/验这条 <这条提交>
cd /tmp/验这条 && cargo test --workspace --no-fail-fast && \
  cd apps/desktop && npm run test && \
  cd ../.. && python3.11 tools/check-docs-consistency.py --cross && \
  python3.11 tools/test_check_docs_consistency.py
```

**整棵工作树绿，不等于这条提交绿**——它可能引用了下一条才引入的文件。
本仓库因此翻过两次车：`ExecutionEnv` 改了构造点没同步、守卫跟着代码跑。

## 3.4 代码风格

**这个仓库用中文标识符**——函数、变量、结构体、错误枚举全是中文
（`fn 抽取正文`、`pub struct 执行器工具`、`执行器错误::权限不足`）。
新代码跟着走，不要一半中文一半英文。

| 约定 | 说明 |
|---|---|
| 注释写**为什么**，不写做什么 | `// 权限先看注册表——那是用户改过的地方` 而不是 `// 查注册表` |
| 注释里的中文用全角标点 | `，`、`。`、`；` |
| 错误信息要说清怎么办 | 「没给网址」「没有封面素材：在公众号后台上传一次封面」 |
| 私有辅助函数放文件末尾 | |
| 不做全仓重排 | 仓库不是 rustfmt 默认格式，**别顺手格式化整个文件** |
| 中文函数名要能让读代码的人猜到它做什么 | |

## 3.5 凭据不进代码

- 密钥从环境变量、钥匙串或凭据文件读
- **不进数据库、不进日志、不进错误信息**
- 桌面用户配的是「密钥引用」（`keychain:服务:账号`），不是密钥本身

---

# 4. 提交信息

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

**这五种是仓库实际在用的**（近 40 条提交里 feat 17、docs 11、fix 10、
test 1、style 1）。别硬凑没在用的类型。

**范围**用模块名。仓库实际在用的：`desktop`（最常见）、`ssot`、`skill`、
`settings`、`executor`、`spec`、`governance`、`ui`、`tools`、`task`、
`provider`、`user` 等——跟改的地方对上就行。

正文写**为什么**，别只写改了什么——「为什么」在半年后才有价值。

## 4.1 中文提交信息怎么写

**别用 bash heredoc**——它会把中文写成坏字符（U+FFFD）。用文件落盘：

```bash
# 用编辑器写好提交信息文件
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

# 5. 提交前自检

**四道，全过再提交**：

```bash
# 1. 前端：类型 + 构建
cd apps/desktop && npm run typecheck && npm run build

# 2. 前端测试
npm run test

# 3. Rust 全量测试与静态检查
cd ../.. && cargo test --workspace --no-fail-fast && cargo clippy --workspace --all-targets

# 4. 文档契约守卫 + 守卫自己的测试
python3.11 tools/check-docs-consistency.py --cross
python3.11 tools/test_check_docs_consistency.py
```

**clippy 必须是 0 警告**——仓库没有 `#[allow]` 压警告的惯例。

**守卫报错先读它给的提示**：它大多会写清楚「缺什么」「多了什么」，
比如「SQL 表清单与 docs/kernel.md §6.1 逐名一致」。

## 5.1 改了守卫判据之后

多跑一遍**反向验证**：把缺陷注进去，确认它真的红。
本仓库的验证脚本放在 `~/cwork/tools/reverse_verify_p*.py`（本机），
每个新守卫配一个。

**守卫脚本自己也是有测试的**（`tools/test_check_docs_consistency.py`）。
改动 `tools/check-docs-consistency.py` 之后，除了跑一遍守卫，
还要跑一遍守卫的测试：

```bash
python3.11 tools/test_check_docs_consistency.py
```

它测的不是「文档对不对」，而是**守卫自己**——造一个假的仓库，
看它该红的时候红不红。守卫有 bug 时，文档守卫会变成「永远通过」的假守卫，
而这种假守卫从外面看不出来。

> 守卫的第 85 组判据查的是「测试文件还在不在、用例够不够多、
> 关键用例的名字还在不在」。因为 `python -m unittest discover -s tools`
> 找不到用例时报的是 `Ran 0 tests` 加一个 `OK`——**绿灯**。
> 测试文件被删掉，跑测试照样「通过」，所以「跑测试」不等于「有测试」。
>
> 第 86 组查的是另一半：**「有没有人跑它」**。
> 把 CI 里那条命令删掉，测试文件照样在、照样有那几百条用例，第 85 组照样绿，
> 而一条用例都不会执行——所以 CI 里那条 `unittest discover` 也不能删。

---

# 6. 提交与推送

```bash
git add -A
git commit -F /path/to/commit-message.txt
git push origin main
```

**推送前确认工作区干净**：

```bash
git status --short   # 应当没有输出
```

## 6.1 上游 CI

推上去之后，CI 会跑八道检查：Rust 测试 / 前端 typecheck+vitest+build /
文档守卫 + 守卫的测试 / 静态检查 / 依赖审计 / 桌面安装包打包（Linux）/
桌面安装包打包（Windows）/ 真引擎的跨仓契约，外加一道结果汇总。

最后那一道要仓库秘密 `ENGINE_REPOS_TOKEN`（aid 与 aiv 是私有仓）。
没配就红——配法见 [`docs/ci.md`](ci.md) 的「engine-contract」那一节。结果记在 `ci/status` 分支的 `ci-status.md`：

```bash
git fetch origin 'refs/heads/ci/status:refs/remotes/origin/ci/status'
git show origin/ci/status:ci-status.md | head -13
```

## 6.2 改已经推出去的提交

**不要 amend、不要 reset --soft**。走隔离 worktree 重做：

```bash
git worktree add --detach /tmp/重做 <原提交>^
cd /tmp/重做 && git cherry-pick --no-commit <原提交>
# 改内容，然后
git commit -C <原提交>        # 保留原提交信息
```

---

# 7. 常见任务怎么下手

| 要做的事 | 从哪儿开始 |
|---|---|
| 改界面 | `docs/ui.md` 对应小节 → `apps/desktop/src/pages/<页面>/` → 守卫 `check-docs-consistency.py` 里那一条 |
| 加一个后端能力 | `docs/kernel.md` 的领域模型 → `crates/vp-domain/src/` → 应用层 `services/` → 桌面命令 `apps/desktop/src-tauri/src/` → 前端契约 `apps/desktop/contract/` → 前端 service → 页面 |
| 加一个执行通道 | `crates/vp-executor-runtime/src/`（照 `wechat.rs` 的样子）→ 注册表条目 → `docs/kernel.md` §2.9.1 |
| 改数据表 | 加迁移 `migrations/00X_*.sql` → `crates/vp-storage/src/sqlite/migrate.rs` 登记 → `docs/kernel.md` §6.1 表清单 + 字段说明 → `docs/v-people-single-machine-architecture-v1.2.md` §6.2 → 守卫的表数 |
| 修一个假承诺 | 先写一条守卫判据证明它现在是红的 → 再修实现 → 反向验证判据能抓得住 |

**最后一类最值钱**：这个仓库刚做完一轮「UI 与后台一致性」审计，
把 57 处假承诺修掉 24 处。剩下的清单在
[`docs/superpowers/specs/2026-12-01-ui-backend-consistency-fixes.md`](superpowers/specs/2026-12-01-ui-backend-consistency-fixes.md) §6。

---

# 8. 一页速查

```text
改之前   读 docs/kernel.md → docs/ui.md → 落地文档
分层     Domain 不依赖 UI；Runtime 走接口；UI 不碰 SQLite
规范     规范 + 守卫 + 实现，同批落地
判据     注入缺陷，验证它真的红
提交     一条提交在干净检出上独立跑通全部测试
风格     中文标识符；注释写为什么；不做全仓重排
信息     中文；git commit -F 文件（别用 heredoc）
自检     typecheck / build / test / cargo test / clippy 0 警告 / 守卫
推送     git status 干净 → push → 看 ci/status
```

---

# 相关文档

| 文档 | 角色 |
|---|---|
| [`user-guide.md`](user-guide.md) | 用户手册：安装、配置、使用、隐私、备份、故障排查 |
| [`ui-debugging-guide.md`](ui-debugging-guide.md) | 开发调试：环境准备、启动、打包、查数据、排障 |
| [`docs/kernel.md`](kernel.md) | 领域 SSOT |
| [`docs/ui.md`](ui.md) | 界面 SSOT |
| [`docs/superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md`](superpowers/specs/2026-11-27-设计对齐与canonical定义V1.0.md) | 跨文档裁定记录（过程记录区） |
