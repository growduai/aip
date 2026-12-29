//! 外部操作的确认与去重。业务适配器只提供操作、输入摘要和非敏感选项。
use super::operations::OperationSpec;
use crate::{
    error::{AipError, Result},
    ids,
};
use serde_json::{json, Value};

pub fn attach(
    spec: &OperationSpec,
    person: &str,
    inputs: &[&str],
    options: &mut Value,
) -> Result<String> {
    let id = ids::new_id();
    let key = ids::sha256_hex(&serde_json::to_vec(&(
        person,
        &spec.operation,
        inputs,
        &options,
    ))?);
    options["confirmation"] = json!({"intent_id":id,"idempotency_key":key});
    Ok(id)
}

pub fn lock_key(spec: &OperationSpec, person: &str, options: &Value) -> Result<Option<String>> {
    if let Some(message) = super::operations::confirmation_error(spec, options) {
        return Err(AipError::Usage(message));
    }
    if spec.external != "publish" {
        return Ok(None);
    }
    let key = &options["confirmation"]["idempotency_key"];
    Ok(Some(ids::sha256_hex(&serde_json::to_vec(&(
        person,
        &spec.operation,
        key,
    ))?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equivalent_requests_share_a_lock_but_not_an_intent() {
        let mut spec:OperationSpec=serde_json::from_value(json!({"operation":"example.send","capability":"demo","title":"send","description":"","input_kinds":[],"platforms":[],"external":"publish","review":true})).unwrap();
        assert!(lock_key(&spec, "a", &json!({})).is_err());
        let mut a = json!({"account":"one"});
        let mut b = a.clone();
        let first = attach(&spec, "a", &["doc", "cover"], &mut a).unwrap();
        assert_ne!(
            first,
            attach(&spec, "a", &["doc", "cover"], &mut b).unwrap()
        );
        assert_eq!(
            lock_key(&spec, "a", &a).unwrap(),
            lock_key(&spec, "a", &b).unwrap()
        );
        let mut c = json!({"account":"one"});
        attach(&spec, "a", &["doc", "new-cover"], &mut c).unwrap();
        assert_ne!(
            lock_key(&spec, "a", &a).unwrap(),
            lock_key(&spec, "a", &c).unwrap()
        );
        spec.external = "none".into();
        assert_eq!(lock_key(&spec, "a", &a).unwrap(), None);
    }
}
