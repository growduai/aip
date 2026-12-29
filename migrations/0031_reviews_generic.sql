-- 审核快照模板化：审核对象由能力清单声明（review_artifact），宿主不写死「口播」。
-- 旧的 script_reviews 逐行搬进 reviews，产物类型记为 script（那是它当时的唯一形态）。
--
-- 顺序要紧：先建新父表并搬数据，再重建引用它的两张子表，最后才删旧父表——
-- 有外键时删父表会连带校验子行，先删子表才不撞约束。
CREATE TABLE reviews (
 task_id TEXT NOT NULL REFERENCES tasks(task_id),
 revision INTEGER NOT NULL,
 artifact_kind TEXT NOT NULL,
 source_sha256 TEXT NOT NULL,
 artifact_sha256 TEXT NOT NULL,
 body TEXT NOT NULL,
 status TEXT NOT NULL CHECK(status IN ('pending','accepted','returned')),
 note TEXT,
 decided_at TEXT,
 PRIMARY KEY(task_id,revision)
);

INSERT INTO reviews(task_id,revision,artifact_kind,source_sha256,artifact_sha256,body,status,note,decided_at)
SELECT task_id,revision,'script',source_sha256,script_sha256,body,status,note,decided_at FROM script_reviews;

CREATE TABLE script_recordings_v2 (
    task_id TEXT NOT NULL,
    revision INTEGER NOT NULL,
    voice_hash TEXT NOT NULL,
    script_sha256 TEXT NOT NULL,
    recording_hash TEXT NOT NULL REFERENCES objects(object_hash),
    duration_ms INTEGER NOT NULL CHECK(duration_ms > 0),
    imported_at TEXT NOT NULL,
    PRIMARY KEY(task_id, revision, voice_hash),
    FOREIGN KEY(task_id,revision) REFERENCES reviews(task_id,revision)
);
INSERT INTO script_recordings_v2 SELECT * FROM script_recordings;
DROP TABLE script_recordings;

CREATE TABLE narration_candidates_v2 (
    candidate_id TEXT PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES tasks(task_id),
    revision INTEGER NOT NULL,
    voice_hash TEXT NOT NULL,
    provider_id TEXT NOT NULL,
    media_type TEXT NOT NULL,
    content_hash TEXT NOT NULL REFERENCES objects(object_hash),
    provider_ref TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('pending','accepted','rejected')),
    request_hash TEXT NOT NULL,
    created_at TEXT NOT NULL,
    decided_at TEXT,
    note TEXT,
    FOREIGN KEY(task_id, revision) REFERENCES reviews(task_id, revision)
);
INSERT INTO narration_candidates_v2 SELECT * FROM narration_candidates;
DROP TABLE narration_candidates;

DROP TABLE script_reviews;

ALTER TABLE script_recordings_v2 RENAME TO script_recordings;
ALTER TABLE narration_candidates_v2 RENAME TO narration_candidates;
CREATE INDEX idx_narration_candidates_task ON narration_candidates(task_id, created_at);
CREATE INDEX idx_reviews_task ON reviews(task_id,status);
