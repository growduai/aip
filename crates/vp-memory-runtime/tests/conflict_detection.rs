//! 记忆冲突识别的行为测试。
//!
//! 依据 `docs/kernel.md` §4.4：Memory Runtime 的职责里有「冲突识别」。
//! 系统只做确定性召回——找出互相矛盾的候选对，判定权归人。

mod common;

use common::假记忆仓储;
use vp_domain::memory::{MemoryKind, MemorySource, MemoryStatus};
use vp_domain::ports::MemoryRepository;
use vp_memory_runtime::{ConflictKind, MemoryProposal, MemoryRuntime, MemoryTriage};

fn 提案(编号: usize, 类型: MemoryKind, 内容: &str) -> MemoryProposal {
    MemoryProposal {
        person_id: "v-people-growdu".into(),
        memory_type: 类型,
        content: 内容.into(),
        confidence: None,
        triage: MemoryTriage::Experience,
        source: MemorySource {
            source_id: format!("s-{编号}"),
            memory_id: String::new(),
            kind: "manual".into(),
            reference: None,
            occurred_at: None,
        },
    }
}

fn 运行时(仓储: &假记忆仓储) -> MemoryRuntime<'_> {
    MemoryRuntime::new(仓储)
}

#[test]
fn 语气相反的两条同类型记忆被判为极性冲突() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    运行时
        .propose(提案(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(2, MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert_eq!(冲突.len(), 1, "应当找出一对冲突");
    assert_eq!(冲突[0].kind, ConflictKind::Polarity);
}

#[test]
fn 取值不同的两条记忆被判为取值冲突() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    运行时
        .propose(提案(1, MemoryKind::Context, "每天喝三杯咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(2, MemoryKind::Context, "每天喝两杯咖啡"))
        .expect("候选应当生成");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert_eq!(冲突.len(), 1);
    assert_eq!(冲突[0].kind, ConflictKind::Value);
}

#[test]
fn 不同类型的记忆不判冲突() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    运行时
        .propose(提案(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(2, MemoryKind::Project, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert!(冲突.is_empty(), "不同类型讲的不是一回事");
}

#[test]
fn 语气一致内容不同的两条记忆不算冲突() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    运行时
        .propose(提案(1, MemoryKind::Preference, "用户偏好源码级分析"))
        .expect("候选应当生成");
    运行时
        .propose(提案(2, MemoryKind::Preference, "用户偏好图表优先"))
        .expect("候选应当生成");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert!(冲突.is_empty(), "两种偏好可以同时成立");
}

#[test]
fn 内容完全相同的两条记忆不算冲突() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    运行时
        .propose(提案(1, MemoryKind::Context, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(2, MemoryKind::Context, "用户喜欢喝咖啡"))
        .expect("候选应当生成");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert!(冲突.is_empty(), "重复不是冲突");
}

#[test]
fn 已失效的记忆不参与冲突判断() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    let 一条 = 运行时
        .propose(提案(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(2, MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");

    运行时
        .expire(&一条.memory_id, "editor-1")
        .expect("失效应当成功");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert!(冲突.is_empty(), "已失效的记忆不再参与判断");
}

#[test]
fn 已被合并的记忆不参与冲突判断() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    let 一条 = 运行时
        .propose(提案(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    let 另一条 = 运行时
        .propose(提案(2, MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");

    // 合并只对已确认的记忆有意义：候选还没进长期记忆（状态机不允许 candidate → superseded）。
    运行时
        .confirm(&一条.memory_id, "editor-1")
        .expect("确认应当成功");
    运行时
        .merge(&一条.memory_id, &另一条.memory_id, "editor-1")
        .expect("合并应当成功");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert!(冲突.is_empty(), "已被合并的记忆不再参与判断");
}

#[test]
fn 包含关系也算极性冲突() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    运行时
        .propose(提案(1, MemoryKind::Context, "我每天喝三杯咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(2, MemoryKind::Context, "我不喝咖啡"))
        .expect("候选应当生成");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert_eq!(冲突.len(), 1, "长短句也要能认出是同一件事");
    assert_eq!(冲突[0].kind, ConflictKind::Polarity);
}

#[test]
fn 否定词个数相同的两条记忆不算冲突() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    运行时
        .propose(提案(1, MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(2, MemoryKind::Preference, "用户不喜欢喝茶"))
        .expect("候选应当生成");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert!(冲突.is_empty(), "语气一致的两条记忆不冲突");
}

#[test]
fn 只看这个数字人的记忆() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    // 别人也有一对冲突记忆：查我的数字人时只能拿到我这一对。
    let mut 别人的一 = 提案(3, MemoryKind::Preference, "用户喜欢喝咖啡");
    别人的一.person_id = "v-people-别人".into();
    运行时.propose(别人的一).expect("候选应当生成");
    let mut 别人的二 = 提案(4, MemoryKind::Preference, "用户不喜欢喝咖啡");
    别人的二.person_id = "v-people-别人".into();
    运行时.propose(别人的二).expect("候选应当生成");

    let 我的一 = 运行时
        .propose(提案(5, MemoryKind::Context, "我每天喝三杯咖啡"))
        .expect("候选应当生成");
    let 我的二 = 运行时
        .propose(提案(6, MemoryKind::Context, "我不喝咖啡"))
        .expect("候选应当生成");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert_eq!(冲突.len(), 1, "只应当拿到我这一对冲突");
    let 涉及: Vec<&str> = vec![冲突[0].left_id.as_str(), 冲突[0].right_id.as_str()];
    assert!(涉及.contains(&我的一.memory_id.as_str()));
    assert!(涉及.contains(&我的二.memory_id.as_str()));
}

#[test]
fn 已确认与待确认的记忆之间也能检出冲突() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    let 一条 = 运行时
        .propose(提案(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    运行时
        .confirm(&一条.memory_id, "editor-1")
        .expect("确认应当成功");
    运行时
        .propose(提案(2, MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert_eq!(冲突.len(), 1, "待确认的候选也会跟已确认的记忆冲突");
}

#[test]
fn 冲突按相似度从高到低排列() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    运行时
        .propose(提案(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(2, MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(3, MemoryKind::Context, "每天喝三杯咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(4, MemoryKind::Context, "每天喝两杯咖啡"))
        .expect("候选应当生成");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert_eq!(冲突.len(), 2);
    assert!(
        冲突[0].similarity >= 冲突[1].similarity,
        "相似度高的排前面"
    );
}

#[test]
fn 冲突只涉及同一数字人的同类型记忆() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    let 一条 = 运行时
        .propose(提案(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    let 另一条 = 运行时
        .propose(提案(2, MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert_eq!(冲突.len(), 1);
    let 涉及: Vec<&str> = vec![冲突[0].left_id.as_str(), 冲突[0].right_id.as_str()];
    assert!(涉及.contains(&一条.memory_id.as_str()));
    assert!(涉及.contains(&另一条.memory_id.as_str()));
}

#[test]
fn 仓储里查不到的记忆不会出现在冲突里() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    let 一条 = 运行时
        .propose(提案(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(2, MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");

    仓储
        .delete_item(&一条.memory_id)
        .expect("删除应当成功");

    let 冲突 = 运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    assert!(冲突.is_empty(), "删掉的记忆不再参与判断");
}

#[test]
fn 确认过的记忆状态不变() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    let 一条 = 运行时
        .propose(提案(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    运行时
        .propose(提案(2, MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");

    运行时
        .detect_conflicts("v-people-growdu")
        .expect("冲突识别应当成功");

    let 读回 = 仓储
        .load_item(&一条.memory_id)
        .expect("读回应当成功")
        .expect("记忆还在");
    assert_eq!(读回.status, MemoryStatus::Candidate, "识别冲突不改变记忆");
}

#[test]
fn 保留一条已确认的记忆会让另一条被取代() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    let 一条 = 运行时
        .propose(提案(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    let 另一条 = 运行时
        .propose(提案(2, MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");
    运行时
        .confirm(&一条.memory_id, "editor-1")
        .expect("确认应当成功");
    运行时
        .confirm(&另一条.memory_id, "editor-1")
        .expect("确认应当成功");

    运行时
        .resolve_conflict(&一条.memory_id, &另一条.memory_id, "editor-1")
        .expect("裁决应当成功");

    let 保留 = 仓储
        .load_item(&一条.memory_id)
        .expect("读回应当成功")
        .expect("记忆还在");
    let 被取代 = 仓储
        .load_item(&另一条.memory_id)
        .expect("读回应当成功")
        .expect("记忆还在");
    assert_eq!(保留.status, MemoryStatus::Confirmed);
    assert_eq!(被取代.status, MemoryStatus::Superseded);
}

#[test]
fn 保留一条候选会先确认它并拒绝另一条候选() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    let 一条 = 运行时
        .propose(提案(1, MemoryKind::Preference, "用户喜欢喝咖啡"))
        .expect("候选应当生成");
    let 另一条 = 运行时
        .propose(提案(2, MemoryKind::Preference, "用户不喜欢喝咖啡"))
        .expect("候选应当生成");

    运行时
        .resolve_conflict(&一条.memory_id, &另一条.memory_id, "editor-1")
        .expect("裁决应当成功");

    let 保留 = 仓储
        .load_item(&一条.memory_id)
        .expect("读回应当成功")
        .expect("记忆还在");
    assert_eq!(保留.status, MemoryStatus::Confirmed, "保留的候选要进长期记忆");
    assert_eq!(保留.confirmed_by.as_deref(), Some("editor-1"));

    assert!(
        仓储.load_item(&另一条.memory_id).expect("读回应当成功").is_none(),
        "被拒绝的候选应当被删掉"
    );
}

#[test]
fn 裁决不存在的记忆会报错() {
    let 仓储 = 假记忆仓储::new();
    let 运行时 = 运行时(&仓储);

    assert!(运行时.resolve_conflict("m-不存在", "m-也没有", "editor-1").is_err());
}
