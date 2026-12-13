# CI 流水线结果

- 提交：`07df4592390aa76d3cea83019704a0cfa2edcb7d`
- 分支：`main`
- 运行：49076635820（第 1 次尝试）
- 时间：2026-12-13T06:35:23Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success / guard tests = success |
| 静态检查 | success | clippy = success / rustfmt = failure（差异 1316 处，只报告不拦截） |
| 依赖审计 | success | cargo audit = success / npm audit = success |
| 桌面安装包打包（Linux） | success | tauri build = success |
| 桌面安装包打包（Windows） | cancelled | tauri build = success / 桌面壳用例 = cancelled |
| 真引擎的跨仓契约 | success | 拉引擎 = success / 契约用例 = success |

## 安装包

- `target/release/bundle/deb/v-people_0.1.0_amd64.deb`
- `target/release/bundle/nsis/v-people_0.1.0_x64-setup.exe`

## cargo-audit.log
```
[0m[0m[1m[32m    Fetching[0m advisory database from `https://github.com/RustSec/advisory-db.git`
[0m[0m[1m[32m      Loaded[0m 1641 security advisories (from /home/runner/.cargo/advisory-db)
[0m[0m[1m[32m    Updating[0m crates.io index
[0m[0m[1m[32m    Scanning[0m Cargo.lock for vulnerabilities (530 crate dependencies)
[0m[0m[1m[33mCrate:    [0m chrono
[0m[0m[1m[33mVersion:  [0m 0.4.45
[0m[0m[1m[33mWarning:  [0m unmaintained
[0m[0m[1m[33mTitle:    [0m chrono is unmaintained
[0m[0m[1m[33mDate:     [0m 2026-09-14
[0m[0m[1m[33mID:       [0m RUSTSEC-2026-0543
[0m[0m[1m[33mURL:      [0m https://rustsec.org/advisories/RUSTSEC-2026-0543
[0m[0m[1m[31mSolution: [0m No fixed upgrade is available!

[0m[0m[1m[33mCrate:    [0m proc-macro-error
[0m[0m[1m[33mVersion:  [0m 1.0.4
[0m[0m[1m[33mWarning:  [0m unmaintained
[0m[0m[1m[33mTitle:    [0m proc-macro-error is unmaintained
[0m[0m[1m[33mDate:     [0m 2024-09-01
[0m[0m[1m[33mID:       [0m RUSTSEC-2024-0370
[0m[0m[1m[33mURL:      [0m https://rustsec.org/advisories/RUSTSEC-2024-0370
[0m[0m[1m[31mSolution: [0m No fixed upgrade is available!

[0m[0m[1m[33mCrate:    [0m ttf-parser
[0m[0m[1m[33mVersion:  [0m 0.25.1
[0m[0m[1m[33mWarning:  [0m unmaintained
[0m[0m[1m[33mTitle:    [0m `ttf-parser` is unmaintained
[0m[0m[1m[33mDate:     [0m 2026-06-28
[0m[0m[1m[33mID:       [0m RUSTSEC-2026-0192
[0m[0m[1m[33mURL:      [0m https://rustsec.org/advisories/RUSTSEC-2026-0192
[0m[0m[1m[31mSolution: [0m No fixed upgrade is available!

[0m[0m[1m[33mCrate:    [0m unsafe-libyaml
[0m[0m[1m[33mVersion:  [0m 0.2.11
[0m[0m[1m[33mWarning:  [0m unmaintained
[0m[0m[1m[33mTitle:    [0m unsafe-libyaml is unmaintained
[0m[0m[1m[33mDate:     [0m 2024-03-25
[0m[0m[1m[33mID:       [0m RUSTSEC-2024-0449
[0m[0m[1m[33mURL:      [0m https://rustsec.org/advisories/RUSTSEC-2024-0449
[0m[0m[1m[31mSolution: [0m No fixed upgrade is available!

[0m[0m[1m[33mCrate:    [0m glib
[0m[0m[1m[33mVersion:  [0m 0.18.5
[0m[0m[1m[33mWarning:  [0m unsound
[0m[0m[1m[33mTitle:    [0m Unsoundness in `Iterator` and `DoubleEndedIterator` impls for `glib::VariantStrIter`
[0m[0m[1m[33mDate:     [0m 2024-03-30
[0m[0m[1m[33mID:       [0m RUSTSEC-2024-0429
[0m[0m[1m[33mURL:      [0m https://rustsec.org/advisories/RUSTSEC-2024-0429
[0m[0m[1m[31mSolution: [0m Upgrade to >=0.20.0 (patched)

[0m[0m[1m[33mCrate:    [0m pin-project-lite
[0m[0m[1m[33mVersion:  [0m 0.2.18
[0m[0m[1m[33mWarning:  [0m yanked

[0m[0m[1m[33mCrate:    [0m serde
[0m[0m[1m[33mVersion:  [0m 1.0.229
[0m[0m[1m[33mWarning:  [0m yanked

[0m[0m[1m[33mCrate:    [0m serde_core
[0m[0m[1m[33mVersion:  [0m 1.0.229
[0m[0m[1m[33mWarning:  [0m yanked

[0m[0m[1m[33mCrate:    [0m serde_derive
[0m[0m[1m[33mVersion:  [0m 1.0.229
[0m[0m[1m[33mWarning:  [0m yanked

[0m[0m[1m[33mCrate:    [0m sha2
[0m[0m[1m[33mVersion:  [0m 0.11.2
[0m[0m[1m[33mWarning:  [0m yanked

[0m[0m[1m[33mwarning:[0m 10 allowed warnings found
```

## clippy.log
```
[1m[92m    Updating[0m crates.io index
[1m[92m    Checking[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m    Checking[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m    Checking[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Checking[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m    Checking[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m    Checking[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m    Checking[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m    Checking[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m    Checking[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m    Checking[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m    Checking[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m    Checking[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m    Checking[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m    Finished[0m `dev` profile [unoptimized] target(s) in 27.99s
```

## docs-guard.log
```
  PASS  规范: §7.3 的快照字段表有 plan_version
  PASS  规范: §7.3 的快照字段表有 plan_digest
  PASS  规范: §7.3 的快照字段表有 input_digest
  PASS  规范: §6.1 D 组写了 task_steps.depends_on
  PASS  规范: docs/ui.md 说了界面上要标出依赖
  PASS  规范: docs/ui.md 说了界面上要显示计划版本
  PASS  规范: docs/ui.md 说了界面上要显示计划摘要
  PASS  规范: docs/ui.md 说了界面上要显示输入摘要
  PASS  代码: 步骤行带依赖
  PASS  代码: 领域层有依赖表与后继闭包（依赖的算法只有一处）
  PASS  代码: 后继闭包按上游往下走
  PASS  代码: 领域层有上游闭包（上游的算法只有一处）
  PASS  代码: 领域层有计划摘要（摘要的算法只有一处）
  PASS  代码: 执行上下文有 pub plan_version: i64
  PASS  代码: 执行上下文有 pub plan_digest: String
  PASS  代码: 执行上下文有 pub input_digest: String
  PASS  数据: 迁移有「ALTER TABLE task_steps ADD COLUMN depends_on」
  PASS  数据: 迁移有「ALTER TABLE task_contexts ADD COLUMN plan_version」
  PASS  数据: 迁移有「ALTER TABLE task_contexts ADD COLUMN plan_digest」
  PASS  数据: 迁移有「ALTER TABLE task_contexts ADD COLUMN input_digest」
  PASS  数据: 迁移只加列，不加表
  PASS  数据: 迁移写明只加列不加表
  PASS  数据: 迁移登记了 014 这一版
  PASS  代码: 步骤行写入依赖
  PASS  代码: 步骤行读出依赖
  PASS  代码: 执行上下文写入计划版本与摘要
  PASS  代码: 重跑按依赖图算后继（不是按位置）
  PASS  代码: 新建的步骤行带依赖
  PASS  代码: 快照冻住计划版本与输入摘要
  PASS  代码: 输入摘要是算出来的，不是空字符串
  PASS  代码: 计划摘要由一处算（别处不许自己拼）
  PASS  代码: 重跑范围按依赖图算（不是按位置）
  PASS  代码: 重跑的上游按依赖图算（上游不重跑）
  PASS  代码: 重跑不再按位置取步骤
  PASS  前端: 步骤行带依赖
  PASS  前端: 执行上下文带计划版本与输入摘要
  PASS  前端: 依赖说明只有一处写（别处不许自己拼）
  PASS  前端: 任务详情显示「计划版本：」
  PASS  前端: 任务详情显示「计划摘要：」
  PASS  前端: 任务详情显示「输入摘要：」
  PASS  规范: docs/ui.md 说了重跑会连依赖它的步骤一起重跑
  PASS  前端: 重跑按钮写清会波及到哪
  PASS  测试: 创作流用例有「步骤行记着依赖」
  PASS  测试: 创作流用例有「快照记着计划版本与输入摘要」
  PASS  测试: 创作流用例有「重跑的范围是这一步加上依赖它的那些步」
  PASS  测试: 创作服务用例有「要重跑的是这一步加上依赖它的那些步」
  PASS  测试: 创作服务用例有「上游不跟着重跑」
  PASS  测试: 创作服务用例有「计划摘要钉住了」
  PASS  测试: 任务仓储用例有「步骤的依赖会被保存」
  PASS  测试: 任务仓储用例有「计划版本与输入摘要能原样往返」
  PASS  测试: 领域用例有「后继闭包沿依赖一路走到底」
  PASS  测试: 领域用例有「不在下游的步骤不算后继」
  PASS  测试: 领域用例有「上游闭包往回走」
  PASS  测试: 领域用例有「摘要认的是内容」

[125] 计划审批（批准了才跑、批的是哪一版）

[126] 并行分支（调度按依赖图、互不依赖同时跑、恢复看全部分支）
  PASS  规范: docs/kernel.md 有 §2.6.4 计划审批那一节
  PASS  规范: §2.6.4 写了「计划与任务是两件事」
  PASS  规范: §2.6.4 写了「批的是哪一版」
  PASS  规范: §2.6.4 写了「旧批准作废」
  PASS  规范: §2.6.4 写了「驳回是终态」
  PASS  规范: §2.6.4 写了「产品策略」
  PASS  规范: §2.6.4 写了「tasks.plan_approval」
  PASS  规范: §2.6.4 说清了没获准不是失败
  PASS  规范: §7.3.1 说清了审批结果记在任务上，不冻进快照
  PASS  规范: §6.1 D 组记着 tasks.plan_approval
  PASS  规范: docs/ui.md 有计划预览与批准 / 驳回的小节
  PASS  欠债: 计划审批的界面没接的部分登记在 ui-debt（UI-D21）
  PASS  代码: 领域层有计划审批与决定
  PASS  代码: 核批准当场重算摘要（不信缓存）
  PASS  代码: 要不要人点头口径只有一处
  PASS  代码: 任务带着审批记录
  PASS  数据: 迁移给 tasks 加 plan_approval 列
  PASS  数据: 迁移只加列，不加表
  PASS  数据: 迁移登记了 015 这一笔
  PASS  代码: 任务仓储读写审批记录
  PASS  代码: 计划闸有 pub fn 批准
  PASS  代码: 计划闸有 pub fn 驳回
  PASS  代码: 计划闸有 pub fn 核批准
  PASS  代码: 驳回把任务落 rejected（终态）
  PASS  代码: 按策略自动批的留痕（批准人=产品策略）
  PASS  代码: 跑之前过计划闸，要人点头的没有自动批这条路
  PASS  代码: 命令层有 pub fn 预览计划
  PASS  代码: 命令层有 pub fn 批准计划
  PASS  代码: 命令层有 pub fn 驳回计划
  PASS  前端词汇: 计划Dto 带要不要人点头
  PASS  测试: 领域用例有「摘要变了旧的批准就对不上」
  PASS  测试: 领域用例有「涨了版本旧的批准就对不上」
  PASS  测试: 领域用例有「驳回的那笔不算批准」
  PASS  测试: 计划闸用例有「摘要前十二位不切坏汉字」
  PASS  规范: §2.6.2 写了「调度按依赖图，不按位置」
  PASS  规范: §2.6.2 写了「互不依赖的步骤**同时跑**」
  PASS  规范: §2.6.2 写了「它的上游闭包**的输出」
  PASS  规范: §2.6.2 写了「就绪判定与依赖验证的算法只有一处」
  PASS  规范: §2.6.2 写了「全部步骤到终态，任务才落 `completed`」
  PASS  规范: §2.6.3 写了并行分支下的恢复决策看全部当前行
  PASS  规范: §2.6.3 说清了多条可重试取 seq 最小的（结论不随扫描顺序漂）
  PASS  界面: docs/ui.md 步骤状态的 pending 说的是上游，不是轮次
  PASS  界面: docs/ui.md 不再说「还没轮到」
  PASS  代码: 领域层有 就绪步骤 与 验证依赖（调度与验证只有一处）
  PASS  代码: 依赖写错的两种报法（上游不在、成环）
  PASS  代码: 领域层的用例钉着「只看依赖」与「成环报错」
  PASS  代码: 通道 trait 带 Send + Sync（每步线程各借一份）
  PASS  代码: 仓储组 trait 带 Send（每步线程搬一整套自己的仓储）
  PASS  代码: 通道组是 Arc 不是 Box（一份声明几处共享）
  PASS  代码: 桌面壳的通道构造用 Arc（与通道组的字段对上）
  PASS  代码: 跑步骤段 在
  PASS  代码: 调度只认行上的依赖，输入按上游闭包取
  PASS  代码: 互不依赖的一波同时跑，每步线程各造一套仓储
  PASS  代码: 被挡住的步骤说清是谁挡的
  PASS  代码: 用例钉着「同时跑」与「失败只挡依赖」
  PASS  代码: decide_recovery 在
  PASS  代码: 恢复决策里对外提交先于普通幂等键判
  PASS  代码: 只剩已失效的分支逐个名字看（不靠单个锚行）
  PASS  代码: 恢复的多分支用例钉着（旧判据只看锚行会漏）
  PASS  台账: 契约盘点的增量 6 记着计划闸与并行分支

OK: 2169 项检查全部通过
```

## engine-contract.log
```
[1m[92m    Updating[0m crates.io index
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m    Finished[0m `test` profile [unoptimized] target(s) in 21.13s
[1m[92m     Running[0m tests/engine_contract.rs (target/debug/build/vp-application/93dee55d03daf2fb/out/engine_contract-93dee55d03daf2fb)

running 40 tests
test aid改了判据平台跟着改 ... ok
test aid改了字段上限平台跟着改 ... ok
test aid改了词表平台跟着改 ... ok
test aid改了限额平台跟着改 ... ok
test aid的脚本都认平台给的参数 ... ok
test aid的能力探针认平台真调的脚本 ... ok
test aid的运行信封交得出状态与产物 ... ok
test aid的闸门用契约层那套退出码 ... ok
test aid能把母稿树编成内容单元 ... ok
test aim改了形状版本平台当场就红 ... ok
test aid的闸门认平台的母稿树 ... ok
test aim的体检认平台导出的契约 ... ok
test aim的体检有它自己那套退出码 ... ok
test aim的能力探针探得着体检命令 ... ok
test aiv改了产物名平台跟着改 ... ok
test aiv改了字幕的宽度上限平台跟着改 ... ok
test aiv改了档位词汇平台当场就红 ... ok
test aiv改了骨架的形状平台当场就红 ... ok
test aim的运行信封交得出体检报告 ... ok
test aiv的人格体检有它自己那套退出码 ... ok
test aiv的派生用契约层那套退出码 ... ok
test aiv的每条子命令都认平台给的参数 ... ok
test aiv的能力目录说得出平台与适配命令 ... ok
test aiv能从骨架派生出口播稿 ... ok
test aiv能体检平台派生的口播稿 ... ok
test 两份规则对不上平台当场就停 ... ok
test 发到微信的限额照aid声明的能力来 ... ok
test 契约的形状版本照aim声明的来 ... ok
test aiv的适配命令探针要有依据 ... ok
test 平台写出来的稿子合aid声明的字段 ... ok
test 平台写出来的稿子合aid声明的词表 ... ok
test 字幕的宽度上限照aiv声明的来 ... ok
test 平台的母稿树照着aid的形状写 ... ok
test 撞保留名的稿平台自己就拦住 ... ok
test 平台写出来的稿子编得出内容单元 ... ok
test 期目录的产物名照aiv声明的来 ... ok
test 母稿的字段上限照aid声明的契约来 ... ok
test 钉住的地址就是钉住的那个仓 ... ok
test 档位词汇照aiv声明的来 ... ok
test 骨架的形状照aiv声明的来 ... ok

test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.79s

```

## engine-deps.log
```
Requirement already satisfied: pip in /opt/hostedtoolcache/Python/3.11.18/x64/lib/python3.11/site-packages (26.3)
Collecting pip
  Downloading pip-26.3.1-py3-none-any.whl.metadata (4.6 kB)
Downloading pip-26.3.1-py3-none-any.whl (2.0 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 2.0/2.0 MB 157.1 MB/s  0:00:00
Installing collected packages: pip
  Attempting uninstall: pip
    Found existing installation: pip 26.3
    Uninstalling pip-26.3:
      Successfully uninstalled pip-26.3
Successfully installed pip-26.3.1
Collecting pyyaml>=6.0
  Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl.metadata (2.3 kB)
Collecting numpy>=1.26
  Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl.metadata (6.6 kB)
Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl (828 kB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 828.0/828.0 kB 92.7 MB/s  0:00:00
Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl (16.9 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 16.9/16.9 MB 196.4 MB/s  0:00:00
Installing collected packages: pyyaml, numpy

Successfully installed numpy-2.4.6 pyyaml-6.0.4
```

## guard-tests.log
```
体检里再写一遍：引擎挪了入口，体检就与真正调它的那条路对不上。 ... ok
test_参数函数里不是真入口会红 (test_check_docs_consistency.跨仓契约.test_参数函数里不是真入口会红) ... ok
test_口径一致时必须绿 (test_check_docs_consistency.跨仓契约.test_口径一致时必须绿) ... ok
test_图文编译通道手搓信封请求会红 (test_check_docs_consistency.跨仓契约.test_图文编译通道手搓信封请求会红)
通道走了信封（§2.12.7），请求的形状还手搓——用例核不到通道。 ... ok
test_图文编译通道手搓跑信封的调用会红 (test_check_docs_consistency.跨仓契约.test_图文编译通道手搓跑信封的调用会红)
跑信封这一步也一样：形状函数在，通道不用就等于没有。 ... ok
test_少钉一个仓会红 (test_check_docs_consistency.跨仓契约.test_少钉一个仓会红) ... ok
test_平台少一个aim参数函数会红 (test_check_docs_consistency.跨仓契约.test_平台少一个aim参数函数会红)
aim 的 CLI 形状也得有唯一出处。 ... ok
test_平台少一个入口函数会红 (test_check_docs_consistency.跨仓契约.test_平台少一个入口函数会红) ... ok
test_平台那几处少一个aid参数函数会红 (test_check_docs_consistency.跨仓契约.test_平台那几处少一个aid参数函数会红) ... ok
test_平台那几处少一个参数函数会红 (test_check_docs_consistency.跨仓契约.test_平台那几处少一个参数函数会红)
CLI 形状要有唯一出处——散着拼迟早拼出两套。 ... ok
test_流水线拉的号与代码不一致会红 (test_check_docs_consistency.跨仓契约.test_流水线拉的号与代码不一致会红) ... ok
test_流水线里允许跳过会红 (test_check_docs_consistency.跨仓契约.test_流水线里允许跳过会红) ... ok
test_流水线里少设一个变量会红 (test_check_docs_consistency.跨仓契约.test_流水线里少设一个变量会红) ... ok
test_流水线里没有这个任务会红 (test_check_docs_consistency.跨仓契约.test_流水线里没有这个任务会红) ... ok
test_源码里自己写死引擎入口会红 (test_check_docs_consistency.跨仓契约.test_源码里自己写死引擎入口会红) ... ok
test_用例不调真引擎会红 (test_check_docs_consistency.跨仓契约.test_用例不调真引擎会红)
拿替身冒充真引擎——缝断了也不会红。 ... ok
test_用例不问真引擎的help会红 (test_check_docs_consistency.跨仓契约.test_用例不问真引擎的help会红)
不问真引擎，参数名对不对就没人核。 ... ok
test_用例手搓aid的编译参数会红 (test_check_docs_consistency.跨仓契约.test_用例手搓aid的编译参数会红)
手搓 argv 的话，通道把参数拼错了这个用例照样绿。 ... ok
test_用例手搓aiv的参数会红 (test_check_docs_consistency.跨仓契约.test_用例手搓aiv的参数会红)
手搓 argv 的话，通道把 CLI 形状拼错了用例照样绿。 ... ok
test_用例手搓对齐参数会红 (test_check_docs_consistency.跨仓契约.test_用例手搓对齐参数会红)
对齐/渲染/合成那几步平台自己拼参数，用例就核不到了。 ... ok
test_用例手搓闸门参数会红 (test_check_docs_consistency.跨仓契约.test_用例手搓闸门参数会红) ... ok
test_用例文件里少一条用例会红 (test_check_docs_consistency.跨仓契约.test_用例文件里少一条用例会红) ... ok
test_用例自己找流水线会红 (test_check_docs_consistency.跨仓契约.test_用例自己找流水线会红) ... ok
test_用例自己拼环境变量会红 (test_check_docs_consistency.跨仓契约.test_用例自己拼环境变量会红)
环境变量少一条，aiv 悄悄读错——缝断在通道里测不出来。 ... ok
test_能力探针的用例不走平台函数会红 (test_check_docs_consistency.跨仓契约.test_能力探针的用例不走平台函数会红) ... ok
test_能力探针的用例从规范里删掉会红 (test_check_docs_consistency.跨仓契约.test_能力探针的用例从规范里删掉会红) ... ok
test_能力目录的函数挪没了会红 (test_check_docs_consistency.跨仓契约.test_能力目录的函数挪没了会红) ... ok
test_规范里不说aid的形状会红 (test_check_docs_consistency.跨仓契约.test_规范里不说aid的形状会红) ... ok
test_规范里不说入口路径只有一处会红 (test_check_docs_consistency.跨仓契约.test_规范里不说入口路径只有一处会红) ... ok
test_规范里不说形状只有一处会红 (test_check_docs_consistency.跨仓契约.test_规范里不说形状只有一处会红) ... ok
test_规范里少写一条用例会红 (test_check_docs_consistency.跨仓契约.test_规范里少写一条用例会红) ... ok
test_规范里少写那条人格体检用例会红 (test_check_docs_consistency.跨仓契约.test_规范里少写那条人格体检用例会红) ... ok
test_规范里少写那条参数探针会红 (test_check_docs_consistency.跨仓契约.test_规范里少写那条参数探针会红) ... ok
test_规范里少写那条退出码用例会红 (test_check_docs_consistency.跨仓契约.test_规范里少写那条退出码用例会红) ... ok
test_规范里没写不许跳过会红 (test_check_docs_consistency.跨仓契约.test_规范里没写不许跳过会红) ... ok
test_规范里没有跨仓契约这一节会红 (test_check_docs_consistency.跨仓契约.test_规范里没有跨仓契约这一节会红) ... ok
test_规范里的号与代码不一致会红 (test_check_docs_consistency.跨仓契约.test_规范里的号与代码不一致会红) ... ok
test_说明文档不写这个任务会红 (test_check_docs_consistency.跨仓契约.test_说明文档不写这个任务会红) ... ok
test_通道手搓argv会红 (test_check_docs_consistency.跨仓契约.test_通道手搓argv会红)
定义了参数函数却不用——等于没有，用例核不到通道。 ... ok
test_代码里先读形状再查硬缺项会红 (test_check_docs_consistency.身份契约导出接线.test_代码里先读形状再查硬缺项会红)
把硬缺项那一块挪到读形状之后——顺序反了，没配 aim 仓的用户 ... ok
test_口径一致时必须绿 (test_check_docs_consistency.身份契约导出接线.test_口径一致时必须绿) ... ok
test_规范里不说硬缺项先查会红 (test_check_docs_consistency.身份契约导出接线.test_规范里不说硬缺项先查会红)
口径只活在代码里的话，过两天就有人把顺序改回去。 ... ok
test_口径一致时必须绿 (test_check_docs_consistency.退出码口径.test_口径一致时必须绿) ... ok
test_口径文件缺一个函数会红 (test_check_docs_consistency.退出码口径.test_口径文件缺一个函数会红) ... ok
test_失败说明不传口径会红 (test_check_docs_consistency.退出码口径.test_失败说明不传口径会红)
口径没传进来，那一步的报错就只剩一个数字。 ... ok
test_失败说明只报数字会红 (test_check_docs_consistency.退出码口径.test_失败说明只报数字会红) ... ok
test_模块没注册会红 (test_check_docs_consistency.退出码口径.test_模块没注册会红) ... ok
test_规范里不说退出码口径会红 (test_check_docs_consistency.退出码口径.test_规范里不说退出码口径会红) ... ok
test_规范里少写一份口径会红 (test_check_docs_consistency.退出码口径.test_规范里少写一份口径会红) ... ok
test_通道用错口径会红 (test_check_docs_consistency.退出码口径.test_通道用错口径会红)
用错一份比不用更糟：把「内容不合格」说成「命令写错了」。 ... ok
test_前端不按尝试号取最新会红 (test_check_docs_consistency.重跑语义.test_前端不按尝试号取最新会红) ... ok
test_前端删掉invalidated会红 (test_check_docs_consistency.重跑语义.test_前端删掉invalidated会红) ... ok
test_前端删掉已失效的标签会红 (test_check_docs_consistency.重跑语义.test_前端删掉已失效的标签会红) ... ok
test_口径一致时必须绿 (test_check_docs_consistency.重跑语义.test_口径一致时必须绿) ... ok
test_存储改成静默覆盖会红 (test_check_docs_consistency.重跑语义.test_存储改成静默覆盖会红) ... ok
test_应用层不作废后继行会红 (test_check_docs_consistency.重跑语义.test_应用层不作废后继行会红) ... ok
test_应用层不归档旧产物会红 (test_check_docs_consistency.重跑语义.test_应用层不归档旧产物会红) ... ok
test_恢复不看失效的行会红 (test_check_docs_consistency.重跑语义.test_恢复不看失效的行会红) ... ok
test_测试删掉归档那条会红 (test_check_docs_consistency.重跑语义.test_测试删掉归档那条会红) ... ok
test_界面删掉已失效这一态会红 (test_check_docs_consistency.重跑语义.test_界面删掉已失效这一态会红) ... ok
test_规范删掉一次执行一次尝试会红 (test_check_docs_consistency.重跑语义.test_规范删掉一次执行一次尝试会红) ... ok
test_规范删掉产物不许被静默覆盖会红 (test_check_docs_consistency.重跑语义.test_规范删掉产物不许被静默覆盖会红) ... ok
test_规范删掉只认没失效的行会红 (test_check_docs_consistency.重跑语义.test_规范删掉只认没失效的行会红) ... ok
test_规范删掉恢复那条口径会红 (test_check_docs_consistency.重跑语义.test_规范删掉恢复那条口径会红) ... ok
test_迁移删掉attempt列会红 (test_check_docs_consistency.重跑语义.test_迁移删掉attempt列会红) ... ok
test_迁移改成加表会红 (test_check_docs_consistency.重跑语义.test_迁移改成加表会红) ... ok
test_产品约束里又抄了一份阶段表会红 (test_check_docs_consistency.阶段路线只有一处.test_产品约束里又抄了一份阶段表会红)
第二份阶段表漂移了，读的人得自己挑一份信——多数人不会挑。 ... ok
test_口径一致时必须绿 (test_check_docs_consistency.阶段路线只有一处.test_口径一致时必须绿) ... ok
test_旧节名复活会红 (test_check_docs_consistency.阶段路线只有一处.test_旧节名复活会红)
旧稿被抄回来时通常连标题一起抄——标题复活就是第二份的信号。 ... ok
test_界面规范里又抄了一份阶段表会红 (test_check_docs_consistency.阶段路线只有一处.test_界面规范里又抄了一份阶段表会红)
界面稿里也有一份阶段表——页面优先级和系统级阶段混在一起会打架。 ... ok
test_规范里没有实施路线会红 (test_check_docs_consistency.阶段路线只有一处.test_规范里没有实施路线会红)
阶段表连一份都没有，实施顺序就没人说得清。 ... ok
test_阶段表缺一段会红 (test_check_docs_consistency.阶段路线只有一处.test_阶段表缺一段会红)
少一段，阶段表就说不全实施顺序。 ... ok
test_别处又写死一个角色名会红 (test_check_docs_consistency.骨架形状.test_别处又写死一个角色名会红)
平台自己抄一份角色名 = 又造一个漂移源。 ... ok
test_口径一致时必须绿 (test_check_docs_consistency.骨架形状.test_口径一致时必须绿) ... ok
test_提示词不从单一出处生成会红 (test_check_docs_consistency.骨架形状.test_提示词不从单一出处生成会红)
清单自己抄一份就有两份——改一处忘一处。 ... ok
test_模块没注册会红 (test_check_docs_consistency.骨架形状.test_模块没注册会红)
模块没注册就是死代码——读骨架形状的那个函数没人调得到。 ... ok
test_用例不在会红 (test_check_docs_consistency.骨架形状.test_用例不在会红)
规范里写的用例在代码里没有——文档说了不算。 ... ok
test_用例不跟aiv对拍会红 (test_check_docs_consistency.骨架形状.test_用例不跟aiv对拍会红)
用例里没有这一句，说明它跑的不是真 aiv。 ... ok
test_规范里不说骨架形状只有一处会红 (test_check_docs_consistency.骨架形状.test_规范里不说骨架形状只有一处会红) ... ok
test_规范里少写一处出处会红 (test_check_docs_consistency.骨架形状.test_规范里少写一处出处会红)
规范没点名那几处出处，守卫盯的就不是同一件事。 ... ok
test_读取文件缺读骨架形状会红 (test_check_docs_consistency.骨架形状.test_读取文件缺读骨架形状会红) ... ok
test_读的不是roles会红 (test_check_docs_consistency.骨架形状.test_读的不是roles会红)
键名也是缝的一部分——引擎改了键名，平台这边什么都不会红。 ... ok
test_通道不核骨架形状会红 (test_check_docs_consistency.骨架形状.test_通道不核骨架形状会红)
不核那一下，平台就会把旧角色名派出去，报错落在 aiv 那一头。 ... ok
test_领域层不说明处会红 (test_check_docs_consistency.骨架形状.test_领域层不说明处会红)
领域层那一份得说清它跟哪一份对——否则两边各记一套。 ... ok
test_领域层没有那份清单会红 (test_check_docs_consistency.骨架形状.test_领域层没有那份清单会红)
领域层得有一份完整的清单——应用层那条对拍要拿它比。 ... ok

----------------------------------------------------------------------
Ran 459 tests in 6.324s

OK
```

## rust-test.log
```
test 推进状态会落库 ... ok
test 暂停任务会记下暂停状态 ... ok
test 运行时错误能透出仓储失败 ... ok
test 非法转移不改变状态也不落库 ... ok
test 重试任务会计上重试次数 ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_recovery.rs (target/debug/build/vp-task-runtime/cd872e782fc01388/out/task_recovery-cd872e782fc01388)

running 22 tests
test 失效的行不参与恢复判断 ... ok
test 失败的步骤要重试 ... ok
test 完成的步骤之后从下一步继续 ... ok
test 对外提交的步骤失败了仍然可以重试 ... ok
test 已失效的步骤要人工处理 ... ok
test 已结束的任务不需要恢复 ... ok
test 并行分支一条失败另一条完成了要重试失败那条 ... ok
test 并行分支下别的步骤只剩已失效的行也要人工处理 ... ok
test 并行分支停在执行中没键的照样要人工处理 ... ok
test 并行分支多条失败取序号最小的那条重试 ... ok
test 并行分支里对外提交的结果未知压过别的分支 ... ok
test 并行分支只待执行的从最早那条接着跑 ... ok
test 待执行的步骤从该步继续 ... ok
test 执行中且有幂等键的步骤要重试 ... ok
test 执行中且没有幂等键的步骤要人工处理 ... ok
test 执行中的对外提交步骤不自动重发 ... ok
test 扫描只找可恢复的任务 ... ok
test 扫描只看当前数字人的任务 ... ok
test 扫描给出每个任务的恢复决策 ... ok
test 找不到当前步骤时退回最后一步 ... ok
test 没有步骤时从当前步骤继续 ... ok
test 跳过的步骤之后从下一步继续 ... ok

test result: ok. 22 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m v_people_desktop_lib

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_agent_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_application

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_common

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_domain

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_executor_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_expression_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_governance_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_knowledge_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_memory_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_persona_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_provider

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_storage

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_task_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```

## rustfmt.log
```
Diff in /home/runner/work/v-people/v-people/crates/vp-storage/tests/user_tool_repository.rs:98:
     SqliteToolRepository::new(&conn)
         .save_tool(&Tool::new("my.api", "我的接口", "说明", r#"["execute"]"#).expect("造工具"))
         .expect("写工具");
-    仓储.save_user_tool(&用户工具("my.api", "GET")).expect("保存");
+    仓储
+        .save_user_tool(&用户工具("my.api", "GET"))
+        .expect("保存");
 
     仓储.delete_user_tool("my.api").expect("删除");
 
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/src/lifecycle.rs:47:
     /// 把任务推进到下一个状态并落库。
     ///
     /// 非法转移会被拒绝，任务状态保持原样，也不会落库。
-    pub fn advance(
-        &self,
-        task: &mut Task,
-        next: TaskStatus,
-    ) -> Result<(), TaskRuntimeError> {
+    pub fn advance(&self, task: &mut Task, next: TaskStatus) -> Result<(), TaskRuntimeError> {
         task.transition_to(next)?;
         self.repo.save_task(task)?;
         Ok(())
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/src/recovery.rs:23:
     Finished,
 
     /// 从第几步继续执行。
-    Resume {
-        task_id: String,
-        next_step: i64,
-    },
+    Resume { task_id: String, next_step: i64 },
 
     /// 重试某一步。
     Retry {
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/common/mod.rs:9:
 use std::collections::BTreeMap;
 
 use vp_domain::ports::{RepositoryError, TaskRepository};
-use vp_domain::task::{Task, TaskContextSnapshot, TaskStatus, TaskStep, 任务命中};
+use vp_domain::task::{任务命中, Task, TaskContextSnapshot, TaskStatus, TaskStep};
 
 /// 内存任务仓储。
 pub struct 假任务仓储 {
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_lifecycle.rs:147:
     let mut step = TaskStep::new("t-001", "step-2", 2, "检索知识").expect("步骤参数应当合法");
     step.start().expect("步骤应当可以开始");
     step.complete("命中 3 条").expect("步骤应当可以完成");
-    runtime.save_step(&mut task, &step).expect("保存步骤应当成功");
+    runtime
+        .save_step(&mut task, &step)
+        .expect("保存步骤应当成功");
 
     // 步骤序号要能盖过任务的初始值，否则「没推进」这件事看不出来。
     assert_eq!(task.current_step, 2);
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_lifecycle.rs:170:
     // 步骤的 task_id 与任务不一致时，仍能存下来——
     // 归属由调用方保证，运行时不做额外猜测。
     let step = TaskStep::new("别的任务", "step-0", 0, "检索知识").expect("步骤参数应当合法");
-    runtime.save_step(&mut task, &step).expect("保存步骤应当成功");
+    runtime
+        .save_step(&mut task, &step)
+        .expect("保存步骤应当成功");
     assert_eq!(repo.步骤("别的任务").len(), 1);
 }
 
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/common/mod.rs:9:
 use std::collections::BTreeMap;
 
 use vp_domain::ports::{RepositoryError, TaskRepository};
-use vp_domain::task::{Task, TaskContextSnapshot, TaskStatus, TaskStep, 任务命中};
+use vp_domain::task::{任务命中, Task, TaskContextSnapshot, TaskStatus, TaskStep};
 
 /// 内存任务仓储。
 pub struct 假任务仓储 {
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_recovery.rs:25:
 /// 一条**指定名字**的步骤行：并行分支的每步各有各的名字，
 /// 「当前那一步」不止一个，决策得看全部没做完的分支。
 fn 命名步骤(seq: i64, 名字: &str, status: StepStatus, 幂等键: Option<&str>) -> TaskStep {
-    let mut step = TaskStep::new("t-001", format!("step-{seq}"), seq, 名字)
-        .expect("步骤参数应当合法");
+    let mut step =
+        TaskStep::new("t-001", format!("step-{seq}"), seq, 名字).expect("步骤参数应当合法");
     if let Some(键) = 幂等键 {
         step.set_idempotency_key(键);
     }
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_recovery.rs:323:
     repo.save_task(&task).unwrap();
 
     let mut 别人的 = Task::new("v-people-别人", "t-other", "chat").expect("任务参数应当合法");
-    别人的
-        .transition_to(TaskStatus::Validating)
-        .unwrap();
+    别人的.transition_to(TaskStatus::Validating).unwrap();
     别人的.transition_to(TaskStatus::Pending).unwrap();
     别人的.transition_to(TaskStatus::Running).unwrap();
     repo.save_task(&别人的).unwrap();
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_recovery.rs:349:
         命名步骤(1, "写正文", StepStatus::Pending, None),
     ];
     match decide_recovery(&task, &steps) {
-        RecoveryDecision::NeedsHuman { step_seq, reason, .. } => {
+        RecoveryDecision::NeedsHuman {
+            step_seq, reason, ..
+        } => {
             assert_eq!(step_seq, 0, "挡人的是那条没键的分支");
             assert!(reason.contains("幂等键"), "{reason}");
         }
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_recovery.rs:422:
         命名步骤(1, "写正文", StepStatus::Completed, None),
     ];
     match decide_recovery(&task, &steps) {
-        RecoveryDecision::NeedsHuman { step_id, reason, .. } => {
+        RecoveryDecision::NeedsHuman {
+            step_id, reason, ..
+        } => {
             assert_eq!(step_id, "step-0");
             assert!(reason.contains("换过了"), "{reason}");
         }
```

## tauri-build.log
```

> v-people-desktop@0.1.0 desktop:build
> tauri build --ci --bundles deb

        Info Looking up installed tauri packages to check mismatched versions...
     Running beforeBuildCommand `npm run build`

> v-people-desktop@0.1.0 build
> tsc --noEmit && vite build

[36mvite v6.4.6 [32mbuilding for production...[36m[39m
transforming...
[32m✓[39m 115 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:742:0:
      742 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-CTp2f5DC.css  [39m[1m[2m 33.49 kB[22m[1m[22m[2m │ gzip:   5.44 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DxtkCeDi.js   [39m[1m[2m408.79 kB[22m[1m[22m[2m │ gzip: 123.41 kB[22m
[32m✓ built in 1.65s[39m
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 1m 22s
       Built application at: /home/runner/work/v-people/v-people/target/release/v-people-desktop
        Info Patching /home/runner/work/v-people/v-people/target/release/v-people-desktop with bundle type information: deb
    Bundling v-people_0.1.0_amd64.deb (/home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb)
    Finished 1 bundle at:
        /home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb (8.34 MiB)

```

## typecheck.log
```

> v-people-desktop@0.1.0 typecheck
> tsc --noEmit

```

## vite-build.log
```

> v-people-desktop@0.1.0 build
> tsc --noEmit && vite build

[36mvite v6.4.6 [32mbuilding for production...[36m[39m
transforming...
[32m✓[39m 115 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:742:0:
      742 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-CTp2f5DC.css  [39m[1m[2m 33.49 kB[22m[1m[22m[2m │ gzip:   5.44 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DxtkCeDi.js   [39m[1m[2m408.79 kB[22m[1m[22m[2m │ gzip: 123.41 kB[22m
[32m✓ built in 1.74s[39m
```

## vitest.log
```

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 settings 渲染对应页面
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 settings 渲染对应页面
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 settings 渲染对应页面
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m未知路径回落到主界面
[22m[39mAn update to MainPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act
An update to MainPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act
An update to MainPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m主界面不会在其它路径上误命中
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m主界面不会在其它路径上误命中
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m主界面不会在其它路径上误命中
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 249[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 7[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 5[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m415 passed[39m[22m[90m (415)[39m
[2m   Start at [22m 06:26:42
[2m   Duration [22m 40.80s[2m (transform 1.83s, setup 2.31s, import 4.92s, tests 18.72s, environment 10.87s)[22m

```

## windows-test.log
```
test 引用到的知识会跟着回答一起记下 ... ok
test 提问不相关时不会硬塞记忆 ... ok
test 没有发布人格时发消息会报错 ... ok
test 空消息会被拒绝 ... ok
test 第一条消息会定下会话标题 ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.49s

[1m[92m     Running[0m tests\creation_commands.rs (target\debug\build\v-people-desktop/b7282b8fe2268c3c\out\creation_commands-b7282b8fe2268c3c.exe)

running 9 tests
test 不是音色的供应方不算音色 ... ok
test 停用的音色供应方不算配了 ... ok
test 没有生效人格就不许起创作 ... ok
test 没配音色时体检要说出缺哪一项 ... ok
test 空的任务标识不许重跑 ... ok
test 体检前先把身份契约导出来 ... ok
test 设置页配的音色密钥引用要认 ... ok
test 空的创作请求当场被拒 ... ok
test 起了创作就有任务行 ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.40s

[1m[92m     Running[0m tests\diagnostics_commands.rs (target\debug\build\v-people-desktop/e0c2872de3086f7b\out\diagnostics_commands-e0c2872de3086f7b.exe)

running 3 tests
test 日志能列出来 ... ok
test 有待应用的迁移时启动会先自动备份 ... ok
test 诊断报告说清实例现状 ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.18s

[1m[92m     Running[0m tests\empowerment_loop.rs (target\debug\build\v-people-desktop/f0a6d435cd0548a4\out\empowerment_loop-f0a6d435cd0548a4.exe)

running 2 tests
test 沉淀的技能默认停用_不抢正常对话 ... ok
test 做完一件事能沉淀成技能并被选中 ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.42s

[1m[92m     Running[0m tests\execution_options.rs (target\debug\build\v-people-desktop/3b5a051695c2c392\out\execution_options-3b5a051695c2c392.exe)

running 6 tests
test 选了不存在的人格版本跑不起来 ... ok
test 选了别家供应方的模型档案会被拒 ... ok
test 选了模型档案就按档案跑 ... ok
test 选了知识范围就只检索该分类 ... ok
test 选了记忆范围就只带该类型的记忆 ... ok
test 选项会跟着任务落库 ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 5.14s

[1m[92m     Running[0m tests\governance_commands.rs (target\debug\build\v-people-desktop/931ba440bfe45f65\out\governance_commands-931ba440bfe45f65.exe)

running 17 tests
test 从反馈生成提案后提案列表里能看到 ... ok
test 任务做完能提出技能提案并发布成技能版本 ... ok
test 审批并发布后有发布记录且新版本生效 ... ok
test 回滚会发布新版本并记下已回滚 ... ok
test 审计事件记着每一步 ... ok
test 对回复的反馈会指回那条回复 ... ok
test 找不到的回复不能提反馈 ... ok
test 按分类筛选反馈 ... ok
test 按状态筛提案 ... ok
test 提交评测后能看到门禁结论 ... ok
test 新建提案能指定改哪一项 ... ok
test 核心立场只增不减时漂移是关注档 ... ok
test 概览给出通过率与漂移档位 ... ok
test 没批准的提案发不出去 ... ok
test 漂移检查在只改语气时是正常 ... ok
test 纠正分类后归属跟着变 ... ok
test 记录反馈能列出来并带上分类 ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 12.51s

[1m[92m     Running[0m tests\help_commands.rs (target\debug\build\v-people-desktop/d8ce25a9eb90ef96\out\help_commands-d8ce25a9eb90ef96.exe)

running 5 tests
test 手册标题取自正文首行 ... ok
test 手册正文就是仓库里那一份 ... ok
test 手册覆盖安装到限制的七节 ... ok
test 资源目录里有手册就读资源目录那份 ... ok
test 资源目录里没有手册就用内嵌那份 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests\home_commands.rs (target\debug\build\v-people-desktop/1bbaeee7ba411f62\out\home_commands-1bbaeee7ba411f62.exe)

running 3 tests
test 最近活动带着类别与时间 ... ok
test 成长评分是门禁通过率并带着趋势 ... ok
test 首页能读出数字人与关键数据 ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.62s

[1m[92m     Running[0m tests\instance_info.rs (target\debug\build\v-people-desktop/53f8bdb2a55b2097\out\instance_info-53f8bdb2a55b2097.exe)

running 5 tests
test 命令名与前端调用一致 ... ok
test 序列化字段名与前端契约一致 ... ok
test 初始化后的实例能读出信息 ... ok
test 显示名经由仓储接口实时读取 ... ok
test 重复初始化不重复创建数字人 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.52s

[1m[92m     Running[0m tests\instance_lock.rs (target\debug\build\v-people-desktop/6861c833f75c10f1\out\instance_lock-6861c833f75c10f1.exe)

running 3 tests
test 同一个数据目录开不了第二个实例 ... ok
test 实例退出后同一个目录能再开 ... ok
test 锁冲突时要能说出是哪个目录 ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.61s

[1m[92m     Running[0m tests\knowledge_commands.rs (target\debug\build\v-people-desktop/083c87e01d197ffa\out\knowledge_commands-083c87e01d197ffa.exe)

running 13 tests
test 从文件导入后原始文件落到资产目录且来源指向它 ... ok
test 从文件导入后可以检索到内容 ... ok
```

