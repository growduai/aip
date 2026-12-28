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
    let mut tx = pool.begin().await?;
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
    .execute(&mut *tx)
    .await?;

    crate::services::audit::record(
        &mut *tx,
        None,
        Some(&p.person_id),
        "user",
        "person.created",
        serde_json::json!({"person_id": p.person_id, "display_name": p.display_name}),
    )
    .await?;
    super::capability::bind_new_person(&mut tx, &p.person_id).await?;
    std::fs::create_dir_all(people_root)?;
    let dir = people_root.join(&p.person_id);
    std::fs::create_dir(&dir)?;
    if let Err(e) = write_projection(people_root, &p) {
        let _ = std::fs::remove_dir(&dir);
        return Err(e);
    }
    if let Err(e) = tx.commit().await {
        let _ = std::fs::remove_file(person::projection_path(people_root, &p.person_id));
        let _ = std::fs::remove_dir(&dir);
        return Err(e.into());
    }
    Ok(p)
}

pub async fn list(pool: &SqlitePool) -> Result<Vec<Person>> {
    let rows: Vec<(String, String, String, String, String, String, String)> = sqlx::query_as(
        "SELECT person_id, display_name, bio, CASE WHEN paused=1 THEN 'paused' ELSE lifecycle_state END, current_branch, created_at, updated_at \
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
        "SELECT person_id, display_name, bio, CASE WHEN paused=1 THEN 'paused' ELSE lifecycle_state END, current_branch, created_at, updated_at \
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
    use std::io::Write;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    writeln!(tmp, "{body}")?;
    tmp.persist(person::projection_path(people_root, &p.person_id))
        .map_err(|e| e.error)?;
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

pub async fn ensure_active(pool: &SqlitePool, id: &str) -> Result<()> {
    let p = get(pool, id).await?;
    if p.lifecycle_state != "active" {
        return Err(AipError::PolicyDenied("人物已停用或归档，请先恢复".into()));
    }
    Ok(())
}

/// Caller holds workspace writer lock. SQLite is authoritative.
pub async fn update(
    pool: &SqlitePool,
    root: &Path,
    id: &str,
    name: Option<&str>,
    bio: Option<&str>,
    state: Option<&str>,
) -> Result<Person> {
    let old = get(pool, id).await?;
    let mut p = old.clone();
    if let Some(name) = name {
        p.display_name = name.trim().into()
    }
    if let Some(bio) = bio {
        p.bio = bio.trim().into()
    }
    if let Some(state) = state {
        p.lifecycle_state = state.into()
    }
    if p.display_name.is_empty()
        || !matches!(p.lifecycle_state.as_str(), "active" | "paused" | "archived")
    {
        return Err(AipError::Usage(
            "名称不能为空，状态仅支持 active、paused、archived".into(),
        ));
    }
    p.updated_at = ids::now_iso();
    let mut tx = pool.begin().await?;
    let stored_state = if p.lifecycle_state == "archived" {
        "archived"
    } else {
        "active"
    };
    sqlx::query("UPDATE people SET display_name=?,bio=?,lifecycle_state=?,paused=?,updated_at=? WHERE person_id=?")
        .bind(&p.display_name)
        .bind(&p.bio)
        .bind(stored_state)
        .bind(p.lifecycle_state=="paused")
        .bind(&p.updated_at)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let changes = serde_json::json!({
        "from":old.lifecycle_state,"to":p.lifecycle_state,
        "renamed":old.display_name!=p.display_name,"bio_changed":old.bio!=p.bio
    });
    crate::services::audit::record(&mut *tx, None, Some(id), "user", "person.updated", changes)
        .await?;
    write_projection(root, &p)?;
    if let Err(e) = tx.commit().await {
        write_projection(root, &old)?;
        return Err(e.into());
    }
    Ok(p)
}
