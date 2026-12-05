# CI 流水线结果

- 提交：`175121340f25f7bd4d9cd602c4814336436fa716`
- 分支：`main`
- 运行：47498807512（第 1 次尝试）
- 时间：2026-12-05T08:25:08Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | failure | cargo test = failure |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success |

## docs-guard.log
```
  PASS  代码: 事件 task-step-completed 有地方真的发（事件名::步骤已完成）
  PASS  代码: 事件 release-published 有地方真的发（事件名::版本已发布）
  PASS  代码: 事件 release-rolled-back 有地方真的发（事件名::版本已回滚）
  PASS  代码: 事件 knowledge-import-progress 有地方真的发（事件名::知识导入有进展）
  PASS  代码: 事件 knowledge-index-completed 有地方真的发（事件名::知识索引已完成）
  PASS  代码: 事件 evaluation-completed 有地方真的发（事件名::评测已完成）
  PASS  代码: vp-task-runtime 有恢复决策 decide_recovery
  PASS  代码: 恢复决策有 Finished 分支
  PASS  代码: 恢复决策有 Resume 分支
  PASS  代码: 恢复决策有 Retry 分支
  PASS  代码: 恢复决策有 NeedsHuman 分支
  PASS  代码: workflows/recovery.rs 有扫描与执行两件事
  PASS  规范: kernel.md §2.6.3 写了 finished 这条恢复决策
  PASS  规范: kernel.md §2.6.3 写了 resume 这条恢复决策
  PASS  规范: kernel.md §2.6.3 写了 retry 这条恢复决策
  PASS  规范: kernel.md §2.6.3 写了 needs_human 这条恢复决策
  PASS  规范: kernel.md §2.6.3 写明重试要退回 pending 且退回是幂等的
  PASS  代码: TaskStep::reset 允许退回 pending/running/failed 三态

[64] 运行时一致性（禁语检查、内容中间层、多模态任务）
  PASS  代码: PersonaRuntime 有检查产出这一步
  PASS  代码: AgentRuntime 调了人格一致性检查
  PASS  代码: AgentError 有 Consistency 分支
  PASS  规范: kernel.md §2.1.3 写明查禁语、且只查最后一步
  PASS  规范: kernel.md §7.3 的 content_ir_id 不再是「预留」
  PASS  规范: kernel.md §7.3 写清单体模态这一栏留空
  PASS  代码: 多模态表达把 IR 标识写进执行上下文快照
  PASS  代码: ExecutionRequest 带 content_ir_id
  PASS  代码: 多模态表达有自己的任务类型
  PASS  规范: kernel.md §5.2 写明多模态表达也是一个任务

[65] 语音合成（密钥从组合根来、没配就说没配、替换不碰原稿）
  PASS  规范: kernel.md 有 §2.5.4 语音合成适配器的契约
  PASS  规范: §2.5.4 写了密钥从组合根来
  PASS  规范: §2.5.4 写了没配就说没配
  PASS  规范: §2.5.4 写了替换只在独立成词时做
  PASS  规范: §2.5.4 写了返回的音频要验头
  PASS  代码: 有语音合成适配器接口
  PASS  代码: 有 MiniMax 语音合成实现
  PASS  代码: 有按显式配置选供应方的入口
  PASS  代码: 有十六进制解码
  PASS  代码: 构造器拒空白密钥
  PASS  代码: 适配器不读环境变量
  PASS  代码: 配置的调试输出遮住密钥
  PASS  代码: 供应方的调试输出遮住密钥
  PASS  代码: 多音字替换只在独立成词时做
  PASS  代码: 独立成词的词照抄 aiv 口径
  PASS  代码: 复合前缀照抄 aiv 口径
  PASS  代码: 选供应方分得清「没配」与「配错」
  PASS  代码: 适配器不改口播稿本身
  PASS  代码: vp-provider 释放了语音合成适配器

[66] 骨架形状（规范说 aiv 会炸的，平台得先炸）
  PASS  规范: 设计文档 §8.2.1 写了每段都要有 visual
  PASS  规范: §8.2.1 那条规矩点出了 aiv 的出处
  PASS  代码: 骨架错误里有「缺视觉」这一条
  PASS  代码: 骨架体检查「段压根没有 visual」
  PASS  代码: 骨架生成器调的是领域层那份体检
  PASS  代码: 骨架的路径由平台定
  PASS  代码: 骨架写盘落在 skeleton.yaml

[67] 创作通道清单（规范与代码各有一份，得对得上）
  PASS  规范: §2.9.1 的通道清单里有 draft.write
  PASS  规范: §2.9.1 里 draft.write 的权限含 write
  PASS  规范: §2.9.1 的通道清单里有 aid.compile
  PASS  规范: §2.9.1 里 aid.compile 的权限含 write
  PASS  规范: §2.9.1 的通道清单里有 aiv.render
  PASS  规范: §2.9.1 里 aiv.render 的权限含 write
  PASS  规范: §2.9.1 里 aiv.render 的权限含 execute

[68] 内置工具目录里的三条创作通道
  PASS  代码: 母稿工具名 就是 draft.write
  PASS  代码: 内置工具目录里有 draft.write 的权限声明
  PASS  代码: draft.write 的权限含 write
  PASS  代码: 图文工具名 就是 aid.compile
  PASS  代码: 内置工具目录里有 aid.compile 的权限声明
  PASS  代码: aid.compile 的权限含 write
  PASS  代码: 成片工具名 就是 aiv.render
  PASS  代码: 内置工具目录里有 aiv.render 的权限声明
  PASS  代码: aiv.render 的权限含 write
  PASS  代码: aiv.render 的权限含 execute

[69] creation 技能的工作流
  PASS  代码: 内置技能里有 creation
  PASS  代码: creation 的三步依次是写母稿、图文编译、成片

[70] 作品目录 data/works
  PASS  规范: kernel.md 的数据目录树里有 works/
  PASS  规范: docs/user-guide.md 的数据目录树里有 works/
  PASS  规范: docs/ui-debugging-guide.md 的数据目录树里有 works/
  PASS  规范: v-people-single-machine-architecture-v1.2.md 的数据目录树里有 works/
  PASS  代码: bootstrap 里有 WORKS_DIRECTORY 常量
  PASS  代码: DATA_DIRECTORIES 里有作品目录这一项

[71] 权限补写的语义写准了
  PASS  规范: §4.6 写了已有技能只在权限为空时补写
  PASS  规范: §4.6 写明「没有权限（None）」也算空
  PASS  规范: §4.6 写明空串也算空
  PASS  规范: §4.6 写明空数组 `[]` 也算空
  PASS  规范: §4.6 写明解析不出来就不动

[72] 种技能的顺序
  PASS  代码: 启动时种下内置技能
  PASS  代码: 启动时种下内置工具
  PASS  代码: 种技能排在种工具前面

[73] creation 那张表与工作流一致
  PASS  规范: §4.2 的表里三步依次是那三个工具
  PASS  规范与代码: §4.2 的表与 creation 的工作流逐项一致

[74] 资产协议：配置与特性对得上
  PASS  规范: kernel.md §9.3 写了资产协议这一节
  PASS  规范: §9.3 写明 Cargo.toml 要开 protocol-asset 特性
  PASS  规范: §9.3 写明配置里要开 assetProtocol 并给 scope
  PASS  代码: tauri.conf.json 的 assetProtocol 是开着的
  PASS  代码: tauri.conf.json 的 assetProtocol.scope 不是空的
  PASS  代码: Cargo.toml 里有 tauri 依赖
  PASS  代码: Cargo.toml 的 tauri 依赖开着 protocol-asset 特性

OK: 772 项检查全部通过
```

