CREATE TABLE worker_progress (
 person_id TEXT PRIMARY KEY REFERENCES people(person_id) ON DELETE CASCADE,
 cursor TEXT NOT NULL, last_poll INTEGER NOT NULL, polls INTEGER NOT NULL,
 advanced INTEGER NOT NULL, errors INTEGER NOT NULL
);
CREATE INDEX invocation_health ON capability_invocations(capability_id, operation, updated_at DESC);
