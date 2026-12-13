# CI 流水线结果

- 提交：`3a0e8cb28c1b82187afd95c3f61062d5a2ad5305`
- 分支：`main`
- 运行：49077521931（第 1 次尝试）
- 时间：2026-12-13T06:37:59Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | cancelled | cargo test = skipped |
| 前端类型检查与测试 | cancelled | typecheck = success / vitest = cancelled / build = skipped |
| 文档一致性守卫 | failure | guard = failure / guard tests = skipped |
| 静态检查 | cancelled | clippy = skipped / rustfmt = failure（差异 1316 处，只报告不拦截） |
| 依赖审计 | success | cargo audit = success / npm audit = success |
| 桌面安装包打包（Linux） | cancelled | tauri build = skipped |
| 桌面安装包打包（Windows） | cancelled | tauri build = skipped / 桌面壳用例 = skipped |
| 真引擎的跨仓契约 | cancelled | 拉引擎 = cancelled / 契约用例 = skipped |

## cargo-audit.log
```
[0m[0m[1m[32m    Fetching[0m advisory database from `https://github.com/RustSec/advisory-db.git`
[0m[0m[1m[32m      Loaded[0m 1641 security advisories (from /home/runner/.cargo/advisory-db)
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

## docs-guard.log
```
  PASS  规范: §7.3 的快照字段表有 plan_digest
  PASS  规范: §7.3 的快照字段表有 input_digest
  PASS  规范: §6.1 D 组写了 task_steps.depends_on
  PASS  规范: docs/ui.md 说了界面上要标出依赖
  PASS  规范: docs/ui.md 说了界面上要显示计划版本
  PASS  规范: docs/ui.md 说了界面上要显示计划摘要
  PASS  规范: docs/ui.md 说了界面上要显示输入摘要
  PASS  代码: 步骤行带依赖
  PASS  代码: 领域层有依赖表与后继闭包（依赖的算法只有一处）
  PASS  代码: 后继闭包按上游往下走
  PASS  代码: 领域层有上游闭包（上游的算法只有一处）
  PASS  代码: 领域层有计划摘要（摘要的算法只有一处）
  PASS  代码: 执行上下文有 pub plan_version: i64
  PASS  代码: 执行上下文有 pub plan_digest: String
  PASS  代码: 执行上下文有 pub input_digest: String
  PASS  数据: 迁移有「ALTER TABLE task_steps ADD COLUMN depends_on」
  PASS  数据: 迁移有「ALTER TABLE task_contexts ADD COLUMN plan_version」
  PASS  数据: 迁移有「ALTER TABLE task_contexts ADD COLUMN plan_digest」
  PASS  数据: 迁移有「ALTER TABLE task_contexts ADD COLUMN input_digest」
  PASS  数据: 迁移只加列，不加表
  PASS  数据: 迁移写明只加列不加表
  PASS  数据: 迁移登记了 014 这一版
  PASS  代码: 步骤行写入依赖
  PASS  代码: 步骤行读出依赖
  PASS  代码: 执行上下文写入计划版本与摘要
  PASS  代码: 重跑按依赖图算后继（不是按位置）
  PASS  代码: 新建的步骤行带依赖
  PASS  代码: 快照冻住计划版本与输入摘要
  PASS  代码: 输入摘要是算出来的，不是空字符串
  PASS  代码: 计划摘要由一处算（别处不许自己拼）
  PASS  代码: 重跑范围按依赖图算（不是按位置）
  PASS  代码: 重跑的上游按依赖图算（上游不重跑）
  PASS  代码: 重跑不再按位置取步骤
  PASS  前端: 步骤行带依赖
  PASS  前端: 执行上下文带计划版本与输入摘要
  PASS  前端: 依赖说明只有一处写（别处不许自己拼）
  PASS  前端: 任务详情显示「计划版本：」
  PASS  前端: 任务详情显示「计划摘要：」
  PASS  前端: 任务详情显示「输入摘要：」
  PASS  规范: docs/ui.md 说了重跑会连依赖它的步骤一起重跑
  PASS  前端: 重跑按钮写清会波及到哪
  PASS  测试: 创作流用例有「步骤行记着依赖」
  PASS  测试: 创作流用例有「快照记着计划版本与输入摘要」
  PASS  测试: 创作流用例有「重跑的范围是这一步加上依赖它的那些步」
  PASS  测试: 创作服务用例有「要重跑的是这一步加上依赖它的那些步」
  PASS  测试: 创作服务用例有「上游不跟着重跑」
  PASS  测试: 创作服务用例有「计划摘要钉住了」
  PASS  测试: 任务仓储用例有「步骤的依赖会被保存」
  PASS  测试: 任务仓储用例有「计划版本与输入摘要能原样往返」
  PASS  测试: 领域用例有「后继闭包沿依赖一路走到底」
  PASS  测试: 领域用例有「不在下游的步骤不算后继」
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

FAILED: 1/2169 项未通过
  - 文档: AGENTS.md 的跨文档章节引用不超过 12 处
```

## engine-deps.log
```
Requirement already satisfied: pip in /opt/hostedtoolcache/Python/3.11.18/x64/lib/python3.11/site-packages (26.3)
Collecting pip
  Downloading pip-26.3.1-py3-none-any.whl.metadata (4.6 kB)
Downloading pip-26.3.1-py3-none-any.whl (2.0 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 2.0/2.0 MB 81.8 MB/s  0:00:00
Installing collected packages: pip
  Attempting uninstall: pip
    Found existing installation: pip 26.3
    Uninstalling pip-26.3:
      Successfully uninstalled pip-26.3
Successfully installed pip-26.3.1
Collecting pyyaml>=6.0
  Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl.metadata (2.3 kB)
Collecting numpy>=1.26
  Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl.metadata (6.6 kB)
Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl (828 kB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 828.0/828.0 kB 105.0 MB/s  0:00:00
Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl (16.9 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 16.9/16.9 MB 70.3 MB/s  0:00:00
Installing collected packages: pyyaml, numpy

Successfully installed numpy-2.4.6 pyyaml-6.0.4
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

## typecheck.log
```

> v-people-desktop@0.1.0 typecheck
> tsc --noEmit

```

## vitest.log
```

> v-people-desktop@0.1.0 test
> vitest run


[1m[30m[46m RUN [49m[39m[22m [36mv4.1.12 [39m[90m/home/runner/work/v-people/v-people/apps/desktop[39m

 [32m✓[39m src/pages/settings/SettingsPage.test.tsx [2m([22m[2m54 tests[22m[2m)[22m[33m 3844[2mms[22m[39m
     [33m[2m✓[22m[39m 新增供应方时把配置存下去 [33m 371[2mms[22m[39m
 [32m✓[39m src/pages/studio/StudioPage.test.tsx [2m([22m[2m35 tests[22m[2m)[22m[33m 2734[2mms[22m[39m
     [33m[2m✓[22m[39m 一次生成多种模态时把要求、模态与范围传过去 [33m 375[2mms[22m[39m
 [32m✓[39m src/pages/main/MainPage.test.tsx [2m([22m[2m25 tests[22m[2m)[22m[33m 1169[2mms[22m[39m
 [32m✓[39m src/pages/knowledge/KnowledgePage.test.tsx [2m([22m[2m25 tests[22m[2m)[22m[33m 1364[2mms[22m[39m
 [32m✓[39m src/components/drawers/ArtifactDrawer.test.tsx [2m([22m[2m18 tests[22m[2m)[22m[33m 705[2mms[22m[39m
 [32m✓[39m src/pages/memory/MemoryPage.test.tsx [2m([22m[2m20 tests[22m[2m)[22m[33m 828[2mms[22m[39m
[90mstderr[2m | src/components/layout/AppShell.test.tsx[2m > [22m[2m应用外壳[2m > [22m[2m渲染八个一级导航项
[22m[39mAn update to AppShell inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/components/layout/AppShell.test.tsx[2m > [22m[2m应用外壳[2m > [22m[2m当前页面的导航项高亮
[22m[39mAn update to AppShell inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/components/layout/AppShell.test.tsx[2m > [22m[2m应用外壳[2m > [22m[2m渲染中央工作区内容
[22m[39mAn update to AppShell inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/components/layout/AppShell.test.tsx[2m > [22m[2m应用外壳[2m > [22m[2m顶栏显示当前页面名称与说明
[22m[39mAn update to AppShell inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/components/layout/AppShell.test.tsx[2m > [22m[2m应用外壳[2m > [22m[2m顶栏有全局设置入口
[22m[39mAn update to AppShell inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

 [32m✓[39m src/components/layout/AppShell.test.tsx [2m([22m[2m17 tests[22m[2m)[22m[33m 497[2mms[22m[39m
 [32m✓[39m src/pages/chat/ChatPage.test.tsx [2m([22m[2m19 tests[22m[2m)[22m[33m 644[2mms[22m[39m
 [32m✓[39m src/pages/persona/PersonaPage.test.tsx [2m([22m[2m17 tests[22m[2m)[22m[33m 665[2mms[22m[39m
 [32m✓[39m src/pages/main/CreationFlow.test.tsx [2m([22m[2m14 tests[22m[2m)[22m[33m 952[2mms[22m[39m
 [32m✓[39m src/pages/evolution/EvolutionPage.test.tsx [2m([22m[2m15 tests[22m[2m)[22m[33m 495[2mms[22m[39m
 [32m✓[39m src/components/setup/SetupWizard.test.tsx [2m([22m[2m8 tests[22m[2m)[22m[33m 816[2mms[22m[39m
```

