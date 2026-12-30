//! Pure snapshot model and merge operations.
#![allow(clippy::type_complexity)]
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeEntry {
    pub path: String,
    pub kind: String, // meta | asset | doc_ref
    pub hash: String,
    pub size: i64,
    /// 恢复所需的元数据（design §5.1 的细化扩展）
    #[serde(default)]
    pub meta: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct CommitSummary {
    pub commit_id: String,
    pub tree_hash: String,
    pub message: String,
    pub author: String,
    pub committed_at: String,
    pub parents: Vec<String>,
}

pub const UNCOMMITTED: &str = "uncommitted";

/// 路径级差异（§5.3/D6：meta 附键集合差仅展示；此处返回哈希级变更）。
pub fn diff_trees(
    a: &[TreeEntry],
    b: &[TreeEntry],
) -> Vec<(String, &'static str, Option<String>, Option<String>)> {
    use std::collections::HashMap;
    let ma: HashMap<&str, &TreeEntry> = a.iter().map(|e| (e.path.as_str(), e)).collect();
    let mb: HashMap<&str, &TreeEntry> = b.iter().map(|e| (e.path.as_str(), e)).collect();
    let mut out = Vec::new();
    for (p, e) in &ma {
        match mb.get(p) {
            None => out.push(((*p).to_string(), "removed", Some(e.hash.clone()), None)),
            Some(o) if o.hash != e.hash => out.push((
                (*p).to_string(),
                "modified",
                Some(e.hash.clone()),
                Some(o.hash.clone()),
            )),
            _ => {}
        }
    }
    for (p, e) in &mb {
        if !ma.contains_key(p) {
            out.push(((*p).to_string(), "added", None, Some(e.hash.clone())));
        }
    }
    out.sort();
    out
}

/// 三方合并（D6 路径粒度选边）：返回合并树 + 冲突清单（须人工裁决）。
pub fn merge_trees(
    base: &[TreeEntry],
    ours: &[TreeEntry],
    theirs: &[TreeEntry],
) -> (Vec<TreeEntry>, Vec<(String, String)>) {
    use std::collections::HashMap;
    fn idx_of(v: &[TreeEntry]) -> HashMap<&str, &TreeEntry> {
        v.iter().map(|e| (e.path.as_str(), e)).collect()
    }
    let (ib, io, it) = (idx_of(base), idx_of(ours), idx_of(theirs));
    let mut merged: Vec<TreeEntry> = Vec::new();
    let mut conflicts: Vec<(String, String)> = Vec::new();
    let mut paths: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    paths.extend(ib.keys().chain(io.keys()).chain(it.keys()).copied());
    for p in paths {
        let b = ib.get(p).map(|e| e.hash.as_str());
        let o = io.get(p).map(|e| e.hash.as_str());
        let t = it.get(p).map(|e| e.hash.as_str());
        let mut pick = |e: &TreeEntry| merged.push(e.clone());
        match (b, o, t) {
            (b, o, t) if o == t => {
                if let Some(e) = io.get(p) {
                    pick(e);
                }
                let _ = (b, t);
            }
            (_, None, Some(_)) if o == b => {
                pick(it.get(p).unwrap());
            }
            (_, Some(_), None) if t == b => {
                pick(io.get(p).unwrap());
            }
            (_, Some(_), Some(_)) => {
                // 双方都动且不同 → 冲突（媒体/meta 一律选边，D6）
                conflicts.push(((*p).to_string(), "both_changed".into()));
            }
            (_, None, Some(_)) | (_, Some(_), None) => {
                // delete vs modify → 冲突
                conflicts.push(((*p).to_string(), "delete_modify".into()));
            }
            _ => {
                // base 无、一方无、另一方有 = added by one side
                if let Some(e) = io.get(p) {
                    pick(e);
                } else if let Some(e) = it.get(p) {
                    pick(e);
                }
            }
        }
    }
    (merged, conflicts)
}

pub mod person;
pub mod policy;
pub mod records;
