use super::*;

impl Goal {
    pub async fn deadline(&mut self, pool: &SqlitePool, at: i64) -> Result<()> {
        if at <= now()
            || matches!(self.status.as_str(), "completed" | "cancelled")
            || self.spec.deadline.is_some_and(|d| at > d)
        {
            return Err(bad("只可为未结束目标设置未来截止时间或提前截止"));
        }
        let mut next = self.clone();
        next.spec.deadline = Some(at);
        next.save(pool, "deadline", json!({"deadline":at})).await?;
        *self = next;
        Ok(())
    }
}

/// Read-only proposals. Neither activate jobs nor change budgets.
pub async fn agenda(pool: &SqlitePool, person: &str) -> Result<Vec<Value>> {
    let jobs = list(pool, person).await?;
    let statuses: std::collections::HashMap<_, _> = jobs
        .iter()
        .map(|g| (g.id.as_str(), g.status.as_str()))
        .collect();
    let mut items = vec![];
    let stamp = now();
    for g in &jobs {
        if matches!(g.status.as_str(), "completed" | "cancelled" | "paused") {
            continue;
        }
        let due = g.spec.deadline.unwrap_or(i64::MAX);
        let parent = g.schedule.as_ref().and_then(|s| s.after.as_deref());
        let (priority, reason, command) = if due <= stamp {
            (0, "expired", "status")
        } else if parent.is_some_and(|p| statuses.get(p) == Some(&"cancelled")) {
            (1, "parent_cancelled", "status")
        } else if matches!(g.status.as_str(), "blocked" | "failed" | "waiting") {
            (2, "needs_review", "reflect")
        } else if due <= stamp + 86400 {
            (3, "due_soon", "status")
        } else if g.schedule.is_none() && matches!(g.status.as_str(), "pending" | "planned") {
            (4, "unassigned", "estimate")
        } else {
            continue;
        };
        items.push((priority,due,json!({"goal":g.id,"objective":g.spec.objective,"reason":reason,"deadline":g.spec.deadline,"parent":parent,"suggestion":format!("/work {command} {}",g.id)})));
    }
    items.sort_by_key(|(p, d, _)| (*p, *d));
    Ok(items.into_iter().take(50).map(|(_, _, v)| v).collect())
}
