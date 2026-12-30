use super::*;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Schedule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    pub interval_seconds: i64,
    pub remaining: u32,
    pub next_due: i64,
}
impl Goal {
    pub async fn schedule(&mut self, pool: &SqlitePool, every: i64, runs: u32) -> Result<()> {
        self.configure(pool, every, runs, None).await
    }
    pub async fn after(&mut self, pool: &SqlitePool, upstream: &str) -> Result<()> {
        let mut id = Some(upstream.to_owned());
        let mut visited = std::collections::HashSet::from([self.id.clone()]);
        while let Some(key) = id {
            if !visited.insert(key.clone()) || visited.len() > 64 {
                return Err(bad("触发链重复或过长"));
            }
            let parent = load(pool, &self.person_id, &key).await?;
            if parent.status == "cancelled" {
                return Err(bad("前置目标已取消"));
            }
            id = parent.schedule.and_then(|s| s.after);
        }
        self.configure(pool, 1, 1, Some(upstream.into())).await
    }
    async fn configure(
        &mut self,
        pool: &SqlitePool,
        every: i64,
        runs: u32,
        after: Option<String>,
    ) -> Result<()> {
        if self.schedule.is_some()
            || !matches!(self.status.as_str(), "pending" | "planned")
            || self.actions != 0
            || !(1..=31536000).contains(&every)
            || !(1..=365).contains(&runs)
        {
            return Err(bad(
                "仅新目标可调度，间隔 1 至 31536000 秒，执行 1 至 365 轮",
            ));
        }
        self.schedule = Some(Schedule {
            after,
            interval_seconds: every,
            remaining: runs,
            next_due: now(),
        });
        self.save(pool, "scheduled", json!(&self.schedule)).await
    }
    pub(super) fn finish_round(&mut self) {
        if let Some(s) = &mut self.schedule {
            s.remaining -= 1;
            if s.remaining > 0 {
                s.next_due = now() + s.interval_seconds;
                self.status = "sleeping".into();
            }
        }
    }
    async fn wake(&mut self, pool: &SqlitePool) -> Result<()> {
        self.plan.clear();
        self.evidence.clear();
        self.failed.clear();
        self.retries = 0;
        self.actions = 0;
        self.cursor = 0;
        self.status = "pending".into();
        self.save(pool, "round_started", json!(&self.schedule))
            .await
    }
}
/// Caller holds the workspace writer lock for one pass only.
pub async fn tick(pool: &SqlitePool, root: &Path, person: &str) -> Result<Vec<Value>> {
    poll(pool, root, person, i64::MAX).await
}
pub async fn health(pool: &SqlitePool, person: &str) -> Result<Value> {
    let pid = person::resolve(pool, person).await?.person_id;
    let v: Option<(i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT last_poll,polls,advanced,errors FROM worker_progress WHERE person_id=?",
    )
    .bind(&pid)
    .fetch_optional(pool)
    .await?;
    let (last, polls, advanced, errors) = v.unwrap_or_default();
    Ok(json!({"person_id":pid,"last_poll":last,"polls":polls,"advanced":advanced,"errors":errors}))
}
pub async fn poll(pool: &SqlitePool, root: &Path, person: &str, limit: i64) -> Result<Vec<Value>> {
    if limit < 1 {
        return Err(bad("轮询额度必须为正数"));
    }
    let pid = person::resolve(pool, person).await?.person_id;
    person::ensure_active(pool, &pid).await?;
    let mut cursor: String =
        sqlx::query_scalar("SELECT cursor FROM worker_progress WHERE person_id=?")
            .bind(&pid)
            .fetch_optional(pool)
            .await?
            .unwrap_or_default();
    let rows:Vec<(String,String)>=sqlx::query_as("SELECT id,body FROM work_goals WHERE person_id=? AND json_extract(body,'$.schedule.remaining')>0 AND json_extract(body,'$.schedule.next_due')<=? AND json_extract(body,'$.status') NOT IN ('paused','cancelled','completed') AND (json_extract(body,'$.status')!='blocked' OR json_extract(body,'$.awaiting_install')=1) AND (json_extract(body,'$.status')!='failed' OR (json_extract(body,'$.retries')<json_extract(body,'$.spec.max_retries') AND json_extract(body,'$.actions')<json_extract(body,'$.spec.max_actions'))) AND (json_extract(body,'$.schedule.after') IS NULL OR EXISTS (SELECT 1 FROM work_goals parent WHERE parent.person_id=work_goals.person_id AND parent.id=json_extract(work_goals.body,'$.schedule.after') AND json_extract(parent.body,'$.status')='completed')) ORDER BY (id<=?),id LIMIT ?").bind(&pid).bind(now()).bind(&cursor).bind(limit).fetch_all(pool).await?;
    let mut out = vec![];
    let mut errors = 0i64;
    for (id, body) in rows {
        cursor = id.clone();
        let result: Result<Option<Value>> = async {
            let mut g: Goal = serde_json::from_str(&body)?;
            if g.id != id || g.person_id != pid {
                return Err(bad("目标归属不一致"));
            }
            let rev = g.revision;
            if g.status == "blocked" {
                if !g.awaiting_install
                    || g.task_id.is_some()
                    || g.spec.deadline.is_some_and(|t| t <= now())
                {
                    return Ok(None);
                }
                // A newly authorized alternative can satisfy the same target.
                // Planning rechecks grants, cooldowns and provider restrictions.
                match g.plan(pool).await {
                    Ok(()) => {}
                    Err(AipError::ConfigMissing(_)) => return Ok(None),
                    Err(e) => return Err(e),
                }
            }
            if g.status == "sleeping" {
                g.wake(pool).await?
            }
            g.drive(pool, root, true).await?;
            Ok((g.revision != rev).then(
                || json!({"id":g.id,"status":g.status,"reason":g.reason,"schedule":g.schedule}),
            ))
        }
        .await;
        match result {
            Ok(Some(v)) => out.push(v),
            Ok(None) => {}
            Err(e) => {
                errors += 1;
                out.push(json!({"id":id,"error":e.to_string()}))
            }
        }
    }
    sqlx::query("INSERT INTO worker_progress VALUES(?,?,?,1,?,?) ON CONFLICT(person_id) DO UPDATE SET cursor=excluded.cursor,last_poll=excluded.last_poll,polls=polls+1,advanced=advanced+excluded.advanced,errors=errors+excluded.errors").bind(pid).bind(cursor).bind(now()).bind(out.len() as i64-errors).bind(errors).execute(pool).await?;
    Ok(out)
}
