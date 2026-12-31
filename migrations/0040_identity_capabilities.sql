-- Preserve each person's existing choice when splitting identity authoring.
INSERT OR IGNORE INTO person_capabilities(person_id, capability_id, enabled, updated_at)
SELECT pc.person_id, c.id, pc.enabled, pc.updated_at
FROM person_capabilities pc CROSS JOIN (
 SELECT 'aip.voice' AS id UNION SELECT 'aip.image' UNION SELECT 'aip.brand' UNION SELECT 'aip.video'
) c WHERE pc.capability_id = 'aip.studio';
