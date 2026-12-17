//! 凭据库适配器。M0 为显式未实现（§12.4 红线：没有 OS 凭据库就拒绝配置远程
//! profile，绝不提供文件回退）；真实 keychain 后端随后续里程碑接入。

use crate::ports::secret::{SecretError, SecretStore};

pub struct NoneStore;

impl SecretStore for NoneStore {
    fn get(&self, cred_ref: &str) -> Result<String, SecretError> {
        Err(SecretError::Unavailable(format!(
            "OS 凭据库访问尚未实现，无法读取 {cred_ref}；远程带鉴权后端暂不可用"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn none_store_always_errors() {
        let s = NoneStore;
        let err = s.get("os-keychain:vpeople/x").unwrap_err();
        assert!(matches!(err, SecretError::Unavailable(_)));
    }
}
