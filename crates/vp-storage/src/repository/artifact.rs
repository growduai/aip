//! 产物与溯源仓储的 SQLite 实现。
//!
//! 产物和溯源一一对应：溯源表以 `artifact_id` 为主键并外键指向产物，
//! 产物删除时溯源随之消失，不会留下追不到出处的溯源记录。
//!
//! `claim_refs` 存 JSON 数组；`memory_selection` 与 `model_parameters`
//! 在领域层本身就是 JSON 文本，原样保存即可。

use rusqlite::Connection;
use vp_domain::artifact::{Artifact, KnowledgeClaimRef, Modality, Provenance};
use vp_domain::ports::{ArtifactRepository, RepositoryError};

use super::{format_time, from_json, parse_time, storage_err, to_json};

/// 基于 SQLite 的产物与溯源仓储。
pub struct SqliteArtifactRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteArtifactRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }
}

impl ArtifactRepository for SqliteArtifactRepository<'_> {
    fn save_artifact(&self, artifact: &Artifact) -> Result<(), RepositoryError> {
        // **产物不可静默覆盖**（`docs/kernel.md` §7.5）：同一个标识已经在库里、
        // 内容还不一样 —— 那不是同一件东西，是两件。两件得有各自的标识，
        // 这里要是放行了，旧产物的摘要就成了假的。
        //
        // **内容一样就放行**：同一件事登记两次不算错。位置可以变——
        // 重跑把旧版挪进版本目录时，挪的是同一件东西。
        if let Some(已有) = self.load_artifact(&artifact.artifact_id)? {
            if 已有.sha256 != artifact.sha256 {
                return Err(RepositoryError::产物冲突(format!(
                    "{}（库里的摘要是 {:?}，这次要写的是 {:?}）",
                    artifact.artifact_id, 已有.sha256, artifact.sha256
                )));
            }
            self.conn
                .execute(
                    "UPDATE artifacts SET
                        task_id            = ?2,
                        modality           = ?3,
                        title              = ?4,
                        path               = ?5,
                        size_bytes         = ?6,
                        mime_type          = ?7,
                        content_ir_id      = ?8,
                        source_step_id     = ?9,
                        parent_artifact_id = ?10,
                        version            = ?11,
                        updated_at         = ?12
                     WHERE artifact_id = ?1",
                    rusqlite::params![
                        artifact.artifact_id,
                        artifact.task_id,
                        artifact.modality.as_str(),
                        artifact.title,
                        artifact.path,
                        artifact.size_bytes,
                        artifact.mime_type,
                        artifact.content_ir_id,
                        artifact.source_step_id,
                        artifact.parent_artifact_id,
                        artifact.version,
                        format_time(artifact.updated_at),
                    ],
                )
                .map_err(storage_err)?;
            return Ok(());
        }

        self.conn
            .execute(
                "INSERT INTO artifacts
                    (artifact_id, person_id, task_id, modality, title, path, sha256,
                     size_bytes, mime_type, content_ir_id, created_at, updated_at,
                     source_step_id, parent_artifact_id, version)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                rusqlite::params![
                    artifact.artifact_id,
                    artifact.person_id,
                    artifact.task_id,
                    artifact.modality.as_str(),
                    artifact.title,
                    artifact.path,
                    artifact.sha256,
                    artifact.size_bytes,
                    artifact.mime_type,
                    artifact.content_ir_id,
                    format_time(artifact.created_at),
                    format_time(artifact.updated_at),
                    artifact.source_step_id,
                    artifact.parent_artifact_id,
                    artifact.version,
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_artifact(&self, artifact_id: &str) -> Result<Option<Artifact>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT artifact_id, person_id, task_id, modality, title, path, sha256,
                        size_bytes, mime_type, content_ir_id, created_at, updated_at,
                        source_step_id, parent_artifact_id, version
                 FROM artifacts WHERE artifact_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([artifact_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(read_artifact(row)?))
    }

    fn list_artifacts(
        &self,
        person_id: &str,
        task_id: Option<&str>,
    ) -> Result<Vec<Artifact>, RepositoryError> {
        // 任务筛选条件可变，用两套 SQL 而不是在 SQL 里拼条件：
        // 参数化查询要求占位符个数固定。
        let sql = match task_id {
            Some(_) => {
                "SELECT artifact_id, person_id, task_id, modality, title, path, sha256,
                        size_bytes, mime_type, content_ir_id, created_at, updated_at,
                        source_step_id, parent_artifact_id, version
                 FROM artifacts
                 WHERE person_id = ?1 AND task_id = ?2
                 ORDER BY created_at DESC, artifact_id"
            }
            None => {
                "SELECT artifact_id, person_id, task_id, modality, title, path, sha256,
                        size_bytes, mime_type, content_ir_id, created_at, updated_at,
                        source_step_id, parent_artifact_id, version
                 FROM artifacts
                 WHERE person_id = ?1
                 ORDER BY created_at DESC, artifact_id"
            }
        };

        let mut stmt = self.conn.prepare(sql).map_err(storage_err)?;
        let mut rows = match task_id {
            Some(task_id) => stmt.query([person_id, task_id]).map_err(storage_err)?,
            None => stmt.query([person_id]).map_err(storage_err)?,
        };

        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_artifact(row)?);
        }
        Ok(结果)
    }

    fn save_provenance(&self, provenance: &Provenance) -> Result<(), RepositoryError> {
        self.conn
            .execute(
                "INSERT INTO provenance
                    (artifact_id, persona_release_id, knowledge_snapshot_id, memory_selection,
                     skill_version_id, prompt_template_version, provider_id, model_id,
                     model_version, model_parameters, claim_refs, evaluation_id, created_at,
                     identity_contract_version, engine_id, engine_version)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
                 ON CONFLICT(artifact_id) DO UPDATE SET
                    persona_release_id         = excluded.persona_release_id,
                    knowledge_snapshot_id      = excluded.knowledge_snapshot_id,
                    memory_selection           = excluded.memory_selection,
                    skill_version_id           = excluded.skill_version_id,
                    prompt_template_version    = excluded.prompt_template_version,
                    provider_id                = excluded.provider_id,
                    model_id                   = excluded.model_id,
                    model_version              = excluded.model_version,
                    model_parameters           = excluded.model_parameters,
                    claim_refs                 = excluded.claim_refs,
                    evaluation_id              = excluded.evaluation_id,
                    identity_contract_version  = excluded.identity_contract_version,
                    engine_id                  = excluded.engine_id,
                    engine_version             = excluded.engine_version",
                rusqlite::params![
                    provenance.artifact_id,
                    provenance.persona_release_id,
                    provenance.knowledge_snapshot_id,
                    provenance.memory_selection,
                    provenance.skill_version_id,
                    provenance.prompt_template_version,
                    provenance.provider_id,
                    provenance.model_id,
                    provenance.model_version,
                    provenance.model_parameters,
                    to_json(&provenance.claim_refs)?,
                    provenance.evaluation_id,
                    format_time(provenance.created_at),
                    provenance.identity_contract_version,
                    provenance.engine_id,
                    provenance.engine_version,
                ],
            )
            .map_err(storage_err)?;
        Ok(())
    }

    fn load_provenance(&self, artifact_id: &str) -> Result<Option<Provenance>, RepositoryError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT artifact_id, persona_release_id, knowledge_snapshot_id, memory_selection,
                        skill_version_id, prompt_template_version, provider_id, model_id,
                        model_version, model_parameters, claim_refs, evaluation_id, created_at,
                        identity_contract_version, engine_id, engine_version
                 FROM provenance WHERE artifact_id = ?1",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([artifact_id]).map_err(storage_err)?;
        let Some(row) = rows.next().map_err(storage_err)? else {
            return Ok(None);
        };

        Ok(Some(read_provenance(row)?))
    }

    fn list_provenance(&self, person_id: &str) -> Result<Vec<Provenance>, RepositoryError> {
        // 溯源表本身没有 person_id，要靠产物表把「这个数字人的产物」筛出来。
        let mut stmt = self
            .conn
            .prepare(
                "SELECT p.artifact_id, p.persona_release_id, p.knowledge_snapshot_id,
                        p.memory_selection, p.skill_version_id, p.prompt_template_version,
                        p.provider_id, p.model_id, p.model_version, p.model_parameters,
                        p.claim_refs, p.evaluation_id, p.created_at, p.identity_contract_version,
                        p.engine_id, p.engine_version
                 FROM provenance p
                 JOIN artifacts a ON a.artifact_id = p.artifact_id
                 WHERE a.person_id = ?1
                 ORDER BY p.created_at DESC, p.artifact_id",
            )
            .map_err(storage_err)?;

        let mut rows = stmt.query([person_id]).map_err(storage_err)?;
        let mut 结果 = Vec::new();
        while let Some(row) = rows.next().map_err(storage_err)? {
            结果.push(read_provenance(row)?);
        }
        Ok(结果)
    }
}

