-- 制作记录记下创建时的选项（字数上限等）：继续推进时用回当初的值，
-- 不必让人再填一遍，也不必由调用方猜。
ALTER TABLE productions ADD COLUMN options TEXT NOT NULL DEFAULT '{}';
