-- Workspace-level installed capability registry and explicit permission grants.
CREATE TABLE capability_installations (
    capability_id TEXT PRIMARY KEY,
    version TEXT NOT NULL,
    root_path TEXT NOT NULL,
    manifest_sha256 TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 0 CHECK (enabled IN (0, 1)),
    installed_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE capability_grants (
    capability_id TEXT NOT NULL REFERENCES capability_installations(capability_id) ON DELETE CASCADE,
    permission TEXT NOT NULL,
    granted_by TEXT NOT NULL,
    granted_at TEXT NOT NULL,
    PRIMARY KEY (capability_id, permission)
);
