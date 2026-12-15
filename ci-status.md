# CI 流水线结果

- 提交：`7b8518d7cbd2c971b37bbb680c0451082f0c66b2`
- 分支：`main`
- 运行：49460018819（第 1 次尝试）
- 时间：2026-12-15T04:15:16Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | failure | typecheck = success / vitest = failure / build = skipped |
| 文档一致性守卫 | success | guard = success / guard tests = success |
| 静态检查 | success | clippy = success / rustfmt = failure（差异 1366 处，只报告不拦截） |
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
[0m[0m[1m[32m      Loaded[0m 1650 security advisories (from /home/runner/.cargo/advisory-db)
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
[1m[92m    Checking[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m    Checking[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m    Checking[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m    Checking[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m    Checking[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m    Checking[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m    Checking[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m    Checking[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m    Finished[0m `dev` profile [unoptimized] target(s) in 28.20s
```

## docs-guard.log
```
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

[127] 不可逆操作先确认（对话框说清对象与后果）
  PASS  规范: ui.md §5.1 写明不可逆操作一律先确认
  PASS  代码: 存在 apps/desktop/src/components/common/ConfirmDialog.tsx
  PASS  代码: apps/desktop/src/pages/knowledge/KnowledgePage.tsx 挂了确认对话框（知识条目删除）
  PASS  代码: apps/desktop/src/pages/settings/SettingsPage.tsx 挂了确认对话框（用户工具删除与备份恢复）
  PASS  代码: apps/desktop/src/pages/studio/StudioPage.tsx 挂了确认对话框（任务记录删除）
  PASS  用例: SettingsPage.test.tsx 有用例钉住「恢复备份前先确认」

[128] 能力目录的完整契约（引擎声明、体检核对）
  PASS  代码: crates/vp-application/src/services/engine_capabilities.rs 有 pub struct 能力契约
  PASS  代码: crates/vp-application/src/services/engine_capabilities.rs 有 pub const 图文在用的契约
  PASS  代码: crates/vp-application/src/services/engine_capabilities.rs 有 pub const 形象在用的契约
  PASS  代码: crates/vp-application/src/services/engine_capabilities.rs 有 pub struct 运行能力契约
  PASS  代码: crates/vp-application/src/services/engine_capabilities.rs 有 pub const 成片在用的契约
  PASS  代码: crates/vp-application/src/services/engine_capabilities.rs 有 pub const 成片在用的运行能力
  PASS  代码: crates/vp-application/src/services/engine_capabilities.rs 有 pub fn 解析aiv运行目录
  PASS  代码: crates/vp-application/src/services/engine_capabilities.rs 有 pub fn aiv运行目录体检项
  PASS  代码: crates/vp-application/src/services/engine_capabilities.rs 有 不在词表里
  PASS  代码: crates/vp-application/src/services/engine.rs 体检接的是 图文目录缝
  PASS  代码: crates/vp-application/src/services/engine.rs 体检接的是 形象目录缝
  PASS  代码: crates/vp-application/src/services/engine.rs 体检接的是 aiv运行目录体检项
  PASS  代码: crates/vp-application/src/services/engine_capabilities.rs 有 pub const 图文目录缝
  PASS  代码: crates/vp-application/src/services/engine_capabilities.rs 有 pub const 形象目录缝
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 有 pub const 母稿树输入名
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 有 校验请求(母稿树
  PASS  代码: crates/vp-application/src/services/creation/identity_export.rs 有 pub const 身份契约输入名
  PASS  代码: crates/vp-application/src/services/creation/identity_export.rs 有 体检请求(契约路径
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 有 pub const 骨架输入名
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 有 pub const 档位参数名
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 有 pub const 期号参数名
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 有 pub const 口播稿产物名
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 有 pub const 分镜契约产物名
  PASS  用例: engine_contract.rs 有「aid的目录契约对得上图文的缝」
  PASS  用例: engine_contract.rs 有「aim的目录契约对得上身份体检的缝」
  PASS  用例: engine_contract.rs 有「aiv的运行目录对得上成片的缝」
  PASS  用例: engine_contract.rs 有「三个引擎的信封能力审批都是none」
  PASS  用例: engine_capabilities.rs 有「在用的输入对不上期望体检就不放行」
  PASS  用例: engine_capabilities.rs 有「在用的产物缺声明体检就不放行」
  PASS  用例: engine_capabilities.rs 有「信封能力标了要批准体检就不放行」
  PASS  用例: engine_capabilities.rs 有「aiv运行目录的声明漂了体检就红」
  PASS  用例: engine_capabilities.rs 有「aiv运行目录没在表里体检就红」

[129] 列表的空状态（真空指路、筛空一键回全部）
  PASS  规范: ui.md §5.4 写明空状态走共享 EmptyState 组件
  PASS  代码: 存在 apps/desktop/src/components/common/EmptyState.tsx 并导出 EmptyState
  PASS  代码: apps/desktop/src/pages/knowledge/KnowledgePage.tsx 挂了空状态（知识列表三态，至少 3 处）
  PASS  代码: apps/desktop/src/pages/memory/MemoryPage.tsx 挂了空状态（长期记忆两态，至少 2 处）
  PASS  代码: apps/desktop/src/pages/evolution/EvolutionPage.tsx 挂了空状态（变更提案列表，至少 1 处）
  PASS  代码: apps/desktop/src/components/drawers/ArtifactDrawer.tsx 挂了空状态（作品抽屉两态，至少 2 处）
  PASS  代码: apps/desktop/src/pages/chat/ChatPage.tsx 挂了空状态（会话列表与消息列表，至少 2 处）
  PASS  用例: KnowledgePage.test.tsx 钉住空库与筛空两条空状态用例

OK: 2250 项检查全部通过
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
[1m[92m    Finished[0m `test` profile [unoptimized] target(s) in 14.66s
[1m[92m     Running[0m tests/engine_contract.rs (target/debug/build/vp-application/93dee55d03daf2fb/out/engine_contract-93dee55d03daf2fb)

running 45 tests
test aid改了字段上限平台跟着改 ... ok
test aid改了判据平台跟着改 ... ok
test aid改了词表平台跟着改 ... ok
test aid改了限额平台跟着改 ... ok
test aid的目录契约对得上图文的缝 ... ok
test aid的脚本都认平台给的参数 ... ok
test aid的能力探针认平台真调的脚本 ... ok
test aid的运行信封交得出状态与产物 ... ok
test aid的闸门用契约层那套退出码 ... ok
test aid能把母稿树编成内容单元 ... ok
test aim改了形状版本平台当场就红 ... ok
test aid的闸门认平台的母稿树 ... ok
test aim的体检有它自己那套退出码 ... ok
test aim的体检认平台导出的契约 ... ok
test aim的目录契约对得上身份体检的缝 ... ok
test aim的能力探针探得着体检命令 ... ok
test aiv改了产物名平台跟着改 ... ok
test aiv改了字幕的宽度上限平台跟着改 ... ok
test aiv改了档位词汇平台当场就红 ... ok
test aiv改了骨架的形状平台当场就红 ... ok
test aim的运行信封交得出体检报告 ... ok
test aiv的每条子命令都认平台给的参数 ... ok
test aiv的人格体检有它自己那套退出码 ... ok
test aiv的能力目录说得出平台与适配命令 ... ok
test aiv的派生用契约层那套退出码 ... ok
test aiv的运行目录对得上成片的缝 ... ok
test aiv的运行信封交得出派生与结论 ... ok
test aiv的适配命令探针要有依据 ... ok
test aiv能从骨架派生出口播稿 ... ok
test 三个引擎的信封能力审批都是none ... ok
test 两份规则对不上平台当场就停 ... ok
test 发到微信的限额照aid声明的能力来 ... ok
test 契约的形状版本照aim声明的来 ... ok
test aiv能体检平台派生的口播稿 ... ok
test 平台写出来的稿子合aid声明的字段 ... ok
test 平台写出来的稿子合aid声明的词表 ... ok
test 平台写出来的稿子编得出内容单元 ... ok
test 平台的母稿树照着aid的形状写 ... ok
test 撞保留名的稿平台自己就拦住 ... ok
test 期目录的产物名照aiv声明的来 ... ok
test 档位词汇照aiv声明的来 ... ok
test 母稿的字段上限照aid声明的契约来 ... ok
test 钉住的地址就是钉住的那个仓 ... ok
test 骨架的形状照aiv声明的来 ... ok
test 字幕的宽度上限照aiv声明的来 ... ok

test result: ok. 45 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.15s

```

## engine-deps.log
```
Requirement already satisfied: pip in /opt/hostedtoolcache/Python/3.11.18/x64/lib/python3.11/site-packages (26.3)
Collecting pip
  Downloading pip-26.3.1-py3-none-any.whl.metadata (4.6 kB)
Downloading pip-26.3.1-py3-none-any.whl (2.0 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 2.0/2.0 MB 28.0 MB/s  0:00:00
Installing collected packages: pip
  Attempting uninstall: pip
    Found existing installation: pip 26.3
    Uninstalling pip-26.3:
      Successfully uninstalled pip-26.3
Successfully installed pip-26.3.1
Collecting pyyaml>=6.0
  Downloading pyyaml-6.0.5-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl.metadata (2.3 kB)
Collecting numpy>=1.26
  Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl.metadata (6.6 kB)
Downloading pyyaml-6.0.5-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl (828 kB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 828.8/828.8 kB 26.9 MB/s  0:00:00
Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl (16.9 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 16.9/16.9 MB 76.0 MB/s  0:00:00
Installing collected packages: pyyaml, numpy

Successfully installed numpy-2.4.6 pyyaml-6.0.5
```

## guard-tests.log
```
test_平台少一个aim信封请求函数会红 (test_check_docs_consistency.跨仓契约.test_平台少一个aim信封请求函数会红)
aim 的信封形状也得有唯一出处。 ... ok
test_平台少一个入口函数会红 (test_check_docs_consistency.跨仓契约.test_平台少一个入口函数会红) ... ok
test_平台那几处少一个aid参数函数会红 (test_check_docs_consistency.跨仓契约.test_平台那几处少一个aid参数函数会红) ... ok
test_平台那几处少一个请求函数会红 (test_check_docs_consistency.跨仓契约.test_平台那几处少一个请求函数会红)
信封的请求形状要有唯一出处——散着拼迟早拼出两套。 ... ok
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
test_用例手搓aiv的请求会红 (test_check_docs_consistency.跨仓契约.test_用例手搓aiv的请求会红)
手搓请求 JSON 的话，通道把信封形状拼错了用例照样绿。 ... ok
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
test_通道手搓体检请求会红 (test_check_docs_consistency.跨仓契约.test_通道手搓体检请求会红)
人格体检那份请求也一样：形状函数在，通道不用就等于没有。 ... ok
test_通道手搓信封请求会红 (test_check_docs_consistency.跨仓契约.test_通道手搓信封请求会红)
通道走了信封，请求还手搓——用例核的是那些函数，核不到通道。 ... ok
test_代码里先读形状再查硬缺项会红 (test_check_docs_consistency.身份契约导出接线.test_代码里先读形状再查硬缺项会红)
把硬缺项那一块挪到读形状之后——顺序反了，没配 aim 仓的用户 ... ok
test_体检不把结论补进报告会红 (test_check_docs_consistency.身份契约导出接线.test_体检不把结论补进报告会红)
「同步过、体检齐不齐」是一份账——各写各的迟早漂。 ... ok
test_口径一致时必须绿 (test_check_docs_consistency.身份契约导出接线.test_口径一致时必须绿) ... ok
test_导出不写报告会红 (test_check_docs_consistency.身份契约导出接线.test_导出不写报告会红)
没有报告不能称为「身份已同步」（§2.9.1）—— ... ok
test_报告的schema退回字面量会红 (test_check_docs_consistency.身份契约导出接线.test_报告的schema退回字面量会红)
schema 是常量——散两处，报告升版时旧解析器读新文件 ... ok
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
Ran 493 tests in 6.554s

OK
```

## rust-test.log
```
test 推进状态会落库 ... ok
test 运行时错误能透出仓储失败 ... ok
test 暂停任务会记下暂停状态 ... ok
test 重试任务会计上重试次数 ... ok
test 非法转移不改变状态也不落库 ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_recovery.rs (target/debug/build/vp-task-runtime/cd872e782fc01388/out/task_recovery-cd872e782fc01388)

running 22 tests
test 失败的步骤要重试 ... ok
test 完成的步骤之后从下一步继续 ... ok
test 失效的行不参与恢复判断 ... ok
test 对外提交的步骤失败了仍然可以重试 ... ok
test 已失效的步骤要人工处理 ... ok
test 已结束的任务不需要恢复 ... ok
test 并行分支一条失败另一条完成了要重试失败那条 ... ok
test 并行分支下别的步骤只剩已失效的行也要人工处理 ... ok
test 并行分支停在执行中没键的照样要人工处理 ... ok
test 并行分支只待执行的从最早那条接着跑 ... ok
test 并行分支多条失败取序号最小的那条重试 ... ok
test 并行分支里对外提交的结果未知压过别的分支 ... ok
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
[32m✓[39m 117 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:781:0:
      781 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-CzL6FYqV.css  [39m[1m[2m 35.85 kB[22m[1m[22m[2m │ gzip:   5.82 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DXPCUfgt.js   [39m[1m[2m418.41 kB[22m[1m[22m[2m │ gzip: 126.51 kB[22m
[32m✓ built in 2.54s[39m
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 1m 26s
       Built application at: /home/runner/work/v-people/v-people/target/release/v-people-desktop
        Info Patching /home/runner/work/v-people/v-people/target/release/v-people-desktop with bundle type information: deb
    Bundling v-people_0.1.0_amd64.deb (/home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb)
    Finished 1 bundle at:
        /home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb (8.41 MiB)

```

## typecheck.log
```

> v-people-desktop@0.1.0 typecheck
> tsc --noEmit

```

## vitest.log
```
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 239[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/components/common/EmptyState.test.tsx [2m([22m[2m2 tests[22m[2m)[22m[32m 77[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 5[2mms[22m[39m
[31m⎯⎯⎯⎯⎯⎯[39m[1m[41m Unhandled Errors [49m[22m[31m⎯⎯⎯⎯⎯⎯[39m
[31m[1m
Vitest caught 1 unhandled error during the test run.
This might cause false positive tests. Resolve unhandled errors to make sure your tests are not affected.[22m[39m

[31m⎯⎯⎯⎯⎯[39m[1m[41m Uncaught Exception [49m[22m[31m⎯⎯⎯⎯⎯[39m
[31m[1mTypeError[22m: Cannot read properties of undefined (reading 'outcome')[39m
[36m [2m❯[22m EvolutionPage src/pages/evolution/EvolutionPage.tsx:[2m484:65[22m[39m
    [90m482|[39m             [90m// 总体结论、能不能发布，以及每条判据各自怎么说——[39m
    [90m483|[39m             [90m// 「门禁结论见下」的「下」就是这一块。[39m
    [90m484|[39m             <div className="evolution-gate" data-outcome={门禁.报告.outcom…
    [90m   |[39m                                                                 [31m^[39m
    [90m485|[39m               [33m<[39m[33mp[39m [33mclassName[39m[33m=[39m[32m"evolution-gate-summary"[39m[33m>[39m
    [90m486|[39m                 提案 [33m{[39m门禁[33m.[39m提案[33m}[39m 的门禁结论：
[90m [2m❯[22m Object.react_stack_bottom_frame node_modules/react-dom/cjs/react-dom-client.development.js:[2m28571:20[22m[39m
[90m [2m❯[22m renderWithHooks node_modules/react-dom/cjs/react-dom-client.development.js:[2m8030:22[22m[39m
[90m [2m❯[22m updateFunctionComponent node_modules/react-dom/cjs/react-dom-client.development.js:[2m10569:19[22m[39m
[90m [2m❯[22m beginWork node_modules/react-dom/cjs/react-dom-client.development.js:[2m12205:18[22m[39m
[90m [2m❯[22m runWithFiberInDEV node_modules/react-dom/cjs/react-dom-client.development.js:[2m1048:13[22m[39m
[90m [2m❯[22m performUnitOfWork node_modules/react-dom/cjs/react-dom-client.development.js:[2m19176:22[22m[39m
[90m [2m❯[22m workLoopSync node_modules/react-dom/cjs/react-dom-client.development.js:[2m19004:41[22m[39m
[90m [2m❯[22m renderRootSync node_modules/react-dom/cjs/react-dom-client.development.js:[2m18985:11[22m[39m
[90m [2m❯[22m performWorkOnRoot node_modules/react-dom/cjs/react-dom-client.development.js:[2m18094:35[22m[39m

[31mThis error originated in "[1msrc/pages/evolution/EvolutionPage.test.tsx[22m" test file. It doesn't mean the error was thrown inside the file itself, but while it was running.[39m
[31mThe latest test that might've caused the error is "[1m草稿提案给出提交评测的入口[22m". It might mean one of the following:
- The error was thrown, while Vitest was running this test.
- If the error occurred after the test had been completed, this was the last documented test before it was thrown.[39m
[31m⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯⎯[39m


[2m Test Files [22m [1m[32m39 passed[39m[22m[90m (39)[39m
[2m      Tests [22m [1m[32m440 passed[39m[22m[90m (440)[39m
[2m     Errors [22m [1m[31m1 error[39m[22m
[2m   Start at [22m 04:04:17
[2m   Duration [22m 45.31s[2m (transform 1.61s, setup 2.59s, import 4.93s, tests 20.12s, environment 13.24s)[22m


::error file=/home/runner/work/v-people/v-people/apps/desktop/src/pages/evolution/EvolutionPage.tsx,title=Unhandled error,line=484,column=65::TypeError: Cannot read properties of undefined (reading 'outcome')%0A ❯ EvolutionPage src/pages/evolution/EvolutionPage.tsx:484:65%0A ❯ Object.react_stack_bottom_frame node_modules/react-dom/cjs/react-dom-client.development.js:28571:20%0A ❯ renderWithHooks node_modules/react-dom/cjs/react-dom-client.development.js:8030:22%0A ❯ updateFunctionComponent node_modules/react-dom/cjs/react-dom-client.development.js:10569:19%0A ❯ beginWork node_modules/react-dom/cjs/react-dom-client.development.js:12205:18%0A ❯ runWithFiberInDEV node_modules/react-dom/cjs/react-dom-client.development.js:1048:13%0A ❯ performUnitOfWork node_modules/react-dom/cjs/react-dom-client.development.js:19176:22%0A ❯ workLoopSync node_modules/react-dom/cjs/react-dom-client.development.js:19004:41%0A ❯ renderRootSync node_modules/react-dom/cjs/react-dom-client.development.js:18985:11%0A ❯ performWorkOnRoot node_modules/react-dom/cjs/react-dom-client.development.js:18094:35%0A%0AThis error originated in "src/pages/evolution/EvolutionPage.test.tsx" test file. It doesn't mean the error was thrown inside the file itself, but while it was running.%0AThe latest test that might've caused the error is "草稿提案给出提交评测的入口". It might mean one of the following:%0A- The error was thrown, while Vitest was running this test.%0A- If the error occurred after the test had been completed, this was the last documented test before it was thrown.%0A
```

## windows-test.log
```
running 13 tests
test 供应方配置能存能列 ... ok
test 供应方详情只给非密信息 ... ok
test 契约文件里的命令与注册的命令一一对应 ... ok
test 供应方里混进密钥明文时保存被拒 ... ok
test 实例目录清单齐活 ... ok
test 必开核验层关不掉 ... ok
test 模型档案能存能列并按供应方筛 ... ok
test 能力配置能读能列 ... ok
test 能力配置能挂在数字人上 ... ok
test 设开关后能读回来 ... ok
test 语义核验能显式打开 ... ok
test 读不存在的供应方详情会报错 ... ok
test 选用本地模型存成本地供应方的档案 ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.72s

[1m[92m     Running[0m tests\setup_commands.rs (target\debug\build\v-people-desktop/f9060a916c6c4664\out\setup_commands-f9060a916c6c4664.exe)

running 5 tests
test 改名后实例信息里也是新名字 ... ok
test 改名后状态里是新名字 ... ok
test 新实例要走向导 ... ok
test 标完之后不再走向导 ... ok
test 空名字改名会报错 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.55s

[1m[92m     Running[0m tests\skill_commands.rs (target\debug\build\v-people-desktop/dac81f412eaf8590\out\skill_commands-dac81f412eaf8590.exe)

running 7 tests
test 全新实例自带至少两个内置技能 ... ok
test 契约文件里的命令与注册的命令一一对应 ... ok
test 启停不存在的技能会报错 ... ok
test 技能版本能列出来 ... ok
test 技能能列出来 ... ok
test 技能能启停 ... ok
test 用户改过的内置技能不会被下次启动覆盖 ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.95s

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

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 19.88s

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
test 未知的状态字符串会被拒绝 ... ok
test 暂停任务后状态变成已暂停 ... ok
test 没有未完成任务时恢复扫描返回空列表 ... ok
test 继续任务后回到排队状态 ... ok
test 读不存在的任务详情会报错 ... ok
test 重试任务后回到排队状态且重试次数加一 ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 11.52s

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
test 注册用户工具能存下来 ... ok
test 用户工具也进工具注册表 ... ok
test 用户工具能列出来 ... ok
test 用户工具能删掉 ... ok
test 能列出某个工具的全部版本 ... ok
test 跟内置工具撞名会报错 ... ok
test 配额余量是真的数出来的 ... ok
test 配额只填一半会报错 ... ok
test 配额设了会记住 ... ok
test 首次启动就有内置工具 ... ok

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 17.35s

[1m[92m   Doc-tests[0m v_people_desktop_lib

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```

