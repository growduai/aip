//! Durable, person-scoped objectives. Revisions prevent competing writers from replaying actions.
use super::person;
use crate::{
    error::{AipError, Result},
    ids,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::path::Path;

pub use aip_domain::records::Spec;
pub use aip_domain::records::Target;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Goal {
    pub id: String,
    pub person_id: String,
    pub spec: Spec,
    pub status: String,
    pub revision: i64,
    pub source: String,
    pub sha256: String,
    pub actions: usize,
    pub retries: usize,
    #[serde(default)]
    suspended: Option<String>,
    pub reason: Option<String>,
    pub plan: Vec<Action>,
    pub cursor: usize,
    pub task_id: Option<String>,
    pub evidence: Vec<Value>,
    #[serde(default)]
    pub schedule: Option<Schedule>,
    #[serde(default)]
    awaiting_install: bool,
    #[serde(default)]
    pub candidates: Vec<Value>,
    #[serde(default)]
    feedback: Option<bool>,
    pub failed: Vec<String>,
}
pub use aip_domain::records::Action;

fn bad(msg: &str) -> AipError {
    AipError::Usage(msg.into())
}
fn now() -> i64 {
    time::OffsetDateTime::now_utc().unix_timestamp()
}
pub async fn create(pool: &SqlitePool, person: &str, spec: Spec, source: &Path) -> Result<Goal> {
    let pid = person::resolve(pool, person).await?.person_id;
    person::ensure_active(pool, &pid).await?;
    if spec.objective.trim().is_empty()
        || spec.objective.len() > 4096
        || invalid_dependencies(&spec.targets)
        || !(1..=16).contains(&spec.targets.len())
        || !(1..=100).contains(&spec.max_actions)
        || spec.max_retries > 10
        || spec.deadline.is_some_and(|t| t <= now())
        || spec
            .targets
            .iter()
            .any(|t| t.kind.trim().is_empty() || t.options.as_ref().is_some_and(|o| !o.is_object()))
    {
        return Err(bad("目标、交付条件或预算无效"));
    }
    if !source.is_file() || source.metadata()?.len() > 8 * 1024 * 1024 {
        return Err(bad("来源须为 8 MiB 内的普通文件"));
    }
    let path = source.canonicalize()?;
    let mut goal = Goal {
        id: ids::new_id(),
        person_id: pid,
        status: "pending".into(),
        revision: 0,
        spec,
        source: path.to_string_lossy().to_string(),
        sha256: super::capability::digest_file(&path)?,
        actions: 0,
        retries: 0,
        suspended: None,
        reason: None,
        plan: vec![],
        cursor: 0,
        task_id: None,
        evidence: vec![],
        schedule: None,
        awaiting_install: false,
        candidates: vec![],
        feedback: None,
        failed: vec![],
    };
    goal.save(pool, "created", json!({})).await?;
    Ok(goal)
}
pub async fn load(pool: &SqlitePool, person: &str, id: &str) -> Result<Goal> {
    let pid = person::resolve(pool, person).await?.person_id;
    let body: String = sqlx::query_scalar("SELECT body FROM work_goals WHERE id=? AND person_id=?")
        .bind(id)
        .bind(pid)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| bad("人物没有该目标"))?;
    Ok(serde_json::from_str(&body)?)
}
pub async fn list(pool: &SqlitePool, person: &str) -> Result<Vec<Goal>> {
    let pid = person::resolve(pool, person).await?.person_id;
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT body FROM work_goals WHERE person_id=? ORDER BY updated_at DESC",
    )
    .bind(pid)
    .fetch_all(pool)
    .await?;
    rows.iter().map(|s| Ok(serde_json::from_str(s)?)).collect()
}
impl Goal {
    async fn save(&mut self, pool: &SqlitePool, event: &str, detail: Value) -> Result<()> {
        self.save_in(super::unit::Unit::plain(pool.begin().await?), event, detail)
            .await
    }
    async fn save_in(
        &mut self,
        mut unit: super::unit::Unit,
        event: &str,
        detail: Value,
    ) -> Result<()> {
        let tx = &mut unit.tx;
        let revision = self.revision;
        let next = revision + 1;
        let stamp = ids::now_iso();
        let mut body = serde_json::to_value(&*self)?;
        body["revision"] = json!(next);
        let body = body.to_string();
        let n = if revision == 0 {
            sqlx::query("INSERT INTO work_goals VALUES(?,?,?,?,?)")
                .bind(&self.id)
                .bind(&self.person_id)
                .bind(next)
                .bind(body)
                .bind(&stamp)
                .execute(&mut **tx)
                .await?
        } else {
            sqlx::query("UPDATE work_goals SET revision=?,body=?,updated_at=? WHERE id=? AND person_id=? AND revision=?").bind(next).bind(body).bind(&stamp).bind(&self.id).bind(&self.person_id).bind(revision).execute(&mut **tx).await?
        };
        if n.rows_affected() != 1 {
            return Err(AipError::Conflict("目标已更新，请重新读取".into()));
        }
        if revision == 0 {
            super::work_thread::attach(
                tx,
                &self.person_id,
                None,
                Some(&self.id),
                &self.spec.objective,
            )
            .await?;
        }
        sqlx::query("INSERT INTO goal_events VALUES(?,?,?,?,?)")
            .bind(&self.id)
            .bind(next)
            .bind(event)
            .bind(json!({"status":self.status,"detail":detail}).to_string())
            .bind(stamp)
            .execute(&mut **tx)
            .await?;
        unit.commit().await?;
        self.revision = next;
        Ok(())
    }
    pub async fn control(&mut self, pool: &SqlitePool, action: &str) -> Result<()> {
        self.status = match (action, self.status.as_str()) {
            (_, "completed" | "cancelled") => return Err(bad("目标已结束")),
            ("cancel", _) => "cancelled",
            ("pause", "paused") => return Err(bad("已经暂停")),
            ("pause", _) => {
                self.suspended = Some(self.status.clone());
                "paused"
            }
            ("resume", "paused") => {
                self.status = self.suspended.take().unwrap_or_else(|| "pending".into());
                return self.save(pool, action, json!({})).await;
            }
            ("resume", "blocked") => {
                self.reason = None;
                if self.task_id.is_none() {
                    self.plan.truncate(self.cursor);
                    "pending"
                } else {
                    "running"
                }
            }
            _ => return Err(bad("目标当前状态不允许此操作")),
        }
        .into();
        self.save(pool, action, json!({})).await
    }
    pub async fn events(&self, pool: &SqlitePool) -> Result<Vec<Value>> {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT event,body,created_at FROM goal_events WHERE goal_id=? ORDER BY revision",
        )
        .bind(&self.id)
        .fetch_all(pool)
        .await?;
        rows.into_iter()
            .map(|(event, body, at)| {
                Ok(json!({"event":event,"at":at,"data":serde_json::from_str::<Value>(&body)?}))
            })
            .collect()
    }
}

