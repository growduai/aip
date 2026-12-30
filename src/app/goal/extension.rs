use super::*;
use crate::app::{
    capability,
    capability_kit::{self, ScaffoldSpec},
};
use std::fs;

impl Goal {
    pub(super) async fn propose(&mut self, pool: &SqlitePool, root: &Path) -> Result<()> {
        for (i, t) in self.spec.targets.clone().into_iter().enumerate() {
            if t.kind != "document"
                || self.plan[..self.cursor]
                    .iter()
                    .any(|a| a.target == i && a.final_step)
            {
                continue;
            }
            let (op, id, expr, expected) = match t.operation.as_deref() {
                Some("text.word_count") => (
                    "text.word_count",
                    "local-word-count",
                    r#"{"words": len(text.split())}"#,
                    json!({"words":3}),
                ),
                Some("text.frequency") => (
                    "text.frequency",
                    "local-frequency",
                    r#"{"frequency": dict(__import__("collections").Counter(text.casefold().split()))}"#,
                    json!({"frequency":{"a":2,"b":1}}),
                ),
                _ => continue,
            };
            if self.candidates.iter().any(|c| c["id"] == id)
                || (!self.spec.providers.is_empty() && !self.spec.providers.iter().any(|p| p == id))
                || self.route(pool, i, "document").await.is_ok()
            {
                continue;
            }
            match build(root, id, op, expr, expected).await {
                Ok(candidate) => {
                    self.candidates.push(candidate.clone());
                    self.save(pool, "candidate", candidate).await?
                }
                Err(e) => {
                    self.save(
                        pool,
                        "candidate_failed",
                        json!({"operation":op,"reason":e.to_string()}),
                    )
                    .await?
                }
            }
        }
        Ok(())
    }
}

// Only compiled-in recipes and a fixed test document enter this isolated fixture.
async fn build(root: &Path, id: &str, op: &str, expr: &str, expected: Value) -> Result<Value> {
    let kit = capability_kit::scaffold(&ScaffoldSpec {
        id: id.into(),
        name: op.into(),
        summary: "本地文本统计".into(),
        description: String::new(),
        language: "python".into(),
        operations: [(op.into(), "文本统计".into())].into(),
        permissions: vec!["input.read".into(), "output.write".into()],
    })?;
    let staging = tempfile::Builder::new()
        .prefix("candidate-")
        .tempdir_in(root)?;
    let dir = staging.path();
    let mut hashes = std::collections::BTreeMap::new();
    for (name, text) in kit.files {
        let file = dir.join(&name);
        fs::create_dir_all(file.parent().unwrap())?;
        let text = text.replace(
            r#"{"chars": len(text), "lines": text.count("\n"), "operation": operation}"#,
            expr,
        );
        fs::write(&file, &text)?;
        hashes.insert(name, ids::sha256_hex(text.as_bytes()));
        #[cfg(unix)]
        if file.extension().is_some_and(|x| x == "py") {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(file, fs::Permissions::from_mode(0o755))?;
        }
    }
    let cap = capability::load(dir)?;
    let test = tempfile::tempdir()?;
    let fixture = "A a b";
    fs::write(test.path().join("sample.txt"), fixture)?;
    let request = json!({"protocol":1,"request_id":"fixture","capability":id,"operation":op,"output_dir":"out","inputs":[{"kind":"document","path":"sample.txt","sha256":ids::sha256_hex(fixture.as_bytes())}]});
    let response = capability::invoke(&cap, op, test.path(), request, 10, None).await?;
    if !response.ok
        || !response
            .artifacts
            .iter()
            .any(|a| a.path == "out/result.json" && a.kind == "document")
        || serde_json::from_slice::<Value>(&fs::read(test.path().join("out/result.json"))?)?
            != expected
    {
        return Err(bad("生成能力未通过样例验收"));
    }
    let report = json!({"id":id,"operation":op,"path":dir,"digest":ids::sha256_hex(&serde_json::to_vec(&hashes)?),"files":hashes,"fixture":fixture,"expected":expected,"review_required":true});
    let _ = staging.keep();
    Ok(report)
}
