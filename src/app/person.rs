//! Person create/list/show 用例（detailed-design §3.1、§14.1）。

use std::path::Path;

use sqlx::SqlitePool;

use crate::core::person::{self, Person};
use crate::error::{AipError, Result};
use crate::ids;

#[derive(Debug, Default, serde::Deserialize, clap::Args)]
pub struct Details {
    /// 性别，空字符串清除
    #[arg(long)]
    pub gender: Option<String>,
    /// 出生年月 YYYY-MM，空字符串清除
    #[arg(long)]
    pub birth_month: Option<String>,
    /// 未填出生年月时的固定年龄，空字符串清除
    #[arg(long)]
    pub age: Option<String>,
}

fn age_at(month: &str, now: time::Date) -> Result<i32> {
    let invalid = || AipError::Usage("出生年月须为 YYYY-MM 且不晚于当前月份".into());
    if month.len() != 7
        || month.as_bytes()[4] != b'-'
        || !month
            .bytes()
            .enumerate()
            .all(|(i, b)| i == 4 || b.is_ascii_digit())
    {
        return Err(invalid());
    }
    let year = month[..4].parse::<i32>().map_err(|_| invalid())?;
    let m = month[5..].parse::<u8>().map_err(|_| invalid())?;
    let age = now.year() - year - i32::from(m > now.month() as u8);
    if year == 0 || !(1..=12).contains(&m) || age < 0 {
        return Err(invalid());
    }
    Ok(age)
}
impl Details {
    fn apply(self, p: &mut Person) -> Result<()> {
        if let Some(g) = self.gender {
            if g.chars().count() > 32 || g.chars().any(char::is_control) {
                return Err(AipError::Usage("性别不超过 32 字且不能包含控制字符".into()));
            }
            p.gender = Some(g.trim().to_string()).filter(|x| !x.is_empty());
        }
        if let Some(m) = self.birth_month {
            p.birth_month = Some(m).filter(|v| !v.is_empty());
            p.age = None;
        }
        if let Some(month) = &p.birth_month {
            if self.age.is_some_and(|v| !v.is_empty()) {
                return Err(AipError::Usage("提供出生年月时年龄自动计算".into()));
            }
            p.age = Some(age_at(month, time::OffsetDateTime::now_utc().date())?);
        } else if let Some(a) = self.age {
            p.age = if a.is_empty() {
                None
            } else {
                Some(
                    a.parse::<i32>()
                        .ok()
                        .filter(|n| (0..=150).contains(n))
                        .ok_or_else(|| AipError::Usage("年龄须为 0 到 150 的整数".into()))?,
                )
            };
        }
        Ok(())
    }
}
pub async fn create(
    pool: &SqlitePool,
    people_root: &Path,
    name: &str,
    bio: &str,
) -> Result<Person> {
    create_with_details(pool, people_root, name, bio, Details::default()).await
}
pub async fn create_with_details(
    pool: &SqlitePool,
    people_root: &Path,
    name: &str,
    bio: &str,
    details: Details,
) -> Result<Person> {
    if name.trim().is_empty() {
        return Err(AipError::Usage(
            "display_name 不能为空（--name 或交互输入）".into(),
        ));
    }
    let now = ids::now_iso();
    let mut p = Person {
        gender: None,
        birth_month: None,
        age: None,
        person_id: ids::new_id(),
        display_name: name.trim().to_string(),
        bio: bio.trim().to_string(),
        lifecycle_state: "active".into(),
        current_branch: "main".into(),
        created_at: now.clone(),
        updated_at: now,
    };
    details.apply(&mut p)?;
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO people (person_id, display_name, bio, lifecycle_state, current_branch, created_at, updated_at,gender,birth_month,fixed_age) \
         VALUES (?, ?, ?, ?, ?, ?, ?,?,?,?)",
    )
    .bind(&p.person_id)
    .bind(&p.display_name)
    .bind(&p.bio)
    .bind(&p.lifecycle_state)
    .bind(&p.current_branch)
    .bind(&p.created_at)
    .bind(&p.updated_at).bind(&p.gender).bind(&p.birth_month).bind(p.age.filter(|_|p.birth_month.is_none()))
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

type Row = (
    String,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<i32>,
);
const SELECT:&str="SELECT person_id,display_name,bio,CASE WHEN paused=1 THEN 'paused' ELSE lifecycle_state END,current_branch,created_at,updated_at,gender,birth_month,fixed_age FROM people";
fn decode(
    (
        person_id,
        display_name,
        bio,
        lifecycle_state,
        current_branch,
        created_at,
        updated_at,
        gender,
        birth_month,
        age,
    ): Row,
) -> Result<Person> {
    let mut p = Person {
        person_id,
        display_name,
        bio,
        lifecycle_state,
        current_branch,
        created_at,
        updated_at,
        gender,
        birth_month,
        age,
    };
    Details::default().apply(&mut p)?;
    Ok(p)
}
pub async fn list(pool: &SqlitePool) -> Result<Vec<Person>> {
    sqlx::query_as::<_, Row>(&format!("{SELECT} ORDER BY created_at"))
        .fetch_all(pool)
        .await?
        .into_iter()
        .map(decode)
        .collect()
}
pub async fn get(pool: &SqlitePool, id: &str) -> Result<Person> {
    decode(
        sqlx::query_as::<_, Row>(&format!("{SELECT} WHERE person_id=?"))
            .bind(id)
            .fetch_optional(pool)
            .await?
            .ok_or_else(|| AipError::PersonMissing(id.into()))?,
    )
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
    update_with_details(pool, root, id, name, bio, state, Details::default()).await
}
pub async fn update_with_details(
    pool: &SqlitePool,
    root: &Path,
    id: &str,
    name: Option<&str>,
    bio: Option<&str>,
    state: Option<&str>,
    details: Details,
) -> Result<Person> {
    let old = get(pool, id).await?;
    let mut p = old.clone();
    details.apply(&mut p)?;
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
    sqlx::query("UPDATE people SET display_name=?,bio=?,lifecycle_state=?,paused=?,updated_at=?,gender=?,birth_month=?,fixed_age=? WHERE person_id=?")
        .bind(&p.display_name)
        .bind(&p.bio)
        .bind(stored_state)
        .bind(p.lifecycle_state=="paused")
        .bind(&p.updated_at).bind(&p.gender).bind(&p.birth_month).bind(p.age.filter(|_|p.birth_month.is_none()))
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let changes = serde_json::json!({
        "from":old.lifecycle_state,"to":p.lifecycle_state,
        "details_changed":old.gender!=p.gender||old.birth_month!=p.birth_month||old.age!=p.age,"renamed":old.display_name!=p.display_name,"bio_changed":old.bio!=p.bio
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
