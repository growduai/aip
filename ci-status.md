# CI 流水线结果

- 提交：`e1a876bdbabac57036c32f76310e45dfaad6fbe9`
- 分支：`main`
- 运行：46600199804（第 1 次尝试）
- 时间：2026-12-01T07:41:49Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success |

## docs-guard.log
```

[44] 主界面不说假话（入口、列表、评分）
  PASS  ui.md: 「去编辑」指向技能管理，不指创作工坊
  PASS  ui.md: 成长评分写明是通过率与趋势
  PASS  代码: 技能的去编辑落到设置页
  PASS  代码: 没有把去编辑指到创作工坊
  PASS  代码: 主界面按状态集合拉任务
  PASS  代码: 拉的是进行中的任务，不含已完成的
  PASS  代码: 通过率与趋势在应用层，是唯一的算法
  PASS  代码: 首页的成长评分走门禁通过率
  PASS  代码: 首页不再取最近一次评测的分数
  PASS  代码: 桌面层不再私藏一份通过率算法

[45] 回滚目标（上一生效版本，不是当前版本）
  PASS  ui.md: 写了发布时要显示回滚目标
  PASS  kernel.md: 回滚目标由 previous_release_id 提供
  PASS  代码: 人格详情带着回滚目标
  PASS  代码: 回滚目标取自发布记录本身
  PASS  代码: 前端的人格详情有回滚目标字段
  PASS  代码: 回滚目标那一栏显示 previous_release_id
  PASS  代码: 回滚目标那一栏不是当前版本

[46] 知识核验（逐层展示，没启用不说通过）
  PASS  ui.md: 写明 L2 未启用时显示「未启用」
  PASS  ui.md: 写明核验要逐层展示
  PASS  代码: 核验记录逐层列出来
  PASS  代码: 不再直接给人看英文摘要串
  PASS  代码: 跳过的层说「未启用」

[47] 设置页的技能管理（契约、版本入口、实话）
  PASS  ui.md: 技能管理承诺了输入输出契约
  PASS  ui.md: 技能管理承诺了版本入口
  PASS  代码: 设置页显示技能的输入契约
  PASS  代码: 设置页显示技能的输出契约
  PASS  代码: 设置页能读技能版本历史
  PASS  代码: 设置页有版本历史的入口
  PASS  代码: 不再把音色参数指向一个不显示它们的地方
  PASS  代码: 工作流解析是共用的一份
  PASS  代码: 技能详情不再自己解析工作流

[48] 工具版本（从存储层上到界面）
  PASS  ui.md: §4.8 写了工具模块
  PASS  kernel.md: 表清单里有工具版本表
  PASS  代码: 应用层有工具服务
  PASS  代码: 应用层能查工具版本
  PASS  代码: 桌面有列工具版本的命令
  PASS  代码: 工具那一项带着版本号
  PASS  代码: 契约里有列工具版本的命令
  PASS  代码: 前端有列工具版本的服务
  PASS  代码: 前端的工具带着版本号
  PASS  代码: 设置页能读工具版本历史
  PASS  代码: 设置页显示工具的版本历史

[49] 执行上下文（这次用了哪一版，看得见）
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

OK: 477 项检查全部通过
```

## rust-test.log
```

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s

[1m[92m     Running[0m unittests src/lib.rs (target/debug/build/vp-task-runtime/719505b67e900586/out/vp_task_runtime-719505b67e900586)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_lifecycle.rs (target/debug/build/vp-task-runtime/f0a05f929be4be5a/out/task_lifecycle-f0a05f929be4be5a)

running 9 tests
test 保存步骤会推进当前步骤并落库 ... ok
test 保存步骤要求步骤属于该任务 ... ok
test 创建任务会落库 ... ok
test 推进状态会落库 ... ok
test 取消任务会记下取消状态 ... ok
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
[32m✓[39m 98 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:728:0:
      728 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-C8xVHSxy.css  [39m[1m[2m 28.60 kB[22m[1m[22m[2m │ gzip:   4.67 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-CinPMMew.js   [39m[1m[2m371.35 kB[22m[1m[22m[2m │ gzip: 111.75 kB[22m
[32m✓ built in 2.21s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[33m 326[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m

[2m Test Files [22m [1m[32m27 passed[39m[22m[90m (27)[39m
[2m      Tests [22m [1m[32m267 passed[39m[22m[90m (267)[39m
[2m   Start at [22m 07:40:10
[2m   Duration [22m 40.42s[2m (transform 1.16s, setup 1.70s, collect 3.83s, tests 15.38s, environment 11.84s, prepare 3.19s)[22m

```

