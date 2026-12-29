-- 制作记录去业务化（D1）：阶段不再写死口播流程。
--
-- 旧表把三个业务任务列（口播 / 分镜 / 成片）与固定阶段取值写死在宿主里；
-- 新表只留「记录 + 当前阶段」，每个阶段一行放在 production_stages 里：
-- 阶段 id、操作与顺序由能力清单的 pipelines 段声明，宿主按声明推进。
--
-- 阶段表不外键到 productions：本迁移要先搬旧行、再重建 productions，
-- 有外键时重建会触发级联删除（旧行会跟着没）。删除由宿主按记录 id 兜底。

CREATE TABLE production_stages (
    production_id TEXT NOT NULL,
    stage_id TEXT NOT NULL,
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
    operation TEXT NOT NULL DEFAULT '',
    task_id TEXT REFERENCES tasks(task_id),
    state TEXT NOT NULL CHECK(state IN ('pending','running','review','completed','failed')),
    updated_at TEXT NOT NULL,
    PRIMARY KEY(production_id, stage_id)
);
CREATE INDEX idx_production_stages_order ON production_stages(production_id, ordinal);

-- 旧记录回填：阶段 id 与能力声明的阶段 id 对齐，宿主按声明认领后可直接续跑。
INSERT INTO production_stages(production_id,stage_id,ordinal,operation,task_id,state,updated_at)
SELECT p.production_id,'script',0,
       COALESCE((SELECT i.operation FROM capability_invocations i
                  WHERE i.task_id=p.script_task_id ORDER BY i.created_at LIMIT 1),''),
       p.script_task_id,
       CASE WHEN p.stage IN ('narration','storyboard','render','review','exported') THEN 'completed'
            WHEN (SELECT t.state FROM tasks t WHERE t.task_id=p.script_task_id)='Completed' THEN 'completed'
            WHEN (SELECT t.state FROM tasks t WHERE t.task_id=p.script_task_id)='Failed' THEN 'failed'
            ELSE 'running' END,
       p.updated_at
FROM productions p WHERE p.script_task_id IS NOT NULL;

INSERT INTO production_stages(production_id,stage_id,ordinal,operation,task_id,state,updated_at)
SELECT p.production_id,'storyboard',1,
       COALESCE((SELECT i.operation FROM capability_invocations i
                  WHERE i.task_id=p.storyboard_task_id ORDER BY i.created_at LIMIT 1),''),
       p.storyboard_task_id,
       CASE WHEN p.stage IN ('render','review','exported') THEN 'completed'
            WHEN (SELECT t.state FROM tasks t WHERE t.task_id=p.storyboard_task_id)='Completed' THEN 'completed'
            WHEN (SELECT t.state FROM tasks t WHERE t.task_id=p.storyboard_task_id)='Failed' THEN 'failed'
            ELSE 'running' END,
       p.updated_at
FROM productions p WHERE p.storyboard_task_id IS NOT NULL;

INSERT INTO production_stages(production_id,stage_id,ordinal,operation,task_id,state,updated_at)
SELECT p.production_id,'render',2,
       COALESCE((SELECT i.operation FROM capability_invocations i
                  WHERE i.task_id=p.render_task_id ORDER BY i.created_at LIMIT 1),''),
       p.render_task_id,
       CASE WHEN p.stage IN ('review','exported') THEN 'completed'
            WHEN (SELECT t.state FROM tasks t WHERE t.task_id=p.render_task_id)='Completed' THEN 'completed'
            WHEN (SELECT t.state FROM tasks t WHERE t.task_id=p.render_task_id)='Failed' THEN 'failed'
            ELSE 'running' END,
       p.updated_at
FROM productions p WHERE p.render_task_id IS NOT NULL;

CREATE TABLE productions_v2 (
    production_id TEXT PRIMARY KEY,
    person_id TEXT NOT NULL REFERENCES people(person_id),
    title TEXT NOT NULL,
    source_name TEXT NOT NULL,
    source_sha256 TEXT NOT NULL,
    -- 流水线名与提供方：来自能力清单的声明。
    pipeline TEXT,
    capability TEXT,
    -- 当前阶段 id：能力声明的阶段名。
    stage TEXT,
    status TEXT NOT NULL CHECK(status IN ('active','paused','failed','completed')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

INSERT INTO productions_v2(production_id,person_id,title,source_name,source_sha256,pipeline,capability,stage,status,created_at,updated_at)
SELECT production_id,person_id,title,source_name,source_sha256,NULL,NULL,stage,status,created_at,updated_at FROM productions;

DROP TABLE productions;
ALTER TABLE productions_v2 RENAME TO productions;
CREATE INDEX idx_productions_person ON productions(person_id, created_at);
