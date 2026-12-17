-- 0011：产物与溯源（detailed-design §3.11、§4.3 artifacts）。
CREATE TABLE artifacts (
  artifact_id   TEXT PRIMARY KEY,
  person_id     TEXT NOT NULL,
  task_id       TEXT,
  run_id        TEXT,
  kind          TEXT NOT NULL CHECK (kind IN ('draft', 'patch', 'media', 'report', 'export')),
  content_hash  TEXT NOT NULL,
  format        TEXT NOT NULL DEFAULT '',
  base_refs     TEXT NOT NULL DEFAULT '{}',
  evaluation_refs TEXT NOT NULL DEFAULT '[]',
  supersedes    TEXT,
  created_at    TEXT NOT NULL
);
CREATE INDEX idx_artifacts_person ON artifacts (person_id, created_at);
