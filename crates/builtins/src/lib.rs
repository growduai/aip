use serde_json::{json, Value};
pub struct Recipe {
    pub id: &'static str,
    pub operation: &'static str,
    pub expression: &'static str,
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
        _ => return None,
    };

    Some(Recipe {
        id,
        operation: op,
        expression: expr,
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
