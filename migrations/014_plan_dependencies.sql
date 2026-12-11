-- 任务得说清「跑的是哪一版计划、哪些输入、哪一步依赖谁」。
--
-- **步骤依赖**（`task_steps.depends_on`）：这一步依赖哪几步上游。
-- 依赖是显式的——排在后面不等于依赖前面，没有依赖的两步可以并行，
-- 也不该因为「碰巧排得靠后」就被作废（`docs/kernel.md` §2.6.2）。
--
-- **计划版本**（`task_contexts.plan_version`）：这次跑的是第几版计划。
-- **计划摘要**（`task_contexts.plan_digest`）：计划内容的摘要。
-- 步骤或依赖改了就是新一版计划——摘要认的是内容，不是版本号。
--
-- **输入摘要**（`task_contexts.input_digest`）：启动那一刻那份输入的摘要。
-- 同样的输入重跑得到同样的摘要，输入换了摘要就变（`docs/kernel.md` §7.3.1）。
--
-- **只加列，不加表**：表数仍然是 36（守卫盯着）。
-- 老数据没有这些列：依赖按「不依赖谁」算，摘要留空，版本按 0 算。

ALTER TABLE task_steps ADD COLUMN depends_on TEXT NOT NULL DEFAULT '[]';
ALTER TABLE task_contexts ADD COLUMN plan_version INTEGER NOT NULL DEFAULT 0;
ALTER TABLE task_contexts ADD COLUMN plan_digest TEXT NOT NULL DEFAULT '';
ALTER TABLE task_contexts ADD COLUMN input_digest TEXT NOT NULL DEFAULT '';
