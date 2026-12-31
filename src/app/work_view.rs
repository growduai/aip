//! User-visible work classification and allowed actions belong to the application.
use super::task;
use crate::error::Result;
use serde_json::{json, Value};
use sqlx::SqlitePool;

pub fn display_state<'a>(state: &'a str, review: Option<&str>) -> &'a str {
    match (state, review) {
        ("ReviewRequired", Some("returned")) => "Returned",
        _ => state,
    }
}

pub async fn counts(pool: &SqlitePool) -> Result<std::collections::HashMap<String, Value>> {
    let mut out = std::collections::HashMap::new();
    let rows:Vec<(String,String,Option<String>,i64)>=sqlx::query_as(
        "SELECT person_id,state,(SELECT status FROM reviews r WHERE r.task_id=t.task_id ORDER BY revision DESC LIMIT 1) decision,count(*)
        FROM tasks t GROUP BY person_id,state,decision").fetch_all(pool).await?;
    for (person, state, decision, n) in rows {
        let counts = out.entry(person).or_insert_with(
            || json!({"review":0,"attention":0,"running":0,"planned":0,"returned":0}),
        );
        let key = match display_state(&state, decision.as_deref()) {
            "ReviewRequired" => "review",
            "Returned" => "returned",
            "Running" => "running",
            "Planned" => "planned",
            "NeedsHuman" | "Paused" | "Failed" => "attention",
            _ => continue,
        };
        counts[key] = json!(counts[key].as_i64().unwrap_or_default() + n);
    }
    Ok(out)
}
pub async fn list(pool: &SqlitePool, id: &str) -> Result<Vec<Value>> {
    let times: Vec<(String, String,Option<String>,Option<String>)> =
        sqlx::query_as("SELECT t.task_id,t.created_at,
        (SELECT status FROM reviews r WHERE r.task_id=t.task_id ORDER BY revision DESC LIMIT 1),
        c.conversation_id FROM tasks t LEFT JOIN conversation_work w ON w.task_id=t.task_id
        LEFT JOIN conversations c ON c.conversation_id=w.conversation_id AND c.person_id=t.person_id AND c.status='active'
        WHERE t.person_id=?")
            .bind(&id)
            .fetch_all(pool)
            .await
            ?;
    let times: std::collections::HashMap<_, _> = times
        .into_iter()
        .map(|(id, at, status, cid)| (id, (at, status, cid)))
        .collect();
    let rows: Vec<_> = task::list(pool, Some(&id))
        .await?
        .into_iter()
        .map(|t| {
            let mut row = json!(t);
            if let Some((at, status, cid)) = times.get(&t.task_id) {
                row["display_state"] = json!(display_state(&t.state, status.as_deref()));
                row["created_at"] = json!(at);
                row["review_status"] = json!(status);
                row["conversation"] = json!(cid);
            }
            row
        })
        .collect();
    Ok(rows)
}
pub fn actions(
    info: &task::TaskInfo,
    review: Option<&Value>,
    verified: Option<bool>,
    speech_ready: bool,
) -> Vec<&'static str> {
    let state = info.state.as_str();
    let review_status = review.and_then(|r| r["status"].as_str());
    let mut actions = vec![];
    match state {
        "Planned" => actions.push("start"),
        "Running" => actions.extend(["pause", "recover"]),
        "ReviewRequired" => match review_status {
            Some("pending") => actions.extend(["accept", "return"]),
            Some("returned")
                if !review
                    .as_ref()
                    .is_some_and(|r| r["artifact_kind"] == "interactive_source") =>
            {
                actions.push("revise")
            }
            // 没有口播稿的审核步骤直接接受
            None => actions.push("accept"),
            _ => {}
        },
        "Paused" => actions.push("resume"),
        _ => {}
    }
    if matches!(state, "NeedsHuman" | "ReviewRequired")
        && info
            .steps
            .iter()
            .any(|s| matches!(s.status.as_str(), "pending" | "running" | "done"))
    {
        actions.push("resolve");
    }
    if !matches!(state, "Completed" | "Cancelled" | "Failed") {
        actions.push("cancel");
    }
    if verified == Some(false) {
        actions.retain(|a| *a != "accept");
    }
    if verified == Some(true) && speech_ready {
        actions.push("narrate");
    }
    actions
}
