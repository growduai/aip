-- Pin the final output contract at creation. Never infer old contracts from a newer plugin.
ALTER TABLE productions ADD COLUMN final_stage_id TEXT;
ALTER TABLE productions ADD COLUMN expected_kind TEXT;

CREATE VIEW pipeline_delivery AS
SELECT p.production_id,p.person_id,p.source_sha256,p.expected_kind,s.task_id,
       EXISTS (
         SELECT 1 FROM tasks t
         JOIN capability_invocations i ON i.task_id=t.task_id AND i.operation=s.operation
              AND i.capability_id=p.capability AND i.state='completed'
         JOIN json_each(CASE WHEN json_valid(i.response_json) THEN i.response_json END,'$.artifacts') a
         WHERE t.task_id=s.task_id AND t.person_id=p.person_id AND t.state='Completed'
           AND s.state='completed' AND a.type='object'
           AND json_extract(a.value,'$.kind')=p.expected_kind
           AND NOT EXISTS (SELECT 1 FROM production_stages other
                           WHERE other.production_id=p.production_id AND other.state!='completed')
           AND (SELECT status FROM task_steps WHERE task_id=t.task_id AND kind='deliver'
                ORDER BY ordinal DESC LIMIT 1)='done'
       ) AS recorded
FROM productions p JOIN production_stages s
  ON s.production_id=p.production_id AND s.stage_id=p.final_stage_id
WHERE length(p.expected_kind) BETWEEN 1 AND 48 AND p.expected_kind NOT GLOB '*[^a-zA-Z0-9_.-]*';
