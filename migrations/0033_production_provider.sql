-- 旧记录首次继续时核对已有阶段和调用记录，再绑定清单。
ALTER TABLE productions ADD COLUMN provider_manifest_sha256 TEXT;
