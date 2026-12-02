# CI 流水线结果

- 提交：`50648e151d9b312cd0af7ea017213022a67db8cf`
- 分支：`main`
- 运行：46856903077（第 1 次尝试）
- 时间：2026-12-02T10:03:36Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success |

## docs-guard.log
```
  PASS  落地文档: 写了明确不做的部分

[54] 执行器（对外做事的通道与四道闸）
  PASS  kernel.md: §2.9.1 写了执行器
  PASS  kernel.md: 执行器有「权限」这一道闸
  PASS  kernel.md: 执行器有「人工确认」这一道闸
  PASS  kernel.md: 执行器有「超时」这一道闸
  PASS  kernel.md: 执行器有「审计」这一道闸
  PASS  kernel.md: 写明审计永远要留
  PASS  kernel.md: 写明权限从注册表来
  PASS  代码: 有执行通道的抽象
  PASS  代码: 浏览网页通道的名字只有一处
  PASS  代码: 通道声明浏览网页要执行权限
  PASS  代码: 浏览网页不触发人工确认
  PASS  代码: 执行器 crate 登记在 workspace 的 members 里

[55] 执行器的四道闸（权限、确认、超时、审计）
  PASS  kernel.md: 写明确认闸就绪前不放行
  PASS  kernel.md: 写明对外做事要单独授权
  PASS  代码: 发布通道不在内置工具目录里
  PASS  代码: 启动时把发布通道种进注册表
  PASS  代码: 执行器有「过权限闸」
  PASS  代码: 执行器有「过确认闸」
  PASS  代码: 执行器有「过时限闸」
  PASS  代码: 执行器有「记审计」
  PASS  代码: 审计在成败两条路上都走
  PASS  代码: 人工确认闸是真实的抽象
  PASS  代码: 浏览网页通道的名字只有一处
  PASS  代码: 浏览网页在内置工具目录里
  PASS  代码: 内置目录里浏览网页要执行权限
  PASS  代码: 有内置技能用得上浏览网页
  PASS  代码: 内置技能的工作流真的引用了浏览网页

[56] 执行通道（界面上认得出来）
  PASS  ui.md: §4.8 写了执行通道
  PASS  ui.md: 写明执行通道要标出来
  PASS  ui.md: 写明第一批有哪些通道
  PASS  代码: 设置页按权限判断是不是执行通道
  PASS  代码: 执行通道有单独的标记

[57] 公众号发布（通道、批准、入口）
  PASS  kernel.md: 表清单里有执行批准表
  PASS  kernel.md: 写明批准是一次性的
  PASS  代码: 公众号通道要的是发布权限
  PASS  代码: 公众号通道声明要人点头
  PASS  代码: 只用 draft/add 建草稿
  PASS  代码: 取 token 用 secret 参数
  PASS  代码: access_token 放 query
  PASS  代码: 发布通道不在内置工具目录里
  PASS  代码: 启动时把发布通道种进注册表
  PASS  代码: 有从批准表里找批准的闸
  PASS  代码: 执行成功后把批准用掉
  PASS  代码: 作品上有发到公众号的入口
  PASS  代码: 发之前要点一下确认
  PASS  代码: 入口会先记批准

[58] 用户手册（六项齐全才算数）
  PASS  用户手册: 有「安装」这一节
  PASS  用户手册: 有「配置」这一节
  PASS  用户手册: 有「使用」这一节
  PASS  用户手册: 有「隐私」这一节
  PASS  用户手册: 有「备份」这一节
  PASS  用户手册: 有「故障排查」这一节
  PASS  用户手册: 写清了当前已知限制
  PASS  用户手册: 指得着开发调试指南
  PASS  README: 指向用户手册
  PASS  single-machine: 交付物清单指向用户手册

[59] 贡献手册（规矩不能丢）
  PASS  贡献手册: 写了「规范 + 守卫 + 实现」
  PASS  贡献手册: 写了「判据要能反向验红」
  PASS  贡献手册: 写了「每条提交必须自包含」
  PASS  贡献手册: 写了「中文标识符」
  PASS  贡献手册: 写了「注释写」
  PASS  贡献手册: 写了「git commit -F」
  PASS  贡献手册: 写了「clippy」
  PASS  贡献手册: 写了「干净检出」
  PASS  贡献手册: 指得着 SSOT
  PASS  README: 指向贡献手册

[60] 用户手册随包分发（帮助入口能点开）
  PASS  代码: 打包配置里的手册文件真的在
  PASS  代码: 打包配置指向的是仓库里那本手册
  PASS  代码: 手册在资源目录里的文件名是 user-guide.md
  PASS  代码: 打包配置把用户手册放进资源目录
  PASS  代码: 后端内嵌了手册正文
  PASS  代码: 内嵌的手册就是 docs/user-guide.md
  PASS  代码: 后端有读手册的命令
  PASS  代码: 后端按打包后的文件名找手册
  PASS  代码: read_user_guide 在命令清单里
  PASS  代码: 契约里写了 readUserGuide
  PASS  代码: 前端有读手册的服务
  PASS  代码: 前端服务真的调了契约里的命令
  PASS  代码: 手册面板真的去读手册
  PASS  代码: 手册正文不直接当 HTML 插进去
  PASS  代码: 顶栏有帮助按钮
  PASS  代码: 帮助按钮不是禁用态
  PASS  代码: 帮助按钮点了有反应
  PASS  代码: 帮助按钮点开的是面板状态
  PASS  代码: 帮助按钮打开的就是手册面板
  PASS  代码: 顶栏渲染了手册面板
  PASS  代码: 渲染器声明了支持的写法清单
  PASS  手册: 「标题」在渲染器支持的清单里
  PASS  手册: 「无序列表」在渲染器支持的清单里
  PASS  手册: 「有序列表」在渲染器支持的清单里
  PASS  手册: 「表格」在渲染器支持的清单里
  PASS  手册: 「代码块」在渲染器支持的清单里
  PASS  手册: 「引用」在渲染器支持的清单里
  PASS  手册: 「分隔线」在渲染器支持的清单里
  PASS  手册: 「行内粗体」在渲染器支持的清单里
  PASS  手册: 「行内代码」在渲染器支持的清单里
  PASS  手册: 「链接」在渲染器支持的清单里
  PASS  README: 不再说手册没打包进应用
  PASS  调试手册: 不再说手册没打包进应用
  PASS  用户手册: 不再说手册没打包进应用
  PASS  README: 不再说帮助入口是禁用态
  PASS  调试手册: 不再说帮助入口是禁用的
  PASS  用户手册: 写明自己随应用打包

OK: 580 项检查全部通过
```

## rust-test.log
```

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
[32m✓[39m 104 modules transformed.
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
[2mdist/[22m[2massets/[22m[36mindex-DHZuld6b.js   [39m[1m[2m378.34 kB[22m[1m[22m[2m │ gzip: 114.15 kB[22m
[32m✓ built in 2.24s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[33m 309[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m

[2m Test Files [22m [1m[32m32 passed[39m[22m[90m (32)[39m
[2m      Tests [22m [1m[32m296 passed[39m[22m[90m (296)[39m
[2m   Start at [22m 10:01:45
[2m   Duration [22m 43.54s[2m (transform 1.11s, setup 1.89s, collect 4.22s, tests 14.90s, environment 13.67s, prepare 3.81s)[22m

```

