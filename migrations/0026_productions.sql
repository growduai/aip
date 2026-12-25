CREATE TABLE productions (
    production_id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL REFERENCES people(person_id),
    title TEXT NOT NULL,
    source_name TEXT NOT NULL,
    source_sha256 TEXT NOT NULL,
    script_task_id TEXT NOT NULL REFERENCES tasks(task_id),
    storyboard_task_id TEXT REFERENCES tasks(task_id),
    render_task_id TEXT REFERENCES tasks(task_id),
    stage TEXT NOT NULL CHECK(stage IN ('script','narration','storyboard','render','review','exported')),
    status TEXT NOT NULL CHECK(status IN ('active','paused','failed','completed')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX idx_productions_person ON productions(person_id, created_at);
