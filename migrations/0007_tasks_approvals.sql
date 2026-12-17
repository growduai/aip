-- 0007：任务状态机与审批请求（detailed-design §3.9、§3.12、§4.3）。
CREATE TABLE tasks (
  task_id     TEXT PRIMARY KEY,
  person_id   TEXT NOT NULL REFERENCES people (person_id),
  title       TEXT NOT NULL,
  goal        TEXT NOT NULL,
  auto_level  TEXT NOT NULL CHECK (auto_level IN ('A0', 'A1', 'A2', 'A3', 'A4')),
  input_refs  TEXT NOT NULL DEFAULT '{}',
  plan_hash   TEXT,
  budget_json TEXT NOT NULL DEFAULT '{}',
  state       TEXT NOT NULL CHECK (state IN ('Draft', 'Clarifying', 'Planned', 'AwaitingApproval', 'Running', 'Paused', 'ReviewRequired', 'Completed', 'Failed', 'Cancelled', 'NeedsHuman')),
  error_class TEXT,
  stop_reason TEXT,
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL
);

CREATE TABLE task_steps (
  task_id         TEXT NOT NULL REFERENCES tasks (task_id),
  step_id         TEXT NOT NULL,
  ordinal         INTEGER NOT NULL,
  kind            TEXT NOT NULL CHECK (kind IN ('clarify', 'plan', 'tool', 'draft', 'review', 'deliver')),
  status          TEXT NOT NULL CHECK (status IN ('pending', 'running', 'done', 'failed', 'skipped')),
  idempotency_key TEXT,
  input_refs      TEXT NOT NULL DEFAULT '{}',
  output_refs     TEXT NOT NULL DEFAULT '{}',
  PRIMARY KEY (task_id, step_id)
);

CREATE TABLE approval_requests (
  approval_id  TEXT PRIMARY KEY,
  person_id    TEXT NOT NULL,
  task_id      TEXT,
  run_id       TEXT,
  action       TEXT NOT NULL,
  target_path  TEXT,
  target_hash  TEXT,
  risk_level   TEXT NOT NULL CHECK (risk_level IN ('L0', 'L1', 'L2', 'L3')),
  summary      TEXT NOT NULL,
  nonce        TEXT NOT NULL,
  status       TEXT NOT NULL CHECK (status IN ('pending', 'approved', 'denied', 'expired', 'consumed', 'invalidated')),
  created_at   TEXT NOT NULL,
  expires_at   TEXT NOT NULL,
  decided_at   TEXT
);
