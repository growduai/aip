//! Person create/list/show 用例（detailed-design §3.1、§14.1）。

use std::path::Path;

use sqlx::SqlitePool;

use crate::core::person::{self, Person};
use crate::error::{AipError, Result};
use crate::ids;

pub async fn create(
    pool: &SqlitePool,
    people_root: &Path,
    name: &str,
    bio: &str,
) -> Result<Person> {
    if name.trim().is_empty() {
        return Err(AipError::Usage(
            "display_name 不能为空（--name 或交互输入）".into(),
        ));
    }
    let now = ids::now_iso();
    let p = Person {
        person_id: ids::new_id(),
        display_name: name.trim().to_string(),
        bio: bio.trim().to_string(),
        lifecycle_state: "active".into(),
        current_branch: "main".into(),
        created_at: now.clone(),
        updated_at: now,
    };
    sqlx::query(
        "INSERT INTO people (person_id, display_name, bio, lifecycle_state, current_branch, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&p.person_id)
    .bind(&p.display_name)
    .bind(&p.bio)
    .bind(&p.lifecycle_state)
    .bind(&p.current_branch)
    .bind(&p.created_at)
    .bind(&p.updated_at)
    .execute(pool)
    .await?;

    write_projection(people_root, &p)?;
    crate::services::audit::record(
        pool,
        None,
        Some(&p.person_id),
        "user",
        "person.created",
        serde_json::json!({"person_id": p.person_id, "display_name": p.display_name}),
    )
    .await?;
    super::capability::bind_new_person(pool, &p.person_id).await?;
    Ok(p)
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<Person>> {
    let rows: Vec<(String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT person_id, display_name, bio, lifecycle_state, current_branch, created_at, updated_at \
         FROM people ORDER BY created_at",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(
                person_id,
                display_name,
                bio,
                lifecycle_state,
                current_branch,
                created_at,
                updated_at,
            )| Person {
                person_id,
                display_name,
                bio,
                lifecycle_state,
                current_branch,
                created_at,
                updated_at,
            },
        )
        .collect())
}

pub async fn get(pool: &SqlitePool, id: &str) -> Result<Person> {
    let p = sqlx::query_as(
        "SELECT person_id, display_name, bio, lifecycle_state, current_branch, created_at, updated_at \
         FROM people WHERE person_id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .map(|(person_id, display_name, bio, lifecycle_state, current_branch, created_at, updated_at)| Person {
        person_id,
        display_name,
        bio,
        lifecycle_state,
        current_branch,
        created_at,
        updated_at,
    });
    match p {
        Some(p) => Ok(p),
        None => Err(AipError::PersonMissing(id.to_string())),
    }
}

/// person.json 投影：幂等重写（崩溃恢复 §4.5：投影陈旧时从 SQLite 重建）。
pub fn write_projection(people_root: &Path, p: &Person) -> Result<()> {
    let dir = people_root.join(&p.person_id);
    std::fs::create_dir_all(&dir)?;
    let body = serde_json::to_string_pretty(&person::projection(p))?;
    std::fs::write(
        person::projection_path(people_root, &p.person_id),
        body + "\n",
    )?;
    Ok(())
}

/// 按 ID 或精确显示名解析 Person；同名多于一个时报错要求用 ID。
pub async fn resolve(pool: &SqlitePool, spec: &str) -> Result<Person> {
    if let Ok(p) = get(pool, spec).await {
        return Ok(p);
    }
    let matches: Vec<Person> = list(pool)
        .await?
        .into_iter()
        .filter(|p| p.display_name == spec && p.lifecycle_state == "active")
        .collect();
    match matches.len() {
        1 => Ok(matches.into_iter().next().unwrap()),
        0 => Err(AipError::PersonMissing(spec.to_string())),
        _ => Err(AipError::Usage(format!(
            "存在 {0} 个同名 Person，请用完整 ID 指定",
            matches.len()
        ))),
    }
}
