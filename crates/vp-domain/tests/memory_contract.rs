//! 记忆领域模型的契约测试。
//!
//! 依据 `docs/kernel.md` §2.2：记忆分六类、有四种状态，
//! 自动提取允许但**自动写入必须经人工确认**。

use vp_domain::memory::{
    MemoryEventType, MemoryItem, MemoryKind, MemoryStatus, Sensitivity,
};

fn 候选() -> MemoryItem {
    MemoryItem::new(
        "person-1",
        "m-1",
        MemoryKind::Preference,
        "用户偏好源码级分析",
    )
    .expect("记忆参数应当合法")
}

#[test]
fn 记忆恰好六类() {
    assert_eq!(MemoryKind::all().len(), 6);
}

#[test]
fn 记忆类型标识与数据库枚举一致() {
    let mut actual: Vec<&str> = MemoryKind::all().iter().map(|kind| kind.as_str()).collect();
    actual.sort_unstable();
    let mut expected = vec![
        "context",
        "experience",
        "interaction",
        "preference",
        "project",
        "reflection",
    ];
    expected.sort_unstable();

    assert_eq!(
        actual, expected,
        "六类记忆必须与数据库枚举一一对应，不多不少"
    );
}

#[test]
fn 记忆状态四种取值() {
    assert_eq!(MemoryStatus::Candidate.as_str(), "candidate");
    assert_eq!(MemoryStatus::Confirmed.as_str(), "confirmed");
    assert_eq!(MemoryStatus::Superseded.as_str(), "superseded");
    assert_eq!(MemoryStatus::Expired.as_str(), "expired");
}

#[test]
fn 自动提取的记忆先落在待确认态() {
    let item = 候选();

    assert_eq!(item.status, MemoryStatus::Candidate);
    assert_eq!(item.confirmed_by, None, "未经确认不该有确认人");
    assert_eq!(item.confirmed_at, None);
    assert!(!item.status.is_confirmed());
}

#[test]
fn 人工确认后才进入长期记忆() {
    let mut item = 候选();
    item.confirm("editor-1").expect("确认应当成功");

    assert_eq!(item.status, MemoryStatus::Confirmed);
    assert!(item.status.is_confirmed());
    assert_eq!(item.confirmed_by.as_deref(), Some("editor-1"));
    assert!(item.confirmed_at.is_some());
}

#[test]
fn 没有确认人不算确认() {
    let mut item = 候选();

    assert!(item.confirm("").is_err());
    assert!(item.confirm("   ").is_err());
    assert_eq!(item.status, MemoryStatus::Candidate);
}

#[test]
fn 已确认的记忆不能重复确认() {
    let mut item = 候选();
    item.confirm("editor-1").unwrap();

    assert!(
        item.confirm("editor-2").is_err(),
        "重复确认应当被拒绝，避免确认人被悄悄改写"
    );
    assert_eq!(item.confirmed_by.as_deref(), Some("editor-1"));
}

#[test]
fn 已确认可以被替代与失效() {
    let mut item = 候选();
    item.confirm("editor-1").unwrap();

    item.supersede().expect("替代应当成功");
    assert_eq!(item.status, MemoryStatus::Superseded);
    assert!(item.status.is_terminal());

    let mut item = 候选();
    item.confirm("editor-1").unwrap();
    item.mark_expired().expect("失效应当成功");
    assert_eq!(item.status, MemoryStatus::Expired);
    assert!(item.status.is_terminal());
}

#[test]
fn 修订已确认的记忆要重新确认() {
    let mut item = 候选();
    item.confirm("editor-1").unwrap();

    item.revise("用户偏好先给结论再解释").unwrap();

    assert_eq!(item.status, MemoryStatus::Candidate);
    assert_eq!(item.confirmed_by, None);
    assert_eq!(item.confirmed_at, None);
    assert_eq!(item.version, 2);
}

#[test]
fn 事件类型标识与数据库枚举一致() {
    assert_eq!(MemoryEventType::Created.as_str(), "created");
    assert_eq!(MemoryEventType::Confirmed.as_str(), "confirmed");
    assert_eq!(MemoryEventType::Revised.as_str(), "revised");
    assert_eq!(MemoryEventType::Merged.as_str(), "merged");
    assert_eq!(MemoryEventType::Expired.as_str(), "expired");
    assert_eq!(MemoryEventType::Deleted.as_str(), "deleted");
}

#[test]
fn 敏感级别与知识共用同一套取值() {
    assert_eq!(Sensitivity::Normal.as_str(), "normal");
    assert_eq!(Sensitivity::High.as_str(), "high");
    assert_eq!(Sensitivity::all().len(), 2);
}

#[test]
fn 记忆条目可以序列化成与数据库同形的形状() {
    let item = 候选();
    let json = serde_json::to_value(&item).unwrap();

    assert_eq!(json.get("memory_id").unwrap(), "m-1");
    assert_eq!(json.get("person_id").unwrap(), "person-1");
    assert_eq!(json.get("type").unwrap(), "preference");
    assert_eq!(json.get("status").unwrap(), "candidate");
    assert_eq!(json.get("version").unwrap(), 1);
    assert_eq!(json.get("sensitivity").unwrap(), "normal");
    assert!(json.get("confirmed_by").is_none());
}

#[test]
fn 空内容与空标识被拒绝() {
    assert!(MemoryItem::new("person-1", "m-1", MemoryKind::Context, "  ").is_err());
    assert!(MemoryItem::new("person-1", " ", MemoryKind::Context, "内容").is_err());
    assert!(MemoryItem::new("", "m-1", MemoryKind::Context, "内容").is_err());
}
