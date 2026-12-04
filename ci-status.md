# CI 流水线结果

- 提交：`f8ba57549e1a1327a16f2ec27dda8f598da3d583`
- 分支：`main`
- 运行：47247936134（第 1 次尝试）
- 时间：2026-12-04T02:03:05Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success |

## docs-guard.log
```
  PASS  kernel.md: §2.2.6 列出了规则 自述属性
  PASS  kernel.md: §2.2.6 列出了规则 版本事实
  PASS  kernel.md: §2.2.6 列出了规则 官方文档
  PASS  kernel.md: §2.2.6 列出了规则 第三方陈述
  PASS  代码: 提取器里有规则 显式记住
  PASS  代码: 提取器里有规则 偏好陈述
  PASS  代码: 提取器里有规则 长期要求
  PASS  代码: 提取器里有规则 项目背景
  PASS  代码: 提取器里有规则 工具上下文
  PASS  代码: 提取器里有规则 反复做法
  PASS  代码: 提取器里有规则 自述属性
  PASS  代码: 提取器里有规则 版本事实
  PASS  代码: 提取器里有规则 官方文档
  PASS  代码: 提取器里有规则 第三方陈述
  PASS  代码: 提取器认得出外部事实
  PASS  代码: 记忆运行时有从消息提取的方法
  PASS  代码: 提取只落候选，不自动确认
  PASS  代码: 命令层有从会话提取的入口
  PASS  代码: 提取命令不碰确认
  PASS  代码: 桌面壳有提取候选的命令
  PASS  代码: 桌面壳有提取候选的测试入口
  PASS  代码: 桌面壳注册了提取候选的命令
  PASS  契约: memory.json 里有提取候选的命令名
  PASS  代码: 前端有提取候选的服务
  PASS  代码: 记忆页真的调了提取
  PASS  代码: 记忆页有提取的入口
  PASS  ui.md: 记忆页要能从会话提取候选

[62] 命令接线（契约 ↔ 后端注册 ↔ 前端调用）
  PASS  契约: memory.json 里 delete 指向 delete_memory
  PASS  后端: 壳注册了 memory::delete_memory
  PASS  壳: memory.rs 有 delete_memory 命令
  PASS  壳: memory.rs 有 delete_memory_of 可测函数
  PASS  命令层: commands/memory.rs 有 删除记忆
  PASS  前端: services/memory.ts 调了 contract.commands.delete
  PASS  前端: 有 MemoryItem 类型声明
  PASS  前端: services/memory.ts 用上了 MemoryItem
  PASS  规范: kernel.md §9.1 列出了 delete_memory
  PASS  契约: studio.json 里 getArtifact 指向 get_artifact
  PASS  后端: 壳注册了 studio::get_artifact
  PASS  壳: studio.rs 有 get_artifact 命令
  PASS  壳: studio.rs 有 get_artifact_of 可测函数
  PASS  命令层: commands/studio.rs 有 读产物详情
  PASS  前端: services/studio.ts 调了 contract.commands.getArtifact
  PASS  前端: 有 ArtifactDetail 类型声明
  PASS  前端: services/studio.ts 用上了 ArtifactDetail
  PASS  规范: kernel.md §9.1 列出了 get_artifact
  PASS  契约: settings.json 里 getProviderConfig 指向 get_provider_config
  PASS  后端: 壳注册了 settings::get_provider_config
  PASS  壳: settings.rs 有 get_provider_config 命令
  PASS  壳: settings.rs 有 get_provider_config_of 可测函数
  PASS  命令层: commands/settings.rs 有 供应方详情
  PASS  前端: services/settings.ts 调了 contract.commands.getProviderConfig
  PASS  前端: 有 ProviderConfigDetail 类型声明
  PASS  前端: services/settings.ts 用上了 ProviderConfigDetail
  PASS  规范: kernel.md §9.1 列出了 get_provider_config
  PASS  规范: kernel.md §4.4 写了记忆删除这项职责
  PASS  规范: kernel.md §4.4 写明删除不物理删行、事件记 deleted
  PASS  规范: kernel.md §7.5 写明读产物详情给本体、溯源与内容摘要
  PASS  规范: kernel.md §11.2 写明读供应方配置只给非密信息
  PASS  代码: ProviderConfigDetail 有 has_api_key_ref 布尔
  PASS  代码: ProviderConfigDetail 没有 api_key_ref 字段

[63] 事件机制与恢复执行器
  PASS  规范: kernel.md §9.2 列了 21 个事件名（实际 21 个）
  PASS  领域: vp-domain 的事件名清单与 kernel.md §9.2 一致
  PASS  领域: vp-domain 有「全部事件名」清单供守卫核对
  PASS  契约: contract/events.json 的事件名与 kernel.md §9.2 一致
  PASS  前端: services/events.ts 从契约文件取事件名
  PASS  前端: services/events.ts 有订阅与退订
  PASS  壳: src-tauri/src/events.rs 实现了事件发布口
  PASS  壳: 事件发布口真的把事件 emit 出去
  PASS  规范: kernel.md §9.2 写明事件只负责通知
  PASS  代码: 事件 artifact-created 有地方真的发（事件名::产物已创建）
  PASS  代码: 事件 persona-draft-saved 有地方真的发（事件名::人格草稿已保存）
  PASS  代码: 事件 persona-evaluation-completed 有地方真的发（事件名::人格评测已完成）
  PASS  代码: 事件 task-reviewing 有地方真的发（事件名::任务在复核）
  PASS  代码: 事件 task-waiting-tool 有地方真的发（事件名::任务在等工具）
  PASS  代码: 事件 task-created 有地方真的发（事件名::任务已创建）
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

OK: 704 项检查全部通过
```

## rust-test.log
```

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_lifecycle.rs (target/debug/build/vp-task-runtime/5e94c7631266f038/out/task_lifecycle-5e94c7631266f038)

running 9 tests
test 保存步骤会推进当前步骤并落库 ... ok
test 保存步骤要求步骤属于该任务 ... ok
test 创建任务会落库 ... ok
test 取消任务会记下取消状态 ... ok
test 推进状态会落库 ... ok
test 暂停任务会记下暂停状态 ... ok
test 运行时错误能透出仓储失败 ... ok
test 非法转移不改变状态也不落库 ... ok
test 重试任务会计上重试次数 ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_recovery.rs (target/debug/build/vp-task-runtime/d5169417e9130660/out/task_recovery-d5169417e9130660)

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
[32m✓[39m 108 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:728:0:
      728 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-joj3DMJI.css  [39m[1m[2m 31.02 kB[22m[1m[22m[2m │ gzip:   5.11 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-Cfm5llVm.js   [39m[1m[2m382.47 kB[22m[1m[22m[2m │ gzip: 115.51 kB[22m
[32m✓ built in 1.79s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 245[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 3[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 3[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 3[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 3[2mms[22m[39m

[2m Test Files [22m [1m[32m34 passed[39m[22m[90m (34)[39m
[2m      Tests [22m [1m[32m318 passed[39m[22m[90m (318)[39m
[2m   Start at [22m 01:58:42
[2m   Duration [22m 36.23s[2m (transform 957ms, setup 1.51s, collect 3.41s, tests 11.95s, environment 11.71s, prepare 3.17s)[22m

```

