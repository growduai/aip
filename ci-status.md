# CI 流水线结果

- 提交：`05a4d13328778815e7a93a1054a43d586e8ea92f`
- 分支：`main`
- 运行：46366623992（第 1 次尝试）
- 时间：2026-11-30T06:30:44Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success |

## docs-guard.log
```
  PASS  README: 里程碑列表里有 P6 前置

[15] 执行上下文契约（用户可调的执行上下文）
  PASS  kernel: 执行上下文里有 persona_release_id
  PASS  kernel: 执行上下文里有 knowledge_scope
  PASS  kernel: 执行上下文里有 memory_scope
  PASS  kernel: 执行上下文里有 model_profile_id
  PASS  kernel: 执行上下文写明「没选范围就是什么都不限」
  PASS  kernel: 执行上下文写明「选项跟着任务走」
  PASS  kernel: 执行上下文写明「模型档案必须属于实际在跑的那个供应方」
  PASS  ui.md: 要求用户能看见并调整执行上下文
  PASS  kernel: 有执行上下文的可选部分一节
  PASS  README: 写了执行上下文这件事

[16] 首页契约（工作台要展示什么）
  PASS  ui.md: 首页要求里有「展示数字人身份」
  PASS  ui.md: 首页要求里有「展示数字人运行状态」
  PASS  ui.md: 首页要求里有「展示关键数据」
  PASS  ui.md: 首页要求里有「展示最近活动」
  PASS  ui.md: 首页要求里有「提供常用功能入口」
  PASS  ui.md: 有首页一节
  PASS  README: 写了首页工作台

[17] P6 契约（产品化的交付清单）
  PASS  kernel: P6 交付里有「安装包签名」
  PASS  kernel: P6 交付里有「备份恢复」
  PASS  kernel: P6 交付里有「日志和诊断」
  PASS  kernel: P6 交付里有「升级机制」
  PASS  README: 讲了备份与恢复
  PASS  README: 讲了诊断

[18] M7 契约（单实例与首次启动向导）
  PASS  kernel: P6 交付里有「单实例」
  PASS  kernel: P6 交付里有「首次启动向导」
  PASS  V1.2: 交付清单勾上了首次启动向导与单实例初始化
  PASS  README: 专节里讲了「实例锁」
  PASS  README: 专节里讲了「首次启动向导」
  PASS  README: 专节里讲了「instance.lock」
  PASS  手册: 讲了「instance.lock」
  PASS  手册: 讲了「首次启动向导」
  PASS  代码: 锁文件名就是 instance.lock

[19] P6 升级契约（迁移失败要有恢复路径）
  PASS  kernel: P6 交付里有「升级机制」
  PASS  kernel: P6 交付里写了迁移失败的「恢复路径」
  PASS  V1.2: 保留了「迁移失败时保留原数据库并提供恢复路径」
  PASS  V1.2: 保留了「检查应用与数据库 schema 兼容性」
  PASS  README: 讲了 schema 兼容性检查
  PASS  手册: 讲了迁移失败怎么办

[20] 顶栏入口契约（备份能点，帮助说清真实原因）
  PASS  README: 讲了顶栏的一键备份
  PASS  手册: 讲了顶栏的一键备份
  PASS  手册: 不再说顶栏备份入口是禁用的
  PASS  手册: 写明帮助入口的真实原因

[21] 内置技能契约（新实例开箱就有技能）
  PASS  V1.2: 交付清单勾上了「Agent Runtime 与至少两个可用 Skill」
  PASS  README: 讲了内置技能
  PASS  手册: 讲了内置技能
  PASS  代码: 桌面壳会种下内置技能
  PASS  代码: 有内置技能 knowledge-qa
  PASS  代码: 有内置技能 tech-article

[22] 源码编码（前端与脚本不能有替换字符）
  PASS  源码: 没有替换字符

[23] V1.0 交付清单（勾上的项代码里要有实现）
  PASS  README: 「macOS 桌面安装包（首发平台）」写明未完成
  PASS  README: 「v-people 桌面应用源代码和可构建工程」标成已完成
  PASS  代码: 「v-people 桌面应用源代码和可构建工程」有 name = "v-people-desktop"（apps/desktop/src-tauri/Cargo.toml）
  PASS  代码: 「v-people 桌面应用源代码和可构建工程」有 "productName"（apps/desktop/src-tauri/tauri.conf.json）
  PASS  README: 「首次启动向导和单实例初始化」标成已完成
  PASS  代码: 「首次启动向导和单实例初始化」有 pub fn acquire（crates/vp-storage/src/instance_lock.rs）
  PASS  代码: 「首次启动向导和单实例初始化」有 get_setup_status（apps/desktop/src-tauri/src/setup.rs）
  PASS  README: 「SQLite schema 与 migration」标成已完成
  PASS  代码: 「SQLite schema 与 migration」有 CREATE TABLE app_meta（migrations/001_initial.sql）
  PASS  代码: 「SQLite schema 与 migration」有 pub fn apply_migrations（crates/vp-storage/src/sqlite/migrate.rs）
  PASS  README: 「本地文件资产管理模块」标成已完成
  PASS  代码: 「本地文件资产管理模块」有 FileIdentityAssetRepository（crates/vp-storage/src/repository/identity_asset.rs）
  PASS  代码: 「本地文件资产管理模块」有 studio::export_artifact（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「Persona 编辑、版本发布和回滚」标成已完成
  PASS  代码: 「Persona 编辑、版本发布和回滚」有 persona::publish_persona（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「Persona 编辑、版本发布和回滚」有 persona::rollback_persona（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「Chat 与本地会话历史」标成已完成
  PASS  代码: 「Chat 与本地会话历史」有 chat::send_message（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「Chat 与本地会话历史」有 chat::list_messages（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「文档导入、知识检索和来源展示」标成已完成
  PASS  代码: 「文档导入、知识检索和来源展示」有 knowledge::import_knowledge_file（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「文档导入、知识检索和来源展示」有 knowledge::search_knowledge（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「长期记忆查看、确认、修订和删除」标成已完成
  PASS  代码: 「长期记忆查看、确认、修订和删除」有 memory::confirm_memory（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「长期记忆查看、确认、修订和删除」有 memory::revise_memory（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「长期记忆查看、确认、修订和删除」有 memory::expire_memory（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「Agent Runtime 与至少两个可用 Skill」标成已完成
  PASS  代码: 「Agent Runtime 与至少两个可用 Skill」有 种下内置技能（apps/desktop/src-tauri/src/skill.rs）
  PASS  README: 「任务列表、进度、取消、重试和恢复」标成已完成
  PASS  代码: 「任务列表、进度、取消、重试和恢复」有 task::cancel_task（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「任务列表、进度、取消、重试和恢复」有 task::retry_task（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「任务列表、进度、取消、重试和恢复」有 task::recover_tasks（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「Artifact 管理和 Provenance」标成已完成
  PASS  代码: 「Artifact 管理和 Provenance」有 studio::get_artifact_provenance（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「Artifact 管理和 Provenance」有 studio::list_artifacts（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「Feedback Event 与 Change Proposal」标成已完成
  PASS  代码: 「Feedback Event 与 Change Proposal」有 governance::record_governance_feedback（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「Feedback Event 与 Change Proposal」有 governance::create_governance_proposal（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「基础评测和人工审批」标成已完成
  PASS  代码: 「基础评测和人工审批」有 governance::submit_proposal_evaluation（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「基础评测和人工审批」有 governance::approve_governance_proposal（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「Provider 配置和隐私控制」标成已完成
  PASS  代码: 「Provider 配置和隐私控制」有 settings::save_provider_config（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「Provider 配置和隐私控制」有 settings::set_capability_switch（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「完整备份、恢复和迁移」标成已完成
  PASS  代码: 「完整备份、恢复和迁移」有 pub fn stage_restore（crates/vp-storage/src/backup.rs）
  PASS  代码: 「完整备份、恢复和迁移」有 pub fn apply_migrations（crates/vp-storage/src/sqlite/migrate.rs）
  PASS  README: 「自动化测试、安装说明和用户手册」标成已完成
  PASS  代码: 「自动化测试、安装说明和用户手册」有 环境准备（docs/ui-debugging-guide.md）
  PASS  代码: 「自动化测试、安装说明和用户手册」有 "test"（apps/desktop/package.json）

OK: 210 项检查全部通过
```

