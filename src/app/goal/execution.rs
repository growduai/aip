use super::*;
use crate::app::{capability, file_task, task};

impl Goal {
    async fn check_trigger(&self, pool: &SqlitePool) -> Result<()> {
        if let Some(parent) = self.schedule.as_ref().and_then(|s| s.after.as_deref()) {
            if load(pool, &self.person_id, parent).await?.status != "completed" {
                return Err(bad("前置目标尚未完成"));
            }
        }
        Ok(())
    }
    pub async fn step(&mut self, pool: &SqlitePool, root: &Path) -> Result<()> {
        if matches!(
            self.status.as_str(),
            "sleeping" | "paused" | "completed" | "cancelled" | "blocked" | "failed"
        ) {
            return Err(bad("请先确认目标状态"));
        }
        person::ensure_active(pool, &self.person_id).await?;
        if self.spec.deadline.is_some_and(|d| d <= now()) {
            return Err(bad("已到截止时间"));
        }
        self.check_trigger(pool).await?;
        if self.task_id.is_none() && self.cursor < self.plan.len() {
            let next = &self.plan[self.cursor];
            let available = capability::usable(pool, Some(&self.person_id))
                .await?
                .into_iter()
                .find(|c| c.manifest.id == next.provider);
            if available.is_none()
                || capability::cooling_down(pool, &self.person_id, &next.provider, &next.operation)
                    .await?
            {
                let prev = next.clone();
                self.plan.truncate(self.cursor);
                self.status = "pending".into();
                self.save(pool, "route_unavailable", json!({"action":prev}))
                    .await?;
            }
        }
        if self.plan.len() == self.cursor {
            self.plan(pool).await?;
        }
        let a = self
            .plan
            .get(self.cursor)
            .ok_or_else(|| bad("计划没有待执行行动"))?
            .clone();
        let cap = capability::usable(pool, Some(&self.person_id))
            .await?
            .into_iter()
            .find(|c| c.manifest.id == a.provider)
            .ok_or_else(|| bad("原提供者不可用，需重新规划"))?;
        if capability::manifest_sha256(&cap)? != a.manifest {
            return Err(bad("能力已变化，请重新规划"));
        }
        if self.task_id.is_none() {
            if self.actions >= self.spec.max_actions {
                return Err(bad("行动预算已用尽"));
            }
            let (path, hash) = self.action_input(&a)?;
            let input_hash = hash.to_owned();
            let input = Path::new(path);
            if capability::digest_file(input)? != hash {
                return Err(bad("输入已变化，拒绝继续"));
            }
            let ext = input.extension().and_then(|x| x.to_str()).unwrap_or("txt");
            let files = [(format!("in/document.{ext}"), input, a.input.as_str())];
            let mut options = if a.final_step {
                self.spec.targets[a.target]
                    .options
                    .clone()
                    .unwrap_or(json!({}))
            } else {
                json!({})
            };
            options["title"] = json!(self.spec.objective);
            let (tid, tx) = crate::app::work_thread::scope(
                crate::app::work_thread::Origin::Goal(self.id.clone()),
                file_task::prepare(
                    pool,
                    root,
                    &self.person_id,
                    &a.provider,
                    &a.operation,
                    options,
                    &files,
                    false,
                ),
            )
            .await?;
            self.task_id = Some(tid.clone());
            self.actions += 1;
            self.status = "running".into();
            self.save_in(
                tx,
                "dispatched",
                json!({"task":tid,"action":a,"input_sha256":input_hash}),
            )
            .await?;
        }
        let tid = self.task_id.clone().unwrap();
        let info = task::show(pool, &tid).await?;
        if info.person_id != self.person_id {
            return Err(bad("任务人物不匹配"));
        }
        let info_state = info.state.clone();
        let state = if matches!(info.state.as_str(), "Planned" | "Running") {
            task::run(pool, root, &tid).await?
        } else {
            info.state
        };
        if self.status == "waiting" && info_state == state {
            return Ok(());
        }
        self.status = match state.as_str() {
            "Completed" => "verifying",
            "Failed" => "failed",
            "Cancelled" => "cancelled",
            _ => "waiting",
        }
        .into();
        self.reason = task::show(pool, &tid).await?.stop_reason;
        self.save(
            pool,
            "observed",
            json!({"task":tid,"state":state,"reason":self.reason}),
        )
        .await
    }
}

