-- 0010：模型凭据明文列（决策 detailed-design D17，推翻 os-keychain 引用方案）。
ALTER TABLE model_profiles ADD COLUMN api_key TEXT NOT NULL DEFAULT '';