/// 从一行结果读出产物。
fn read_artifact(row: &rusqlite::Row<'_>) -> Result<Artifact, RepositoryError> {
    let modality: String = row.get(3).map_err(storage_err)?;
    let created_at: String = row.get(10).map_err(storage_err)?;
    let updated_at: String = row.get(11).map_err(storage_err)?;

    Ok(Artifact {
        artifact_id: row.get(0).map_err(storage_err)?,
        person_id: row.get(1).map_err(storage_err)?,
        task_id: row.get(2).map_err(storage_err)?,
        modality: Modality::parse(&modality).map_err(|e| RepositoryError::InvalidData(e.to_string()))?,
        title: row.get(4).map_err(storage_err)?,
        path: row.get(5).map_err(storage_err)?,
        sha256: row.get(6).map_err(storage_err)?,
        size_bytes: row.get(7).map_err(storage_err)?,
        mime_type: row.get(8).map_err(storage_err)?,
        content_ir_id: row.get(9).map_err(storage_err)?,
        created_at: parse_time(&created_at)?,
        updated_at: parse_time(&updated_at)?,
        // 新列加在末尾（第 13、14 列，索引 12、13）：前 12 个列号不动，
        // 插在中间的话每个 row.get 的索引都得跟着挪，漏一个就读到别的列。
        source_step_id: row.get(12).map_err(storage_err)?,
        parent_artifact_id: row.get(13).map_err(storage_err)?,
        // 版本号也是末尾那一列（索引 14）：第几版 = 产出它的那次尝试。
        version: row.get(14).map_err(storage_err)?,
    })
}

