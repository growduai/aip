use crate::error::Result;
pub(super) use aip_builtins::Recipe;
use serde_json::Value;
use std::path::Path;
#[async_trait::async_trait]
pub(super) trait Builder: Sync {
    fn recipe(&self, operation: Option<&str>) -> Option<Recipe>;
    async fn build(&self, root: &Path, recipe: Recipe) -> Result<Value>;
}
pub(super) fn provider() -> &'static dyn Builder {
    &super::builtins::generator::Templates
}
