-- 用户自定义工具：用户自己加的一个 HTTP 工具。
--
-- 依据 `kernel.md` §2.9.1：用户工具**也是执行通道**——它走出这个进程，
-- 一样过五道闸（权限、配额、人工确认、超时、审计）。
--
-- **这张表只存「怎么调」，不存「调什么」**：
-- 工具本身（名字、说明、权限、能不能用、配额）仍然在 tools 表里——
-- 权限闸与配额闸查的是注册表，用户工具也得在注册表里留一行，
-- 否则它等于没有权限、没有配额。
--
-- **加表**：表数 34 → 35（守卫盯着）。
--
-- tool_id         ← 与 tools 表里的同一行（工具标识）
-- method          ← HTTP 方法：GET / POST / PUT / PATCH / DELETE
-- url             ← 地址：http(s)
-- timeout_seconds ← 时限（秒）
-- secret_ref      ← 密钥**引用**（如 env:MY_API_TOKEN）；空 = 不带凭据
--
-- **这里没有密钥本身**：密钥从环境变量读，不进数据库、不进日志、
-- 不进错误信息（`kernel.md` §5.4）。这一列存的永远是「哪个变量」。
CREATE TABLE user_tools (
    tool_id         TEXT PRIMARY KEY REFERENCES tools(tool_id) ON DELETE CASCADE,
    display_name    TEXT NOT NULL,
    description     TEXT NOT NULL DEFAULT '',
    method          TEXT NOT NULL,
    url             TEXT NOT NULL,
    timeout_seconds INTEGER NOT NULL,
    secret_ref      TEXT,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);