/// 从一行结果读出溯源。
fn read_provenance(row: &rusqlite::Row<'_>) -> Result<Provenance, RepositoryError> {
    let claim_refs: Option<String> = row.get(10).map_err(storage_err)?;
    let created_at: String = row.get(12).map_err(storage_err)?;

    Ok(Provenance {
        artifact_id: row.get(0).map_err(storage_err)?,
        persona_release_id: row.get(1).map_err(storage_err)?,
        knowledge_snapshot_id: row.get(2).map_err(storage_err)?,
        memory_selection: row.get(3).map_err(storage_err)?,
        skill_version_id: row.get(4).map_err(storage_err)?,
        prompt_template_version: row.get(5).map_err(storage_err)?,
        provider_id: row.get(6).map_err(storage_err)?,
        model_id: row.get(7).map_err(storage_err)?,
        model_version: row.get(8).map_err(storage_err)?,
        model_parameters: row.get(9).map_err(storage_err)?,
        claim_refs: match claim_refs {
            Some(text) => from_json::<Vec<KnowledgeClaimRef>>(&text)?,
            None => Vec::new(),
        },
        evaluation_id: row.get(11).map_err(storage_err)?,
        // 新列加在末尾（第 14 列，索引 13）：前 13 个列号不动，
        // 插在中间的话每个 row.get 的索引都得跟着挪，漏一个就读到别的列。
        identity_contract_version: row.get(13).map_err(storage_err)?,
        // 引擎两列同样加在末尾（索引 14、15）。
        engine_id: row.get(14).map_err(storage_err)?,
        engine_version: row.get(15).map_err(storage_err)?,
        created_at: parse_time(&created_at)?,
    })
}
