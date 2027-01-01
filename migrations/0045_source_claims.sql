CREATE TABLE source_claims (
 id TEXT PRIMARY KEY, person_id TEXT NOT NULL REFERENCES people(person_id),
 conversation_id TEXT NOT NULL, run_id TEXT NOT NULL, statement TEXT NOT NULL,
 evidence TEXT NOT NULL, created_at TEXT NOT NULL,
 UNIQUE(person_id,conversation_id,statement,evidence)
);
CREATE INDEX source_claims_owner ON source_claims(person_id,created_at);
CREATE TRIGGER source_claim_revoke BEFORE DELETE ON learning_sources
BEGIN
 DELETE FROM source_claims WHERE person_id=OLD.person_id AND EXISTS
 (SELECT 1 FROM json_each(source_claims.evidence) WHERE json_extract(value,'$.source_id')=OLD.id);
END;
