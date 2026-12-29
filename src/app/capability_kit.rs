//! 能力制作套件：协议说明、制作步骤与脚手架生成。
//! 脚手架只产出文本文件，不执行任何程序；用户自测后再安装。
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{AipError, Result};

fn invalid(s: impl Into<String>) -> AipError {
    AipError::Usage(s.into())
}

pub const PROTOCOL_GUIDE: &str = include_str!("kit/protocol.md");
pub const MAKE_STEPS: &str = include_str!("kit/steps.md");

#[derive(Debug, Clone, Deserialize)]
pub struct ScaffoldSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub description: String,
    /// `python` 或 `node`。
    #[serde(default = "default_language")]
    pub language: String,
    /// 操作名 → 一句话说明；至少一项。
    pub operations: BTreeMap<String, String>,
    #[serde(default)]
    pub permissions: Vec<String>,
}

fn default_language() -> String {
    "python".to_string()
}

/// 一份可写的脚手架：相对路径 → 文件内容（文本）。
#[derive(Debug, Serialize)]
pub struct Scaffold {
    pub id: String,
    /// 相对路径 → UTF-8 文本。
    pub files: BTreeMap<String, String>,
    /// 自测命令（在能力目录内执行）。
    pub selftest: String,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

fn valid_op(op: &str) -> bool {
    !op.is_empty()
        && op.len() <= 60
        && op
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_')
}

fn toml_str(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn toml_block(s: &str) -> String {
    format!("\"\"\"\n{}\n\"\"\"", s.replace("\"\"\"", "\\\"\\\"\\\""))
}

/// 按规格生成脚手架。所有用户输入只进入文本内容，不会作为路径或命令执行。
pub fn scaffold(spec: &ScaffoldSpec) -> Result<Scaffold> {
    if !valid_id(&spec.id) {
        return Err(invalid(
            "能力 ID 只能是小写字母、数字、-、_，不超过 40 个字符",
        ));
    }
    if spec.name.trim().is_empty() || spec.name.chars().count() > 60 {
        return Err(invalid("名称不能为空，且不超过 60 个字"));
    }
    if spec.operations.is_empty() || spec.operations.len() > 12 {
        return Err(invalid("操作至少一项，至多十二项"));
    }
    for (op, desc) in &spec.operations {
        if !valid_op(op) || desc.trim().is_empty() {
            return Err(invalid(
                "操作名只能是小写字母、数字、.、_，且每项都要有说明",
            ));
        }
    }
    for p in &spec.permissions {
        if !valid_op(p) || p.len() > 40 {
            return Err(invalid("权限名无效"));
        }
    }
    let language = match spec.language.as_str() {
        "python" | "node" => spec.language.clone(),
        _ => return Err(invalid("language 只能是 python 或 node")),
    };
    let first_op = spec.operations.keys().next().expect("non-empty");
    let (script_ext, selftest_path, selftest) = match language.as_str() {
        "python" => (
            "py",
            "test/selftest.py",
            "python test/selftest.py".to_string(),
        ),
        _ => (
            "mjs",
            "test/selftest.mjs",
            "node test/selftest.mjs".to_string(),
        ),
    };
    let script = format!("bin/{id}.{ext}", id = spec.id, ext = script_ext);
    let windows = cfg!(windows);
    let entry = if windows {
        format!("bin/{id}.cmd", id = spec.id)
    } else {
        script.clone()
    };

    let mut files = BTreeMap::new();
    let mut operations = String::new();
    for op in spec.operations.keys() {
        if !operations.is_empty() {
            operations.push_str(", ");
        }
        operations.push_str(&toml_str(op));
    }
    let mut manifest = String::new();
    manifest.push_str(&format!("# 由 AIP 脚手架生成的能力清单（协议 v1）。\nid = {}\nversion = \"0.1.0\"\nprotocol = 1\nentry = {}\noperations = [{}]\n", toml_str(&spec.id), toml_str(&entry), operations));
    if spec.permissions.is_empty() {
        manifest.push_str("permissions = []\n");
    } else {
        let perms: Vec<String> = spec.permissions.iter().map(|p| toml_str(p)).collect();
        manifest.push_str(&format!("permissions = [{}]\n", perms.join(", ")));
    }
    let summary = if spec.summary.trim().is_empty() {
        spec.operations[first_op].clone()
    } else {
        spec.summary.clone()
    };
    let description = if spec.description.trim().is_empty() {
        format!(
            "### 做什么\n{}\n\n### 输入与输出\n- 输入：待补充。\n- 输出：`out/result.json`。\n\n### 外部影响\n无（请如实修改）。\n",
            summary
        )
    } else {
        spec.description.clone()
    };
    manifest.push_str(&format!(
        "\n[meta]\nname = {}\nsummary = {}\ndescription = {}\n",
        toml_str(spec.name.trim()),
        toml_str(summary.trim()),
        toml_block(description.trim())
    ));
    manifest.push_str("\n[meta.operations]\n");
    for (op, desc) in &spec.operations {
        manifest.push_str(&format!("{} = {}\n", toml_str(op), toml_str(desc.trim())));
    }
    if !spec.permissions.is_empty() {
        manifest.push_str("\n[meta.permissions]\n");
        for p in &spec.permissions {
            let hint = super::catalog::permission_hint(p).unwrap_or("待补充说明");
            manifest.push_str(&format!("{} = {}\n", toml_str(p), toml_str(hint)));
        }
    }
    // 仅示例入口已实现，避免将待实现的分支加入自动编排。
    manifest.push_str(&format!(
        "\n[operation_specs.{}]\ntitle = {}\nexternal = \"none\"\ninput_kinds = [\"document\"]\n\n[pipelines.example]\nstages = [{{ id = \"sample\", operation = {}, artifact = \"document\" }}]\n",
        toml_str(first_op),toml_str(&spec.operations[first_op]),toml_str(first_op)
    ));
    files.insert("capability.toml".into(), manifest);

    // 入口脚本：第一个操作是已实现的示例，其余操作给出待实现的分发分支。
    let (template, selftest_template): (&str, &str) = match language.as_str() {
        "python" => (
            include_str!("kit/template_entry.py"),
            include_str!("kit/template_selftest.py"),
        ),
        _ => (
            include_str!("kit/template_entry.mjs"),
            include_str!("kit/template_selftest.mjs"),
        ),
    };
    let mut script_text = template
        .replace("{{NAME}}", spec.name.trim())
        .replace("{{ID}}", &spec.id)
        .replace("{{OP}}", first_op);
    let marker = match language.as_str() {
        "python" => "        # ===============================================\n",
        _ => "    // ===============================================\n",
    };
    let todo = if language.as_str() == "python" {
        spec.operations
            .keys()
            .skip(1)
            .map(|op| format!("        # TODO: elif operation == \"{op}\": ...\n"))
            .collect::<Vec<_>>()
            .join("")
    } else {
        spec.operations
            .keys()
            .skip(1)
            .map(|op| format!("    // TODO: if (operation === '{op}') {{ ... }}\n"))
            .collect::<Vec<_>>()
            .join("")
    };
    script_text = script_text.replace(marker, &format!("{marker}{todo}"));
    files.insert(script, script_text);
    if windows {
        files.insert(
            entry.clone(),
            include_str!("kit/template_entry.cmd")
                .replace("{{ID}}", &spec.id)
                .replace(
                    "{{RUNNER}}",
                    &format!(
                        "{} \"%~dp0{}.{}\"",
                        if language == "python" {
                            "python"
                        } else {
                            "node"
                        },
                        spec.id,
                        script_ext
                    ),
                ),
        );
    }

    files.insert(selftest_path.to_string(), selftest_template.to_string());
    files.insert(
        "examples/request.json".into(),
        include_str!("kit/template_request.json")
            .replace("{{ID}}", &spec.id)
            .replace("{{OP}}", first_op),
    );
    files.insert(
        "examples/response-ok.json".into(),
        "{\n  \"protocol\": 1,\n  \"request_id\": \"example-0001\",\n  \"ok\": true,\n  \"artifacts\": [{ \"kind\": \"document\", \"path\": \"out/result.json\", \"sha256\": \"<文件内容的 sha256>\" }]\n}\n".to_string(),
    );
    files.insert(
        "examples/response-fail.json".into(),
        "{\n  \"protocol\": 1,\n  \"request_id\": \"example-0001\",\n  \"ok\": false,\n  \"error\": { \"code\": \"INPUT_INVALID\", \"message\": \"示例失败\", \"retryable\": false }\n}\n".into(),
    );
    let perms_doc = if spec.permissions.is_empty() {
        "这个能力不申请权限。".to_string()
    } else {
        spec.permissions
            .iter()
            .map(|p| {
                format!(
                    "- `{p}`：{}",
                    super::catalog::permission_hint(p).unwrap_or("待补充说明")
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    files.insert(
        "README.md".into(),
        include_str!("kit/template_readme.md")
            .replace("{{NAME}}", spec.name.trim())
            .replace("{{SUMMARY}}", summary.trim())
            .replace("{{OP}}", first_op)
            .replace("{{OPDESC}}", spec.operations[first_op].trim())
            .replace("{{PERMS}}", &perms_doc)
            .replace("{{SELFTEST}}", &selftest),
    );
    files.insert("SPEC.md".into(), PROTOCOL_GUIDE.to_string());
    Ok(Scaffold {
        id: spec.id.clone(),
        files,
        selftest,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scaffold_python_renders_all_placeholders() {
        let mut ops = BTreeMap::new();
        ops.insert("text.count".to_string(), "统计字数".to_string());
        ops.insert("text.upper".to_string(), "转大写".to_string());
        let s = scaffold(&ScaffoldSpec {
            id: "demo-cap".into(),
            name: "演示能力".into(),
            summary: String::new(),
            description: String::new(),
            language: "python".into(),
            operations: ops,
            permissions: vec!["input.read".into(), "output.write".into()],
        })
        .unwrap();
        assert_eq!(
            s.files.len(),
            8 + usize::from(cfg!(windows)),
            "{:?}",
            s.files.keys()
        );
        let manifest = &s.files["capability.toml"];
        assert!(manifest.contains("id = \"demo-cap\""));
        assert!(manifest.contains("[meta.operations]"));
        assert!(!manifest.contains("{{"));
        for (path, body) in &s.files {
            assert!(!body.contains("{{"), "{path} 仍有未替换占位符");
            assert!(!path.contains(".."), "{path}");
        }
        assert!(s.files["bin/demo-cap.py"].contains("text.upper"));
        assert!(s.files["README.md"].contains("python test/selftest.py"));
        let parsed: toml::Value = toml::from_str(manifest).unwrap();
        assert_eq!(
            parsed["meta"]["operations"]["text.upper"].as_str(),
            Some("转大写")
        );
    }

    #[test]
    fn scaffold_rejects_bad_input() {
        let mut ops = BTreeMap::new();
        ops.insert("Bad Op".to_string(), "x".to_string());
        assert!(scaffold(&ScaffoldSpec {
            id: "demo".into(),
            name: "n".into(),
            summary: String::new(),
            description: String::new(),
            language: "python".into(),
            operations: ops,
            permissions: vec![],
        })
        .is_err());
        let mut ops = BTreeMap::new();
        ops.insert("ok.op".to_string(), "x".to_string());
        assert!(scaffold(&ScaffoldSpec {
            id: "../x".into(),
            name: "n".into(),
            summary: String::new(),
            description: String::new(),
            language: "python".into(),
            operations: ops,
            permissions: vec![],
        })
        .is_err());
    }
}
