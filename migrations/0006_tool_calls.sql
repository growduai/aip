-- 0006：工具调用记录（detailed-design §4.3 tool_calls）。
CREATE TABLE tool_calls (
  run_id           TEXT NOT NULL REFERENCES runs (run_id),
  call_id          TEXT NOT NULL,
  tool_id          TEXT NOT NULL,
  contract_version INTEGER NOT NULL,
  params_hash      TEXT NOT NULL,
  params_summary   TEXT NOT NULL,
  risk_level       TEXT NOT NULL,
  authz_result     TEXT NOT NULL CHECK (authz_result IN ('allowed', 'denied', 'approval_required')),
  approval_id      TEXT,
  status           TEXT NOT NULL CHECK (status IN ('ok', 'error', 'timeout', 'cancelled')),
  result_ref       TEXT,
  error_code       TEXT,
  started_at       TEXT NOT NULL,
  ended_at         TEXT NOT NULL,
  PRIMARY KEY (run_id, call_id)
);
