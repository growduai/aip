//! 任务仓储的 SQLite 实现。
//!
//! 任务与执行上下文一一对应；上下文独立成表，便于按「历史任务用了哪个
//! 知识快照」检索。

use std::collections::{HashMap, HashSet};

use rusqlite::Connection;
use vp_domain::ports::{RepositoryError, TaskRepository};
use vp_domain::task::{
    EngineCommitRef, MemorySelection, SkillVersionRef, StepStatus, Task, TaskContextSnapshot,
    TaskExecutionOptions, TaskStatus, TaskStep, ToolVersionRef, 计划审批, 任务命中,
};

use super::{format_time, from_json, parse_time, storage_err, to_json};

/// 一个任务的登记：它用了哪些技能版本、哪些工具版本。
///
/// 单独起个名字——这一对元组在反查的路径上出现好几次，
/// 写成裸元组既长又难读。
type 登记 = (Vec<SkillVersionRef>, Vec<ToolVersionRef>);

/// 这个人的执行上下文登记：任务标识 → 登记。
type 上下文登记表 = HashMap<String, 登记>;

/// 基于 SQLite 的任务仓储。
pub struct SqliteTaskRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteTaskRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// 这个人的执行上下文登记：任务标识 →（技能版本，工具版本）。
    ///
    /// **JSON 列在 Rust 侧解析**，不用 SQL 的 JSON 函数——存储层至今
    /// 没有一处依赖 SQLite 的 JSON 扩展，这条惯例不动（`docs/kernel.md` §7.2）。
    fn 上下文登记(&self, person_id: &str) -> Result<上下文登记表, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT c.task_id, c.skill_versions, c.tool_versions
                 FROM task_contexts c
                 JOIN tasks t ON t.task_id = c.task_id
                 WHERE t.person_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([person_id]).map_err(storage_err)?;
        let mut 结果: 上下文登记表 = HashMap::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let task_id: String = row.get(0).map_err(storage_err)?;
            let 技能版本: String = row.get(1).map_err(storage_err)?;
            let 工具版本: String = row.get(2).map_err(storage_err)?;
            结果.insert(
                task_id,
                (
                    from_json::<Vec<SkillVersionRef>>(&技能版本)?,
                    from_json::<Vec<ToolVersionRef>>(&工具版本)?,
                ),
            );
        }
        Ok(结果)
    }

    /// 哪些任务的某一步真的调过这个工具。
    ///
    /// 步骤表记的是「这一步调了哪个工具」（`task_steps.tool`），
    /// 它比执行上下文更实：上下文说的是「计划用它」，步骤说的是「真调了」。
    fn 调过该工具的任务(
        &self,
        person_id: &str,
        tool_id: &str,
    ) -> Result<HashSet<String>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT s.task_id
                 FROM task_steps s
                 JOIN tasks t ON t.task_id = s.task_id
                 WHERE t.person_id = ?1 AND s.tool = ?2",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([person_id, tool_id]).map_err(storage_err)?;
        let mut 结果 = HashSet::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.insert(row.get(0).map_err(storage_err)?);
        }
        Ok(结果)
    }
}

