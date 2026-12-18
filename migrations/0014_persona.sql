-- 0014：人格修订（detailed-design §3.2/§4.3 persona_revisions）。
-- artifacts 表已在 0011 建立。
CREATE TABLE persona_revisions (
  person_id          TEXT NOT NULL,
  revision_id        TEXT NOT NULL,
  status             TEXT NOT NULL DEFAULT 'draft'
                     CHECK (status IN ('draft', 'proposed', 'published')),
  parent_revision_id TEXT,
  file_path          TEXT NOT NULL,
  created_at         TEXT NOT NULL,
  published_at       TEXT,
  PRIMARY KEY (person_id, revision_id)
);
CREATE INDEX idx_persona_live ON persona_revisions (person_id, status);