## rust-test.log
```

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s

[1m[92m     Running[0m unittests src/lib.rs (target/debug/build/vp-task-runtime/719505b67e900586/out/vp_task_runtime-719505b67e900586)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_lifecycle.rs (target/debug/build/vp-task-runtime/f0a05f929be4be5a/out/task_lifecycle-f0a05f929be4be5a)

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

[1m[92m     Running[0m tests/task_recovery.rs (target/debug/build/vp-task-runtime/94c8739917baa55b/out/task_recovery-94c8739917baa55b)

running 12 tests
test 失败的步骤要重试 ... ok
test 完成的步骤之后从下一步继续 ... ok
test 已结束的任务不需要恢复 ... ok
test 待执行的步骤从该步继续 ... ok
test 执行中且有幂等键的步骤要重试 ... ok
test 扫描只找可恢复的任务 ... ok
test 扫描只看当前数字人的任务 ... ok
test 执行中且没有幂等键的步骤要人工处理 ... ok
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
[32m✓[39m 91 modules transformed.
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-CG-psGT0.css  [39m[1m[2m 26.74 kB[22m[1m[22m[2m │ gzip:   4.43 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DhExLfMp.js   [39m[1m[2m348.41 kB[22m[1m[22m[2m │ gzip: 105.81 kB[22m
[32m✓ built in 2.17s[39m
```

## vitest.log
```
act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 memory 渲染对应页面
[22m[39mAn update to MemoryPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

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

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m未知路径回落到首页
[22m[39mAn update to HomePage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act
An update to HomePage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m首页不会在其它路径上误命中
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 300[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 7[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m

[2m Test Files [22m [1m[32m27 passed[39m[22m[90m (27)[39m
[2m      Tests [22m [1m[32m227 passed[39m[22m[90m (227)[39m
[2m   Start at [22m 06:29:15
[2m   Duration [22m 36.78s[2m (transform 1.04s, setup 1.59s, collect 3.52s, tests 11.71s, environment 12.35s, prepare 3.14s)[22m

```

