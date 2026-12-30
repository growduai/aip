-- Existing installations keep their V1 policy until explicitly upgraded.
ALTER TABLE capability_installations ADD COLUMN entry_sha256 TEXT;
