-- 0004：审计事件（detailed-design §3.12/§12.3）。append-only，不可更新删除。
CREATE TABLE audit_events (
  event_id     INTEGER PRIMARY KEY AUTOINCREMENT,
  trace_id     TEXT NOT NULL,
  person_id    TEXT,
  actor        TEXT NOT NULL,
  event_type   TEXT NOT NULL,
  subject_refs TEXT NOT NULL DEFAULT '{}',
  decision     TEXT,
  created_at   TEXT NOT NULL
);
