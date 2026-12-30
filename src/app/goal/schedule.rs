use super::*;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Schedule {
    pub interval_seconds: i64,
    pub remaining: u32,
    pub next_due: i64,
}
impl Goal {
    pub async fn schedule(&mut self, pool: &SqlitePool, every: i64, runs: u32) -> Result<()> {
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
    let mut out = vec![];
    for mut g in list(pool, person).await? {
        let Some(s) = &g.schedule else { continue };
        if s.remaining == 0
            || s.next_due > now()
            || matches!(
                g.status.as_str(),
                "paused" | "blocked" | "cancelled" | "completed"
            )
        {
            continue;
        }
        let rev = g.revision;
        if g.status == "sleeping" {
            g.wake(pool).await?
        }
        g.drive(pool, root, true).await?;
        if g.revision != rev {
            out.push(json!({"id":g.id,"status":g.status,"reason":g.reason,"schedule":g.schedule}))
        }
    }
    Ok(out)
}
