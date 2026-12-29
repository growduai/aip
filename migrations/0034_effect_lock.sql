-- 本地与只读调用不占用外部操作键。人工核实未执行后沿用原 reset 流程。
ALTER TABLE capability_invocations ADD COLUMN effect_key TEXT;
CREATE UNIQUE INDEX idx_invocation_effect ON capability_invocations(effect_key);
