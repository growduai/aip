-- 步骤记下调了哪个工具，以及这一步的输入**模板**。
--
-- 以前步骤只记 name 与解析后的输入：
--   - 工具名没落库 → 推不出 workflow 的 tool 字段
--   - 只剩解析后的输入 → 模板丢了，把第一次的请求固化进技能里
--
-- 两列都可空：老任务的步骤没有这两个值。
ALTER TABLE task_steps ADD COLUMN tool TEXT;
ALTER TABLE task_steps ADD COLUMN input_template TEXT;
