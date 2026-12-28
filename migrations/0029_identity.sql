-- Keep the original active/archived constraint compatible with existing workspaces.
ALTER TABLE people ADD COLUMN paused INTEGER NOT NULL DEFAULT 0
 CHECK (paused IN (0,1) AND (paused=0 OR lifecycle_state='active'));

CREATE TABLE persona_history (
 person_id TEXT NOT NULL, revision_id TEXT NOT NULL,
 status TEXT NOT NULL CHECK(status IN ('draft','proposed','published','archived')),
 parent_revision_id TEXT, file_path TEXT NOT NULL, created_at TEXT NOT NULL,
 published_at TEXT, PRIMARY KEY(person_id,revision_id)
);
INSERT INTO persona_history SELECT * FROM persona_revisions;
DROP TABLE persona_revisions;
ALTER TABLE persona_history RENAME TO persona_revisions;
CREATE INDEX idx_persona_live ON persona_revisions(person_id,status);
CREATE UNIQUE INDEX one_live_persona ON persona_revisions(person_id) WHERE status='published';
-- Recover older published revisions where the audit trail records publication.
UPDATE persona_revisions AS p SET status='archived', published_at=(
 SELECT max(a.created_at) FROM audit_events a WHERE a.person_id=p.person_id
 AND a.event_type='persona.published' AND json_valid(a.subject_refs)
 AND json_extract(a.subject_refs,'$.revision_id')=p.revision_id)
 WHERE status='draft' AND EXISTS (
 SELECT 1 FROM audit_events a WHERE a.person_id=p.person_id AND a.event_type='persona.published'
 AND json_valid(a.subject_refs) AND json_extract(a.subject_refs,'$.revision_id')=p.revision_id);
