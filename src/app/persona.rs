//! 人格契约最小闭环（detailed-design §3.2，D11 简化形态）：
//! 编辑产生 draft revision → publish 置 published + audit；
//! 对话上下文只读 published（同一时刻仅一份）；历史 revision 只读。

use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};

use crate::error::{AipError, Result};
use crate::ids;

pub const PERSONA_FILE_EXT: &str = "md";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonaRevision {
    pub revision_id: String,
    pub status: String,
    pub created_at: String,
    pub published_at: Option<String>,
}

fn revisions_dir(ws_root: &Path, person_id: &str) -> PathBuf {
    ws_root.join("people").join(person_id).join("persona")
}

fn file_for(ws_root: &Path, person_id: &str, revision_id: &str) -> PathBuf {
    revisions_dir(ws_root, person_id).join(format!("{revision_id}.{PERSONA_FILE_EXT}"))
}

/// 编辑：创建 draft revision（每次编辑产生新 revision_id，历史可追）。
pub async fn edit(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
    content: &str,
) -> Result<String> {
    if content.trim().is_empty() {
        return Err(AipError::Usage("人格契约不能为空".into()));
    }
    let revision_id = ids::new_id();
    let dir = revisions_dir(ws_root, person_id);
    std::fs::create_dir_all(&dir)?;
    let path = file_for(ws_root, person_id, &revision_id);
    std::fs::write(&path, content)?;
    let now = ids::now_iso();
    sqlx::query(
        "INSERT INTO persona_revisions (person_id, revision_id, status, file_path, created_at) \
         VALUES (?, ?, 'draft', ?, ?)",
    )
    .bind(person_id)
    .bind(&revision_id)
    .bind(path.display().to_string())
    .bind(&now)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "persona.drafted",
        serde_json::json!({ "revision_id": revision_id }),
    )
    .await?;
    Ok(revision_id)
}

/// 发布：draft/proposed → published；同时刻仅一份 published（旧发布保持历史只读）。
pub async fn publish(pool: &SqlitePool, person_id: &str, revision_id: &str) -> Result<()> {
    let (status, path): (String, String) = sqlx::query_as(
        "SELECT status, file_path FROM persona_revisions WHERE person_id=? AND revision_id=?",
    )
    .bind(person_id)
    .bind(revision_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AipError::Usage(format!("人格修订不存在：{revision_id}")))?;
    let _ = status;
    if !Path::new(&path).exists() {
        return Err(AipError::Usage(format!("修订文件丢失：{path}")));
    }
    let now = ids::now_iso();
    // 旧 published 降级为历史（保留行），新行置 published
    sqlx::query(
        "UPDATE persona_revisions SET status='draft', published_at=NULL WHERE person_id=? AND status='published'",
    )
    .bind(person_id)
    .execute(pool)
    .await?;
    sqlx::query(
        "UPDATE persona_revisions SET status='published', published_at=? WHERE person_id=? AND revision_id=?",
    )
    .bind(&now)
    .bind(person_id)
    .bind(revision_id)
    .execute(pool)
    .await?;
    crate::services::audit::record(
        pool,
        None,
        Some(person_id),
        "user",
        "persona.published",
        serde_json::json!({ "revision_id": revision_id }),
    )
    .await?;
    Ok(())
}

/// 导出当前 published 正本（vai aip.md §四，解 X4——「这个人」给不到模块）：
/// 返回修订指针 + 全文，外部程序（如 aig 登记的实例）按此取「这个人是谁」。
pub async fn export_published(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
) -> Result<ExportedPersona> {
    let r: Option<(String, String, String)> = sqlx::query_as(
        "SELECT revision_id, file_path, published_at FROM persona_revisions \
         WHERE person_id=? AND status='published' ORDER BY published_at DESC LIMIT 1",
    )
    .bind(person_id)
    .fetch_optional(pool)
    .await?;
    let Some((revision_id, path, published_at)) = r else {
        return Err(AipError::NoPersona(format!(
            "{person_id} 没有 published 人格契约（先 persona edit → persona publish）"
        )));
    };
    let content = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => {
            let alt = file_for(ws_root, person_id, &revision_id);
            std::fs::read_to_string(&alt).map_err(|_| {
                AipError::Usage(format!("published 人格文件丢失：{}", alt.display()))
            })?
        }
    };
    Ok(ExportedPersona {
        person_id: person_id.to_string(),
        revision_id,
        published_at,
        content,
    })
}

