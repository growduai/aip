-- The contiguous sequence of accepted snapshots is also the progress cursor.
CREATE TABLE reviewed_drafts (
    task_id TEXT PRIMARY KEY REFERENCES tasks(task_id),
    person_id TEXT NOT NULL,
    collection_id TEXT NOT NULL,
    position INTEGER NOT NULL CHECK(position >= 0),
    item_id TEXT NOT NULL,
    queue_sha256 TEXT NOT NULL,
    draft_sha256 TEXT NOT NULL,
    draft BLOB NOT NULL,
    accepted_at TEXT NOT NULL,
    UNIQUE(person_id,collection_id,position),
    UNIQUE(person_id,collection_id,item_id)
);
