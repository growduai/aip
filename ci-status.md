# CI 流水线结果

- 提交：`48bcf2c9cb1222500291c1ef7c7f908eb2fa72a3`
- 分支：`main`
- 运行：48000473438（第 1 次尝试）
- 时间：2026-12-08T06:28:34Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success / guard tests = success |
| 静态检查 | success | clippy = success / rustfmt = failure（差异 1227 处，只报告不拦截） |
| 依赖审计 | success | cargo audit = success / npm audit = success |
| 桌面安装包打包（Linux） | success | tauri build = success |
| 桌面安装包打包（Windows） | success | tauri build = success / 桌面壳用例 = success |
| 真引擎的跨仓契约 | failure | 拉引擎 = failure / 契约用例 = skipped |

## 安装包

- `target/release/bundle/deb/v-people_0.1.0_amd64.deb`
- `target/release/bundle/nsis/v-people_0.1.0_x64-setup.exe`

## cargo-audit.log
```
[0m[0m[1m[32m    Fetching[0m advisory database from `https://github.com/RustSec/advisory-db.git`
[0m[0m[1m[32m      Loaded[0m 1627 security advisories (from /home/runner/.cargo/advisory-db)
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

[0m[0m[1m[33mCrate:    [0m sha2
[0m[0m[1m[33mVersion:  [0m 0.11.2
[0m[0m[1m[33mWarning:  [0m yanked

[0m[0m[1m[33mwarning:[0m 7 allowed warnings found
```

## clippy.log
```
[1m[92m    Updating[0m crates.io index
[1m[92m Downloading[0m crates ...
[1m[92m  Downloaded[0m serde_json v1.0.157
[1m[92m   Compiling[0m serde_json v1.0.157
[1m[92m    Checking[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m    Checking[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m    Checking[0m ureq v3.5.2
[1m[92m   Compiling[0m jsonptr v0.7.1
[1m[92m   Compiling[0m schemars v0.8.22
[1m[92m   Compiling[0m cargo_metadata v0.19.2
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
[1m[92m   Compiling[0m json-patch v4.2.0
[1m[92m    Checking[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m tauri-utils v2.10.4
[1m[92m    Checking[0m tauri-runtime v2.12.4
[1m[92m    Checking[0m serialize-to-javascript v0.1.2
[1m[92m    Checking[0m tauri-runtime-wry v2.12.5
[1m[92m   Compiling[0m tauri-codegen v2.7.6
[1m[92m   Compiling[0m tauri-build v2.7.6
[1m[92m   Compiling[0m tauri v2.12.7
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m tauri-macros v2.7.6
[1m[92m    Finished[0m `dev` profile [unoptimized] target(s) in 44.27s
```

## docs-guard.log
```
  PASS  README: 状态表里「能力接线」标成已实现

[111] 跨文档章节引用有上限
  PASS  文档: README.md 的跨文档章节引用不超过 1 处
  PASS  文档: AGENTS.md 的跨文档章节引用不超过 12 处
  PASS  文档: docs/kernel.md 的跨文档章节引用不超过 6 处
  PASS  文档: docs/ui.md 的跨文档章节引用不超过 20 处
  PASS  文档: docs/v-people-single-machine-architecture-v1.2.md 的跨文档章节引用不超过 8 处
  PASS  文档: docs/contributing.md 的跨文档章节引用不超过 7 处
  PASS  文档: docs/user-guide.md 的跨文档章节引用不超过 2 处
  PASS  文档: docs/ci.md 的跨文档章节引用不超过 6 处
  PASS  文档: docs/ui-debugging-guide.md 的跨文档章节引用不超过 10 处

[112] kernel.md 与运行时对得上（变更说明、入库顺序）
  PASS  规范: docs/kernel.md 有「关于版本元数据」一段
  PASS  代码: 找得到 PersonaRelease 结构
  PASS  规范: kernel.md 写明变更说明目前没有落处
  PASS  规范: 不再声称变更说明由 persona_releases 承载
  PASS  规范: §2.7.1 的流程里有入库、核验、建索引三步
  PASS  规范: §2.7.1 的顺序是入库 → 核验 → 建索引
  PASS  代码: 导入是候选态入库 → 核验 → 建索引

[113] 产物登记不留假成功（核验、来源步骤、父产物、引擎版本）
  PASS  规范: docs/kernel.md 有 §7.5.1 登记产物之前要核
  PASS  规范: §7.5.1 写明通道说成了不算数、核不过这一步就失败
  PASS  规范: §7.5.1 列了要核的三样（路径、文件、摘要与大小）
  PASS  规范: §7.5.1 写明目录怎么算摘要、为什么要排序
  PASS  规范: §6.1 D 组写了 source_step_id
  PASS  规范: §6.1 D 组写了 parent_artifact_id
  PASS  规范: §6.1 D 组写了 engine_id
  PASS  规范: §6.1 D 组写了 engine_version
  PASS  迁移: 011 加了 source_step_id 列
  PASS  迁移: 011 加了 parent_artifact_id 列
  PASS  迁移: 011 加了 engine_id 列
  PASS  迁移: 011 加了 engine_version 列
  PASS  迁移: 011 只加列不加表
  PASS  代码: 迁移清单里登记了 011
  PASS  代码: Artifact 有来源步骤与父产物两个字段
  PASS  代码: Provenance 有引擎与引擎版本两个字段
  PASS  代码: 产物仓储读写带着来源步骤与父产物
  PASS  代码: 溯源仓储读写带着引擎与引擎版本
  PASS  代码: 跑步骤段里先核产物再登记
  PASS  代码: 登记时把平台自己算的摘要写进产物
  PASS  代码: 登记时记来源步骤与父产物
  PASS  代码: 溯源记的是通道报的实际引擎版本
  PASS  代码: 产物摘要先核文件在不在，不在就报错
  PASS  代码: 目录摘要按相对路径排序后再算
  PASS  代码: aid 通道报出实际跑的引擎与提交号
  PASS  代码: aiv 通道报出实际跑的引擎与提交号

[114] 执行上下文冻结（写一次、内容不同拒绝、改写要理由）
  PASS  规范: docs/kernel.md 有 §7.3.1 快照只写一次
  PASS  规范: §7.3.1 写了「库里没有才写」
  PASS  规范: §7.3.1 写了「同一份内容再写一遍是幂等的」
  PASS  规范: §7.3.1 写了「内容不同就拒绝」
  PASS  规范: §7.3.1 写了「读不出提交号的仓不记」
  PASS  规范: §7.3.1 写了「文件不在就留空」
  PASS  规范: §7.3.1 写了「重跑不改快照」
  PASS  规范: §7.3 的快照结构写了 engine_commits
  PASS  规范: §7.3 的快照结构写了 identity_bundle_digest
  PASS  规范: §7.3 的快照结构写了 rewrite_reason
  PASS  迁移: 012 给 task_contexts 加了 engine_commits 列
  PASS  迁移: 012 给 task_contexts 加了 identity_bundle_digest 列
  PASS  迁移: 012 给 task_contexts 加了 rewrite_reason 列
  PASS  迁移: 012 只加列不加表
  PASS  代码: 迁移清单里登记了 012
  PASS  代码: 领域定义 EngineCommitRef
  PASS  代码: TaskContextSnapshot 带着引擎提交、身份包摘要与改写理由
  PASS  代码: 空引擎提交与空身份包摘要会被拒绝
  PASS  代码: 内容相同比冻结内容，不比时刻与改写理由
  PASS  测试: 领域用例钉住幂等口径与空摘要
  PASS  代码: save_context 先问库里有没有，内容不同就拒绝
  PASS  代码: 底层写入与显式改写分成两道口
  PASS  代码: 改写口要理由、先冻结过、理由跟着快照存
  PASS  代码: 上下文仓储写入三样新内容
  PASS  代码: 上下文仓储读出三样新内容
  PASS  代码: 自持连接仓储把底层写入转给 SQLite 仓储
  PASS  代码: 新建与重跑两条路都在启动时冻快照
  PASS  代码: 冻快照库里已有就什么都不做，没有才写
  PASS  代码: 冻快照记知识快照、引擎提交与身份包摘要
  PASS  代码: 知识快照是启动那一刻知识库里的条目，真的落库
  PASS  代码: 读不出提交号的引擎仓不记，不编假提交号
  PASS  代码: 恢复任务沿用库里的快照与它记的人格版本
  PASS  测试: 仓储用例有「同一份内容再写一遍什么都不改」
  PASS  测试: 仓储用例有「内容不同不许悄悄改写」
  PASS  测试: 仓储用例有「显式改写要写理由并把理由存下来」
  PASS  测试: 仓储用例有「没冻结过不许走改写口」
  PASS  测试: 仓储用例有「引擎提交与身份包摘要能原样往返」
  PASS  测试: 创作编排用例有「跑三步会冻结执行上下文」
  PASS  测试: 创作编排用例有「引擎提交读得出来就记上」
  PASS  测试: 创作编排用例有「重跑不改快照」
  PASS  测试: 智能体运行时用例有「恢复出来的任务沿用冻结的快照」

[115] 外部副作用：批准在动作发出前就用掉，结果未知不许报失败
  PASS  规范: docs/kernel.md 有批准是一次性的那一节
  PASS  规范: 批准那节写了「失败不等于没发出去」
  PASS  规范: 批准那节写了「先标用掉，再执行」
  PASS  规范: 批准那节写了「结果未知」
  PASS  规范: docs/kernel.md 有 §2.9 权限与治理模型
  PASS  规范: §2.9.1 点名 wechat.draft 是当前唯一要确认的通道
  PASS  规范: §2.9.1 不再说「现在的通道没有需要确认的」
  PASS  规范: docs/ui.md 写了结果不确定时「先看草稿箱，别直接重发」
  PASS  代码: 执行器先把批准用掉，再调通道执行
  PASS  代码: 用掉批准在时限闸之后
  PASS  代码: 用不掉批准就整笔失败，不放行
  PASS  代码: 有「批准没能标成已用」这个错误类型
  PASS  代码: 指不出是哪条批准就不发（缺仓储或查不到都拦）
  PASS  代码: 微信通道只走 draft/add，不碰会被 WAF 拦的 draft/update
  PASS  代码: 建草稿这笔失败报「未知」，不报「失败」
  PASS  代码: 取令牌这笔失败才是真的失败（草稿一笔都没动）
  PASS  代码: 未知的发布结果翻译成「先看草稿箱，别直接重发」
  PASS  代码: 发布命令的返回值都过一遍发布结果文案
  PASS  测试: 微信通道用例有「草稿这笔失败要报未知不报失败」
  PASS  测试: 执行器用例有「通道执行失败也已经把批准用掉了」
  PASS  测试: 执行器用例有「结果未知不报失败批准也照样用掉了」
  PASS  测试: 执行器用例有「需确认却没有批准仓储就不发」
  PASS  测试: 执行器用例有「发布结果未知要说清先看草稿箱」
  PASS  测试: 执行器用例有「发布结果成功原样给」

OK: 1935 项检查全部通过
```

## engine-deps.log
```
Requirement already satisfied: pip in /opt/hostedtoolcache/Python/3.11.18/x64/lib/python3.11/site-packages (26.3)
Collecting pyyaml>=6.0
  Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl.metadata (2.3 kB)
Collecting numpy>=1.26
  Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl.metadata (6.6 kB)
Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl (828 kB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 828.0/828.0 kB 48.3 MB/s  0:00:00
Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl (16.9 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 16.9/16.9 MB 266.6 MB/s  0:00:00
Installing collected packages: pyyaml, numpy

Successfully installed numpy-2.4.6 pyyaml-6.0.4
```

## guard-tests.log
```
test_占位模型不当核验依据会红 (test_check_docs_consistency.语义核验路径.test_占位模型不当核验依据会红) ... ok
test_去掉L0L1那道闸会红 (test_check_docs_consistency.语义核验路径.test_去掉L0L1那道闸会红) ... ok
test_命令DTO少字段会红 (test_check_docs_consistency.语义核验路径.test_命令DTO少字段会红) ... ok
test_壳不挂判别器会红 (test_check_docs_consistency.语义核验路径.test_壳不挂判别器会红) ... ok
test_壳不挂配置仓储会红 (test_check_docs_consistency.语义核验路径.test_壳不挂配置仓储会红) ... ok
test_少读一个隐私开关会红 (test_check_docs_consistency.语义核验路径.test_少读一个隐私开关会红) ... ok
test_界面不把选择传给后端会红 (test_check_docs_consistency.语义核验路径.test_界面不把选择传给后端会红) ... ok
test_界面没有勾选项会红 (test_check_docs_consistency.语义核验路径.test_界面没有勾选项会红) ... ok
test_真仓库跑这一组必须绿 (test_check_docs_consistency.语义核验路径.test_真仓库跑这一组必须绿) ... ok
test_规范不再说L2怎么跑会红 (test_check_docs_consistency.语义核验路径.test_规范不再说L2怎么跑会红) ... ok
test_规范不再说模型没跑成不算通过会红 (test_check_docs_consistency.语义核验路径.test_规范不再说模型没跑成不算通过会红) ... ok
test_规范不再说跳过与未启用是两回事会红 (test_check_docs_consistency.语义核验路径.test_规范不再说跳过与未启用是两回事会红) ... ok
test_运行时不调判别器会红 (test_check_docs_consistency.语义核验路径.test_运行时不调判别器会红) ... ok
test_运行时只在注释里写调判别器会红 (test_check_docs_consistency.语义核验路径.test_运行时只在注释里写调判别器会红)
注释里写一句「以前在这儿调过」骗不过判据。 ... ok
test_领域没有判别器端口会红 (test_check_docs_consistency.语义核验路径.test_领域没有判别器端口会红) ... ok
test_aid的参数函数里没有真入口会红 (test_check_docs_consistency.跨仓契约.test_aid的参数函数里没有真入口会红) ... ok
test_代码里少那条人格体检用例会红 (test_check_docs_consistency.跨仓契约.test_代码里少那条人格体检用例会红) ... ok
test_代码里少那条参数探针会红 (test_check_docs_consistency.跨仓契约.test_代码里少那条参数探针会红) ... ok
test_代码里少那条退出码用例会红 (test_check_docs_consistency.跨仓契约.test_代码里少那条退出码用例会红) ... ok
test_体检不用平台那几处算入口会红 (test_check_docs_consistency.跨仓契约.test_体检不用平台那几处算入口会红) ... ok
test_体检里再写一遍入口路径会红 (test_check_docs_consistency.跨仓契约.test_体检里再写一遍入口路径会红)
体检里再写一遍：引擎挪了入口，体检就与真正调它的那条路对不上。 ... ok
test_参数函数里不是真入口会红 (test_check_docs_consistency.跨仓契约.test_参数函数里不是真入口会红) ... ok
test_口径一致时必须绿 (test_check_docs_consistency.跨仓契约.test_口径一致时必须绿) ... ok
test_图文编译通道手搓argv会红 (test_check_docs_consistency.跨仓契约.test_图文编译通道手搓argv会红)
定义了参数函数却不用——等于没有，用例核不到通道。 ... ok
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
Ran 379 tests in 4.478s

OK
```

## rust-test.log
```

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_lifecycle.rs (target/debug/build/vp-task-runtime/c1e7d9f169204939/out/task_lifecycle-c1e7d9f169204939)

running 9 tests
test 保存步骤会推进当前步骤并落库 ... ok
test 保存步骤要求步骤属于该任务 ... ok
test 创建任务会落库 ... ok
test 取消任务会记下取消状态 ... ok
test 推进状态会落库 ... ok
test 暂停任务会记下暂停状态 ... ok
test 重试任务会计上重试次数 ... ok
test 运行时错误能透出仓储失败 ... ok
test 非法转移不改变状态也不落库 ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_recovery.rs (target/debug/build/vp-task-runtime/cd872e782fc01388/out/task_recovery-cd872e782fc01388)

running 12 tests
test 失败的步骤要重试 ... ok
test 完成的步骤之后从下一步继续 ... ok
test 已结束的任务不需要恢复 ... ok
test 待执行的步骤从该步继续 ... ok
test 执行中且有幂等键的步骤要重试 ... ok
test 执行中且没有幂等键的步骤要人工处理 ... ok
test 扫描只找可恢复的任务 ... ok
test 扫描只看当前数字人的任务 ... ok
test 扫描给出每个任务的恢复决策 ... ok
test 找不到当前步骤时退回最后一步 ... ok
test 没有步骤时从当前步骤继续 ... ok
test 跳过的步骤之后从下一步继续 ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m v_people_desktop_lib

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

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
     assert_eq!(读到.method, "GET");
     assert_eq!(读到.url, "https://example.com/api");
Diff in /home/runner/work/v-people/v-people/crates/vp-storage/tests/user_tool_repository.rs:67:
     工具.url = "https://example.com/v2".to_string();
     仓储.save_user_tool(&工具).expect("改一次");
 
-    let 读到 = 仓储.load_user_tool("my.api").expect("读取").expect("工具在");
+    let 读到 = 仓储
+        .load_user_tool("my.api")
+        .expect("读取")
+        .expect("工具在");
     assert_eq!(读到.method, "POST");
     assert_eq!(读到.url, "https://example.com/v2");
-    assert_eq!(仓储.list_user_tools().expect("列表").len(), 1, "不该多出一行");
+    assert_eq!(
+        仓储.list_user_tools().expect("列表").len(),
+        1,
+        "不该多出一行"
+    );
 }
 
 #[test]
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
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/src/recovery.rs:17:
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
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_recovery.rs:19:
 }
 
 fn 步骤(seq: i64, status: StepStatus, 幂等键: Option<&str>) -> TaskStep {
-    let mut step = TaskStep::new("t-001", format!("step-{seq}"), seq, "检索知识")
-        .expect("步骤参数应当合法");
+    let mut step =
+        TaskStep::new("t-001", format!("step-{seq}"), seq, "检索知识").expect("步骤参数应当合法");
     if let Some(键) = 幂等键 {
         step.set_idempotency_key(键);
     }
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_recovery.rs:232:
     repo.save_task(&task).unwrap();
 
     let mut 别人的 = Task::new("v-people-别人", "t-other", "chat").expect("任务参数应当合法");
-    别人的
-        .transition_to(TaskStatus::Validating)
-        .unwrap();
+    别人的.transition_to(TaskStatus::Validating).unwrap();
     别人的.transition_to(TaskStatus::Pending).unwrap();
     别人的.transition_to(TaskStatus::Running).unwrap();
     repo.save_task(&别人的).unwrap();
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
[2mdist/[22m[2massets/[22m[35mindex-TQAmhMk0.css  [39m[1m[2m 33.37 kB[22m[1m[22m[2m │ gzip:   5.42 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-VOR_5CHy.js   [39m[1m[2m407.19 kB[22m[1m[22m[2m │ gzip: 122.94 kB[22m
[32m✓ built in 2.29s[39m
[1m[92m   Compiling[0m serde_json v1.0.157
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m jsonptr v0.7.1
[1m[92m   Compiling[0m schemars v0.8.22
[1m[92m   Compiling[0m cargo_metadata v0.19.2
[1m[92m   Compiling[0m json-patch v4.2.0
[1m[92m   Compiling[0m tauri-utils v2.10.4
[1m[92m   Compiling[0m ureq v3.5.2
[1m[92m   Compiling[0m tauri v2.12.7
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m tauri-build v2.7.6
[1m[92m   Compiling[0m tauri-runtime v2.12.4
[1m[92m   Compiling[0m tauri-codegen v2.7.6
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m serialize-to-javascript v0.1.2
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m tauri-macros v2.7.6
[1m[92m   Compiling[0m tauri-runtime-wry v2.12.5
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 1m 59s
       Built application at: /home/runner/work/v-people/v-people/target/release/v-people-desktop
        Info Patching /home/runner/work/v-people/v-people/target/release/v-people-desktop with bundle type information: deb
    Bundling v-people_0.1.0_amd64.deb (/home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb)
    Finished 1 bundle at:
        /home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb (8.24 MiB)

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
[2mdist/[22m[2massets/[22m[35mindex-TQAmhMk0.css  [39m[1m[2m 33.37 kB[22m[1m[22m[2m │ gzip:   5.42 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-VOR_5CHy.js   [39m[1m[2m407.19 kB[22m[1m[22m[2m │ gzip: 122.94 kB[22m
[32m✓ built in 1.82s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 255[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m408 passed[39m[22m[90m (408)[39m
[2m   Start at [22m 06:13:57
[2m   Duration [22m 41.60s[2m (transform 1.37s, setup 2.43s, import 4.37s, tests 18.19s, environment 12.41s)[22m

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
test 能力配置能挂在数字人上 ... ok
test 能力配置能读能列 ... ok
test 设开关后能读回来 ... ok
test 语义核验能显式打开 ... ok
test 读不存在的供应方详情会报错 ... ok
test 选用本地模型存成本地供应方的档案 ... ok

test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.65s

[1m[92m     Running[0m tests\setup_commands.rs (target\debug\build\v-people-desktop/f9060a916c6c4664\out\setup_commands-f9060a916c6c4664.exe)

running 5 tests
test 改名后实例信息里也是新名字 ... ok
test 改名后状态里是新名字 ... ok
test 新实例要走向导 ... ok
test 标完之后不再走向导 ... ok
test 空名字改名会报错 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 2.27s

[1m[92m     Running[0m tests\skill_commands.rs (target\debug\build\v-people-desktop/dac81f412eaf8590\out\skill_commands-dac81f412eaf8590.exe)

running 7 tests
test 全新实例自带至少两个内置技能 ... ok
test 契约文件里的命令与注册的命令一一对应 ... ok
test 启停不存在的技能会报错 ... ok
test 技能版本能列出来 ... ok
test 技能能列出来 ... ok
test 技能能启停 ... ok
test 用户改过的内置技能不会被下次启动覆盖 ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.61s

[1m[92m     Running[0m tests\studio_commands.rs (target\debug\build\v-people-desktop/578e549cf3d61526\out\studio_commands-578e549cf3d61526.exe)

running 21 tests
test 产物溯源能追到模型人格知识与模板版本 ... ok
test 一次多模态表达产出多个模态并共享同一份内容中间层 ... ok
test 产物详情带着本体溯源与内容摘要 ... ok
test 保存声音资产存的是新一版 ... ok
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

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 13.71s

[1m[92m     Running[0m tests\task_commands.rs (target\debug\build\v-people-desktop/77d4b299b9b1ae33\out\task_commands-77d4b299b9b1ae33.exe)

running 16 tests
test 列出任务可以按状态过滤 ... ok
test 任务详情包含步骤与执行上下文 ... ok
test 反查只认当前数字人的任务 ... ok
test 删除任务记录后任务没了但产物还在 ... ok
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

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 8.82s

[1m[92m     Running[0m tests\tool_commands.rs (target\debug\build\v-people-desktop/02c6f9b289fe2660\out\tool_commands-02c6f9b289fe2660.exe)

running 18 tests
test 写方法标出来要人点头 ... ok
test 停用工具会记住 ... ok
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

test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.13s

[1m[92m   Doc-tests[0m v_people_desktop_lib

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

```

