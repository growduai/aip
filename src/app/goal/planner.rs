use super::*;
use crate::app::capability;

impl Goal {
    pub(super) async fn route(
        &self,
        pool: &SqlitePool,
        target: usize,
        start: &str,
    ) -> Result<Vec<Action>> {
        let goal = &self.spec.targets[target];
        let mut edges = vec![];
        for cap in capability::usable(pool, Some(&self.person_id)).await? {
            let m = &cap.manifest;
            if !self.spec.providers.is_empty() && !self.spec.providers.contains(&m.id) {
                continue;
            }
            if m.permissions
                .iter()
                .any(|p| !matches!(p.as_str(), "input.read" | "output.write"))
            {
                continue;
            }
            for (op, spec) in &m.operation_specs {
                if capability::cooling_down(pool, &self.person_id, &m.id, op).await?
                    || spec.account
                    || spec.external == "publish"
                    || self.failed.contains(&format!("{}:{op}", m.id))
                {
                    continue;
                }
                if spec.input_kinds.iter().skip(1).any(|s| !s.starts_with('*')) {
                    continue;
                }
                let input = spec
                    .input_kinds
                    .first()
                    .map(|s| s.trim_start_matches('*'))
                    .unwrap_or("document");
                let stages = m
                    .pipelines
                    .values()
                    .flat_map(|p| &p.stages)
                    .filter(|s| s.operation == *op)
                    .collect::<Vec<_>>();
                if stages
                    .iter()
                    .any(|s| !s.context.is_empty() || s.from.is_some() || s.assets)
                {
                    continue;
                }
                let output = stages
                    .iter()
                    .find_map(|s| s.artifact.clone())
                    .or_else(|| spec.review_artifact.clone())
                    .or_else(|| (goal.operation.as_ref() == Some(op)).then(|| goal.kind.clone()));
                if let Some(output) = output {
                    edges.push(Action {
                        provider: m.id.clone(),
                        operation: op.clone(),
                        input: input.into(),
                        output,
                        target,
                        final_step: false,
                        manifest: capability::manifest_sha256(&cap)?,
                    });
                }
            }
        }
        let outcomes = experience(pool, &self.person_id).await?;
        if let Some(path) = aip_autonomy::route(&self.spec, target, start, edges, &outcomes) {
            return Ok(path);
        }
        Err(AipError::ConfigMissing(format!(
            "没有已授权的本地转换路径 {start} → {}（{}）",
            goal.kind,
            goal.operation.as_deref().unwrap_or("按交付类型")
        )))
    }
    pub async fn preview(&self, pool: &SqlitePool) -> Result<Vec<Action>> {
        if !matches!(self.status.as_str(), "pending" | "blocked" | "planned")
            || self.task_id.is_some()
        {
            return Err(bad("当前状态不允许重排"));
        }
        let mut plan = self.plan[..self.cursor].to_vec();
        for i in 0..self.spec.targets.len() {
            if plan.iter().any(|a| a.target == i && a.final_step) {
                continue;
            }
            let input = plan
                .last()
                .filter(|a| a.target == i)
                .map(|a| a.output.as_str())
                .or_else(|| {
                    self.spec.targets[i]
                        .input_from
                        .map(|j| self.spec.targets[j].kind.as_str())
                })
                .unwrap_or("document");
            plan.extend(self.route(pool, i, input).await?);
        }
        Ok(plan)
    }
    pub async fn plan(&mut self, pool: &SqlitePool) -> Result<()> {
        let plan = self.preview(pool).await?;
        if self.actions + plan.len() - self.cursor > self.spec.max_actions {
            return Err(bad("行动预算不足"));
        }
        self.awaiting_install = false;
        self.plan = plan;
        self.status = "planned".into();
        self.reason = None;
        self.save(pool, "planned", json!(&self.plan)).await
    }
}
