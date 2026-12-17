-- 0013：模型 profile 供应商私有参数透传（如 GLM thinking 开关）。
ALTER TABLE model_profiles ADD COLUMN extra_json TEXT NOT NULL DEFAULT '';
