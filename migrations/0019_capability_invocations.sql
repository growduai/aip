-- Durable one-shot capability invocation receipts for task tool steps.
CREATE TABLE capability_invocations (
    invocation_id TEXT PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES tasks(task_id),
    step_id TEXT NOT NULL,
    capability_id TEXT NOT NULL,
    operation TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    request_id TEXT NOT NULL UNIQUE,
    request_sha256 TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('running', 'completed', 'failed', 'needs_human', 'confirmed')),
    response_json TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(task_id, step_id),
    FOREIGN KEY(task_id, step_id) REFERENCES task_steps(task_id, step_id)
);
