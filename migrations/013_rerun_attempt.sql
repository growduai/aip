-- 重跑要说得清「这是第几次」与「这一版还算不算数」。
--
-- **尝试号**（`task_steps.attempt`）：一次执行一次尝试。同一步骤的第 N 次
-- 执行是新的一行，尝试号是 N——重跑不覆盖旧的步骤行，旧行是上一次的事实。
--
-- **失效**（`StepStatus::Invalidated`）：输入换过了，那一版的结果就不算了。
-- 重跑一步时，沿依赖图把**依赖它的那些步骤**的既有行标成已失效
-- （波及范围按依赖图算传递闭包，不按位置——本迁移写的时候还是「第 N 步之后」
-- 的位置口径，后来 014 加了 `depends_on`，口径以 kernel.md §2.6.2 为准）；
-- 记录留着供比较与回滚，但恢复决策与「这一步的当前结果」都只认没失效的行。
--
-- **版本号**（`artifacts.version`）：产出它的那次尝试是第几次。
-- 产物不可静默覆盖——重跑产生新的产物标识与新的文件位置，
-- 旧产物的路径与摘要继续为真（`docs/kernel.md` §7.5）。
--
-- **只加列，不加表**：表数仍然是 36（守卫盯着）。

ALTER TABLE task_steps ADD COLUMN attempt INTEGER NOT NULL DEFAULT 1;
ALTER TABLE artifacts ADD COLUMN version INTEGER NOT NULL DEFAULT 1;
