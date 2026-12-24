CREATE TABLE script_recordings (
    task_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    voice_hash TEXT NOT NULL,
    script_sha256 TEXT NOT NULL,
    recording_hash TEXT NOT NULL REFERENCES objects(object_hash),
    duration_ms INTEGER NOT NULL CHECK(duration_ms > 0),
    imported_at TEXT NOT NULL,
    PRIMARY KEY(task_id, revision, voice_hash),
    FOREIGN KEY(task_id,revision) REFERENCES script_reviews(task_id,revision)
);
