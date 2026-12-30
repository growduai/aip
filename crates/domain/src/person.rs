//! Person 领域对象（detailed-design §3.1）。
//! 不变量：person_id 不可变；删除 = archived；显示名可重复、ID 唯一。

use serde::{Deserialize, Serialize};

pub const PROJECTION_FILE: &str = "person.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Person {
    pub person_id: String,
    pub display_name: String,
    pub bio: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gender: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub birth_month: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<i32>,
    pub lifecycle_state: String,
    pub current_branch: String,
    pub created_at: String,
    pub updated_at: String,
}

/// `people/<id>/person.json` 投影（§3.1：ID、显示名、当前分支、schema 版本）。
pub fn projection(p: &Person) -> serde_json::Value {
    let mut value = serde_json::json!({
        "schema_version": 1,
        "person_id": p.person_id,
        "display_name": p.display_name,
        "bio": p.bio,
        "lifecycle_state": p.lifecycle_state,
        "current_branch": p.current_branch,
        "created_at": p.created_at,
        "updated_at": p.updated_at,
    });
    if let Some(gender) = &p.gender {
        value["gender"] = gender.clone().into()
    }
    if let Some(month) = &p.birth_month {
        value["birth_month"] = month.clone().into()
    } else if let Some(age) = p.age {
        value["age"] = age.into()
    }
    value
}

pub fn projection_path(people_root: &std::path::Path, person_id: &str) -> std::path::PathBuf {
    people_root.join(person_id).join(PROJECTION_FILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Person {
        Person {
            person_id: "01960000-0000-7000-8000-000000000001".into(),
            display_name: "Alice".into(),
            bio: String::new(),
            gender: None,
            birth_month: None,
            age: None,
            lifecycle_state: "active".into(),
            current_branch: "main".into(),
            created_at: "2026-12-17T00:00:00Z".into(),
            updated_at: "2026-12-17T00:00:00Z".into(),
        }
    }

    #[test]
    fn projection_contains_required_fields() {
        let v = projection(&sample());
        assert_eq!(v["schema_version"], 1);
        assert_eq!(v["current_branch"], "main");
        assert_eq!(v["person_id"], sample().person_id);
    }
}
