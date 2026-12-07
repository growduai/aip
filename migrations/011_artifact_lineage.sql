-- 产物要能追到「哪一步做的」与「它是哪件产物的下游」；溯源要记
-- 「实际是哪个引擎的哪一版做的」。
--
-- **来源步骤**（`source_step_id`）：产物挂在任务上不够——一条任务重跑过
-- 之后有好几行同名的步骤，光看任务认不出这件产物是哪一次跑出来的。
--
-- **父产物**（`parent_artifact_id`）：图文编译的输入是母稿、成片的输入是
-- 内容单元。没有这一列，「这条片子是从哪篇稿子来的」只能靠猜路径。
--
-- **引擎与引擎版本**（`engine_id` / `engine_version`）：溯源里记的是
-- 「这次实际跑的是哪个仓的哪个提交」。引擎仓在平台外面，用户随时可能
-- 换版本——不记下来，事后没人说得清这条片子是哪一版引擎做的。
--
-- **只加列，不加表**：表数仍然是 36（守卫盯着）。

ALTER TABLE artifacts ADD COLUMN source_step_id TEXT;
ALTER TABLE artifacts ADD COLUMN parent_artifact_id TEXT;
ALTER TABLE provenance ADD COLUMN engine_id TEXT;
ALTER TABLE provenance ADD COLUMN engine_version TEXT;
