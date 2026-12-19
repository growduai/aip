-- 0015：身份素材登记（aip asset）。
-- 素材文件入内容寻址对象库（objects/<hash>），这里只装事实：
-- 谁（person）、什么（kind/format）、在哪（content_hash）、什么许可、何时登记。
-- UNIQUE (person_id, content_hash) = 同哈希幂等（重复登记返回既有行）。

CREATE TABLE assets (
  asset_id      TEXT PRIMARY KEY,
  person_id     TEXT NOT NULL REFERENCES people (person_id),
  kind          TEXT NOT NULL CHECK (kind IN ('image', 'voice', 'video', 'font', 'other')),
  content_hash  TEXT NOT NULL,
  format        TEXT NOT NULL,
  source_path   TEXT NOT NULL DEFAULT '',
  license       TEXT NOT NULL DEFAULT '',
  notes         TEXT NOT NULL DEFAULT '',
  registered_at TEXT NOT NULL,
  UNIQUE (person_id, content_hash)
);
