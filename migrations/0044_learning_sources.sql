CREATE TABLE learning_sources(
 id TEXT PRIMARY KEY, person_id TEXT NOT NULL REFERENCES people(person_id),
 repo TEXT NOT NULL, path TEXT NOT NULL, share INTEGER NOT NULL DEFAULT 0,
 head TEXT NOT NULL, revision INTEGER NOT NULL, digest TEXT NOT NULL, body TEXT NOT NULL,
 UNIQUE(person_id,repo,path)
);
