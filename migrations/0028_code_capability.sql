INSERT OR IGNORE INTO person_capabilities (person_id, capability_id, enabled, updated_at)
SELECT person_id, 'aip.code', 1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now') FROM people;