impl Goal {
    async fn recover(&mut self, pool: &SqlitePool) -> Result<()> {
        if !aip_autonomy::retry_allowed(self.actions, self.retries, &self.spec) {
            return Ok(());
        }
        let a = &self.plan[self.cursor];
        let key = format!("{}:{}", a.provider, a.operation);
        self.failed.push(key.clone());
        self.retries += 1;
        let task = self.task_id.take();
        self.plan.truncate(self.cursor);
        self.status = "pending".into();
        self.save(
            pool,
            "replan",
            json!({"excluded":key,"task":task,"reason":self.reason}),
        )
        .await
    }
    pub async fn run(&mut self, pool: &SqlitePool, root: &Path) -> Result<()> {
        self.drive(pool, root, false).await
    }
    pub(super) async fn drive(
        &mut self,
        pool: &SqlitePool,
        root: &Path,
        single: bool,
    ) -> Result<()> {
        self.check_trigger(pool).await?;
        let before = self.actions;
        loop {
            if single && self.actions > before && self.status != "verifying" {
                return Ok(());
            }
            let result = match self.status.as_str() {
                "failed" => {
                    self.recover(pool).await?;
                    if self.status == "failed" {
                        return Ok(());
                    }
                    continue;
                }
                "verifying" => {
                    self.verify(pool, root).await?;
                    continue;
                }
                "pending" | "planned" | "running" | "waiting" => self.step(pool, root).await,
                _ => return Ok(()),
            };
            if let Err(e) = result {
                // Never overwrite a newer revision or dispatch a replacement for an uncertain task.
                let mut saved = load(pool, &self.person_id, &self.id).await?;
                if saved.revision != self.revision {
                    return Err(e);
                }
                saved.awaiting_install = matches!(e, AipError::ConfigMissing(_))
                    && saved.task_id.is_none()
                    && saved.schedule.is_some();
                saved.status = "blocked".into();
                saved.reason = Some(e.to_string());
                saved
                    .save(pool, "blocked", json!({"reason":saved.reason}))
                    .await?;
                if matches!(e, AipError::ConfigMissing(_))
                    && saved.task_id.is_none()
                    && saved.status == "blocked"
                {
                    saved.propose(pool, root).await?;
                }
                *self = saved;
                return Ok(());
            }
            if self.status == "waiting" {
                return Ok(());
            }
        }
    }
}

impl Goal {
    pub(super) fn action_input(&self, a: &Action) -> Result<(&str, &str)> {
        let prior = if self.cursor > 0 && self.plan[self.cursor - 1].target == a.target {
            self.evidence.last()
        } else if let Some(index) = self.spec.targets[a.target].input_from {
            let verified = |j: usize| {
                self.evidence
                    .iter()
                    .find(|item| item["deliverable"] == true && item["target"] == j)
            };
            let primary = verified(index).ok_or_else(|| bad("主输入未验收"))?;
            if let Some(f) = &self.spec.targets[a.target].fallback {
                if primary["bytes"]
                    .as_u64()
                    .ok_or_else(|| bad("缺少上游大小"))?
                    < f.below_bytes
                {
                    verified(f.from)
                } else {
                    Some(primary)
                }
            } else {
                Some(primary)
            }
        } else {
            return Ok((&self.source, &self.sha256));
        }
        .ok_or_else(|| bad("上游未验收"))?;
        Ok((
            prior["path"].as_str().ok_or_else(|| bad("缺少上游文件"))?,
            prior["sha256"]
                .as_str()
                .ok_or_else(|| bad("缺少上游摘要"))?,
        ))
    }
}
