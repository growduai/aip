CREATE TABLE capability_previous (
 id TEXT PRIMARY KEY REFERENCES capability_installations(capability_id) ON DELETE CASCADE,
 path TEXT NOT NULL, manifest TEXT NOT NULL, entry TEXT NOT NULL, target TEXT NOT NULL
);
