use super::*;
use crate::app::capability;
use std::collections::{HashSet, VecDeque};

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
        edges.sort_by_key(|a| {
            let penalty = outcomes
                .iter()
                .find(|e| {
                    e.provider == a.provider
                        && e.operation == a.operation
                        && e.manifest == a.manifest
                })
                .map_or(0, |e| e.rejected - e.verified);
            (
                self.spec
                    .providers
                    .iter()
                    .position(|p| p == &a.provider)
                    .unwrap_or(usize::MAX),
                penalty,
                a.provider.clone(),
                a.operation.clone(),
            )
        });
        let mut visited = HashSet::new();
        let mut queue = VecDeque::from([(start.to_owned(), Vec::<Action>::new())]);
        while let Some((kind, steps)) = queue.pop_front() {
            if !visited.insert(kind.clone()) {
                continue;
            }
            for edge in edges.iter().filter(|e| e.input == kind) {
                let mut path = steps.clone();
                let mut next = edge.clone();
                next.final_step = next.output == goal.kind
                    && goal
                        .operation
                        .as_ref()
                        .is_none_or(|op| op == &edge.operation);
                path.push(next.clone());
                if next.final_step {
                    return Ok(path);
                }
                queue.push_back((next.output, path));
            }
        }
        Err(AipError::ConfigMissing(format!(
            "没有已授权的本地转换路径 {start} → {}（{}）",
            goal.kind,
            goal.operation.as_deref().unwrap_or("按交付类型")
        )))
    }
    pub async fn plan(&mut self, pool: &SqlitePool) -> Result<()> {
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
                .unwrap_or("document");
            plan.extend(self.route(pool, i, input).await?);
        }
        if self.actions + plan.len() - self.cursor > self.spec.max_actions {
            return Err(bad("行动预算不足"));
        }
        self.plan = plan;
        self.status = "planned".into();
        self.reason = None;
        self.save(pool, "planned", json!(&self.plan)).await
    }
}
