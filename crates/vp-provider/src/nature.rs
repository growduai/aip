//! 供应方的性质：本地、远程，还是占位的假模型。
//!
//! **调用方要靠它决定能不能把资料发出去**（`docs/kernel.md` §11.2）：
//! 本机模型发的资料不出本机；远程模型发的资料要问过用户；
//! 占位的假模型给的结论不算数——不能拿它当核验依据。
//!
//! 认不出来的供应方一律当**远程**处理：宁可多问一句，
//! 也不能在用户不知情时把本地资料发出去。

use crate::mock::MOCK_PROVIDER_ID;
use crate::openai::LOCAL_PROVIDER_ID;

/// 供应方的性质。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 供应方性质 {
    /// 本机模型：资料不出本机。
    本地,
    /// 远程模型：资料要发出去。
    远程,
    /// 占位的假模型：结论不算数。
    占位,
}

/// 判一个供应方标识的性质。
pub fn 供应方性质(provider_id: &str) -> 供应方性质 {
    match provider_id {
        MOCK_PROVIDER_ID => 供应方性质::占位,
        LOCAL_PROVIDER_ID => 供应方性质::本地,
        // 认不出来的一律当远程：多问一句总比把资料发出去强。
        _ => 供应方性质::远程,
    }
}

/// 这个供应方是不是远程的。
///
/// **占位模型不算远程**：它不联网，但它也不是真模型——
/// 调用方要分清「发不发得出去」与「算不算数」两件事。
pub fn 是远程(provider_id: &str) -> bool {
    matches!(供应方性质(provider_id), 供应方性质::远程)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minimax::MINIMAX_PROVIDER_ID;

    #[test]
    fn 占位模型是占位不是本地() {
        // mock 的供应方标识也叫 "local"，但它不是真模型：
        // 拿它的结论当核验依据，等于拿假话当证据。
        assert_eq!(供应方性质(MOCK_PROVIDER_ID), 供应方性质::占位);
        assert!(!是远程(MOCK_PROVIDER_ID));
    }

    #[test]
    fn 本机推理服务是本地() {
        assert_eq!(供应方性质(LOCAL_PROVIDER_ID), 供应方性质::本地);
        assert!(!是远程(LOCAL_PROVIDER_ID));
    }

    #[test]
    fn 远程供应方是远程() {
        assert_eq!(供应方性质(MINIMAX_PROVIDER_ID), 供应方性质::远程);
        assert!(是远程(MINIMAX_PROVIDER_ID));
    }

    #[test]
    fn 认不出来的供应方按远程处理() {
        assert_eq!(供应方性质("某个没听说过的"), 供应方性质::远程);
    }
}
