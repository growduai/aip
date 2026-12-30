use super::*;
impl Goal {
    pub(super) async fn propose(&mut self, pool: &SqlitePool, root: &Path) -> Result<()> {
        for (i, t) in self.spec.targets.clone().into_iter().enumerate() {
            if t.input_from
                .is_some_and(|j| self.spec.targets[j].kind != "document")
                || t.kind != "document"
                || self.plan[..self.cursor]
                    .iter()
                    .any(|a| a.target == i && a.final_step)
            {
                continue;
            }
            let builder = crate::app::builder::provider();
            let Some(recipe) = builder.recipe(t.operation.as_deref()) else {
                continue;
            };
            let id = recipe.id.clone();
            if self.candidates.iter().any(|c| c["id"] == id)
                || (!self.spec.providers.is_empty()
                    && !self.spec.providers.iter().any(|p| p == &id))
                || self.route(pool, i, "document").await.is_ok()
            {
                continue;
            }
            match builder.build(root, recipe).await {
                Ok(candidate) => {
                    self.awaiting_install = true;
                    self.candidates.push(candidate.clone());
                    self.save(pool, "candidate", candidate).await?
                }
                Err(e) => {
                    self.save(
                        pool,
                        "candidate_failed",
                        json!({"operation":t.operation,"reason":e.to_string()}),
                    )
                    .await?
                }
            }
        }
        Ok(())
    }
}
