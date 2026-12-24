CREATE TABLE script_reviews (
 task_id TEXT NOT NULL REFERENCES tasks(task_id),
 revision INTEGER NOT NULL,
 source_sha256 TEXT NOT NULL,
 script_sha256 TEXT NOT NULL,
 body TEXT NOT NULL,
 status TEXT NOT NULL CHECK(status IN ('pending','accepted','returned')),
 note TEXT,
 decided_at TEXT,
 PRIMARY KEY(task_id,revision)
);
