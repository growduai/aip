-- A single immutable checkpoint per approved source, written before remote synthesis.
CREATE TABLE narration_resume (
    task_id TEXT PRIMARY KEY REFERENCES tasks(task_id) ON DELETE CASCADE,
    person_id TEXT NOT NULL REFERENCES people(person_id),
    plan_digest TEXT NOT NULL,
    created_at TEXT NOT NULL
);
