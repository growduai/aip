CREATE TABLE external_calls(
 id TEXT PRIMARY KEY,person_id TEXT NOT NULL REFERENCES people(person_id),
 kind TEXT NOT NULL, provider TEXT NOT NULL, fingerprint TEXT NOT NULL,
 state TEXT NOT NULL CHECK(state IN ('pending','submitted','completed','cleared')),
 remote_ref TEXT,created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE UNIQUE INDEX active_external_request ON external_calls(person_id,kind,fingerprint)
 WHERE state IN ('pending','submitted');