## rust-test.log
```
test services::channels::aid::tests::输入里没有上一步的输出要报错 ... ok
test services::channels::aid::tests::通道的声明要跟契约对上 ... ok
test services::channels::aiv::tests::契约指了不存在的立绘就不算有贴片 ... ok
test services::channels::aiv::tests::契约里没有音色也算未配置音色 ... ok
test services::channels::aiv::tests::抽口播稿不收下一个小节的内容 ... ok
test services::channels::aiv::tests::抽口播稿小节里没有代码块要报错 ... ok
test services::channels::aiv::tests::抽口播稿找不到小节要报错 ... ok
test services::channels::aiv::tests::抽口播稿按aiv的口径取代码块里的句子 ... ok
test services::channels::aiv::tests::有立绘时传参数且贴片为真 ... ok
test services::channels::aiv::tests::没有立绘时第3步照常出片并说明降级 ... ok
test services::channels::aiv::tests::没有音色供应方时第3步不编造产物 ... ok
test services::channels::aiv::tests::调aiv时带上那两条缝 ... ok
test services::channels::aiv::tests::身份契约还没有时也说未配置音色但说清是哪一种 ... ok
test services::channels::aiv::tests::通道的声明要跟契约对上 ... ok
test services::channels::draft::tests::写母稿会补齐索引链 ... ok
test services::channels::draft::tests::分类里有上一级目录要被拦住 ... ok
test services::channels::draft::tests::分类里有斜杠要被拦住 ... ok
test services::channels::draft::tests::分类页的分类名与标题对得上 ... ok
test services::channels::draft::tests::标题太长要被拦住 ... ok
test services::channels::draft::tests::模型没给标题要报错并点名 ... ok
test services::channels::draft::tests::模型给的不是json要报错 ... ok
test services::channels::draft::tests::母稿树根部不补索引页 ... ok
test services::channels::draft::tests::输入是空的在调模型之前就红 ... ok
test services::channels::draft::tests::输出是单行的 ... ok
test services::channels::draft::tests::通道的声明要跟契约对上 ... ok
test services::channels::tests::传了环境子进程就真拿得到 ... ok
test services::channels::tests::单行json不许内嵌换行 ... ok
test services::channels::tests::没传环境就一个都不加 ... ok
test services::channels::tests::没配仓的路径就报错不猜 ... ok
test services::channels::tests::被信号杀掉的退出码是负一 ... FAILED
test services::channels::tests::解析历史按行切开 ... ok
test services::channels::tests::解析历史遇到坏行要报错不跳过 ... ok
test services::channels::tests::解释器没配时是那个固定路径 ... ok
test services::channels::tests::超时要中断子进程 ... FAILED
test services::channels::tests::跑一个真解释器能拿到退出码与输出 ... FAILED
test services::channels::tests::跑不起来的解释器要报跑不了 ... ok
test services::creation::identity_export::tests::合人格把人格映射进契约 ... ok
test services::creation::identity_export::tests::合资产把视觉资产映射进契约 ... ok
test services::creation::identity_export::tests::合资产时坏颜色就不填 ... ok
test services::creation::identity_export::tests::导出会写出model_json与相对路径的素材 ... ok
test services::creation::identity_export::tests::导出的契约能被aim读 ... ok
test commands::skill::tests::种下内置技能会写上权限 ... ok
test services::creation::identity_export::tests::源和目标是同一个文件时跳过拷贝 ... ok
test services::creation::identity_export::tests::硬缺项没补齐就不导出 ... ok
test services::creation::identity_export::tests::素材是拷过去的且源没被毁掉 ... ok
test services::creation::identity_export::tests::素材不在了就跳过不报错 ... ok
test services::creation::identity_export::tests::颜色不像rrggbb的就不写进去 ... ok
test services::creation::skeleton_writer::tests::体检挑得出超宽字幕 ... ok
test services::creation::skeleton_writer::tests::写盘落在文档目录下的skeleton_yaml ... ok
test services::creation::skeleton_writer::tests::标题取母稿的一级标题取不到就用期路径的文档名 ... ok
test services::creation::skeleton_writer::tests::模型套了代码围栏也能读 ... ok
test services::creation::skeleton_writer::tests::模型给的段没有visual也要炸 ... ok
test services::creation::skeleton_writer::tests::模型给的骨架一个段都没有要报错 ... ok
test services::creation::skeleton_writer::tests::模型给的骨架缺字段要报错不补 ... ok
test services::creation::skeleton_writer::tests::模型调不通要说清是模型没成 ... ok
test services::creation::skeleton_writer::tests::母稿是空的在调模型之前就红 ... ok
test services::creation::tests::契约不在时没有形象那一段 ... ok
test services::creation::skeleton_writer::tests::骨架的路径由平台定不由模型定 ... ok
test services::creation::tests::母稿提示里有人格也有形象 ... ok
test services::creation::tests::形象契约在时提示里有它 ... ok
test services::creation::tests::没有形象契约时母稿提示里还是有人格 ... ok
test services::creation::tests::重跑请求要任务标识也要步序 ... ok
test services::governance::tests::基线分数表只收有分数的评测集 ... ok
test services::governance::tests::总分只算能打分的评测集 ... ok
test services::governance::tests::总分没有可打分的就返回空 ... ok
test services::retrieval::tests::有重排器时召回池更大 ... ok
test services::governance::tests::评测明细同时列出评测集与门禁 ... ok
test services::retrieval::tests::没有重排器时不多召回 ... ok

failures:

---- services::channels::tests::被信号杀掉的退出码是负一 stdout ----

thread 'services::channels::tests::被信号杀掉的退出码是负一' (7486) panicked at crates/vp-application/src/services/channels/mod.rs:440:10:
跑: Failed { name: "跑引擎", reason: "/home/dys/.local/bin/python3.11 跑不起来（解释器在不在？）：No such file or directory (os error 2)" }
stack backtrace:
   0: __rustc::rust_begin_unwind
   1: core::panicking::panic_fmt
   2: core::result::unwrap_failed
   3: <core::result::Result<vp_application::services::channels::子进程结果, vp_executor_runtime::channel::通道错误>>::expect
   4: vp_application::services::channels::tests::被信号杀掉的退出码是负一
   5: vp_application::services::channels::tests::被信号杀掉的退出码是负一::{closure#0}
   6: <vp_application::services::channels::tests::被信号杀掉的退出码是负一::{closure#0} as core::ops::function::FnOnce<()>>::call_once
note: Some details are omitted, run with `RUST_BACKTRACE=full` for a verbose backtrace.

---- services::channels::tests::超时要中断子进程 stdout ----

thread 'services::channels::tests::超时要中断子进程' (7491) panicked at crates/vp-application/src/services/channels/mod.rs:422:9:
超时该报 Timeout：通道 跑引擎 执行失败：/home/dys/.local/bin/python3.11 跑不起来（解释器在不在？）：No such file or directory (os error 2)
stack backtrace:
   0: __rustc::rust_begin_unwind
   1: core::panicking::panic_fmt
   2: vp_application::services::channels::tests::超时要中断子进程
   3: vp_application::services::channels::tests::超时要中断子进程::{closure#0}
   4: <vp_application::services::channels::tests::超时要中断子进程::{closure#0} as core::ops::function::FnOnce<()>>::call_once
note: Some details are omitted, run with `RUST_BACKTRACE=full` for a verbose backtrace.

---- services::channels::tests::跑一个真解释器能拿到退出码与输出 stdout ----

thread 'services::channels::tests::跑一个真解释器能拿到退出码与输出' (7493) panicked at crates/vp-application/src/services/channels/mod.rs:404:10:
跑: Failed { name: "跑引擎", reason: "/home/dys/.local/bin/python3.11 跑不起来（解释器在不在？）：No such file or directory (os error 2)" }
stack backtrace:
   0: __rustc::rust_begin_unwind
   1: core::panicking::panic_fmt
   2: core::result::unwrap_failed
   3: <core::result::Result<vp_application::services::channels::子进程结果, vp_executor_runtime::channel::通道错误>>::expect
   4: vp_application::services::channels::tests::跑一个真解释器能拿到退出码与输出
   5: vp_application::services::channels::tests::跑一个真解释器能拿到退出码与输出::{closure#0}
   6: <vp_application::services::channels::tests::跑一个真解释器能拿到退出码与输出::{closure#0} as core::ops::function::FnOnce<()>>::call_once
note: Some details are omitted, run with `RUST_BACKTRACE=full` for a verbose backtrace.


failures:
    services::channels::tests::被信号杀掉的退出码是负一
    services::channels::tests::超时要中断子进程
    services::channels::tests::跑一个真解释器能拿到退出码与输出

test result: FAILED. 84 passed; 3 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s

[1m[91merror[0m: test failed, to rerun pass `-p vp-application --lib`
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
[32m✓[39m 112 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:728:0:
      728 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-1RPvKmbq.css  [39m[1m[2m 32.66 kB[22m[1m[22m[2m │ gzip:   5.30 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DINg7zi2.js   [39m[1m[2m386.92 kB[22m[1m[22m[2m │ gzip: 116.93 kB[22m
[32m✓ built in 2.23s[39m
```

## vitest.log
```
act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act
An update to MemoryPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 studio 渲染对应页面
[22m[39mAn update to StudioPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act
An update to StudioPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 evolution 渲染对应页面
[22m[39mAn update to EvolutionPage inside a test was not wrapped in act(...).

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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[33m 311[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 3[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m346 passed[39m[22m[90m (346)[39m
[2m   Start at [22m 08:23:21
[2m   Duration [22m 50.05s[2m (transform 1.23s, setup 2.17s, collect 4.77s, tests 17.08s, environment 15.85s, prepare 4.37s)[22m

```

