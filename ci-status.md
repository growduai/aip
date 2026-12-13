# CI 流水线结果

- 提交：`c0e178d75e86b35fb4cc7955a73745aa997a55be`
- 分支：`main`
- 运行：49081301083（第 1 次尝试）
- 时间：2026-12-13T07:31:22Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | failure | guard = success / guard tests = failure |
| 静态检查 | success | clippy = success / rustfmt = failure（差异 1316 处，只报告不拦截） |
| 依赖审计 | success | cargo audit = success / npm audit = success |
| 桌面安装包打包（Linux） | success | tauri build = success |
| 桌面安装包打包（Windows） | success | tauri build = success / 桌面壳用例 = success |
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
[1m[92m    Finished[0m `dev` profile [unoptimized] target(s) in 27.38s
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

OK: 2167 项检查全部通过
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
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Finished[0m `test` profile [unoptimized] target(s) in 16.58s
[1m[92m     Running[0m tests/engine_contract.rs (target/debug/build/vp-application/93dee55d03daf2fb/out/engine_contract-93dee55d03daf2fb)

running 40 tests
test aid改了字段上限平台跟着改 ... ok
test aid改了判据平台跟着改 ... ok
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
test aiv的每条子命令都认平台给的参数 ... ok
test aiv的派生用契约层那套退出码 ... ok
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
test 平台写出来的稿子编得出内容单元 ... ok
test 撞保留名的稿平台自己就拦住 ... ok
test 平台的母稿树照着aid的形状写 ... ok
test 期目录的产物名照aiv声明的来 ... ok
test 母稿的字段上限照aid声明的契约来 ... ok
test 钉住的地址就是钉住的那个仓 ... ok
test 骨架的形状照aiv声明的来 ... ok
test 档位词汇照aiv声明的来 ... ok

test result: ok. 40 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.43s

```

## engine-deps.log
```
Requirement already satisfied: pip in /opt/hostedtoolcache/Python/3.11.18/x64/lib/python3.11/site-packages (26.3)
Collecting pip
  Downloading pip-26.3.1-py3-none-any.whl.metadata (4.6 kB)
Downloading pip-26.3.1-py3-none-any.whl (2.0 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 2.0/2.0 MB 34.8 MB/s  0:00:00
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
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 828.0/828.0 kB 118.3 MB/s  0:00:00
Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl (16.9 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 16.9/16.9 MB 89.4 MB/s  0:00:00
Installing collected packages: pyyaml, numpy

Successfully installed numpy-2.4.6 pyyaml-6.0.4
```

## guard-tests.log
```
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

======================================================================
FAIL: test_手册的平台行漏掉Linux会红 (test_check_docs_consistency.目标平台.test_手册的平台行漏掉Linux会红)
----------------------------------------------------------------------
Traceback (most recent call last):
  File "/home/runner/work/v-people/v-people/tools/test_check_docs_consistency.py", line 1685, in test_手册的平台行漏掉Linux会红
    self.改(
  File "/home/runner/work/v-people/v-people/tools/test_check_docs_consistency.py", line 1643, in 改
    self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟文档脱节了")
AssertionError: '| 平台 | Windows、Linux（macOS 不在本轮范围） |' not found in '# v-people 用户手册\n\n> 面向用 v-people 的人：不写代码，只管用。\n> 想改代码、看架构的，看 [`ui-debugging-guide.md`](ui-debugging-guide.md)（开发调试）\n> 与 [`contributing.md`](contributing.md)（参与贡献）。\n\n| 属性 | 内容 |\n|---|---|\n| 适用版本 | v-people 0.1.0（应用标识 `cn.growduai.vpeople`） |\n| 平台 | Windows、Linux（macOS 不在交付范围） |\n| 文档地位 | 用户操作说明；功能契约以 `docs/kernel.md` 与 `docs/ui.md` 为准 |\n| 在哪看 | **随应用打包**：顶栏「帮助」打开的就是这份 |\n| 更新日期 | 2026-12-12 |\n\n## 本手册怎么用\n\n第一次使用：按“安装 → 首次打开 → 配置模型/引擎 → 完成一个任务”顺序操作。日常使用：查第 3 章。隐私和数据迁移：查第 4、5 章。遇到问题：先看第 6 章，再按需生成诊断信息。\n\n文中会区分三种状态：**已提供**（界面和后台都有实现）、**需配置**（功能存在，但依赖引擎/供应方/凭据）、**规划中**（尚未开放）。设计文档里的路线图不能当作当前版本的功能承诺。\n\n---\n\n# 1. 安装\n\n## 1.1 现在怎么装\n\n**Windows（NSIS `.exe`）与 Linux（`.deb`）安装包由项目发布流程构建。** 请从项目正式发布页或维护者提供的发布渠道获取，并核对该版本的说明与校验信息；CI 工作流的临时 Artifacts 是构建产物，不等同于面向用户的正式发行版。**现阶段去哪儿拿**：流水线每次构建的 Artifacts 里，Windows 的包叫 `desktop-bundle-windows`，Linux 的叫 `desktop-bundle-linux`——在流水线运行页面的 Artifacts 一栏按这两个名字下载。\n\n**它们没有代码签名**——签名要证书，仓库里放不了（Windows 要 Authenticode 证书）。\n没签名的安装包照样能装，只是系统会弹一句「未知发布者」的告警。\nmacOS 不在交付范围：那边的安装包要签名与公证，证书放不进仓库。\n\n也可以**从源码跑起来**：\n\n```bash\n# 1. 装 Rust（需要 1.90+）与 Node.js（需要 20+）\n# 2. 装依赖\ncd v-people\ncargo install tauri-cli --version "^2"\nnpm --prefix apps/desktop install\n\n# 3. 起桌面端\nnpm --prefix apps/desktop run tauri:dev\n```\n\n详细的每一步、环境变量、常见报错见 [`ui-debugging-guide.md`](ui-debugging-guide.md) §2、§3。\n\n## 1.2 装完第一次打开\n\n第一次打开会走**首装向导**（4 步）：\n\n1. **欢迎使用**——说明接下来要建什么\n2. **起名字**——数字人叫什么\n3. **定调子**——角色定位、说话语言、核心边界（至少一条不能越的线，比如「不编造技术事实」）在这一步一起定\n4. **准备就绪**——复述一遍，点「开始使用」后人格才存草稿并发布\n\n走完向导会把这份人格**存草稿并发布**——发布完才能对话（对话要有人格版本才能跑）。\n之后向导不再出现；改人格去**人格页**。\n\n## 1.3 装在哪\n\n| 东西 | 位置 |\n|---|---|\n| 程序 | 源码目录（开发模式）或系统应用目录（打包后） |\n| 数据 | Windows `%APPDATA%\\cn.growduai.vpeople`；Linux `~/.local/share/cn.growduai.vpeople` |\n| 密钥 | `~/.config/v-people/credentials.toml`（**不在数据目录里**——见 §4） |\n\n数据目录里长这样：\n\n```text\n<实例根目录>/\n├── data/\n│   ├── vpeople.sqlite      ← 数据库：人格、知识、记忆、任务、产物、审计\n│   ├── works/              ← 作品根：母稿树、身份契约、期节目录\n│   ├── assets/             ← 产物文件（文章、音频、图片……）\n│   ├── models/             ← 模型缓存\n│   ├── logs/               ← 运行日志\n│   ├── backups/            ← 备份包\n│   ├── temp/               ← 临时文件\n│   └── restore-pending/    ← 待恢复区（恢复发起后、重启前）\n└── config/                 ← 实例配置\n```\n\n设置页「数据管理」里能直接看到这些路径。\n\n---\n\n# 2. 配置\n\n## 2.1 配模型供应方\n\n设置页 → **模型配置** → 新增供应方：\n\n| 填什么 | 说明 |\n|---|---|\n| 标识 | 自己认得出就行，比如 `minimax` |\n| 种类 | `llm` / `embedding` / `asr` / `tts` / `image` / `video` |\n| 地址 | 端点地址；填了 `api.minimax` 会按开放平台那套走 |\n| 密钥引用 | **不是密钥本身**，是「密钥在哪」的引用，见下 |\n\n凭据通过密钥引用读取。可用的引用格式和凭据存放位置以当前安装包的“设置 → API Key 管理”帮助为准；不要把密钥直接填进普通配置、截图或日志。\n\n**凭据文件格式示例（仅在当前构建支持该凭据后端时使用）**：\n\n```text\nenv:变量名                ← 读环境变量\nkeychain:服务名:账号名     ← 读系统钥匙串（仅 macOS 有实现，交付的两个平台解析不出来）\n```\n\n或者直接写在凭据文件里：\n\n```toml\n# ~/.config/v-people/credentials.toml\n[minimax]\napi_key = "sk-..."\nbase_url = "https://api.minimax.io/v1"\nmodel = "MiniMax-M3.1-Flash"\n```\n\n存进钥匙串（macOS 的实现，交付的两个平台不走这条）：\n\n```bash\nsecurity add-generic-password -s minimax -a owner -w \'sk-...\'\n```\n\nWindows 与 Linux 用的是这三条路里的前两条：环境变量或凭据文件。\n\n## 2.2 配模型档案\n\n供应方是「哪家公司」，模型档案是「用哪个模型、调到什么程度」：\n\n| 字段 | 说明 |\n|---|---|\n| 模型标识 | 如 `MiniMax-M3.1-Flash` |\n| 温度 | 0 最稳，1 以上更发散 |\n| 上下文窗口 | 这次能塞多少字 |\n| 超时（毫秒） | 多久算超时 |\n\n没配供应方也能用——本地 mock 供应方会顶上，但生成的东西是假的。\n\n## 2.3 知识核验的层\n\n设置页 → **知识核验设置**：\n\n| 层 | 能不能关 | 管什么 |\n|---|---|---|\n| L0 确定性核验 | **不能**（恒开） | 校验和、解析、原文回溯 |\n| L1 结构核验 | **不能**（恒开） | 元数据完整度、去重、时效 |\n| L2 语义核验 | 能，**默认关** | 模型判定内容对不对；开启前会先说清会发送什么 |\n| L3 人工复核 | 触发式 | 分歧条目、进人工队列 |\n\n**L2 开启前有确认提示**——它会把「当前条目 + 原文片段」发到远程模型，费用也走远程。\n\n## 2.4 隐私开关\n\n设置页 → **隐私配置**：\n\n| 开关 | 默认 | 管什么 |\n|---|---|---|\n| 敏感信息过滤 | **开** | 过滤掉敏感内容 |\n| 允许远程模型调用 | 关 | 关了就不往远程发 |\n| 允许发送知识片段 | 关 | 关了就不把知识条目正文发出去 |\n| 允许发送记忆上下文 | 关 | 关了就不把长期记忆发出去 |\n\n**默认是保守的**：三个「允许」都关着，要往外发东西得自己开。\n\n## 2.5 配三个仓的路径\n\n「数字创作人」这条流水线要用三个引擎仓。\n\n**它们不在安装包里，要另外装。** 应用能做的是帮你配路径、查依赖、看版本对不对，\n装引擎这一步得你自己来。\n\n| 仓 | 干什么 | 在哪儿拿 |\n|---|---|---|\n| aim 仓 | 形象契约与形象素材（身份体检、母稿的人格提示） | `https://github.com/growduai/aim.git`（公开） |\n| aid 仓 | 图文编译（校验母稿树、产出内容单元与图文件） | `https://github.com/growduai/aid.git`（私有，要令牌） |\n| aiv 仓 | 出片流水线（骨架 → 配音 → 分镜 → 渲染 → 合成） | `https://github.com/growduai/aiv.git`（私有，要令牌） |\n\n**拉哪一版**：产品核对过的那一版——提交号钉在 `docs/kernel.md` §2.12.3 的表里。\n装完不用自己记那个号：体检会拿你手上那一版跟它比，\n对不上就报「提醒」，并把**该去哪儿拿那一版**一起写出来\n（地址是「去哪儿拿」，提交号是「拿哪一版」，两样缺一样就没法照着做）。\n\n**在应用里配**：设置页的「引擎」那一块，三个仓的路径各一个输入框，\n再填一个跑引擎脚本的解释器（**要 3.7 以上**；图文编译那步走 aid 的\n统一入口，要 **3.11+**——不够新时体检的能力目录那步会拦住）。\n填完点「保存引擎配置」。\n\n**这里配的解释器就是创作时用的那一个**：体检与创作跑的是同一个解释器——\n体检说「通过」，创作就起得来。两处不会各用各的。\n\n**用环境变量也行**：`VP_AIM_DIR`、`VP_AID_DIR`、`VP_AIV_DIR`，\n外加 `VP_PYTHON`（解释器）。\n\n```sh\nexport VP_AIM_DIR=/work/ai/growudai/aim\nexport VP_AID_DIR=/work/ai/growudai/aid\nexport VP_AIV_DIR=/work/ai/growudai/aiv\nexport VP_PYTHON=/usr/bin/python3.11\n```\n\n**两档都配了谁生效**：应用里填的优先——那是你明确表达的意图；\n环境变量是给没有界面的人（CI、脚本）留的口子。设置页的「引擎」那一块\n会告诉你**现在用的是哪一个**。\n\n**两档都没配时的第三档**：Linux 上是本机那个固定路径；\nWindows 上那个路径不存在，改成从 `PATH` 里找一个 3.7 以上的解释器\n（每个候选都要真的跑一下探针验版本）。**一个都找不到就是「没配」**——\n那一句「没配解释器（去设置页的「引擎」那一节填）」就是给这种情况的。\n\n**体检**：设置页点「体检」，会真的去跑一遍，逐项给结论：\n\n- 解释器在不在、是不是 3.7 以上（图文编译要 3.11+，不够新时能力目录那步会拦住）；\n- `PyYAML`（aid 的校验脚本要它）与 `numpy`（aiv 的 CLI 要它）能不能 import；\n- 三个仓在不在、关键入口文件在不在；\n- **各引擎的能力目录与能力探针**——aid 与 aim 从各自统一入口的\n  `capabilities --json` 读引擎自己声明的目录，再挑创作时真会调的那几条\n  逐条试「能不能起来」；aid 那两条在用的还得**声明接受运行信封**\n  （说了不收或没说，`--help` 起得来也不放行）；aiv 的能力目录与\n  各平台适配命令同理。探的全是创作时**真会调**的那条命令：\n  体检说「通过」，创作就起得来；探针超时或被中断是「未知」，\n  不得当「通过」；\n- **aid 运行信封的空转探针**——递一份故意坏掉的请求跑 `aid run`，\n  看它按「请求坏了也交一份结果」的规矩交不交 usage 结果。\n  不碰任何真输入，几毫秒就有答案；图文编译走的就是这条路，\n  信封不应答，体检先红。\n- 各个仓的版本对不对。\n\n结论分四档：**通过 / 不通过 / 提醒 / 未知**。版本对不上是「提醒」不是「不通过」——\n版本不一样不等于装坏了；探针超时是「未知」不是「通过」——\n说不准的结果不许当成能跑。\n\n**没配就报错，不猜目录**：缺哪一个仓，那一步就说「没配 X 仓的路径」，\n并指路到设置页的「引擎」那一块——平台不会替你在某个地方新建目录，\n也不会把产物写到自己都不知道的地方去。\n\n## 2.6 配本机推理服务\n\n设置页 → **模型配置** → **本地模型**：\n\n| 填什么 | 说明 |\n|---|---|\n| 本地模型地址 | 本机推理服务的 OpenAI 兼容基址，填到 `/v1` 那一层 |\n\n比如 Ollama：`http://127.0.0.1:11434/v1`；LM Studio：`http://127.0.0.1:1234/v1`。\n\nOllama / vLLM / LM Studio 都提供 OpenAI 兼容的那两个入口，所以填个地址就够用。\n\n- **没有密钥这一项**：本机服务默认没有密钥，也不会凭空造一个发出去。\n- **「读模型列表」是真的发请求**（`GET {地址}/models`）：读回来的是服务自己报的清单。\n  连不上就报错，不会拿一个空列表冒充「服务上就这些模型」。\n- **「状态检查」真的去连一下**：结论只有两种——连上了，或者连不上（外加一句为什么）。\n- **清单里每个模型一个「用它」**：点了就存成模型档案，本供应方才启用。\n  没选模型的本地供应方不启用：拿一个猜的模型名去调，只会得到一句看不懂的\n  「没这个模型」。\n\n**本地优先**：本地供应方（启用 + 选了模型）→ 远程供应方（配了端点与密钥）→ 本机 mock。\n本机跑得快、不花钱、不外发；远程照样能配。\n\n**先确认服务起来了**（Ollama 为例）：\n\n```bash\nollama serve\ncurl http://127.0.0.1:11434/v1/models\n```\n\n## 2.7 配声音\n\n**在创作工坊页的「声音」那一栏**，不在设置页——设置页管的是供应方与模型档案。\n\n| 填什么 | 说明 |\n|---|---|\n| 音色标识 | 引擎认的音色标识 |\n| 音调 | -12～12，留空不调 |\n| 语速 | 0.5～2.0，留空不调 |\n| 情绪 | 开心、平静……留空不指定 |\n\n**存一次就是新的一版**：旧版还留着，产物记着自己用的是哪一版。\n\n**没配音色就不配音**：创作工坊会写明「未启用（未配置音色）」，不拿别的东西凑。\n\n## 2.8 设工具配额\n\n设置页 → **工具** → 每个工具一行配额：\n\n| 填什么 | 说明 |\n|---|---|\n| 窗口内最多调 | 窗口内最多调几次 |\n| 窗口（秒） | 窗口多长 |\n\n**两个一起填**——只填一个说不清「多久调几次」，界面会拦下来。\n\n**只给执行通道这个入口**：内部工具不走执行器，给它配额就是「看着能管其实管不着」。\n\n**剩余次数是后端数出来的**：界面上写「30 秒内最多 5 次 · 已发起 2 次 · 还剩 3 次」，\n数字来自审计表里的真实调用记录，不是界面上自己记的数。两个都留空 = **不限**。\n\n**配额是执行器的第五道闸**：权限、配额、人工确认、超时、审计——五道闸都得过，\n少一道就是「看着能用其实不能」。\n\n## 2.9 配用户自定义工具\n\n设置页 → 「用户自定义工具」：把你自己挂的 HTTP 接口登记进来，数字人就能调它。\n\n- **形态只支持 HTTP**：填名称、网址、方法与权限（读 / 写 / 执行 / 发布）\n- **密钥只填引用**（`env:变量名` 这种写法），不把密钥本身写进配置——\n  密钥的管理走 2.1 那一套\n- **写的方法要逐次批准**：读本地的可以真跑，写数据的每一次都要人点头\n- 配额在上一节「设工具配额」里配；每次调用都进审计\n\n---\n\n# 3. 使用\n\n## 3.1 主界面：一个数字人的工作台\n\n主界面（`/`）是枢纽——派活、提问都从这里发生；**提案的审批不在主界面**，在人格进化页（见「人格成长」一节）。\n\n```text\n┌──────────────┬───────────────────────────┬───────────────┐\n│ 它会什么      │                           │ 它是谁        │\n│  知识问答     │                           │  人格 [去编辑] │\n│  技术文章     │        对话流             │  知识 [去编辑] │\n│  视频脚本     │                           │  记忆 [去编辑] │\n│ ──────────   │                           │  技能 [去编辑] │\n│ 历史          │                           │               │\n│  会话         │                           │ 本次          │\n│  进行中的任务 │                           │  模型 / 人格版 │\n│  最近活动     │                           │  技能版 / 工具版 │\n│              │  ┌─────────────────────┐  │               │\n│              │  │ 派个活，或说句话      │  │ 这次学会的     │\n│              │  │            发送 ↑   │  │  [固化为技能]  │\n│              │  └─────────────────────┘  │               │\n└──────────────┴───────────────────────────┴───────────────┘\n```\n\n**唯一输入框**：派活与提问都从它走（提案的提交评测、批准与发布在进化页）。\n\n**左栏「它会什么」**是技能列表——技能是这个数字人会做的活（知识问答、技术文章、视频脚本、网页速览……）。点一个，右栏就切到它的详情：收什么、给什么、要什么权限、走过哪些版本。\n\n**左栏「历史」**是会话、进行中的任务、最近活动。\n\n**右栏**是只读快照 + 「去编辑」入口：**改数据在详情页改**（人格、知识、记忆各一页），主界面只负责告诉你「该去哪一页」。右栏还有两块：\n\n- **形象体检**：点「体检形象」就跑引擎的体检（`aim doctor`），**报告原样显示**——缺什么、缺多少，照引擎说的显示，不另编一套说法。体检前平台先把当前身份导成引擎要的格式，导不出来（比如还没配音色）会把缺的那一项说出来，并指到创作工坊的「声音」那一栏。\n- **关键数据**：对话次数这类实打实从库里数出来的数字；还没有就是还没有，不拿零充数。\n\n## 3.2 挑一个技能用\n\n技能可以按任务类型自动挑（同类任务里**最近动过的先用**），也可以在技能详情里点「用这个技能做下面的活儿」**指定**——指定了接下来的消息就用它，输入框上方会显示当前用的是哪个，可以「不指定」取消。\n\n## 3.2.1 看一个技能跑过哪些任务\n\n在主界面点左栏的一个技能，右栏的技能详情里有一块「**用它跑过的任务**」——\n这个技能被登记过哪些任务、每次用的是哪一版（`docs/kernel.md` §7.6）。\n\n一个都没有就写「没有任务登记过这个技能」；查不出来就写出错——\n不会拿一个空列表冒充「没跑过」。\n\n设置页的「工具」那一块里，每个工具都有「**看用过它的任务**」，\n列的是这个工具出现在哪些任务里。工具有两个来源，列表里分得清：\n\n- **登记过**：这次的计划里有它，但不一定真调了\n- **真的调过**：这一步确实调了它\n\n## 3.3 对话页\n\n对话页（`/chat`）是主界面的完整展开：**同一套会话数据**，看到的是同一段对话。右侧「对话上下文」显示**这次真的冻结下来的上下文**——人格版本、知识快照、引用到的知识、用了哪些记忆、模型与提示模板版本。不是界面上另编的一套说法。\n\n每条回复下面可以：反馈（有帮助 / 没帮助 / 修改回答 / 加入知识库 / 生成记忆 / 提改进建议）。\n\n**数字人的回复按 Markdown 排**——标题、列表、表格、代码块都摊开成能读的样子。\n你自己发的话原样显示：`**` 就是两个星号，不是粗体。\n\n**「修改回答」不改写历史**——改写后的内容作为反馈证据留着，原消息不动。\n\n## 3.4 知识页\n\n- **导入**：粘贴文本或选文件（`.md` / `.txt` / `.pdf` / `.docx`）\n- **核验**：每条条目带核验状态，展开看逐层结论\n- **逐层有依据**：每一层还带说明（哪条判据没过）、核验人与核验时间\n- **没跑过的层显示「没核过」**：不显示成「通过」，也不显示核验人\n- **待复核**：`flagged` 的条目进「待复核」分组，逐条通过 / 驳回\n- **裁决有记录**：裁决完，这一层的结论、核验人与时间都会更新\n- **重新处理**：重建索引与向量（索引坏了、向量没建上的时候用）\n- **本次导入启用语义核验**：导入表单里有个独立勾选——L2 语义核验默认整体关着\n  （见 2.3），这里可以**只对这一条**打开；没打开的导入不受影响\n\n## 3.5 记忆页\n\n- 长期记忆**左边**列着，**右边**是治理（冲突检测与裁决）\n- 自动提取的记忆只是**候选**，要人在记忆页确认才进长期记忆\n- 每条能**看来源**、**修改**、**合并到另一条**、**标记失效**\n- **删除 = 标记失效**——记忆生命周期里没有物理删除态\n\n## 3.6 创作工坊\n\n选人格版本、知识范围、记忆范围、模型档案 → 生成 → 产物进「我的作品」。\n\n**生成是一条三步流水线**：写母稿 → 图文编译 → 成片。点「生成」后任务在\n后台跑，主界面的对话流区域里有一条**创作流时间线**，三步各画一行——\n跑到哪一步、成了还是败了一眼能看到。\n\n- **失败那一步能单独重跑**：母稿没变的步不重做。重跑的波及范围按步骤\n  依赖算——依赖它的那些步会跟着重跑，按钮上写清「重跑这一步，以及依赖\n  它的那些步骤」；上游的产物原样复用，不白花一遍钱。\n- **重跑是追加记录**：同一步跑过几次，任务详情里按「第 N 次尝试」分得清，\n  旧的那次留着，不会冒充这次的结果。\n\n**每一单创作先过一道「批准闸」**：跑之前平台会把这次的计划\n（要跑哪几步、各依赖谁、有没有对外的动作）核一遍。**全部在本地做的\n创作按产品策略自动批准**，你不用点任何东西；哪一天计划里有对外\n的步骤（要发到外面去的），就得你点头才跑——驳回是终态，理由必填。\n批准记的是「哪一版计划」：计划改了，旧的批准作废，得重新批。\n「详情」里的**计划版本**就是这次跑的是哪一版。\n\n**步骤的执行顺序按依赖算**：没有依赖关系的步骤会同时跑；\n一步失败挡住的只是**依赖它的**那些步，别的分支照跑。\n任务详情里每一步都写着它依赖谁、第几次尝试、产物从哪来。\n\n**任务管理面板**在创作工坊页：每条任务列标题、类型、创建时间与当前状态，\n能暂停、继续、取消、重试、删除；「详情」里看这次用的模型、人格版本、\n计划版本与每一步的产物。\n\n**重启后没跑完的任务进「待恢复」**：系统按每一步的幂等性给决策，列表里\n写清是「从第 N 步继续」「重试第 N 步」还是「需要人工处理」。有一种决策要\n特别注意——**「对外提交结果不确定，先去核实」**：那一步可能已经把东西\n发出去了（比如发到公众号），机器不会替你重发；先去外面的系统核实有没有\n发出（公众号就去草稿箱看），确认没发出去才重发，重发要重新确认。\n\n**产出按 Markdown 排**，母稿的标题、列表、代码块摊开成能读的样子。\n\n**母稿的长度上限照 aid 仓声明的来**：标题与描述各能有多长，\n读的是 aid 仓里的 `rules/content-contract.json`——aid 改了上限，\n平台这边跟着改，不会拿旧上限写稿子。超限的稿子**不写出去**，\n当场说清超了多少。\n\n作品抽屉：创作工坊页底部「我的作品」右上角「查看全部」打开全局抽屉，能按**模态**（文本 / 图像 / 音频 / 视频）与**时间**（最近 7 天 / 最近 30 天）筛。抽屉里能：预览、播放、导出、编辑（生成反馈）、**发到公众号**。\n视频的「播放」放的是产物文件里已有的东西——**目前视频产物是分镜清单 + 封面帧，不是真 mp4**；真 mp4 要等真实视频供应方接上。\n\n## 3.7 进化页\n\n人格的治理闭环：**反馈 → 提案 → 评测 → 审批 → 发布 → 回滚**。\n\n- 「固化为技能」只生成一条**变更提案**，不入库——沉淀要走治理，人去进化页批准、发布后才算数\n- 刚沉淀出来的技能**默认停用**，得看得见它躺在那儿\n- 评测概览给通过率与趋势；漂移检查分「正常 / 关注 / 越界」，越界会阻断自动发布\n\n## 3.8 发到公众号\n\n作品抽屉 →「发到公众号」→ **点「确认发到草稿箱」**才发。\n\n**发布走的是「执行通道」**：通道是数字人对外做事的路子，每条通道带权限\n（读本地 / 走出本机）、配额与审计，设置页的「工具」里标出哪些是通道。\n目前只有微信公众号草稿箱一条发布通道；网页浏览这类只读的通道不用批准，\n写出去的通道每次都要人点头——批准一次性，发过这一篇，下一篇重新点。\n\n- **只写草稿，不群发**：群发撤不回，发不发由你在公众号后台自己决定\n- **批准一次性**：批准「发这一篇」不等于「批准以后都发」，下一篇要重新点\n- 凭据在凭据文件的 `[wechat]` 段：`app_id`、`app_secret`、`thumb_media_id`\n  （封面素材在公众号后台上传一次，把 media_id 配进来）\n- **限额照 aid 仓声明的来**：标题、正文、摘要各有多长，\n  读的是 aid 仓里的 `platforms/wechat/capability.toml`——\n  **所以发到公众号要配好 aid 仓的路径**（设置页的「引擎」那一节）。\n  超限了平台会先拦下来并说清超了多少，不会发出去让微信回一个看不懂的错码\n\n## 3.9 设置页\n\n设置页是**三个区域**（与界面规范的设置页「配置模块」表同一口径）：\n\n| 区域 | 分组 |\n|---|---|\n| 实例配置 | 诊断 · 最近日志 · 数据管理 · 备份恢复 |\n| 模型与能力配置 | 模型配置 · 模型档案 · 本地模型 · 语音配置 · 引擎 · 技能管理 · 工具 · 用户自定义工具 · 知识核验设置 |\n| 隐私配置 | 四个隐私开关 · API Key 管理 |\n\n## 3.10 顶栏「帮助」\n\n点顶栏的「帮助」，打开的就是**这份手册**——它随应用打包，不联网也能看。\n\n左边是目录（点一下跳到那一节），右边是正文。手册与安装包里的文件是同一份；\n改了仓库里的 `docs/user-guide.md` 得重新打包才看得到新内容。\n\n手册里指向开发文档（开发调试手册、贡献手册）的链接，在应用里是**文字**——\n那些文件是给改代码的人看的，没跟着打包进来。\n\n---\n\n# 4. 隐私\n\n## 4.1 数据都在本机\n\nv-people 是**单机单实例**的：没有账号系统、没有中心服务器、不联网也能查看编辑管理已有数据。你的数字人、它的知识、它的记忆，只在你这台机器上。\n\n## 4.2 什么会离开这台机器\n\n只有三件事，而且**默认都关着**：\n\n| 事 | 开关 | 默认 |\n|---|---|---|\n| 调远程模型 | 允许远程模型调用 | 关 |\n| 把知识条目正文发出去 | 允许发送知识片段 | 关 |\n| 把长期记忆发出去 | 允许发送记忆上下文 | 关 |\n\n开了之后发出去的是什么，要看具体开的是哪一项——L2 语义核验开启前会明确列出来。\n\n## 4.3 密钥不进数据目录\n\n密钥写在 `~/.config/v-people/credentials.toml` 或系统钥匙串里，**不在实例数据目录里**——备份会拷走数据目录，密钥不能跟着备份走。\n\n## 4.4 备份带走什么\n\n备份包 `vpeople-backup.zip` 里是：\n\n```text\nmanifest.json          ← 清单（版本、校验和）\ndatabase/vpeople.sqlite\nassets/\nconfig/\n```\n\n**`config/` 里的东西会跟着备份走**，密钥不会。\n\n---\n\n# 5. 备份、恢复与迁移\n\n## 5.1 建备份\n\n- **顶栏「备份」**：一键备份当前实例\n- **设置页 → 备份恢复**：建备份、列备份记录\n\n备份包是 zip（`vpeople-backup.zip`），含数据库的一致快照、资产与配置，并带 sha256 校验和。\n\n## 5.2 恢复\n\n设置页 → 备份恢复 → 对着一条记录点「恢复这份备份」。\n\n**恢复不会立刻覆盖正在用的数据库**：备份先摊到 `data/restore-pending/`，**重启应用后才生效**。这是故意的——运行中换库会坏。\n\n恢复前会查 schema 兼容性；迁移失败会保留原库并给出恢复路径，不会把你锁在外面。\n\n## 5.3 迁移到另一台机器\n\n**现下能走的是手工路径**（「迁移实例」这个一键功能还没有，界面规范里标着 UI-D20）：\n在旧机器上建一份备份，把备份包拷过去，在新机器上装好应用，用设置页的\n「恢复这份备份」指向那个包，重启。备份包含库、**资产目录**与配置；\n**作品目录 `data/works/`（母稿树、身份契约、期节目录）不在备份包里**，\n要按同一套数据目录手工带过去（见「装在哪」一节）。\n\n---\n\n# 6. 故障排查\n\n## 6.1 先看诊断\n\n设置页 → **诊断**：\n\n| 看到什么 | 说明 |\n|---|---|\n| 应用版本 / schema 版本 | 跟 `latest_schema_version` 对不上，说明迁移没跑完 |\n| 业务表数量 | 正常是 36 张；少了说明库不完整 |\n| 资产文件数与字节 | 产物丢了会这里对不上 |\n| 备份数 | 备份不在了会这里少 |\n| 当前供应方 | 没配供应方时这里是本地 mock |\n\n设置页 → **最近日志**：最近的运行日志（等级、时间、消息）。\n\n## 6.2 常见问题\n\n| 现象 | 多半是 |\n|---|---|\n| 启动就说「实例锁」被占 | 上一个实例没退干净。锁文件是 `data/instance.lock`，确认没有残留进程再删它 |\n| 对话没反应 / 报没人格 | 首装向导没走完，或人格草稿没发布——对话要有人格**发布版本** |\n| 生成的内容像模板 | 没配供应方，用的是本地 mock |\n| 报余额不足 / 401 | 密钥引用不对，或凭据文件里的 `api_key` 过期了 |\n| 知识导入失败 | 只支持 `.md` / `.txt` / `.pdf` / `.docx`；图片、音频、视频、URL 都还不支持 |\n| 检索不到刚导入的知识 | 还没重建索引与向量——知识页「重新处理」 |\n| 恢复后数据没变 | 恢复要**重启**应用才生效 |\n| 顶栏「帮助」打不开 | 手册随应用打包，不走网络。打不开先看设置页「诊断」里的日志 |\n\n## 6.3 活体验证\n\n想确认供应方、嵌入、重排是不是真的通，仓库里有现成的真机验证脚本（`apps/desktop/src-tauri/examples/`）：\n\n```bash\nCARGO_PROFILE_DEV_DEBUG=0 cargo run -p v-people-desktop --example minimax_live\nCARGO_PROFILE_DEV_DEBUG=0 cargo run -p v-people-desktop --example vpeople_live\n```\n\n用法见 [`ui-debugging-guide.md`](ui-debugging-guide.md) §3。\n\n---\n\n# 7. 当前已知限制\n\n| 限制 | 说明 |\n|---|---|\n| 安装包没有签名 | Windows 要 Authenticode 证书，仓库里放不了——装的时候会看到「未知发布者」的告警 |\n| macOS 不在交付范围 | 流水线里没有 macOS runner，没打过它的安装包；交付只出 Windows 与 Linux |\n| 手册随包分发，不随文档改动自动更新 | 改了 `docs/user-guide.md` 要重新编译打包才看得到 |\n| 对话不是流式 | 一次生成完才显示 |\n| 知识导入只支持四种格式 | 图片、音频、视频、URL 还不支持 |\n| 记住「删除记忆」= 标记失效 | 记忆生命周期里没有物理删除态 |\n| 发布只支持微信公众号草稿箱 | 别的渠道还没接；群发也没做 |\n\n---\n\n# 相关文档\n\n| 文档 | 角色 |\n|---|---|\n| [`ui-debugging-guide.md`](ui-debugging-guide.md) | 开发与调试：环境准备、启动、打包、排障 |\n| [`contributing.md`](contributing.md) | 参与贡献：规矩、流程、自检清单 |\n| `docs/kernel.md` | 领域 SSOT：人格契约、任务状态机、数据表、架构约束 |\n| `docs/ui.md` | 界面 SSOT：一级导航、页面布局、视觉规范 |\n| `docs/v-people-single-machine-architecture-v1.2.md` | 产品约束：单机部署、数据目录、隐私 |\n' : 注入点不在 docs/user-guide.md 里——测试跟文档脱节了

----------------------------------------------------------------------
Ran 459 tests in 6.267s

FAILED (failures=1)
```

## rust-test.log
```
test 暂停任务会记下暂停状态 ... ok
test 推进状态会落库 ... ok
test 运行时错误能透出仓储失败 ... ok
test 重试任务会计上重试次数 ... ok
test 非法转移不改变状态也不落库 ... ok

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
test 并行分支只待执行的从最早那条接着跑 ... ok
test 并行分支停在执行中没键的照样要人工处理 ... ok
test 并行分支多条失败取序号最小的那条重试 ... ok
test 并行分支里对外提交的结果未知压过别的分支 ... ok
test 执行中且有幂等键的步骤要重试 ... ok
test 待执行的步骤从该步继续 ... ok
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

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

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
[32m✓ built in 2.47s[39m
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 1m 28s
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
[32m✓ built in 2.25s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[33m 332[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 7[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 7[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m415 passed[39m[22m[90m (415)[39m
[2m   Start at [22m 07:21:03
[2m   Duration [22m 55.73s[2m (transform 2.07s, setup 3.27s, import 6.17s, tests 25.00s, environment 15.84s)[22m

```

## windows-test.log
```
running 13 tests
test 供应方详情只给非密信息 ... ok
test 供应方配置能存能列 ... ok
test 契约文件里的命令与注册的命令一一对应 ... ok
test 供应方里混进密钥明文时保存被拒 ... ok
test 实例目录清单齐活 ... ok
test 必开核验层关不掉 ... ok
test 模型档案能存能列并按供应方筛 ... ok
test 能力配置能挂在数字人上 ... ok
test 能力配置能读能列 ... ok
test 设开关后能读回来 ... ok
test 语义核验能显式打开 ... ok
test 读不存在的供应方详情会报错 ... ok
test 选用本地模型存成本地供应方的档案 ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.66s

[1m[92m     Running[0m tests\setup_commands.rs (target\debug\build\v-people-desktop/f9060a916c6c4664\out\setup_commands-f9060a916c6c4664.exe)

running 5 tests
test 改名后实例信息里也是新名字 ... ok
test 改名后状态里是新名字 ... ok
test 新实例要走向导 ... ok
test 标完之后不再走向导 ... ok
test 空名字改名会报错 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.01s

[1m[92m     Running[0m tests\skill_commands.rs (target\debug\build\v-people-desktop/dac81f412eaf8590\out\skill_commands-dac81f412eaf8590.exe)

running 7 tests
test 全新实例自带至少两个内置技能 ... ok
test 契约文件里的命令与注册的命令一一对应 ... ok
test 启停不存在的技能会报错 ... ok
test 技能版本能列出来 ... ok
test 技能能列出来 ... ok
test 技能能启停 ... ok
test 用户改过的内置技能不会被下次启动覆盖 ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.24s

[1m[92m     Running[0m tests\studio_commands.rs (target\debug\build\v-people-desktop/578e549cf3d61526\out\studio_commands-578e549cf3d61526.exe)

running 21 tests
test 产物溯源能追到模型人格知识与模板版本 ... ok
test 一次多模态表达产出多个模态并共享同一份内容中间层 ... ok
test 保存声音资产存的是新一版 ... ok
test 产物详情带着本体溯源与内容摘要 ... ok
test 契约文件里的命令与注册的命令一一对应 ... ok
test 创建创作任务后任务立刻落库并出现在列表里 ... ok
test 对不存在的任务运行会报错 ... ok
test 导出不存在的产物会报错 ... ok
test 导出产物会复制一份出来且不动原件 ... ok
test 我的作品列出全部产物 ... ok
test 没有身份资产时语音模态不出活 ... ok
test 空的创作要求会被拒绝 ... ok
test 读不存在的产物会报错 ... ok
test 读不存在的产物溯源不会报错但也没有内容 ... ok
test 读不存在的产物详情会报错 ... ok
test 读图像产物给的是base64 ... ok
test 读文本产物能拿到正文 ... ok
test 读视频产物给的是分镜清单正文 ... ok
test 跑创作任务会走完多步骤并把产物落盘 ... ok
test 身份资产能被列出来 ... ok
test 音调超范围保存会报错 ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 63.73s

[1m[92m     Running[0m tests\task_commands.rs (target\debug\build\v-people-desktop/77d4b299b9b1ae33\out\task_commands-77d4b299b9b1ae33.exe)

running 16 tests
test 列出任务可以按状态过滤 ... ok
test 任务详情包含步骤与执行上下文 ... ok
test 删除任务记录后任务没了但产物还在 ... ok
test 反查只认当前数字人的任务 ... ok
test 契约文件里列出的状态与状态机的十二个状态一致 ... ok
test 契约文件里的命令与注册的命令一一对应 ... ok
test 取消任务后状态变成已取消 ... ok
test 恢复扫描只报未完成的任务并给出继续决策 ... ok
test 按工具能查到登记过与真调过的任务 ... ok
test 按技能能查到这个技能跑过的任务 ... ok
test 暂停任务后状态变成已暂停 ... ok
test 未知的状态字符串会被拒绝 ... ok
test 没有未完成任务时恢复扫描返回空列表 ... ok
test 继续任务后回到排队状态 ... ok
test 读不存在的任务详情会报错 ... ok
test 重试任务后回到排队状态且重试次数加一 ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 11.43s

[1m[92m     Running[0m tests\tool_commands.rs (target\debug\build\v-people-desktop/02c6f9b289fe2660\out\tool_commands-02c6f9b289fe2660.exe)

running 18 tests
test 停用工具会记住 ... ok
test 写方法标出来要人点头 ... ok
test 启停不存在的工具会报错 ... ok
test 密钥只存引用不存密钥本身 ... ok
test 密钥填了密钥本身会报错 ... ok
test 工具带着它的版本号 ... ok
test 没有的工具没有版本 ... ok
test 没配配额的工具余量是空的 ... ok
test 用户工具也进工具注册表 ... ok
test 注册用户工具能存下来 ... ok
test 用户工具能列出来 ... ok
test 用户工具能删掉 ... ok
test 能列出某个工具的全部版本 ... ok
test 跟内置工具撞名会报错 ... ok
test 配额余量是真的数出来的 ... ok
test 配额只填一半会报错 ... ok
test 首次启动就有内置工具 ... ok
test 配额设了会记住 ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 17.03s

[1m[92m   Doc-tests[0m v_people_desktop_lib

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```