impl TaskRepository for SqliteTaskRepository<'_> {
    fn save_task(&self, task: &Task) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO tasks
                    (task_id, person_id, task_type, status, input, current_step, error,
                     retry_count, created_at, started_at, finished_at, execution_options,
                     plan_approval)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(task_id) DO UPDATE SET
                    status       = excluded.status,
                    input        = excluded.input,
                    current_step = excluded.current_step,
                    error        = excluded.error,
                    retry_count  = excluded.retry_count,
                    started_at   = excluded.started_at,
                    finished_at  = excluded.finished_at,
                    execution_options = excluded.execution_options,
                    plan_approval = excluded.plan_approval",
                rusqlite::params![
                    task.task_id,
                    task.person_id,
                    task.task_type,
                    task.status.as_str(),
                    task.input,
                    task.current_step,
                    task.error,
                    task.retry_count,
                    format_time(task.created_at),
                    task.started_at.map(format_time),
                    task.finished_at.map(format_time),
                    task.execution_options
                        .as_ref()
                        .map(to_json)
                        .transpose()?,
                    task.plan_approval.as_ref().map(to_json).transpose()?,
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_task(&self, task_id: &str) -> Result<Option<Task>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT task_id, person_id, task_type, status, input, current_step, error,
                        retry_count, created_at, started_at, finished_at, execution_options,
                        plan_approval
                 FROM tasks WHERE task_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([task_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        let status: String = row.get(3).map_err(storage_err)?;
        let created_at: String = row.get(8).map_err(storage_err)?;
        let started_at: Option<String> = row.get(9).map_err(storage_err)?;
        let finished_at: Option<String> = row.get(10).map_err(storage_err)?;
        let execution_options: Option<String> = row.get(11).map_err(storage_err)?;
        let plan_approval: Option<String> = row.get(12).map_err(storage_err)?;

        Ok(Some(Task {
            task_id: row.get(0).map_err(storage_err)?,
            person_id: row.get(1).map_err(storage_err)?,
            task_type: row.get(2).map_err(storage_err)?,
            status: parse_status(&status)?,
            input: row.get(4).map_err(storage_err)?,
            current_step: row.get(5).map_err(storage_err)?,
            error: row.get(6).map_err(storage_err)?,
            retry_count: row.get(7).map_err(storage_err)?,
            created_at: parse_time(&created_at)?,
            started_at: started_at.as_deref().map(parse_time).transpose()?,
            finished_at: finished_at.as_deref().map(parse_time).transpose()?,
            execution_options: execution_options
                .as_deref()
                .map(from_json::<TaskExecutionOptions>)
                .transpose()?,
            plan_approval: plan_approval
                .as_deref()
                .map(from_json::<计划审批>)
                .transpose()?,
        }))
    }

    fn delete_task(&self, task_id: &str) -> Result<(), RepositoryError> {
        // 产物与消息只是关联到这个任务，先解绑再删任务本身，
        // 产物要留在「我的作品」里，消息要留在会话里。
        self.conn
            .execute(
                "UPDATE artifacts SET task_id = NULL WHERE task_id = ?1",
                [task_id],
            )
            .map_err(storage_err)?;
        self.conn
            .execute(
                "UPDATE messages SET task_id = NULL WHERE task_id = ?1",
                [task_id],
            )
            .map_err(storage_err)?;
        // 步骤与执行上下文有 ON DELETE CASCADE，随任务一起删。
        self.conn
            .execute("DELETE FROM tasks WHERE task_id = ?1", [task_id])
            .map_err(storage_err)?;
        Ok(())
    }

    fn 写入上下文(&self, snapshot: &TaskContextSnapshot) -> Result<(), RepositoryError> {
        // 缺必填项的上下文无法复现，直接拒绝入库。
        snapshot
            .validate()
            .map_err(|e| RepositoryError::InvalidData(e.to_string()))?;

        self.conn
            .execute(
                "INSERT INTO task_contexts
                    (task_id, persona_release_id, knowledge_snapshot_id, memory_selection,
                     skill_versions, prompt_template_version, provider_id, model_id,
                     model_version, model_parameters, tool_versions, privacy_policy_version,
                     content_ir_id, engine_commits, identity_bundle_digest, rewrite_reason,
                     plan_version, plan_digest, input_digest, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                         ?17, ?18, ?19, ?20)
                 ON CONFLICT(task_id) DO UPDATE SET
                    persona_release_id      = excluded.persona_release_id,
                    knowledge_snapshot_id   = excluded.knowledge_snapshot_id,
                    memory_selection        = excluded.memory_selection,
                    skill_versions          = excluded.skill_versions,
                    prompt_template_version = excluded.prompt_template_version,
                    provider_id             = excluded.provider_id,
                    model_id                = excluded.model_id,
                    model_version           = excluded.model_version,
                    model_parameters        = excluded.model_parameters,
                    tool_versions           = excluded.tool_versions,
                    privacy_policy_version  = excluded.privacy_policy_version,
                    content_ir_id           = excluded.content_ir_id,
                    engine_commits          = excluded.engine_commits,
                    identity_bundle_digest  = excluded.identity_bundle_digest,
                    rewrite_reason          = excluded.rewrite_reason,
                    plan_version            = excluded.plan_version,
                    plan_digest             = excluded.plan_digest,
                    input_digest            = excluded.input_digest",
                rusqlite::params![
                    snapshot.task_id,
                    snapshot.persona_release_id,
                    snapshot.knowledge_snapshot_id,
                    to_json(&snapshot.memory_selection)?,
                    to_json(&snapshot.skill_versions)?,
                    snapshot.prompt_template_version,
                    snapshot.provider_id,
                    snapshot.model_id,
                    snapshot.model_version,
                    to_json(&snapshot.model_parameters)?,
                    to_json(&snapshot.tool_versions)?,
                    snapshot.privacy_policy_version,
                    snapshot.content_ir_id,
                    to_json(&snapshot.engine_commits)?,
                    snapshot.identity_bundle_digest,
                    snapshot.rewrite_reason,
                    snapshot.plan_version,
                    snapshot.plan_digest,
                    snapshot.input_digest,
                    format_time(snapshot.created_at),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_context(&self, task_id: &str) -> Result<Option<TaskContextSnapshot>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT task_id, persona_release_id, knowledge_snapshot_id, memory_selection,
                        skill_versions, prompt_template_version, provider_id, model_id,
                        model_version, model_parameters, tool_versions, privacy_policy_version,
                        content_ir_id, engine_commits, identity_bundle_digest, rewrite_reason,
                        plan_version, plan_digest, input_digest, created_at
                 FROM task_contexts WHERE task_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([task_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        let memory_selection: String = row.get(3).map_err(storage_err)?;
        let skill_versions: String = row.get(4).map_err(storage_err)?;
        let model_version: Option<String> = row.get(8).map_err(storage_err)?;
        let model_parameters: String = row.get(9).map_err(storage_err)?;
        let tool_versions: String = row.get(10).map_err(storage_err)?;
        let content_ir_id: Option<String> = row.get(12).map_err(storage_err)?;
        let engine_commits: String = row.get(13).map_err(storage_err)?;
        let identity_bundle_digest: Option<String> = row.get(14).map_err(storage_err)?;
        let rewrite_reason: Option<String> = row.get(15).map_err(storage_err)?;
        let created_at: String = row.get(19).map_err(storage_err)?;

        Ok(Some(TaskContextSnapshot {
            task_id: row.get(0).map_err(storage_err)?,
            persona_release_id: row.get(1).map_err(storage_err)?,
            knowledge_snapshot_id: row.get(2).map_err(storage_err)?,
            memory_selection: from_json::<Vec<MemorySelection>>(&memory_selection)?,
            skill_versions: from_json::<Vec<SkillVersionRef>>(&skill_versions)?,
            prompt_template_version: row.get(5).map_err(storage_err)?,
            provider_id: row.get(6).map_err(storage_err)?,
            model_id: row.get(7).map_err(storage_err)?,
            model_version,
            model_parameters: from_json(&model_parameters)?,
            tool_versions: from_json::<Vec<ToolVersionRef>>(&tool_versions)?,
            privacy_policy_version: row.get(11).map_err(storage_err)?,
            content_ir_id,
            engine_commits: from_json::<Vec<EngineCommitRef>>(&engine_commits)?,
            identity_bundle_digest,
            rewrite_reason,
            plan_version: row.get(16).map_err(storage_err)?,
            plan_digest: row.get(17).map_err(storage_err)?,
            input_digest: row.get(18).map_err(storage_err)?,
            created_at: parse_time(&created_at)?,
        }))
    }

    fn save_step(&self, step: &TaskStep) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO task_steps
                    (step_id, task_id, seq, attempt, name, status, depends_on, tool,
                     input_template, idempotency_key, payload, output, error, started_at,
                     finished_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
                 ON CONFLICT(step_id) DO UPDATE SET
                    seq             = excluded.seq,
                    attempt         = excluded.attempt,
                    name            = excluded.name,
                    status          = excluded.status,
                    depends_on      = excluded.depends_on,
                    tool            = excluded.tool,
                    input_template  = excluded.input_template,
                    idempotency_key = excluded.idempotency_key,
                    payload         = excluded.payload,
                    output          = excluded.output,
                    error           = excluded.error,
                    started_at      = excluded.started_at,
                    finished_at     = excluded.finished_at",
                rusqlite::params![
                    step.step_id,
                    step.task_id,
                    step.seq,
                    step.attempt,
                    step.name,
                    step.status.as_str(),
                    to_json(&step.depends_on)?,
                    step.tool,
                    step.input_template,
                    step.idempotency_key,
                    step.payload,
                    step.output,
                    step.error,
                    step.started_at.map(format_time),
                    step.finished_at.map(format_time),
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn list_steps(&self, task_id: &str) -> Result<Vec<TaskStep>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT step_id, task_id, seq, attempt, name, status, depends_on, tool,
                        input_template, idempotency_key, payload, output, error, started_at,
                        finished_at
                 FROM task_steps WHERE task_id = ?1 ORDER BY seq",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([task_id]).map_err(storage_err)?;
        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let status: String = row.get(5).map_err(storage_err)?;
            let depends_on: String = row.get(6).map_err(storage_err)?;
            let started_at: Option<String> = row.get(13).map_err(storage_err)?;
            let finished_at: Option<String> = row.get(14).map_err(storage_err)?;

            结果.push(TaskStep {
                step_id: row.get(0).map_err(storage_err)?,
                task_id: row.get(1).map_err(storage_err)?,
                seq: row.get(2).map_err(storage_err)?,
                attempt: row.get(3).map_err(storage_err)?,
                name: row.get(4).map_err(storage_err)?,
                status: parse_step_status(&status)?,
                depends_on: from_json::<Vec<String>>(&depends_on)?,
                tool: row.get(7).map_err(storage_err)?,
                input_template: row.get(8).map_err(storage_err)?,
                idempotency_key: row.get(9).map_err(storage_err)?,
                payload: row.get(10).map_err(storage_err)?,
                output: row.get(11).map_err(storage_err)?,
                error: row.get(12).map_err(storage_err)?,
                started_at: started_at.as_deref().map(parse_time).transpose()?,
                finished_at: finished_at.as_deref().map(parse_time).transpose()?,
            });
        }
        Ok(结果)
    }

    fn list_tasks(
        &self,
        person_id: &str,
        statuses: &[TaskStatus],
    ) -> Result<Vec<Task>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT task_id, person_id, task_type, status, input, current_step, error,
                        retry_count, created_at, started_at, finished_at, execution_options,
                        plan_approval
                 FROM tasks WHERE person_id = ?1 ORDER BY created_at",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([person_id]).map_err(storage_err)?;
        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let status: String = row.get(3).map_err(storage_err)?;
            let status = parse_status(&status)?;
            if !statuses.is_empty() && !statuses.contains(&status) {
                continue;
            }

            let created_at: String = row.get(8).map_err(storage_err)?;
            let started_at: Option<String> = row.get(9).map_err(storage_err)?;
            let finished_at: Option<String> = row.get(10).map_err(storage_err)?;
            let execution_options: Option<String> = row.get(11).map_err(storage_err)?;
            let plan_approval: Option<String> = row.get(12).map_err(storage_err)?;

            结果.push(Task {
                task_id: row.get(0).map_err(storage_err)?,
                person_id: row.get(1).map_err(storage_err)?,
                task_type: row.get(2).map_err(storage_err)?,
                status,
                input: row.get(4).map_err(storage_err)?,
                current_step: row.get(5).map_err(storage_err)?,
                error: row.get(6).map_err(storage_err)?,
                retry_count: row.get(7).map_err(storage_err)?,
                created_at: parse_time(&created_at)?,
                started_at: started_at.as_deref().map(parse_time).transpose()?,
                finished_at: finished_at.as_deref().map(parse_time).transpose()?,
                execution_options: execution_options
                    .as_deref()
                    .map(from_json::<TaskExecutionOptions>)
                    .transpose()?,
                plan_approval: plan_approval
                    .as_deref()
                    .map(from_json::<计划审批>)
                    .transpose()?,
            });
        }
        Ok(结果)
    }

    fn list_tasks_by_skill(
        &self,
        person_id: &str,
        skill_id: &str,
    ) -> Result<Vec<任务命中>, RepositoryError> {
        let mut 任务们 = self.list_tasks(person_id, &[])?;
        // 最近跑的任务排在前面：这是给人看的「它跑过哪些活儿」，
        // 翻到最底下看三个月前的记录没意义。
        任务们.reverse();
        let 上下文们 = self.上下文登记(person_id)?;

        let mut 结果 = Vec::new();
        for 任务 in 任务们 {
            let Some((技能版本, _)) = 上下文们.get(&任务.task_id) else {
                continue;
            };
            let Some(命中) = 技能版本.iter().find(|项| 项.skill_id == skill_id) else {
                continue;
            };
            结果.push(任务命中 {
                task: 任务,
                version: Some(命中.version.clone()),
                // 技能是被挑中的，没有「真的调过」这一说。
                executed: false,
            });
        }
        Ok(结果)
    }

    fn list_tasks_by_tool(
        &self,
        person_id: &str,
        tool_id: &str,
    ) -> Result<Vec<任务命中>, RepositoryError> {
        let mut 任务们 = self.list_tasks(person_id, &[])?;
        任务们.reverse();
        let 上下文们 = self.上下文登记(person_id)?;
        let 真调过 = self.调过该工具的任务(person_id, tool_id)?;

        let mut 结果 = Vec::new();
        for 任务 in 任务们 {
            let 登记版本 = 上下文们
                .get(&任务.task_id)
                .and_then(|(_, 工具版本)| 工具版本.iter().find(|项| 项.tool_id == tool_id))
                .map(|项| 项.version.clone());
            let executed = 真调过.contains(&任务.task_id);
            // 两个来源都没有，就不是它跑过的任务。
            if 登记版本.is_none() && !executed {
                continue;
            }
            结果.push(任务命中 {
                task: 任务,
                version: 登记版本,
                executed,
            });
        }
        Ok(结果)
    }
}

fn parse_step_status(text: &str) -> Result<StepStatus, RepositoryError> {
    text.parse::<StepStatus>()
        .map_err(|e| RepositoryError::InvalidData(e.to_string()))
}

fn parse_status(text: &str) -> Result<TaskStatus, RepositoryError> {
    text.parse::<TaskStatus>()
        .map_err(|e| RepositoryError::InvalidData(e.to_string()))
}
