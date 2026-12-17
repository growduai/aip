-- 0005：文档工作区与知识（detailed-design §4.3、§8）。
-- 细化：knowledge_sources 增加 source_revision（解析批次）；
-- document_revisions 增加 blocks_hash（块结构对象，供 PatchSet 定位）。
CREATE TABLE workspace_grants (
  grant_id      TEXT PRIMARY KEY,
  root_path     TEXT NOT NULL,
  access_levels TEXT NOT NULL,
  subdirs       TEXT NOT NULL DEFAULT 'all',
  formats       TEXT NOT NULL,
  status        TEXT NOT NULL DEFAULT 'active'
                CHECK (status IN ('active', 'revoked')),
  granted_at    TEXT NOT NULL,
  revoked_at    TEXT
);

CREATE TABLE documents (
  person_id        TEXT NOT NULL,
  document_id      TEXT NOT NULL,
  grant_id         TEXT NOT NULL,
  rel_path         TEXT NOT NULL,
  current_revision INTEGER NOT NULL,
  status           TEXT NOT NULL DEFAULT 'active',
  PRIMARY KEY (person_id, document_id)
);

CREATE TABLE document_revisions (
  person_id     TEXT NOT NULL,
  document_id   TEXT NOT NULL,
  revision      INTEGER NOT NULL,
  content_hash  TEXT NOT NULL,
  blocks_hash   TEXT NOT NULL,
  parse_version TEXT NOT NULL,
  origin        TEXT NOT NULL CHECK (origin IN ('import', 'patch', 'external_change')),
  base_revision INTEGER,
  created_at    TEXT NOT NULL,
  PRIMARY KEY (person_id, document_id, revision)
);

CREATE TABLE knowledge_sources (
  person_id       TEXT NOT NULL,
  source_id       TEXT NOT NULL,
  grant_id        TEXT NOT NULL,
  rel_path        TEXT NOT NULL,
  original_hash   TEXT NOT NULL,
  media_type      TEXT NOT NULL,
  parse_version   TEXT NOT NULL,
  source_revision INTEGER NOT NULL DEFAULT 1,
  status          TEXT NOT NULL DEFAULT 'parsed',
  imported_at     TEXT NOT NULL,
  PRIMARY KEY (person_id, source_id)
);

CREATE TABLE knowledge_chunks (
  person_id       TEXT NOT NULL,
  source_id       TEXT NOT NULL,
  source_revision INTEGER NOT NULL,
  chunk_id        TEXT NOT NULL,
  ordinal         INTEGER NOT NULL,
  span_start      INTEGER NOT NULL,
  span_end        INTEGER NOT NULL,
  heading_path    TEXT NOT NULL DEFAULT '',
  text            TEXT NOT NULL,
  PRIMARY KEY (person_id, source_id, source_revision, chunk_id)
);

-- FTS5 trigram（决策 D3）：可丢弃重建的索引；事实源是 knowledge_chunks + 原文对象
CREATE VIRTUAL TABLE knowledge_fts USING fts5(
  text, person_id UNINDEXED, source_id UNINDEXED,
  source_revision UNINDEXED, chunk_id UNINDEXED,
  tokenize = 'trigram'
);
