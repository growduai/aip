-- 执行上下文要真的「冻结」：启动时把引擎提交与身份包摘要记下来，
-- 之后不许悄悄改写（`docs/kernel.md` §7.3.1）。
--
-- **引擎提交**（`engine_commits`）：任务启动时在盘上的引擎仓与提交号。
-- 读不出提交号的仓不记——JSON 数组里少一项，比编一个假提交号强。
-- 每一步实际跑的是哪一版仍由溯源的 `engine_id` / `engine_version` 记，
-- 这一列回答的是「这条任务是在什么条件下启动的」。
--
-- **身份包摘要**（`identity_bundle_digest`）：启动那一刻 `model.json` 的内容摘要；
-- 文件不在就留 NULL，不留空字符串。
--
-- **改写理由**（`rewrite_reason`）：快照只写一次；确需改写要走显式的改写口，
-- 理由跟着快照一起存，事后翻得到「这份快照为什么被改过」。
--
-- **只加列，不加表**：表数仍然是 36（守卫盯着）。

ALTER TABLE task_contexts ADD COLUMN engine_commits TEXT NOT NULL DEFAULT '[]';
ALTER TABLE task_contexts ADD COLUMN identity_bundle_digest TEXT;
ALTER TABLE task_contexts ADD COLUMN rewrite_reason TEXT;
