//! 标识符与哈希工具（detailed-design §0.3）。

use sha2::{Digest, Sha256};

/// UUIDv7（时间有序），用于 person_id / conversation_id / task_id / run_id 等。
pub fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
}

/// UTC ISO-8601（RFC3339）时间戳。
pub fn now_iso() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .expect("rfc3339 format")
}

/// sha256 十六进制（小写），对象存储与哈希绑定审批共用。
pub fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex::encode(h.finalize())
}

/// 4 位随机后缀（slug + 后缀的 ID 形态，§0.3；取 UUIDv7 尾部随机段防同毫秒碰撞）。
pub fn short_suffix() -> String {
    let s = new_id().replace('-', "");
    s[s.len() - 4..].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_v7_shaped() {
        let a = new_id();
        let b = new_id();
        assert_ne!(a, b);
        assert_eq!(a.len(), 36);
        assert_eq!(a.split('-').next().unwrap().len(), 8);
    }

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn iso_timestamp_parses_back() {
        let s = now_iso();
        let parsed =
            time::OffsetDateTime::parse(&s, &time::format_description::well_known::Rfc3339);
        assert!(parsed.is_ok(), "bad timestamp: {s}");
    }
}
