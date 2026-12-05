# CI 流水线结果

- 提交：`86743f8088829079e0cdd2c77609abcd75b63ec3`
- 分支：`main`
- 运行：47498302194（第 1 次尝试）
- 时间：2026-12-05T08:18:31Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | failure | cargo test = failure |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success |

## docs-guard.log
```
  PASS  代码: 事件 task-cancelled 有地方真的发（事件名::任务已取消）
  PASS  代码: 事件 task-started 有地方真的发（事件名::任务已启动）
  PASS  代码: 事件 task-failed 有地方真的发（事件名::任务已失败）
  PASS  代码: 事件 task-completed 有地方真的发（事件名::任务已完成）
  PASS  代码: 事件 task-resumed 有地方真的发（事件名::任务已恢复）
  PASS  代码: 事件 task-paused 有地方真的发（事件名::任务已暂停）
  PASS  代码: 事件 task-progress 有地方真的发（事件名::任务有进展）
  PASS  代码: 事件 proposal-created 有地方真的发（事件名::提案已创建）
  PASS  代码: 事件 feedback-received 有地方真的发（事件名::收到反馈）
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

OK: 765 项检查全部通过
```

## rust-test.log
```
[1m[92m    Updating[0m crates.io index
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[91merror[0m: failed to run custom build command for `v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)`
note: To improve backtraces for build dependencies, set the CARGO_PROFILE_TEST_BUILD_OVERRIDE_DEBUG=true environment variable to enable debug information generation.

Caused by:
  process didn't exit successfully: `/home/runner/work/v-people/v-people/target/debug/build/v-people-desktop/20de40095dbc2abb/out/build_script_build` (exit status: 1)
  --- stdout
  cargo:rerun-if-env-changed=TAURI_CONFIG
  cargo:rustc-check-cfg=cfg(desktop)
  cargo:rustc-cfg=desktop
  cargo:rustc-check-cfg=cfg(mobile)
  cargo:rerun-if-changed=/home/runner/work/v-people/v-people/apps/desktop/src-tauri/tauri.conf.json
  cargo:rustc-env=TAURI_ANDROID_PACKAGE_NAME_APP_NAME=vpeople
  cargo:rustc-env=TAURI_ANDROID_PACKAGE_NAME_PREFIX=cn_growduai
  cargo:rustc-check-cfg=cfg(dev)
  cargo:rustc-cfg=dev

        The `tauri` dependency features on the `Cargo.toml` file does not match the allowlist defined under `tauri.conf.json`.
        Please run `tauri dev` or `tauri build` or add the `protocol-asset` feature.
      
[1m[33mwarning[0m: build failed, waiting for other jobs to finish...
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
[32m✓ built in 2.04s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 273[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 3[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 3[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 3[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m346 passed[39m[22m[90m (346)[39m
[2m   Start at [22m 08:17:27
[2m   Duration [22m 42.57s[2m (transform 1.11s, setup 1.70s, collect 4.22s, tests 15.16s, environment 12.57s, prepare 3.88s)[22m

```

