-- v-people 初始 schema
-- 对应 kernel.md §6.1 的六组共 31 张核心表。
--
-- 约定：
--   * 时间统一存 ISO-8601 UTC 字符串（SQLite 没有原生时间类型）
--   * 结构化但无需索引的嵌套值存 JSON 文本
--   * 枚举值用 CHECK 约束锁死，避免出现「文档里没有的状态」
--   * 文件引用存相对于数据根目录的路径，不写绝对路径

-- ============================================================
-- A. 实例和人格（5 张）
-- ============================================================

CREATE TABLE app_meta (
    key         TEXT PRIMARY KEY,
    value       TEXT NOT NULL,
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
);

CREATE TABLE v_people (
    person_id    TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    positioning  TEXT NOT NULL DEFAULT '',
    instance_id  TEXT NOT NULL,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);

CREATE TABLE persona_assets (
    asset_id   TEXT PRIMARY KEY,
    person_id  TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    asset_kind TEXT NOT NULL CHECK (asset_kind IN ('identity', 'tone', 'stance', 'taste')),
    version    INTEGER NOT NULL DEFAULT 1,
    content    TEXT NOT NULL,
    checksum   TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE (person_id, asset_kind, version)
);

CREATE TABLE persona_releases (
    release_id          TEXT PRIMARY KEY,
    person_id           TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    status              TEXT NOT NULL CHECK (status IN ('draft', 'released', 'archived')),
    previous_release_id TEXT REFERENCES persona_releases(release_id),
    anchor_snapshot     TEXT,
    evaluation_id       TEXT,
    approved_by         TEXT,
    created_at          TEXT NOT NULL,
    published_at        TEXT
);

CREATE TABLE persona_release_items (
    release_id    TEXT NOT NULL REFERENCES persona_releases(release_id) ON DELETE CASCADE,
    asset_kind    TEXT NOT NULL CHECK (asset_kind IN ('identity', 'tone', 'stance', 'taste')),
    asset_id      TEXT NOT NULL REFERENCES persona_assets(asset_id),
    asset_version INTEGER NOT NULL,
    checksum      TEXT NOT NULL,
    PRIMARY KEY (release_id, asset_kind)
);

-- ============================================================
-- B. 知识（5 张）
-- ============================================================

CREATE TABLE knowledge_items (
    knowledge_id         TEXT PRIMARY KEY,
    person_id            TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    title                TEXT NOT NULL,
    type                 TEXT NOT NULL,
    content              TEXT NOT NULL,
    source_uri           TEXT NOT NULL,
    source_locator       TEXT,
    source_sha256        TEXT,
    created_at           TEXT NOT NULL,
    updated_at           TEXT NOT NULL,
    valid_from           TEXT,
    valid_until          TEXT,
    verification_status  TEXT NOT NULL DEFAULT 'unverified'
        CHECK (verification_status IN ('unverified', 'passed', 'flagged', 'rejected')),
    verification_layers  TEXT,
    verifier             TEXT,
    verified_at          TEXT,
    confidence           REAL,
    lifecycle            TEXT NOT NULL DEFAULT 'candidate'
        CHECK (lifecycle IN ('candidate', 'validating', 'active', 'rejected', 'superseded', 'expired', 'archived')),
    version              INTEGER NOT NULL DEFAULT 1,
    sensitivity          TEXT NOT NULL DEFAULT 'normal',
    supersedes           TEXT,
    conflicts_with       TEXT
);

CREATE TABLE knowledge_chunks (
    chunk_id     TEXT PRIMARY KEY,
    knowledge_id TEXT NOT NULL REFERENCES knowledge_items(knowledge_id) ON DELETE CASCADE,
    seq          INTEGER NOT NULL,
    content      TEXT NOT NULL,
    start_offset INTEGER,
    end_offset   INTEGER,
    token_count  INTEGER,
    UNIQUE (knowledge_id, seq)
);

CREATE TABLE knowledge_sources (
    source_id    TEXT PRIMARY KEY,
    knowledge_id TEXT NOT NULL REFERENCES knowledge_items(knowledge_id) ON DELETE CASCADE,
    uri          TEXT NOT NULL,
    locator      TEXT,
    title        TEXT,
    sha256       TEXT,
    imported_at  TEXT NOT NULL
);

