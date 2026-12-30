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
