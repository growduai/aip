-- Only new runs can attest which model was actually selected.
ALTER TABLE runs ADD COLUMN model_ref TEXT;
ALTER TABLE conversation_work ADD COLUMN origin_kind TEXT;
ALTER TABLE conversation_work ADD COLUMN origin_run TEXT REFERENCES runs(run_id);
ALTER TABLE conversation_work ADD COLUMN origin_version TEXT;
ALTER TABLE conversation_work ADD COLUMN source_goal_revision INTEGER;
CREATE INDEX work_origin_run ON conversation_work(origin_run);
