-- 0012：表现配置绑定（detailed-design §3.4、§4.3 presentations）。
-- revision_id='live' 为工作态；提交时绑定进入树快照（可随时间线回滚）。
CREATE TABLE presentations (
  person_id   TEXT NOT NULL,
  revision_id TEXT NOT NULL DEFAULT 'live',
  channel     TEXT NOT NULL CHECK (channel IN ('dialogue', 'voice', 'image', 'video')),
  binding     TEXT NOT NULL,
  config_hash TEXT NOT NULL,
  status      TEXT NOT NULL DEFAULT 'ready'
              CHECK (status IN ('ready', 'unconfigured', 'external_dependency')),
  updated_at  TEXT NOT NULL,
  PRIMARY KEY (person_id, revision_id, channel)
);
