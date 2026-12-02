# CI 流水线结果

- 提交：`78606c0ef7e80ea8d7dad59051a944b26db8e076`
- 分支：`main`
- 运行：46791200168（第 1 次尝试）
- 时间：2026-12-02T01:58:33Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success |

## docs-guard.log
```
  PASS  ui.md: 写明技能的执行记录是「用了哪一版」
  PASS  ui.md: 写明工具的执行记录是「用了哪一版」
  PASS  ui.md: 说清执行记录这一层的边界
  PASS  kernel.md: 执行上下文刻意不做索引
  PASS  代码: 任务详情显示技能版本
  PASS  代码: 任务详情显示工具版本
  PASS  代码: 主界面的「本次」显示技能版本
  PASS  代码: 主界面的「本次」显示工具版本
  PASS  代码: 版本引用的格式化是共用的一份
  PASS  代码: 没用到的就说没用到

[50] 记忆治理（来源、修改、合并有入口）
  PASS  ui.md: 每条记忆要记来源
  PASS  ui.md: 记忆要能修改
  PASS  ui.md: 记忆要能合并
  PASS  ui.md: 记忆要能查看来源
  PASS  代码: 前端有读记忆来源的服务
  PASS  代码: 前端有修改记忆的服务
  PASS  代码: 前端有合并记忆的服务
  PASS  代码: 记忆页有看来源的入口
  PASS  代码: 记忆页有修改的入口
  PASS  代码: 记忆页真的调了合并
  PASS  代码: 记忆页真的读了来源

[51] 进化页（回滚、评测追踪、反馈来源）
  PASS  ui.md: 反馈来源里有人格评测结果
  PASS  ui.md: 反馈来源里有平台内容反馈指标
  PASS  ui.md: 反馈来源里有数字人自省日志
  PASS  ui.md: 来源在反馈录入处选择
  PASS  ui.md: 评测数据要能追踪到
  PASS  代码: 进化页真的调了回滚
  PASS  代码: 进化页真的列了评测
  PASS  代码: 进化页真的写了反馈
  PASS  代码: 反馈来源里有「evaluation」
  PASS  代码: 反馈来源里有「usage_metric」
  PASS  代码: 反馈来源里有「self_reflection」

[52] 剩下三处接线（重新处理、超时、版本变更记录）
  PASS  ui.md: 知识详情承诺了重新处理
  PASS  ui.md: 说清重新处理当前是全量重建
  PASS  ui.md: 人格版本管理承诺了查看版本变更记录
  PASS  ui.md: 设置页承诺了超时配置
  PASS  代码: 知识页真的调了重建索引
  PASS  代码: 界面上说清是全量重建
  PASS  代码: 模型档案的超时不再是写死的 null
  PASS  代码: 不再把超时写死成空
  PASS  代码: 版本记录带审批人
  PASS  代码: 版本记录带评测记录

[53] 产品定位（判据，不能丢）
  PASS  kernel.md: §1.1 写了产品定位
  PASS  kernel.md: 写明是对通用助手的优化与专精
  PASS  kernel.md: 写明以自然语言交互为主
  PASS  kernel.md: 写明边界是单实例单数字人
  PASS  kernel.md: 能力按意图暴露，不按 API 暴露
  PASS  kernel.md: 通用性两个来源都得成立
  PASS  kernel.md: 深度优先，不做多数字人协作
  PASS  kernel.md: 说清内置与工具集合的区别
  PASS  落地文档: 写了按定位排的下一轮顺序
  PASS  落地文档: 第一顺位是发布执行器
  PASS  落地文档: 第二顺位是工具配额与超时
  PASS  落地文档: 第三顺位是用户自定义工具
  PASS  落地文档: 下一轮顺序表列全了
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

OK: 523 项检查全部通过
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
[32m✓[39m 100 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:728:0:
      728 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-B8OdBKRM.css  [39m[1m[2m 28.96 kB[22m[1m[22m[2m │ gzip:   4.74 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DHmBzMLK.js   [39m[1m[2m372.56 kB[22m[1m[22m[2m │ gzip: 112.12 kB[22m
[32m✓ built in 1.65s[39m
```

## vitest.log
```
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 231[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 3[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 3[2mms[22m[39m

[2m Test Files [22m [1m[32m27 passed[39m[22m[90m (27)[39m
[2m      Tests [22m [1m[32m271 passed[39m[22m[90m (271)[39m
[2m   Start at [22m 01:56:51
[2m   Duration [22m 29.89s[2m (transform 822ms, setup 1.18s, collect 2.75s, tests 10.85s, environment 9.28s, prepare 2.31s)[22m

```

