-- 0009：Person 时间线（detailed-design §4.3、§5）。提交不可变；分支/标签是引用。
CREATE TABLE commits (
  commit_id       TEXT PRIMARY KEY,
  person_id       TEXT NOT NULL REFERENCES people (person_id),
  tree_hash       TEXT NOT NULL,
  message         TEXT NOT NULL,
  author          TEXT NOT NULL,
  committed_at    TEXT NOT NULL,
  evaluation_refs TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX idx_commits_person ON commits (person_id, committed_at);

CREATE TABLE commit_parents (
  commit_id TEXT NOT NULL REFERENCES commits (commit_id),
  ordinal   INTEGER NOT NULL,
  parent_id TEXT NOT NULL,
  PRIMARY KEY (commit_id, ordinal)
);

CREATE TABLE commit_changes (
  commit_id   TEXT NOT NULL REFERENCES commits (commit_id),
  path        TEXT NOT NULL,
  change_kind TEXT NOT NULL CHECK (change_kind IN ('added', 'modified', 'removed')),
  old_hash    TEXT,
  new_hash    TEXT,
  PRIMARY KEY (commit_id, path)
);

CREATE TABLE branches (
  person_id     TEXT NOT NULL,
  name          TEXT NOT NULL,
  head_commit_id TEXT NOT NULL REFERENCES commits (commit_id),
  updated_at    TEXT NOT NULL,
  PRIMARY KEY (person_id, name)
);

CREATE TABLE tags (
  person_id  TEXT NOT NULL,
  name       TEXT NOT NULL,
  commit_id  TEXT NOT NULL REFERENCES commits (commit_id),
  message    TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL,
  PRIMARY KEY (person_id, name)
);
