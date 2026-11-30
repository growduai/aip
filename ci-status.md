# CI 流水线结果

- 提交：`4c432ece2c2aa7c4ae770eb9518bf23e78e08e95`
- 分支：`main`
- 运行：46434515928（第 1 次尝试）
- 时间：2026-11-30T14:04:07Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success |

## docs-guard.log
```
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

[24] 真实供应方与向量检索（代码里有、文档里写着）
  PASS  README: 写了「MINIMAX_API_KEY」
  PASS  README: 写了「RRF」
  PASS  README: 写了「词袋」
  PASS  手册: 写了嵌入端点怎么接
  PASS  手册: 写了怎么查连通性
  PASS  代码: 有 MiniMax 对话适配器
  PASS  代码: 对话走 Anthropic 形状的 /messages
  PASS  代码: 有 MiniMax 嵌入适配器
  PASS  代码: 有本机确定性嵌入兜底
  PASS  代码: 嵌入请求用 MiniMax 的 texts 形状
  PASS  代码: 嵌入出错时 vectors 为 null 也读得出来
  PASS  代码: 存储层能按向量检索
  PASS  代码: 知识检索走共用的混合检索

[25] 开放平台供应方（两种形状都在、文档说清怎么接）
  PASS  README: 写了「开放平台」
  PASS  README: 写了「OpenAI 形状」
  PASS  README: 写了「MINIMAX_API_SHAPE」
  PASS  手册: 写了开放平台的端点
  PASS  手册: 两种形状的路径都写了
  PASS  代码: 供应方支持两种协议形状
  PASS  代码: 两种形状都实现了
  PASS  代码: OpenAI 形状打 chat/completions
  PASS  代码: 壳按端点选协议形状

[26] 凭据文件（桌面用户配一次就长期用）
  PASS  手册: 写了「credentials.toml」
  PASS  手册: 写了「chmod 600」
  PASS  README: 讲了凭据文件
  PASS  代码: 凭据文件能读出 api_key
  PASS  代码: 凭据文件是 TOML
  PASS  代码: 凭据文件不在实例目录里

[27] 站点与凭据（key 与站点要对上）
  PASS  README: 写了「api.minimaxi.com」
  PASS  README: 写了「api.minimax.io」
  PASS  手册: 写了站点不对时的报错
  PASS  手册: 写了余额不足时的报错
  PASS  手册: 写了活体验证怎么跑
  PASS  代码: 活体验证工具读凭据文件
  PASS  代码: 活体验证与应用走同一条解析路
  PASS  代码: 测试夹具用本地 mock
  PASS  代码: 测试夹具覆盖了选出来的供应方

[28] 备份包格式与恢复校验
  PASS  手册: 写了「checksums.sha256」
  PASS  手册: 写了「manifest.json」
  PASS  手册: 写了备份包的结构（vpeople-backup.zip）
  PASS  README: 说了备份包的格式
  PASS  代码: 备份包里写校验和清单
  PASS  代码: 恢复前核对校验和
  PASS  代码: 恢复后检查产物引用的文件

[29] 运维卫生（日志轮转与目录权限）
  PASS  README: 说了日志会轮转
  PASS  README: 说了目录权限
  PASS  手册: 说了日志会轮转
  PASS  手册: 说了目录权限
  PASS  代码: 日志有单文件大小上限
  PASS  代码: 日志有保留份数上限
  PASS  代码: 日志会轮转
  PASS  代码: 实例目录会收紧权限

[30] 密钥存钥匙串（§11 的首选方案）
  PASS  README: 写了钥匙串引用
  PASS  手册: 写了怎么把密钥存进钥匙串
  PASS  手册: 写了引用怎么写
  PASS  代码: 能从钥匙串读密钥
  PASS  代码: 用 security 命令行读钥匙串

[31] 向量检索（两路口径一致、对话里也生效）
  PASS  手册: 写了嵌入模型名 embo-01
  PASS  手册: 写了嵌入维度 1536
  PASS  README: 写了嵌入模型名
  PASS  README: 说了对话里也走向量那路
  PASS  代码: 有共用的混合检索
  PASS  代码: 应用层把两路结果融合
  PASS  代码: 用了 RRF 融合
  PASS  代码: 对话里的知识检索走混合检索
  PASS  代码: 向量检索也按知识分类过滤
  PASS  代码: 向量检索也按核验状态过滤

[32] 重排（接进检索了、默认不开、坏了不致命）
  PASS  README: 写了怎么开重排
  PASS  手册: 写了怎么开重排
  PASS  手册: 说了 MiniMax 没有重排端点
  PASS  代码: 有重排适配器接口
  PASS  代码: 有用对话模型重排的实现
  PASS  代码: 有本机确定性重排的实现
  PASS  代码: 应用层有重排这一步
  PASS  代码: 召回池比返回条数大
  PASS  代码: 重排坏了就退回原来的顺序
  PASS  代码: 桌面壳会选重排器
  PASS  代码: 重排有开关

OK: 288 项检查全部通过
```

## rust-test.log
```

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s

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
test 重试任务会计上重试次数 ... ok
test 非法转移不改变状态也不落库 ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_recovery.rs (target/debug/build/vp-task-runtime/94c8739917baa55b/out/task_recovery-94c8739917baa55b)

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
[2mdist/[22m[2massets/[22m[35mindex-Bq9epdF6.css  [39m[1m[2m 26.91 kB[22m[1m[22m[2m │ gzip:   4.45 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DEMZoFIj.js   [39m[1m[2m349.04 kB[22m[1m[22m[2m │ gzip: 105.99 kB[22m
[32m✓ built in 2.08s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 278[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m

[2m Test Files [22m [1m[32m27 passed[39m[22m[90m (27)[39m
[2m      Tests [22m [1m[32m230 passed[39m[22m[90m (230)[39m
[2m   Start at [22m 14:02:23
[2m   Duration [22m 36.45s[2m (transform 1.05s, setup 1.71s, collect 3.63s, tests 11.25s, environment 12.14s, prepare 3.20s)[22m

```

