//! 任务仓储的 SQLite 实现。
//!
//! 任务与执行上下文一一对应；上下文独立成表，便于按「历史任务用了哪个
//! 知识快照」检索。

use rusqlite::Connection;
use vp_domain::ports::{RepositoryError, TaskRepository};
use vp_domain::task::{
    MemorySelection, SkillVersionRef, StepStatus, Task, TaskContextSnapshot, TaskExecutionOptions,
    TaskStatus, TaskStep, ToolVersionRef,
};

use super::{format_time, from_json, parse_time, storage_err, to_json};

/// 基于 SQLite 的任务仓储。
pub struct SqliteTaskRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteTaskRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl TaskRepository for SqliteTaskRepository<'_> {
    fn save_task(&self, task: &Task) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO tasks
                    (task_id, person_id, task_type, status, input, current_step, error,
                     retry_count, created_at, started_at, finished_at, execution_options)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(task_id) DO UPDATE SET
                    status       = excluded.status,
                    input        = excluded.input,
                    current_step = excluded.current_step,
                    error        = excluded.error,
                    retry_count  = excluded.retry_count,
                    started_at   = excluded.started_at,
                    finished_at  = excluded.finished_at,
                    execution_options = excluded.execution_options",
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
                        retry_count, created_at, started_at, finished_at, execution_options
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

    fn save_context(&self, snapshot: &TaskContextSnapshot) -> Result<(), RepositoryError> {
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
                     content_ir_id, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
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
                    content_ir_id           = excluded.content_ir_id",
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
                        content_ir_id, created_at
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
        let created_at: String = row.get(13).map_err(storage_err)?;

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
            created_at: parse_time(&created_at)?,
        }))
    }

    fn save_step(&self, step: &TaskStep) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO task_steps
                    (step_id, task_id, seq, name, status, tool, input_template,
                     idempotency_key, payload, output, error, started_at, finished_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
                 ON CONFLICT(step_id) DO UPDATE SET
                    status          = excluded.status,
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
                    step.name,
                    step.status.as_str(),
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
                "SELECT step_id, task_id, seq, name, status, tool, input_template,
                        idempotency_key, payload, output, error, started_at, finished_at
                 FROM task_steps WHERE task_id = ?1 ORDER BY seq",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([task_id]).map_err(storage_err)?;
        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            let status: String = row.get(4).map_err(storage_err)?;
            let started_at: Option<String> = row.get(11).map_err(storage_err)?;
            let finished_at: Option<String> = row.get(12).map_err(storage_err)?;

            结果.push(TaskStep {
                step_id: row.get(0).map_err(storage_err)?,
                task_id: row.get(1).map_err(storage_err)?,
                seq: row.get(2).map_err(storage_err)?,
                name: row.get(3).map_err(storage_err)?,
                status: parse_step_status(&status)?,
                tool: row.get(5).map_err(storage_err)?,
                input_template: row.get(6).map_err(storage_err)?,
                idempotency_key: row.get(7).map_err(storage_err)?,
                payload: row.get(8).map_err(storage_err)?,
                output: row.get(9).map_err(storage_err)?,
                error: row.get(10).map_err(storage_err)?,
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
                        retry_count, created_at, started_at, finished_at, execution_options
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