CREATE TABLE knowledge_snapshots (
    snapshot_id TEXT PRIMARY KEY,
    person_id   TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    item_ids    TEXT NOT NULL,
    created_at  TEXT NOT NULL
);

CREATE TABLE knowledge_indexes (
    index_id   TEXT PRIMARY KEY,
    person_id  TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    index_kind TEXT NOT NULL CHECK (index_kind IN ('fts', 'vector')),
    status     TEXT NOT NULL CHECK (status IN ('pending', 'building', 'ready', 'failed')),
    detail     TEXT,
    updated_at TEXT NOT NULL
);

-- ============================================================
-- C. 记忆（4 张）
-- ============================================================

CREATE TABLE memory_items (
    memory_id    TEXT PRIMARY KEY,
    person_id    TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    memory_type  TEXT NOT NULL
        CHECK (memory_type IN ('preference', 'experience', 'project', 'context', 'interaction', 'reflection')),
    content      TEXT NOT NULL,
    status       TEXT NOT NULL DEFAULT 'candidate'
        CHECK (status IN ('candidate', 'confirmed', 'superseded', 'expired')),
    confidence   REAL,
    confirmed_by TEXT,
    confirmed_at TEXT,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL,
    version      INTEGER NOT NULL DEFAULT 1,
    sensitivity  TEXT NOT NULL DEFAULT 'normal'
);

CREATE TABLE memory_events (
    event_id    TEXT PRIMARY KEY,
    memory_id   TEXT NOT NULL REFERENCES memory_items(memory_id) ON DELETE CASCADE,
    event_type  TEXT NOT NULL
        CHECK (event_type IN ('created', 'confirmed', 'revised', 'merged', 'expired', 'deleted')),
    payload     TEXT,
    actor       TEXT,
    occurred_at TEXT NOT NULL
);

CREATE TABLE memory_snapshots (
    snapshot_id TEXT PRIMARY KEY,
    person_id   TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    item_ids    TEXT NOT NULL,
    created_at  TEXT NOT NULL
);

CREATE TABLE memory_sources (
    source_id   TEXT PRIMARY KEY,
    memory_id   TEXT NOT NULL REFERENCES memory_items(memory_id) ON DELETE CASCADE,
    kind        TEXT NOT NULL,
    ref         TEXT,
    occurred_at TEXT
);

-- ============================================================
-- D. 任务与表达（7 张）
-- ============================================================

CREATE TABLE tasks (
    task_id      TEXT PRIMARY KEY,
    person_id    TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    task_type    TEXT NOT NULL,
    status       TEXT NOT NULL DEFAULT 'created'
        CHECK (status IN ('created', 'validating', 'pending', 'running', 'waiting_tool',
                           'reviewing', 'paused', 'completed', 'failed', 'cancelled',
                           'rejected', 'archived')),
    input        TEXT,
    current_step INTEGER NOT NULL DEFAULT 0,
    retry_count  INTEGER NOT NULL DEFAULT 0,
    error        TEXT,
    created_at   TEXT NOT NULL,
    started_at   TEXT,
    finished_at  TEXT
);

CREATE TABLE task_steps (
    step_id         TEXT PRIMARY KEY,
    task_id         TEXT NOT NULL REFERENCES tasks(task_id) ON DELETE CASCADE,
    seq             INTEGER NOT NULL,
    name            TEXT NOT NULL,
    status          TEXT NOT NULL DEFAULT 'pending',
    idempotency_key TEXT,
    payload         TEXT,
    output          TEXT,
    error           TEXT,
    started_at      TEXT,
    finished_at     TEXT,
    UNIQUE (task_id, seq)
);

-- 执行上下文与任务一对一：单独成表以便按「历史任务用了哪个知识快照」检索。
CREATE TABLE task_contexts (
    task_id                 TEXT PRIMARY KEY REFERENCES tasks(task_id) ON DELETE CASCADE,
    persona_release_id      TEXT NOT NULL,
    knowledge_snapshot_id   TEXT NOT NULL,
    memory_selection        TEXT NOT NULL DEFAULT '[]',
    skill_versions          TEXT NOT NULL DEFAULT '[]',
    prompt_template_version TEXT NOT NULL,
    provider_id             TEXT NOT NULL,
    model_id                TEXT NOT NULL,
    model_version           TEXT,
    model_parameters        TEXT NOT NULL DEFAULT '{}',
    tool_versions           TEXT NOT NULL DEFAULT '[]',
    privacy_policy_version  TEXT NOT NULL,
    content_ir_id           TEXT,
    created_at              TEXT NOT NULL
);

