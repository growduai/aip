-- 0002：会话、消息、运行、对象索引（detailed-design §4.3）。
CREATE TABLE conversations (
  conversation_id       TEXT PRIMARY KEY,
  person_id             TEXT NOT NULL REFERENCES people (person_id),
  title                 TEXT NOT NULL DEFAULT '',
  status                TEXT NOT NULL DEFAULT 'active'
                        CHECK (status IN ('active', 'closed', 'deleted')),
  model_profile         TEXT NOT NULL,
  privacy_snapshot_hash TEXT NOT NULL,
  created_at            TEXT NOT NULL,
  updated_at            TEXT NOT NULL
);

CREATE TABLE messages (
  conversation_id TEXT NOT NULL REFERENCES conversations (conversation_id),
  seq             INTEGER NOT NULL,
  role            TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'tool', 'system_context')),
  content_text    TEXT,
  content_ref     TEXT,
  sensitive_level TEXT NOT NULL DEFAULT 'private',
  source_refs     TEXT NOT NULL DEFAULT '[]',
  run_id          TEXT,
  created_at      TEXT NOT NULL,
  PRIMARY KEY (conversation_id, seq)
);

CREATE TABLE runs (
  run_id                TEXT PRIMARY KEY,
  trace_id              TEXT NOT NULL,
  conversation_id       TEXT,
  task_id               TEXT,
  person_id             TEXT NOT NULL,
  person_revision       TEXT NOT NULL,
  presentation_revision TEXT NOT NULL DEFAULT '',
  model_profile         TEXT NOT NULL,
  policy_snapshot_hash  TEXT NOT NULL,
  status                TEXT NOT NULL CHECK (status IN ('running', 'succeeded', 'failed', 'cancelled', 'timeout', 'indeterminate')),
  error_class           TEXT,
  usage_json            TEXT NOT NULL DEFAULT '{}',
  started_at            TEXT NOT NULL,
  ended_at              TEXT
);
CREATE INDEX idx_runs_person ON runs (person_id, started_at);

CREATE TABLE objects (
  object_hash     TEXT PRIMARY KEY,
  size            INTEGER NOT NULL,
  media_type      TEXT NOT NULL,
  origin          TEXT NOT NULL DEFAULT '',
  parent_hash     TEXT,
  license         TEXT NOT NULL DEFAULT '',
  rights_holder   TEXT NOT NULL DEFAULT '',
  sensitive_level TEXT NOT NULL DEFAULT 'public',
  imported_at     TEXT NOT NULL
);
-- 无引用计数列；首期不做 GC（detailed-design D12）
