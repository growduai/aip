-- 迭代第 3 轮：记忆适用范围（detailed-design §3.6 检索已实现形态）。
-- scope 为 JSON 对象：{"project": "..."} 限定项目；空对象 = 全局生效。
ALTER TABLE memories ADD COLUMN scope TEXT NOT NULL DEFAULT '{}';
