CREATE TABLE work_goals(
 id TEXT PRIMARY KEY, person_id TEXT NOT NULL REFERENCES people(person_id),
 revision INTEGER NOT NULL, body TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE INDEX work_goals_owner ON work_goals(person_id,updated_at);
CREATE TABLE goal_events(
 goal_id TEXT NOT NULL REFERENCES work_goals(id), revision INTEGER NOT NULL,
 event TEXT NOT NULL, body TEXT NOT NULL, created_at TEXT NOT NULL,
 PRIMARY KEY(goal_id,revision));
