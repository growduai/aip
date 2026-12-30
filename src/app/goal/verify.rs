use super::*;
use crate::app::{capability, task};
impl Goal {
    async fn inspect(&self, pool: &SqlitePool, root: &Path) -> Result<Value> {
        let tid = self.task_id.as_ref().ok_or_else(|| bad("缺少任务"))?;
        let info = task::show(pool, tid).await?;
        if info.state != "Completed" || info.person_id != self.person_id {
            return Err(bad("任务尚未审核完成"));
        }
        let action = &self.plan[self.cursor];
        let step = info.steps.first().ok_or_else(|| bad("没有任务步骤"))?;
        if step.input_version["manifest_sha256"] != action.manifest {
            return Err(bad("执行清单不匹配"));
        }
        let artifacts = step.output_refs["artifacts"]
            .as_array()
            .ok_or_else(|| bad("无回执"))?;
        let item = artifacts
            .iter()
            .find(|i| i["kind"] == action.output)
            .ok_or_else(|| bad("缺少指定产物类型"))?;
        let path = task::artifact_path(
            root,
            tid,
            &step.step_id,
            item["path"].as_str().ok_or_else(|| bad("缺少产物文件名"))?,
        )?;
        let size = path.metadata()?.len();
        if size == 0 {
            return Err(bad("产物为空"));
        }
        let sha = capability::digest_file(&path)?;
        if item["sha256"] != sha {
            return Err(bad("产物摘要不匹配"));
        }
        let target = &self.spec.targets[action.target];
        if action.final_step && aip_builtins::recipe(Some(&action.operation)).is_some() {
            if size > 8 * 1024 * 1024 {
                return Err(bad("文本验收超过限制"));
            }
            let (input, hash) = self.action_input(action)?;
            if std::fs::metadata(input)?.len() > 8 * 1024 * 1024 {
                return Err(bad("统计输入超过限制"));
            }
            let source = std::fs::read_to_string(input)?;
            if ids::sha256_hex(source.as_bytes()) != hash {
                return Err(bad("验收时原文已变化"));
            }
            let result: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
            if !aip_builtins::check_statistics(&action.operation, &source, &result) {
                return Err(bad("统计结果与原文不一致"));
            }
        }
        if action.final_step {
            if size < target.min_bytes as u64 {
                return Err(bad("产物低于最低字节数"));
            }
            if !target.contains.is_empty() || !target.json_keys.is_empty() {
                if size > 8 * 1024 * 1024 {
                    return Err(bad("文本验收超过 8 MiB"));
                }
                let text = std::fs::read_to_string(&path)?;
                if !target.contains.iter().all(|s| text.contains(s)) {
                    return Err(bad("产物缺少必要内容"));
                }
                if !target.json_keys.is_empty() {
                    let parsed: Value = serde_json::from_str(&text)?;
                    if !target
                        .json_keys
                        .iter()
                        .all(|key| parsed.get(key).is_some_and(|v| !v.is_null()))
                    {
                        return Err(bad("缺少 JSON 字段"));
                    }
                }
            }
        }
        Ok(
            json!({"manifest":action.manifest,"task":tid,"target":action.target,"provider":action.provider,"operation":action.operation,"path":path,"kind":action.output,"sha256":sha,"bytes":size,"deliverable":action.final_step}),
        )
    }
    pub async fn verify(&mut self, pool: &SqlitePool, root: &Path) -> Result<()> {
        if self.status != "verifying" {
            return Err(bad("当前没有可验收的任务"));
        }
        match self.inspect(pool, root).await {
            Ok(item) => {
                self.evidence.push(item.clone());
                self.cursor += 1;
                self.task_id = None;
                self.status = if self.cursor == self.plan.len() {
                    "completed"
                } else {
                    "planned"
                }
                .into();
                if self.status == "completed" {
                    self.finish_round();
                }
                self.save(pool, "verified", item).await
            }
            Err(e) => {
                self.reason = Some(e.to_string());
                self.status = "failed".into();
                self.save(
                    pool,
                    "rejected",
                    json!({"provider":self.plan[self.cursor].provider,"operation":self.plan[self.cursor].operation,"manifest":self.plan[self.cursor].manifest,"reason":self.reason,"task":self.task_id}),
                )
                .await
            }
        }
    }
}
