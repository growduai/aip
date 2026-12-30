use super::*;
use crate::app::{capability, file_task, task};

impl Goal {
    pub async fn step(&mut self, pool: &SqlitePool, root: &Path) -> Result<()> {
        if matches!(
            self.status.as_str(),
            "paused" | "completed" | "cancelled" | "blocked"
        ) {
            return Err(bad("请先确认目标状态"));
        }
        if self.plan.is_empty() {
            self.plan(pool).await?;
        }
        person::ensure_active(pool, &self.person_id).await?;
        if self.spec.deadline.is_some_and(|d| d <= now()) {
            return Err(bad("已到截止时间"));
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
            let (path, hash) = if self.cursor > 0 && self.plan[self.cursor - 1].target == a.target {
                let prior = self.evidence.last().ok_or_else(|| bad("上游未验收"))?;
                (
                    prior["path"].as_str().ok_or_else(|| bad("缺少上游文件"))?,
                    prior["sha256"]
                        .as_str()
                        .ok_or_else(|| bad("缺少上游摘要"))?,
                )
            } else {
                (self.source.as_str(), self.sha256.as_str())
            };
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
            let tid = file_task::prepare(
                pool,
                root,
                &self.person_id,
                &a.provider,
                &a.operation,
                options,
                &files,
                false,
            )
            .await?;
            self.task_id = Some(tid.clone());
            self.actions += 1;
            self.status = "running".into();
            self.save(pool, "dispatched", json!({"task":tid,"action":a}))
                .await?;
        }
        let tid = self.task_id.clone().unwrap();
        let info = task::show(pool, &tid).await?;
        if info.person_id != self.person_id {
            return Err(bad("任务人物不匹配"));
        }
        let state = if matches!(info.state.as_str(), "Planned" | "Running") {
            task::run(pool, root, &tid).await?
        } else {
            info.state
        };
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
