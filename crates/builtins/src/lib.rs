use serde_json::{json, Value};
pub struct Recipe {
    pub id: String,
    pub operation: String,
    pub expression: String,
    pub expected: Value,
}
pub fn recipe(operation: Option<&str>) -> Option<Recipe> {
    let (op, id, expr, expected) = match operation {
        Some("text.word_count") => (
            "text.word_count",
            "local-word-count",
            r#"{"words": len(text.split())}"#,
            json!({"words":3}),
        ),
        Some("text.frequency") => (
            "text.frequency",
            "local-frequency",
            r#"{"frequency": dict(__import__("collections").Counter(text.casefold().split()))}"#,
            json!({"frequency":{"a":2,"b":1}}),
        ),
        Some(op) if op.starts_with("stats.") => return compile(op),
        _ => return None,
    };

    Some(Recipe {
        id: id.into(),
        operation: op.into(),
        expression: expr.into(),
        expected,
    })
}

/// Independent acceptance check for statistics computed over the original input.
pub fn check_statistics(operation: &str, text: &str, value: &Value) -> bool {
    match operation {
        "text.word_count" => {
            value["words"].as_u64() == Some(text.split_whitespace().count() as u64)
        }
        "text.frequency" => value["frequency"].as_object().is_some_and(|map| {
            let mut total = 0u64;
            for n in map.values() {
                let Some(v) = n.as_u64().filter(|v| *v > 0) else {
                    return false;
                };
                let Some(sum) = total.checked_add(v) else {
                    return false;
                };
                total = sum;
            }
            if total != text.split_whitespace().count() as u64 {
                return false;
            }
            if !text.is_ascii() {
                return true;
            }
            let mut counts = std::collections::BTreeMap::new();
            for w in text.split_whitespace() {
                *counts.entry(w.to_ascii_lowercase()).or_insert(0u64) += 1;
            }
            value["frequency"] == json!(counts)
        }),
        op if op.starts_with("stats.") => op[6..].split('_').all(|key| {
            let n = match key {
                "words" => text.split_whitespace().count(),
                "unique" => text
                    .split_whitespace()
                    .collect::<std::collections::HashSet<_>>()
                    .len(),
                "digits" => text.chars().filter(char::is_ascii_digit).count(),
                "maxlen" => text
                    .split_whitespace()
                    .map(|w| w.chars().count())
                    .max()
                    .unwrap_or_default(),
                _ => return false,
            };
            value[key].as_u64() == Some(n as u64)
        }),
        _ => true,
    }
}
#[test]
fn rejects_semantically_wrong() {
    assert!(!check_statistics(
        "text.word_count",
        "a b",
        &json!({"words":0})
    ));
    assert!(!check_statistics(
        "text.frequency",
        "a b",
        &json!({"frequency":{"a":2}})
    ));
}

const FIELDS: [(&str, &str, u64); 4] = [
    ("words", "len(text.split())", 3),
    ("unique", "len(set(text.split()))", 3),
    ("digits", "sum('0' <= x <= '9' for x in text)", 0),
    ("maxlen", "max(map(len,text.split()),default=0)", 1),
];
pub fn combinations() -> Vec<String> {
    (1..16)
        .map(|mask| {
            format!(
                "stats.{}",
                FIELDS
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| mask & (1 << i) != 0)
                    .map(|(_, f)| f.0)
                    .collect::<Vec<_>>()
                    .join("_")
            )
        })
        .collect()
}
fn compile(op: &str) -> Option<Recipe> {
    if !combinations().iter().any(|x| x == op) {
        return None;
    }
    let mut expected = json!({});
    let mut expressions = vec![];
    for key in op.strip_prefix("stats.")?.split('_') {
        let (_, expr, n) = FIELDS.iter().find(|f| f.0 == key)?;
        expected[key] = json!(n);
        expressions.push(format!("{key:?}: {expr}"));
    }
    Some(Recipe {
        id: op.replace('.', "-").replace('_', "-"),
        operation: op.into(),
        expression: format!("{{{}}}", expressions.join(",")),
        expected,
    })
}
#[test]
fn only_known_combinations() {
    assert_eq!(combinations().len(), 15);
    assert!(recipe(Some("stats.words_bad")).is_none());
}