CREATE TABLE conversations (
    conversation_id TEXT PRIMARY KEY,
    person_id       TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    title           TEXT,
    created_at      TEXT NOT NULL,
    updated_at      TEXT NOT NULL
);

CREATE TABLE messages (
    message_id      TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL REFERENCES conversations(conversation_id) ON DELETE CASCADE,
    role            TEXT NOT NULL CHECK (role IN ('user', 'assistant', 'system', 'tool')),
    content         TEXT NOT NULL,
    citations       TEXT,
    task_id         TEXT REFERENCES tasks(task_id),
    seq             INTEGER NOT NULL,
    created_at      TEXT NOT NULL
);

CREATE TABLE artifacts (
    artifact_id  TEXT PRIMARY KEY,
    person_id    TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    task_id      TEXT REFERENCES tasks(task_id),
    modality     TEXT NOT NULL,
    title        TEXT,
    path         TEXT NOT NULL,
    sha256       TEXT,
    size_bytes   INTEGER,
    mime_type    TEXT,
    content_ir_id TEXT,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);

CREATE TABLE provenance (
    artifact_id             TEXT PRIMARY KEY REFERENCES artifacts(artifact_id) ON DELETE CASCADE,
    persona_release_id      TEXT,
    knowledge_snapshot_id   TEXT,
    memory_selection        TEXT,
    skill_version_id        TEXT,
    prompt_template_version TEXT,
    provider_id             TEXT,
    model_id                TEXT,
    model_version           TEXT,
    model_parameters        TEXT,
    claim_refs              TEXT,
    evaluation_id           TEXT,
    created_at              TEXT NOT NULL
);

-- ============================================================
-- E. 治理和反馈（5 张）
-- ============================================================

CREATE TABLE feedback_events (
    event_id           TEXT PRIMARY KEY,
    person_id          TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    task_id            TEXT REFERENCES tasks(task_id),
    artifact_id        TEXT REFERENCES artifacts(artifact_id),
    event_type         TEXT NOT NULL,
    category           TEXT NOT NULL
        CHECK (category IN ('fact', 'technical', 'retrieval', 'tone', 'stance', 'taste',
                            'structural', 'compliance', 'session_preference')),
    source             TEXT NOT NULL,
    owner              TEXT NOT NULL,
    persona_release_id TEXT,
    modality           TEXT,
    edits              TEXT,
    draft_ref          TEXT,
    final_ref          TEXT,
    actor              TEXT,
    occurred_at        TEXT NOT NULL
);

CREATE TABLE change_proposals (
    proposal_id   TEXT PRIMARY KEY,
    person_id     TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    scope         TEXT NOT NULL,
    target        TEXT NOT NULL,
    operation     TEXT NOT NULL,
    value         TEXT,
    evidence      TEXT,
    rationale     TEXT,
    risk          TEXT NOT NULL DEFAULT 'low',
    evaluation_id TEXT,
    status        TEXT NOT NULL DEFAULT 'pending_approval'
        CHECK (status IN ('draft', 'pending_approval', 'approved', 'rejected', 'published', 'rolled_back')),
    created_at    TEXT NOT NULL,
    decided_at    TEXT,
    decided_by    TEXT
);

CREATE TABLE evaluations (
    evaluation_id    TEXT PRIMARY KEY,
    person_id        TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    proposal_id      TEXT REFERENCES change_proposals(proposal_id),
    suite_version    TEXT NOT NULL,
    model_id         TEXT,
    criteria_version TEXT,
    score            REAL,
    passed           INTEGER NOT NULL DEFAULT 0,
    detail           TEXT,
    created_at       TEXT NOT NULL
);

