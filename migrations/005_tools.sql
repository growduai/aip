-- 工具注册表。
--
-- 以前工具只在代码里注册：技能的工作流引用了什么工具、这个工具是第几版，
-- 都无处声明——执行上下文里的 tool_versions 一直是空的，「本次用了什么」
-- 答不上来。
--
-- 这两张表让工具成为**数据**：
--   tools          工具本身：名字、说明、要什么权限、能不能用
--   tool_versions  工具的版本：这次执行用的是哪一版
--
-- 与 skills / skill_versions 同一套路：工具与工具版本分开。
CREATE TABLE tools (
    tool_id      TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    description  TEXT NOT NULL DEFAULT '',
    permissions  TEXT NOT NULL DEFAULT '[]',
    enabled      INTEGER NOT NULL DEFAULT 1,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);

CREATE TABLE tool_versions (
    tool_version_id TEXT PRIMARY KEY,
    tool_id         TEXT NOT NULL REFERENCES tools(tool_id) ON DELETE CASCADE,
    version         TEXT NOT NULL,
    created_at      TEXT NOT NULL,
    UNIQUE (tool_id, version)
);

CREATE INDEX idx_tool_versions_tool ON tool_versions (tool_id);
