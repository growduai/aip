-- 0001：Person 表（detailed-design §4.3）。迁移不可修改，只追加。
CREATE TABLE people (
  person_id       TEXT PRIMARY KEY,
  display_name    TEXT NOT NULL,
  bio             TEXT NOT NULL DEFAULT '',
  lifecycle_state TEXT NOT NULL DEFAULT 'active'
                  CHECK (lifecycle_state IN ('active', 'archived')),
  current_branch  TEXT NOT NULL DEFAULT 'main',
  created_at      TEXT NOT NULL,
  updated_at      TEXT NOT NULL
);
