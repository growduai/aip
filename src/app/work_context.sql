SELECT json_object('task',t.task_id,'turn',w.seq,'parent',w.parent_task,
        'goal',w.parent_goal,'state',t.state,
        'pipeline_output',(SELECT json_object('expected',v.expected_kind,'recorded',v.recorded)
            FROM production_stages s JOIN pipeline_delivery v USING(production_id)
            WHERE s.task_id=t.task_id AND v.person_id=t.person_id
              AND (v.task_id IS NULL OR EXISTS (
                  SELECT 1 FROM conversation_work last_work WHERE last_work.task_id=v.task_id
                    AND last_work.conversation_id=w.conversation_id AND last_work.seq IS w.seq))),
        'revision',(SELECT max(revision) FROM reviews WHERE task_id=t.task_id),
        'review',(SELECT status FROM reviews WHERE task_id=t.task_id ORDER BY revision DESC LIMIT 1),
        'delivery_step',(SELECT status FROM task_steps WHERE task_id=t.task_id AND kind='deliver' ORDER BY ordinal DESC LIMIT 1),
        'generated_kinds',json((SELECT json_group_array(kind) FROM (
            SELECT DISTINCT json_extract(a.value,'$.kind') AS kind
            FROM capability_invocations i,
                 json_each(CASE WHEN json_valid(i.response_json) THEN i.response_json END,'$.artifacts') a
            WHERE i.task_id=t.task_id AND i.state='completed' AND a.type='object'
              AND json_type(a.value,'$.kind')='text'
              AND length(kind) BETWEEN 1 AND 48 AND kind NOT GLOB '*[^a-zA-Z0-9_.-]*'
            ORDER BY kind LIMIT 16
        ))),
        'completed_steps',(SELECT count(*) FROM task_steps WHERE task_id=t.task_id AND status='done'))
        FROM conversation_work w JOIN tasks t USING(task_id) JOIN conversations c USING(conversation_id)
        WHERE w.conversation_id=? AND c.status='active' AND c.person_id=? AND t.person_id=c.person_id
        ORDER BY t.updated_at DESC,w.rowid DESC LIMIT 12