CREATE TABLE releases (
    release_id          TEXT PRIMARY KEY,
    person_id           TEXT NOT NULL REFERENCES v_people(person_id) ON DELETE CASCADE,
    kind                TEXT NOT NULL CHECK (kind IN ('persona', 'knowledge', 'skill')),
    target_id           TEXT NOT NULL,
    previous_release_id TEXT,
    evaluation_id       TEXT,
    approved_by         TEXT,
    status              TEXT NOT NULL,
    created_at          TEXT NOT NULL
);

CREATE TABLE audit_events (
    audit_id    TEXT PRIMARY KEY,
    person_id   TEXT,
    action      TEXT NOT NULL,
    target      TEXT,
    detail      TEXT,
    actor       TEXT,
    occurred_at TEXT NOT NULL
);

-- ============================================================
-- F. 能力和配置（5 张）
-- ============================================================

CREATE TABLE provider_configs (
    provider_id  TEXT PRIMARY KEY,
    display_name TEXT NOT NULL,
    kind         TEXT NOT NULL,
    endpoint     TEXT,
    -- 密钥不落库：这里只存系统钥匙串的引用
    api_key_ref  TEXT,
    enabled      INTEGER NOT NULL DEFAULT 1,
    config       TEXT,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);

CREATE TABLE model_profiles (
    model_profile_id TEXT PRIMARY KEY,
    provider_id      TEXT NOT NULL REFERENCES provider_configs(provider_id) ON DELETE CASCADE,
    model_id         TEXT NOT NULL,
    model_version    TEXT,
    temperature      REAL,
    context_window   INTEGER,
    timeout_ms       INTEGER,
    created_at       TEXT NOT NULL,
    updated_at       TEXT NOT NULL,
    UNIQUE (provider_id, model_id)
);

CREATE TABLE skills (
    skill_id      TEXT PRIMARY KEY,
    display_name  TEXT NOT NULL,
    description   TEXT NOT NULL,
    input_schema  TEXT,
    output_schema TEXT,
    permissions   TEXT,
    enabled       INTEGER NOT NULL DEFAULT 1,
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL
);

CREATE TABLE skill_versions (
    skill_version_id TEXT PRIMARY KEY,
    skill_id         TEXT NOT NULL REFERENCES skills(skill_id) ON DELETE CASCADE,
    version          TEXT NOT NULL,
    workflow         TEXT,
    enabled          INTEGER NOT NULL DEFAULT 1,
    created_at       TEXT NOT NULL,
    UNIQUE (skill_id, version)
);

CREATE TABLE capability_configs (
    capability_config_id TEXT PRIMARY KEY,
    person_id            TEXT REFERENCES v_people(person_id) ON DELETE CASCADE,
    capability           TEXT NOT NULL,
    config               TEXT NOT NULL,
    created_at           TEXT NOT NULL,
    updated_at           TEXT NOT NULL
);

-- ============================================================
-- 索引
-- ============================================================

CREATE INDEX idx_persona_assets_person      ON persona_assets (person_id, asset_kind);
CREATE INDEX idx_persona_releases_person    ON persona_releases (person_id, status);
CREATE INDEX idx_knowledge_items_person     ON knowledge_items (person_id, lifecycle);
CREATE INDEX idx_knowledge_items_verif      ON knowledge_items (verification_status);
CREATE INDEX idx_knowledge_chunks_item      ON knowledge_chunks (knowledge_id, seq);
CREATE INDEX idx_memory_items_person        ON memory_items (person_id, status);
CREATE INDEX idx_tasks_person               ON tasks (person_id, status);
CREATE INDEX idx_tasks_created              ON tasks (created_at);
CREATE INDEX idx_task_steps_task            ON task_steps (task_id, seq);
CREATE INDEX idx_messages_conversation      ON messages (conversation_id, seq);
CREATE INDEX idx_artifacts_person           ON artifacts (person_id, created_at);
CREATE INDEX idx_feedback_person            ON feedback_events (person_id, occurred_at);
CREATE INDEX idx_proposals_person           ON change_proposals (person_id, status);
CREATE INDEX idx_evaluations_person         ON evaluations (person_id, created_at);
CREATE INDEX idx_audit_person               ON audit_events (person_id, occurred_at);
CREATE INDEX idx_skill_versions_skill       ON skill_versions (skill_id, version);
