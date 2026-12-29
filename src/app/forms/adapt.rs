//! 图文任务的开箱用例：一篇文档加若干图片 → aid article.adapt → 人工审核。
//! 输入文件先按声明的摘要暂存进任务目录，能力调用、产物校验和审核门都在任务引擎里。
use std::path::Path;

use serde_json::json;

use crate::error::{AipError, Result};

use crate::app::file_task;

pub enum ArticleInput<'a> {
    Document(&'a Path),
    Image(&'a Path),
}

/// 每个输入在任务目录中的相对路径。文档固定为 in/document.<ext>，图片保留原文件名。
/// 同一文件只登记一次；文档必须恰好一篇。
pub(crate) fn relative_names<'a>(
    inputs: &[ArticleInput<'a>],
) -> Result<Vec<(String, &'a Path, &'static str)>> {
    let mut documents = 0usize;
    let mut seen = std::collections::BTreeSet::new();
    let mut out: Vec<(String, &Path, &'static str)> = Vec::new();
    for input in inputs {
        let (path, name, kind) = match input {
            ArticleInput::Document(path) => {
                documents += 1;
                let ext = path
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|e| e.to_ascii_lowercase())
                    .filter(|e| matches!(e.as_str(), "md" | "txt"))
                    .ok_or_else(|| AipError::Usage("文档只支持 .md 或 .txt".into()))?;
                (*path, format!("in/document.{ext}"), "document")
            }
            ArticleInput::Image(path) => {
                let file_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .filter(|n| {
                        !n.is_empty()
                            && n.len() <= 120
                            && n.chars().all(|c| !c.is_control() && c != '/' && c != '\\')
                    })
                    .ok_or_else(|| AipError::Usage("图片文件名无效".into()))?;
                (*path, format!("in/images/{file_name}"), "image")
            }
        };
        if !path.is_file() {
            return Err(AipError::Usage(format!(
                "输入文件不存在：{}",
                path.display()
            )));
        }
        if !seen.insert(path.canonicalize()?) {
            continue;
        }
        out.push((name, path, kind));
    }
    if documents != 1 {
        return Err(AipError::Usage("需要且只能有一篇文档".into()));
    }
    Ok(out)
}

/// 图文表单只负责文档和图片布局，任务编排由通用文件入口负责。
pub async fn create_article_task(
    pool: &sqlx::SqlitePool,
    root: &Path,
    person: &str,
    platform: &str,
    title: Option<&str>,
    inputs: &[ArticleInput<'_>],
) -> Result<(String, String)> {
    let files = relative_names(inputs)?;
    if files.len() > 21 {
        return Err(AipError::Usage("图片最多 20 张".into()));
    }
    let mut options = json!({"platform": platform});
    if let Some(t) = title.map(str::trim).filter(|t| !t.is_empty()) {
        if t.chars().count() > 200 {
            return Err(AipError::Usage("标题不超过 200 字".into()));
        }
        options["title"] = json!(t);
    }
    let mut files = files;
    files.sort_by_key(|(_, _, kind)| *kind != "document");
    file_task::run(pool, root, person, "article.adapt", options, &files, true).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_names_rejects_bad_document_and_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let doc = dir.path().join("a.md");
        std::fs::write(&doc, "# x").unwrap();
        let bad = dir.path().join("a.docx");
        std::fs::write(&bad, "x").unwrap();
        assert!(relative_names(&[ArticleInput::Document(&bad)]).is_err());
        assert!(
            relative_names(&[ArticleInput::Document(&doc), ArticleInput::Document(&doc)]).is_err()
        );
        let img = dir.path().join("a.png");
        std::fs::write(&img, "png").unwrap();
        let names =
            relative_names(&[ArticleInput::Document(&doc), ArticleInput::Image(&img)]).unwrap();
        assert_eq!(names.len(), 2);
        assert_eq!(names[0].0, "in/document.md");
        assert_eq!(names[1].0, "in/images/a.png");
    }
}
