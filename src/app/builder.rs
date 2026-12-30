use crate::error::Result;
use serde_json::Value;
use std::path::Path;
pub(super) struct Recipe {
    pub id: &'static str,
    pub operation: &'static str,
    pub expression: &'static str,
    pub expected: Value,
}
#[async_trait::async_trait]
pub(super) trait Builder: Sync {
    fn recipe(&self, operation: Option<&str>) -> Option<Recipe>;
    async fn build(&self, root: &Path, recipe: Recipe) -> Result<Value>;
}
pub(super) fn provider() -> &'static dyn Builder {
    &super::builtins::generator::Templates
}
