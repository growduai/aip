//! Compare explicit file:line references without opening paths supplied by a document.
use crate::{
    error::{AipError, Result},
    ids,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

pub fn compare(document: &str, file: &str, old: &str, new: &str) -> Result<Value> {
    if file.is_empty()
        || file.len() > 240
        || file.contains([':', '\n', '\r'])
        || old.is_empty()
        || new.is_empty()
        || old.len() > 1024 * 1024
        || new.len() > 1024 * 1024
    {
        return Err(AipError::Usage(
            "请提供文件名和两份不超过 1 MiB 的非空源码".into(),
        ));
    }
    let mut refs = BTreeMap::new();
    for line in document.lines() {
        for (pos, rest) in line.match_indices(&format!("{file}:")) {
            if line[..pos]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || "_-.".contains(c))
            {
                continue;
            }
            let digits = line[pos + rest.len()..]
                .split(|c: char| !c.is_ascii_digit())
                .next()
                .unwrap_or("");
            if let Ok(n) = digits.parse::<usize>() {
                if n > 0 {
                    refs.entry(n)
                        .or_insert_with(|| line.chars().take(200).collect::<String>());
                }
            }
        }
    }
    if refs.is_empty() || refs.len() > 200 {
        return Err(AipError::Usage(
            "请检查文档和文件名。需要 1 至 200 个 文件名:行号 引用".into(),
        ));
    }
    let a = old.lines().collect::<Vec<_>>();
    let b = new.lines().collect::<Vec<_>>();
    fn index<'a>(lines: &'a [&'a str]) -> HashMap<&'a [&'a str], Option<usize>> {
        let mut map = HashMap::new();
        for (i, window) in lines.windows(3).enumerate() {
            map.entry(window)
                .and_modify(|v| *v = None)
                .or_insert(Some(i + 2));
        }
        map
    }
    let before = index(&a);
    let after = index(&b);
    let rows:Vec<_>=refs.into_iter().map(|(line,citation)|{
    let anchor=line.checked_sub(2).and_then(|i|a.get(i..i.saturating_add(3)));
    let target=anchor.filter(|w|!w[1].trim().is_empty()&&before.get(w)==Some(&Some(line))).and_then(|w|after.get(w).copied().flatten());
    let status=match target{Some(n) if n==line=>"same",Some(_)=>"moved",None if line>a.len()=>"missing",None=>"review"};
    let snippet=a.get(line-1).map(|s|s.chars().take(160).collect::<String>());
    json!({"line":line,"target":target,"status":status,"citation":citation,"snippet":snippet})
 }).collect();
    Ok(
        json!({"file":file,"old_sha256":ids::sha256_hex(old.as_bytes()),"new_sha256":ids::sha256_hex(new.as_bytes()),"rows":rows}),
    )
}

#[test]
fn evidence_never_guesses_ambiguous_locations() {
    let source = "a\nb\nc\nd\ne\nf";
    let v = compare(
        "lib.c:2-3 lib.c:4 lib.c:99 mylib.c:3",
        "lib.c",
        source,
        "a\nb\nc\na\nb\nc\nd\ne\nf",
    )
    .unwrap();
    assert_eq!(v["rows"][0]["status"], "review");
    assert_eq!(v["rows"][1]["target"], 7);
    assert_eq!(v["rows"][2]["status"], "missing");
    assert_eq!(v["rows"].as_array().unwrap().len(), 3);
    assert_eq!(
        compare("lib.c:2", "lib.c", source, source).unwrap()["rows"][0]["status"],
        "same"
    );
}

fn entries(text: &str, commit: &str) -> Result<Vec<(String, String, usize, String)>> {
    let hashes = text
        .split(|c: char| !c.is_ascii_hexdigit())
        .filter(|s| s.len() == 40)
        .map(str::to_ascii_lowercase)
        .collect::<std::collections::BTreeSet<_>>();
    if hashes.len() != 1 || !hashes.contains(commit) {
        return Err(AipError::Usage(
            "文章须包含唯一、与已授权版本一致的完整提交号。".into(),
        ));
    }
    let mut rows = Vec::new();
    use pulldown_cmark::{Event, Options, Parser, Tag};
    let mut section = String::new();
    for (event, range) in Parser::new_ext(text, Options::ENABLE_TABLES).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { .. }) => {
                section = text[range]
                    .trim()
                    .trim_start_matches('#')
                    .trim()
                    .chars()
                    .take(100)
                    .collect();
                continue;
            }
            Event::Start(Tag::TableRow) => {}
            _ => continue,
        }
        let line = &text[range];
        let mut cols = line.trim().split('|');
        if cols.next() != Some("") {
            continue;
        }
        let (Some(label), Some(location)) = (cols.next(), cols.next()) else {
            continue;
        };
        let location = location.trim().trim_matches('`');
        let Some((path, n)) = location.rsplit_once(':') else {
            continue;
        };
        if !path.starts_with("src/") || !(path.ends_with(".c") || path.ends_with(".h")) {
            continue;
        }
        let Ok(n) = n.parse::<usize>() else { continue };
        if path.len() > 200
            || !path.split('/').all(|s| {
                !s.is_empty()
                    && s != "."
                    && s != ".."
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            })
            || n == 0
        {
            return Err(AipError::Usage("源码表含无效路径或行号。".into()));
        }
        let label = label
            .trim()
            .trim_start_matches('`')
            .split('`')
            .next()
            .unwrap_or("");
        if label.len() > 120 || rows.len() >= 40 {
            return Err(AipError::Usage("单次最多核对 40 条短标签引用。".into()));
        }
        rows.push((label.to_owned(), path.to_owned(), n, section.clone()));
    }
    if rows.is_empty() {
        return Err(AipError::Usage(
            "未找到第二列为 src/ 路径和单行行号的 C 源码表。".into(),
        ));
    }
    Ok(rows)
}

