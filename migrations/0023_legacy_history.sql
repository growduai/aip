-- Imported evidence never grants a review decision or advances a live task.
CREATE TABLE legacy_history (
    snapshot_sha256 TEXT PRIMARY KEY,
    person_id TEXT NOT NULL REFERENCES people(person_id),
    collection_id TEXT NOT NULL,
    evidence_json TEXT NOT NULL,
    imported_at TEXT NOT NULL
);