mod planner;

mod execution;

mod verify;

pub use aip_domain::records::Experience;
pub async fn experience(pool: &SqlitePool, person: &str) -> Result<Vec<Experience>> {
    let pid = person::resolve(pool, person).await?.person_id;
    let rows:Vec<(String,String,String,i64,i64)>=sqlx::query_as(
 "SELECT json_extract(e.body,'$.detail.provider'),json_extract(e.body,'$.detail.operation'),
 json_extract(e.body,'$.detail.manifest'),sum(e.event='verified'),sum(e.event='rejected')
 FROM goal_events e JOIN work_goals g ON g.id=e.goal_id
 WHERE g.person_id=? AND e.event IN ('verified','rejected') AND json_extract(e.body,'$.detail.manifest') IS NOT NULL
 GROUP BY 1,2,3").bind(pid).fetch_all(pool).await?;
    Ok(rows
        .into_iter()
        .map(
            |(provider, operation, manifest, verified, rejected)| Experience {
                provider,
                operation,
                manifest,
                verified,
                rejected,
            },
        )
        .collect())
}

mod extension;

mod schedule;
pub use schedule::{health, poll, tick, Schedule};

/// Transfer successful procedures, never previous inputs or freeform conclusions.
pub async fn lessons(pool: &SqlitePool, person: &str) -> Result<Vec<Value>> {
    let pid = person::resolve(pool, person).await?.person_id;
    let rows:Vec<String>=sqlx::query_scalar("SELECT body FROM work_goals WHERE person_id=? AND json_extract(body,'$.status')='completed' ORDER BY updated_at DESC,id DESC LIMIT 100").bind(pid).fetch_all(pool).await?;
    #[derive(Default)]
    struct Procedure {
        item: Value,
        score: i32,
        count: usize,
        rated: usize,
        clean: usize,
    }
    impl Procedure {
        fn quality(&self) -> usize {
            let positive = (self.rated as i32 + self.score) as usize / 2;
            100 * (1 + self.clean + positive) / (2 + self.count + self.rated)
        }
    }
    let mut lessons: Vec<Procedure> = vec![];
    for row in rows {
        let g: Goal = serde_json::from_str(&row)?;
        let ops: Vec<_> = g
            .evidence
            .iter()
            .filter(|e| e["deliverable"] == true)
            .map(|e| e["operation"].clone())
            .collect();
        if ops.len() != g.spec.targets.len() {
            continue;
        }
        let dependencies: Vec<_> = g.spec.targets.iter().map(|t| t.input_from).collect();
        let fallbacks: Vec<_> = g.spec.targets.iter().map(|t| &t.fallback).collect();
        let key = json!({"operations":ops,"input_from":dependencies,"fallback":fallbacks});
        let vote = match g.feedback {
            Some(true) => 1,
            Some(false) => -1,
            None => 0,
        };
        let pos = lessons.iter().position(|p| {
            ["operations", "input_from", "fallback"]
                .iter()
                .all(|k| p.item[*k] == key[*k])
        });
        let index = pos.unwrap_or_else(|| {
            let mut item = key;
            item["source_goal"] = json!(g.id);
            item["retries"] = json!(g.retries);
            lessons.push(Procedure {
                item,
                ..Default::default()
            });
            lessons.len() - 1
        });
        let p = &mut lessons[index];
        p.score += vote;
        p.count += 1;
        p.clean += usize::from(g.retries == 0);
        p.rated += usize::from(g.feedback.is_some());
    }
    lessons.retain(|p| p.score >= 0);
    lessons.sort_by_key(|p| std::cmp::Reverse((p.quality(), p.score, p.count)));
    Ok(lessons
        .into_iter()
        .take(5)
        .map(|mut p| {
            p.item["quality"] = json!(p.quality());
            p.item["rated"] = json!(p.rated);
            p.item["first_pass"] = json!(p.clean);
            p.item["feedback_score"] = json!(p.score);
            p.item["verified_goals"] = json!(p.count);
            p.item
        })
        .collect())
}

impl Goal {
    pub async fn feedback(&mut self, pool: &SqlitePool, useful: bool) -> Result<()> {
        if self.status != "completed" {
            return Err(bad("仅已完成目标可评价"));
        }
        if self.feedback != Some(useful) {
            let mut next = self.clone();
            next.feedback = Some(useful);
            next.save(pool, "feedback", json!({"useful":useful}))
                .await?;
            *self = next;
        }
        Ok(())
    }
}
mod agenda;
pub use agenda::agenda;

pub(super) fn invalid_dependencies(targets: &[Target]) -> bool {
    targets.iter().enumerate().any(|(i, t)| {
        t.input_from.is_some_and(|j| j >= i)
            || t.fallback.as_ref().is_some_and(|f| {
                f.from >= i
                    || f.below_bytes == 0
                    || t.input_from
                        .is_none_or(|j| j == f.from || targets[j].kind != targets[f.from].kind)
            })
    })
}