#[derive(Debug, Serialize)]
pub struct ExportedPersona {
    pub person_id: String,
    pub revision_id: String,
    pub published_at: String,
    pub content: String,
}

/// 对话上下文读取：当前 published 契约文本；无发布 → None。
pub async fn published_content(
    pool: &SqlitePool,
    ws_root: &Path,
    person_id: &str,
) -> Result<Option<String>> {
    let r: Option<(String, String)> = sqlx::query_as(
        "SELECT revision_id, file_path FROM persona_revisions WHERE person_id=? AND status='published' \
         ORDER BY published_at DESC LIMIT 1",
    )
    .bind(person_id)
    .fetch_optional(pool)
    .await?;
    let Some((rid, path)) = r else {
        return Ok(None);
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text)),
        Err(_) => {
            let alt = file_for(ws_root, person_id, &rid);
            std::fs::read_to_string(&alt)
                .map(Some)
                .map_err(|_| AipError::Usage(format!("published 人格文件丢失：{}", alt.display())))
        }
    }
}

pub async fn list(pool: &SqlitePool, person_id: &str) -> Result<Vec<PersonaRevision>> {
    let rows: Vec<(String, String, String, Option<String>)> = sqlx::query_as(
        "SELECT revision_id, status, created_at, published_at FROM persona_revisions \
         WHERE person_id=? ORDER BY created_at DESC",
    )
    .bind(person_id)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(revision_id, status, created_at, published_at)| PersonaRevision {
                revision_id,
                status,
                created_at,
                published_at,
            },
        )
        .collect())
}

pub fn read_file(ws_root: &Path, person_id: &str, revision_id: &str) -> Result<String> {
    std::fs::read_to_string(file_for(ws_root, person_id, revision_id))
        .map_err(|_| AipError::Usage(format!("人格修订文件丢失：{revision_id}")))
}

/// 四资产解析结果（detailed-design §3.2 已实现形态）。
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedPersona {
    /// 自由背景段（约定节之外的内容，含未知标题行，原样保留）
    pub background: String,
    pub identity: Option<String>,
    pub tone: Option<String>,
    pub stance: Option<String>,
    pub taste: Option<String>,
}

/// 四资产约定节解析：Markdown 标题行 `## Identity / Tone / Stance / Taste`
/// （任意级标题，大小写不敏感）开启对应资产节，节内容到下一个标题行为止；
/// 节外内容是自由背景段。约定节全部可缺省——无任何约定节即旧契约
/// （四资产全 None，背景段为全文，装配与旧版逐字一致）；
/// 同名节重复 → 最后一节生效；节标题下无正文 → 未填（None）。
pub fn parse_assets(content: &str) -> ParsedPersona {
    #[derive(PartialEq, Clone, Copy)]
    enum Slot {
        Background,
        Identity,
        Tone,
        Stance,
        Taste,
    }
    // (槽, 内容)；背景段可能有多段（节外文本 + 未知标题段），按序拼接
    let mut slots: Vec<(Slot, String)> = vec![(Slot::Background, String::new())];
    for line in content.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') && !trimmed.starts_with("#!") {
            let title = trimmed.trim_start_matches('#').trim().to_ascii_lowercase();
            let slot = match title.as_str() {
                "identity" => Some(Slot::Identity),
                "tone" => Some(Slot::Tone),
                "stance" => Some(Slot::Stance),
                "taste" => Some(Slot::Taste),
                _ => None,
            };
            match slot {
                Some(s) => slots.push((s, String::new())),
                // 未知标题行归背景段（结构不丢）
                None => slots.push((Slot::Background, format!("{line}\n"))),
            }
        } else {
            let cur = slots.last_mut().expect("初始背景段存在");
            cur.1.push_str(line);
            cur.1.push('\n');
        }
    }
    let mut background = String::new();
    let take = |slot: Slot, into: &mut Option<String>| {
        for (s, body) in &slots {
            if *s == slot {
                let t = body.trim();
                // 后节生效；空节视为未填
                *into = if t.is_empty() {
                    None
                } else {
                    Some(t.to_string())
                };
            }
        }
    };
    for (s, body) in &slots {
        if *s == Slot::Background {
            background.push_str(body);
        }
    }
    let mut identity = None;
    let mut tone = None;
    let mut stance = None;
    let mut taste = None;
    take(Slot::Identity, &mut identity);
    take(Slot::Tone, &mut tone);
    take(Slot::Stance, &mut stance);
    take(Slot::Taste, &mut taste);
    ParsedPersona {
        background,
        identity,
        tone,
        stance,
        taste,
    }
}
