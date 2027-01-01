-- Only host-created production records define expected outputs.
WITH requests AS (
    SELECT m.seq,r.run_id, c.person_id, c.conversation_id, tc.tool_id,
           CASE WHEN json_valid(tc.params_summary) THEN tc.params_summary END AS spec
    FROM conversations c JOIN messages m USING(conversation_id)
    JOIN runs r ON r.run_id=m.run_id AND r.conversation_id=c.conversation_id AND r.person_id=c.person_id
    JOIN tool_calls tc ON tc.run_id=r.run_id
    WHERE c.conversation_id=? AND c.person_id=? AND c.status='active' AND m.role='user'
      AND tc.authz_result='allowed' AND tc.tool_id IN ('production.create','draft.create')
), goals AS (
    SELECT seq,run_id,person_id,conversation_id,
           json_extract(spec,'$.document') AS doc, json_extract(spec,'$.revision') AS rev,
           max(json_extract(spec,'$.expected')='["document","video"]') AS composed,
           max(json_extract(spec,'$.expected')='["document","interactive_html","video"]') AS interactive
    FROM requests
    WHERE json_extract(spec,'$.expected') IN ('["document","interactive_html","video"]','["document","video"]','["video"]')
    GROUP BY seq,run_id, person_id, conversation_id, doc, rev

), linked AS (
    SELECT g.*, (
        SELECT CASE WHEN count(*)=1 THEN min(w.task_id) END
        FROM conversation_work w JOIN tasks t USING(task_id)
        WHERE g.interactive AND w.origin_run=g.run_id AND w.origin_kind='conversation'
          AND w.conversation_id=g.conversation_id AND w.seq=g.seq AND t.person_id=g.person_id
    ) AS proposal FROM goals g
)
SELECT json_object('turn',g.seq,'expected',json(CASE WHEN g.interactive THEN '["document","interactive_html","video"]' WHEN g.composed THEN '["document","video"]' ELSE '["video"]' END),
    'proposal_task',g.proposal,
    'proposal_state',(SELECT state FROM tasks WHERE task_id=g.proposal),
    'proposal_review',(SELECT status FROM reviews WHERE task_id=g.proposal ORDER BY revision DESC LIMIT 1),
    'source_recorded',d.content_hash IS NOT NULL,
    'video_delivery_recorded',CASE WHEN g.interactive THEN EXISTS (
        SELECT 1 FROM conversation_work w JOIN tasks t USING(task_id)
        JOIN task_steps step ON step.task_id=t.task_id AND step.kind='tool' AND step.status='done'
        JOIN reviews r ON r.task_id=g.proposal AND r.status='accepted'
        JOIN json_each(step.output_refs,'$.artifacts') a
        WHERE w.conversation_id=g.conversation_id AND w.seq=g.seq AND w.parent_task=g.proposal
          AND t.person_id=g.person_id AND t.state='Completed'
          AND r.revision=(SELECT max(revision) FROM reviews WHERE task_id=g.proposal)
          AND CASE WHEN json_valid(json_extract(step.input_refs,'$.content')) THEN json_extract(json_extract(step.input_refs,'$.content'),'$.options.source_task')=g.proposal
          AND json_extract(json_extract(step.input_refs,'$.content'),'$.options.source_sha256')=r.artifact_sha256 END
          AND a.type='object' AND json_extract(a.value,'$.kind')='video'
    ) ELSE EXISTS (
        SELECT 1 FROM conversation_work w
        JOIN pipeline_delivery v ON v.task_id=w.task_id AND v.person_id=g.person_id
        WHERE w.conversation_id=g.conversation_id AND w.seq=g.seq AND v.source_sha256=d.content_hash
          AND v.expected_kind='video' AND v.recorded=1
    ) END)
FROM linked g
LEFT JOIN document_revisions d ON d.person_id=g.person_id AND d.document_id=g.doc AND d.revision=g.rev
ORDER BY g.seq DESC
