-- 人物与能力的绑定：能力安装在工作区，是否加载给某个数字人由这里决定。
CREATE TABLE person_capabilities (
    person_id TEXT NOT NULL REFERENCES people(person_id),
    capability_id TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (person_id, capability_id)
);
-- 升级前已安装的能力对所有已有人物生效，迁移时保持这一行为；之后新装的能力和新人物默认不加载。
INSERT INTO person_capabilities (person_id, capability_id, enabled, updated_at)
SELECT p.person_id, c.capability_id, 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
FROM people p CROSS JOIN capability_installations c;
-- 内置能力同样按人物加载；升级前它们对所有人可用，迁移时保持全部加载。
INSERT INTO person_capabilities (person_id, capability_id, enabled, updated_at)
SELECT p.person_id, b.id, 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
FROM people p CROSS JOIN (
    SELECT 'aip.chat' AS id UNION SELECT 'aip.persona' UNION SELECT 'aip.document' UNION SELECT 'aip.memory'
    UNION SELECT 'aip.learning' UNION SELECT 'aip.studio' UNION SELECT 'aip.narration' UNION SELECT 'aip.production'
    UNION SELECT 'aip.bundle'
) b;
