-- A work item has exactly one origin. seq is the user or assistant message
-- when known. A manually started thread has no synthetic model reply.
CREATE TABLE conversation_work(
 conversation_id TEXT NOT NULL REFERENCES conversations(conversation_id),
 seq INTEGER,
 task_id TEXT UNIQUE REFERENCES tasks(task_id),
 goal_id TEXT UNIQUE REFERENCES work_goals(id),
 parent_task TEXT REFERENCES tasks(task_id),
 parent_goal TEXT REFERENCES work_goals(id),
 FOREIGN KEY(conversation_id,seq) REFERENCES messages(conversation_id,seq),
 CHECK ((task_id IS NULL) != (goal_id IS NULL))
);
CREATE INDEX work_by_thread ON conversation_work(conversation_id,seq);
CREATE INDEX runs_by_thread ON runs(conversation_id,person_id);
CREATE TABLE task_history(
 event_id INTEGER PRIMARY KEY, task_id TEXT NOT NULL REFERENCES tasks(task_id),
 event TEXT NOT NULL, state TEXT NOT NULL, at TEXT NOT NULL
);
CREATE INDEX history_by_task ON task_history(task_id,event_id);
-- Only recover host-generated proposal receipts, never assistant prose.
INSERT INTO conversation_work(conversation_id,seq,task_id)
SELECT m.conversation_id,u.seq,t.task_id
FROM messages m JOIN runs r ON r.run_id=m.run_id AND r.conversation_id=m.conversation_id
JOIN messages u ON u.run_id=r.run_id AND u.conversation_id=r.conversation_id AND u.role='user'
JOIN conversations c ON c.conversation_id=r.conversation_id AND c.person_id=r.person_id
JOIN tasks t ON t.person_id=r.person_id AND t.task_id=json_extract(CASE WHEN json_valid(m.content_text) THEN m.content_text END,'$.task_id')
WHERE m.role='tool' AND json_extract(CASE WHEN json_valid(m.content_text) THEN m.content_text END,'$.state')='Planned'
AND EXISTS(SELECT 1 FROM tool_calls x WHERE x.run_id=r.run_id AND x.tool_id='capability.propose' AND x.status='ok')
GROUP BY t.task_id HAVING count(DISTINCT m.conversation_id)=1 AND count(DISTINCT u.seq)=1;

INSERT INTO conversation_work(conversation_id,seq,goal_id)
SELECT u.conversation_id,u.seq,g.id FROM messages m
JOIN runs r ON r.run_id=m.run_id AND r.conversation_id=m.conversation_id
JOIN messages u ON u.run_id=r.run_id AND u.conversation_id=m.conversation_id AND u.role='user'
JOIN conversations c ON c.conversation_id=r.conversation_id AND c.person_id=r.person_id
JOIN work_goals g ON g.person_id=r.person_id AND json_extract(CASE WHEN json_valid(m.content_text) THEN m.content_text END,'$.confirm')='/work run '||g.id
WHERE m.role='assistant' AND (u.content_text LIKE '/work plan %' OR u.content_text LIKE '/work research %')
GROUP BY g.id HAVING count(*)=1;

INSERT OR IGNORE INTO conversation_work(conversation_id,seq,task_id,parent_goal)
SELECT w.conversation_id,w.seq,t.task_id,g.id FROM conversation_work w
JOIN work_goals g ON g.id=w.goal_id JOIN goal_events e ON e.goal_id=g.id AND e.event='dispatched'
JOIN tasks t ON t.task_id=json_extract(e.body,'$.detail.task') AND t.person_id=g.person_id;

INSERT INTO task_history(task_id,event,state,at) SELECT task_id,'snapshot',state,updated_at FROM tasks;
CREATE TRIGGER history_new AFTER INSERT ON tasks BEGIN
 INSERT INTO task_history(task_id,event,state,at) VALUES(NEW.task_id,'task',NEW.state,NEW.created_at);
END;
CREATE TRIGGER history_state AFTER UPDATE OF state ON tasks WHEN OLD.state<>NEW.state BEGIN
 INSERT INTO task_history(task_id,event,state,at) VALUES(NEW.task_id,'task',NEW.state,NEW.updated_at);
 UPDATE conversations SET updated_at=max(updated_at,NEW.updated_at) WHERE conversation_id=(SELECT conversation_id FROM conversation_work WHERE task_id=NEW.task_id);
END;
CREATE TRIGGER history_step AFTER UPDATE OF status ON task_steps WHEN OLD.status<>NEW.status BEGIN
 INSERT INTO task_history(task_id,event,state,at) VALUES(NEW.task_id,'step:'||NEW.ordinal||':'||NEW.kind,NEW.status,strftime('%Y-%m-%dT%H:%M:%fZ','now'));
END;
CREATE TRIGGER history_review AFTER INSERT ON reviews BEGIN
 INSERT INTO task_history(task_id,event,state,at) VALUES(NEW.task_id,'review:'||NEW.revision,NEW.status,strftime('%Y-%m-%dT%H:%M:%fZ','now'));
END;
CREATE TRIGGER history_decision AFTER UPDATE OF status ON reviews WHEN OLD.status<>NEW.status BEGIN
 INSERT INTO task_history(task_id,event,state,at) VALUES(NEW.task_id,'review:'||NEW.revision,NEW.status,coalesce(NEW.decided_at,strftime('%Y-%m-%dT%H:%M:%fZ','now')));
END;
CREATE TRIGGER work_goal_activity AFTER INSERT ON goal_events BEGIN
 UPDATE conversations SET updated_at=max(updated_at,NEW.created_at) WHERE conversation_id=(SELECT conversation_id FROM conversation_work WHERE goal_id=NEW.goal_id);
END;
