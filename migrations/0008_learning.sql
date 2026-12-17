-- 0008：学习闭环（detailed-design §3.6/§3.7/§3.8/§3.13、决策 D14）。
-- 规则即记忆：rule_candidates 不设独立实体，走 memory_candidates（category=rule）。
CREATE TABLE memory_candidates (
  person_id   TEXT NOT NULL,
  candidate_id TEXT NOT NULL,
  content     TEXT NOT NULL,
  category    TEXT NOT NULL CHECK (category IN ('fact', 'preference', 'rule')),
  source_refs TEXT NOT NULL DEFAULT '[]',
  status      TEXT NOT NULL DEFAULT 'pending'
              CHECK (status IN ('pending', 'accepted', 'edited', 'rejected')),
  decided_by  TEXT,
  decided_at  TEXT,
  created_at  TEXT NOT NULL,
  PRIMARY KEY (person_id, candidate_id)
);

CREATE TABLE memories (
  person_id      TEXT NOT NULL,
  memory_id      TEXT NOT NULL,
  content        TEXT NOT NULL,
  category       TEXT NOT NULL CHECK (category IN ('fact', 'preference', 'rule')),
  source_refs    TEXT NOT NULL DEFAULT '[]',
  status         TEXT NOT NULL DEFAULT 'active'
                 CHECK (status IN ('active', 'expired', 'superseded')),
  conflicts_with TEXT,
  effective_from TEXT NOT NULL,
  effective_until TEXT,
  created_at     TEXT NOT NULL,
  PRIMARY KEY (person_id, memory_id)
);

CREATE TABLE learning_activities (
  person_id     TEXT NOT NULL,
  activity_id   TEXT NOT NULL,
  target_kind   TEXT NOT NULL,
  goal          TEXT NOT NULL,
  material_refs TEXT NOT NULL DEFAULT '[]',
  status        TEXT NOT NULL DEFAULT 'planned'
                CHECK (status IN ('planned', 'in_progress', 'applied', 'rejected', 'cancelled')),
  started_at    TEXT NOT NULL,
  finished_at   TEXT,
  PRIMARY KEY (person_id, activity_id)
);

CREATE TABLE skills (
  person_id       TEXT NOT NULL,
  skill_id        TEXT NOT NULL,
  name            TEXT NOT NULL,
  goal            TEXT NOT NULL,
  contract_hash   TEXT NOT NULL DEFAULT '',
  state           TEXT NOT NULL DEFAULT 'learning'
                  CHECK (state IN ('learning', 'practicing', 'mastered', 'paused')),
  mastery_revision TEXT,
  suite_id        TEXT,
  created_at      TEXT NOT NULL,
  updated_at      TEXT NOT NULL,
  PRIMARY KEY (person_id, skill_id)
);

CREATE TABLE evaluation_suites (
  person_id  TEXT NOT NULL,
  suite_id   TEXT NOT NULL,
  suite_hash TEXT NOT NULL,
  created_at TEXT NOT NULL,
  PRIMARY KEY (person_id, suite_id)
);

CREATE TABLE evaluation_runs (
  eval_run_id     TEXT PRIMARY KEY,
  person_id       TEXT NOT NULL,
  suite_id        TEXT NOT NULL,
  suite_hash      TEXT NOT NULL,
  person_revision TEXT NOT NULL DEFAULT 'unversioned',
  rule_revision   TEXT,
  model_profile   TEXT NOT NULL DEFAULT '',
  artifact_doc_id TEXT,
  verdict         TEXT NOT NULL CHECK (verdict IN ('pass', 'regressed', 'failed')),
  metrics_json    TEXT NOT NULL DEFAULT '{}',
  started_at      TEXT NOT NULL,
  ended_at        TEXT
);
