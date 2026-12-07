//! v-people 通用基础类型：错误类型、公共常量与工具。不依赖任何内部 crate。
//!
//! 这一层放**多个 crate 都要用**的东西：自己实现一份，
//! 各处各写一遍就会漂——校验和算法换了一次，
//! 写入侧和读取侧就对不上了（`docs/kernel.md` §2.3.3 的执行上下文要能比）。

use sha2::{Digest, Sha256};

/// 内容摘要：sha256 的十六进制小写。
///
/// 摘要只说明「是不是同一份内容」，不说明内容是什么。
/// 写进去的摘要和读出来对不上，就是内容被改过了。
pub fn 内容摘要(字节: &[u8]) -> String {
    let mut 摘要器 = Sha256::new();
    摘要器.update(字节);
    摘要器
        .finalize()
        .iter()
        .map(|字节| format!("{字节:02x}"))
        .collect()
}

/// 文本摘要：按 UTF-8 字节算 sha256。
pub fn 文本摘要(文本: &str) -> String {
    内容摘要(文本.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 同样的字节得到同样的摘要() {
        assert_eq!(内容摘要(b"abc"), 内容摘要(b"abc"));
    }

    #[test]
    fn 不同的字节得到不同的摘要() {
        assert_ne!(内容摘要(b"abc"), 内容摘要(b"abd"));
    }

    #[test]
    fn 摘要是六十四位十六进制() {
        let 摘要 = 文本摘要("v-people");
        assert_eq!(摘要.len(), 64);
        assert!(摘要.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn 已知向量算得出固定的摘要() {
        // 固定向量：算法换了的话这里立刻炸，省得写到一半才发现。
        assert_eq!(
            文本摘要("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
