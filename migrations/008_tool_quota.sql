-- 工具配额：窗口内最多调几次。
--
-- 配额管的是「对外做事」的次数，所以挂在执行通道上（`kernel.md` §2.9.1）：
-- 内部工具不走执行器，给它配额就是「看着能管其实管不着」。
--
-- **只加列，不加表**：这条迁移本身不加表（守卫盯着）。
--
-- quota_limit           ← 窗口内最多调几次；空 = 不限
-- quota_window_seconds  ← 窗口多长（秒）；空 = 没有窗口
--
-- 两个都填了才生效：只填一个说不清「多久调几次」。
ALTER TABLE tools ADD COLUMN quota_limit INTEGER;
ALTER TABLE tools ADD COLUMN quota_window_seconds INTEGER;
