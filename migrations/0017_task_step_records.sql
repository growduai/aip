-- 迭代第 4 轮：任务步骤执行记录（detailed-design §3.9 长期任务已实现形态）。
-- input_version：执行时刻的输入版本快照（Person head commit / 产物哈希与 revision）。
-- verify_result：步骤验证结果 JSON（checks 数组）。
ALTER TABLE task_steps ADD COLUMN input_version TEXT NOT NULL DEFAULT '{}';
ALTER TABLE task_steps ADD COLUMN verify_result TEXT;
