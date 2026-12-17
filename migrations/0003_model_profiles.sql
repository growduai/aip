-- 0003：模型 profile（detailed-design §4.3 model_profiles；密钥只存凭据引用）。
CREATE TABLE model_profiles (
  profile_id       TEXT PRIMARY KEY,
  provider         TEXT NOT NULL,
  endpoint         TEXT,
  model            TEXT NOT NULL,
  capabilities     TEXT NOT NULL DEFAULT '[]',
  credential_ref   TEXT NOT NULL DEFAULT '',
  default_for_chat INTEGER NOT NULL DEFAULT 0,
  created_at       TEXT NOT NULL,
  updated_at       TEXT NOT NULL
);