fn matches_symbol(label: &str, line: &str) -> bool {
    !label.is_empty()
        && label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        && line
            .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .any(|s| s == label)
}

pub(super) async fn git_object(repo: &std::path::Path, kind: &str, spec: &str) -> Result<Vec<u8>> {
    let fail = || AipError::Usage("无法读取已授权的本地 Git 对象，请检查仓库与版本。".into());
    let output = tokio::time::timeout(
        std::time::Duration::from_secs(4),
        tokio::process::Command::new("git")
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "")
            .args(["--no-replace-objects", "-C"])
            .arg(repo)
            .args(["cat-file", kind, spec])
            .kill_on_drop(true)
            .output(),
    )
    .await
    .map_err(|_| fail())?
    .map_err(|_| fail())?;
    if !output.status.success() {
        return Err(fail());
    }
    Ok(output.stdout)
}

/// Only the host binds a person to a local repository and immutable revision.
pub async fn verify(ctx: &crate::services::tools::ToolCtx<'_>, params: &Value) -> Result<Value> {
    let denied = || AipError::Usage("当前人物未配置源码库和固定提交，请使用手动比对。".into());
    if std::env::var("AIP_SOURCE_PERSON").ok().as_deref() != Some(ctx.person_id) {
        return Err(denied());
    }
    let repo = std::path::PathBuf::from(std::env::var_os("AIP_SOURCE_REPO").ok_or_else(denied)?);
    let commit = std::env::var("AIP_SOURCE_COMMIT").map_err(|_| denied())?;
    if !repo.is_absolute() || !repo.join(".git").exists() {
        return Err(denied());
    }
    let id = params["document_id"].as_str().unwrap_or("");
    let rev = params["revision"].as_i64().unwrap_or(0);
    let doc = super::document::doc_list(ctx.pool, ctx.person_id)
        .await?
        .into_iter()
        .find(|d| d.document_id == id && d.current_revision == rev)
        .ok_or_else(|| AipError::Usage("文档不可用或版本已变，请重新选择。".into()))?;
    let text =
        super::document::revision_text(ctx.pool, ctx.ws_root, ctx.person_id, id, rev).await?;
    let plan = entries(&text, &commit)?;
    if git_object(&repo, "-t", &commit).await? != b"commit\n" {
        return Err(denied());
    }
    let mut files = HashMap::new();
    let mut rows = Vec::new();
    let mut sections: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    for (label, path, line, section) in plan {
        if let Some(wanted) = params["section"].as_str().filter(|s| !s.is_empty()) {
            if wanted != section {
                continue;
            }
        }
        if !files.contains_key(&path) {
            let spec = format!("{commit}:{path}");
            let data = async {
                let size = git_object(&repo, "-s", &spec).await.ok()?;
                if std::str::from_utf8(&size)
                    .ok()?
                    .trim()
                    .parse::<usize>()
                    .ok()?
                    > 1048576
                {
                    return None;
                }
                String::from_utf8(git_object(&repo, "blob", &spec).await.ok()?).ok()
            }
            .await;
            files.insert(path.clone(), data);
        }
        let source = files[&path].as_ref().and_then(|s| s.lines().nth(line - 1));
        let snippet = source.map(|s| s.trim().chars().take(160).collect::<String>());
        let status = match snippet.as_deref() {
            Some(s) if matches_symbol(&label, s) => "matched",
            Some(_) => "review",
            None => "unavailable",
        };
        let counts = sections.entry(section.clone()).or_default();
        counts[0] += 1;
        counts[1] += usize::from(status == "matched");
        rows.push(json!({"section":section,"label":label,"path":path,"line":line,"text":snippet,"status":status}));
    }
    if rows.is_empty() {
        return Err(AipError::Usage(
            "指定章节没有可核对的源码表。请确认标题。".into(),
        ));
    }
    let summary=sections.into_iter().map(|(section,[total,matched])|json!({"section":section,"total":total,"matched":matched,"pending":total-matched})).collect::<Vec<_>>();
    Ok(
        json!({"sections":summary,"document_id":id,"document":doc.rel_path,"revision":rev,"commit":commit,"rows":rows,"scope":"仅检查表格指定行是否出现同名标识符，未确认定义或语义。review 和 unavailable 不代表原文有误。"}),
    )
}

#[test]
fn source_table_requires_bound_version_and_exact_identifier() {
    let hash = "a".repeat(40);
    let doc =
        format!("{hash}\n## Sources\n| name | file |\n| --- | --- |\n| `Exec` | `src/a.c:2` |");
    assert_eq!(
        entries(&doc, &hash).unwrap()[0],
        ("Exec".into(), "src/a.c".into(), 2, "Sources".into())
    );
    assert!(entries(&doc, &"b".repeat(40)).is_err());
    assert!(entries(&format!("{doc} {}", "b".repeat(40)), &hash).is_err());
    assert!(entries(&doc.replace("src/", "src/../"), &hash).is_err());
    assert!(matches_symbol("Exec", "Exec(int i)"));
    assert!(!matches_symbol("Exec", "ExecMore()"));
}
