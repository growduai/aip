CREATE TABLE narration_candidates (
    candidate_id TEXT PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES tasks(task_id),
    revision INTEGER NOT NULL,
    voice_hash TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    media_type TEXT NOT NULL,
    content_hash TEXT NOT NULL REFERENCES objects(object_hash),
    provider_ref TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('pending','accepted','rejected')),
    request_hash TEXT NOT NULL,
    created_at TEXT NOT NULL,
    decided_at TEXT,
    note TEXT,
    FOREIGN KEY(task_id, revision) REFERENCES script_reviews(task_id, revision)
);
CREATE INDEX idx_narration_candidates_task ON narration_candidates(task_id, created_at);
