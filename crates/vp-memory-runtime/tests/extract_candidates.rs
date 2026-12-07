//! 记忆候选提取的集成测试。
//!
//! 依据 `docs/kernel.md` §2.2.6：提取是规则式的，每条规则认得出自己的句式，
//! 外部事实归知识库不产候选。
//!
//! 这里不依赖任何存储实现：提取器是纯函数，换成任何输入都该有同样的结果。

mod common;

use common::假记忆仓储;
use vp_domain::conversation::{Message, MessageRole};
use vp_domain::memory::{MemoryKind, MemoryStatus};
use vp_domain::ports::MemoryRepository;
use vp_memory_runtime::{MemoryRuntime, 提取候选};

use vp_memory_runtime::MemoryCandidate;

/// 造一条用户消息。
fn 用户消息(标识: &str, 正文: &str) -> Message {
    Message::new(标识, "conv-1", MessageRole::User, 正文, 0).expect("消息参数应当合法")
}

/// 造一条数字人消息。
fn 助手消息(标识: &str, 正文: &str) -> Message {
    Message::new(标识, "conv-1", MessageRole::Assistant, 正文, 1).expect("消息参数应当合法")
}

/// 提取第一条候选。
fn 第一条(消息: &[Message]) -> Option<MemoryCandidate> {
    提取候选(消息).into_iter().next()
}

#[test]
fn 显式记住是长期上下文() {
    let 候选 = 第一条(&[用户消息("m-1", "记住我用的是中英混排的标点")]).expect("应当产出候选");

    assert_eq!(候选.rule, "显式记住");
    assert_eq!(候选.memory_type, MemoryKind::Context);
    assert_eq!(候选.content, "记住我用的是中英混排的标点");
}

#[test]
fn 偏好陈述是用户偏好() {
    let 候选 = 第一条(&[用户消息("m-1", "我喜欢先给结论再解释")]).expect("应当产出候选");

    assert_eq!(候选.rule, "偏好陈述");
    assert_eq!(候选.memory_type, MemoryKind::Preference);
}

#[test]
fn 长期要求是用户偏好() {
    let 候选 = 第一条(&[用户消息("m-1", "以后都用中文回答")]).expect("应当产出候选");

    assert_eq!(候选.rule, "长期要求");
    assert_eq!(候选.memory_type, MemoryKind::Preference);
}

#[test]
fn 项目背景归项目类() {
    let 候选 = 第一条(&[用户消息("m-1", "我在做一个本地知识库工具")]).expect("应当产出候选");

    assert_eq!(候选.rule, "项目背景");
    assert_eq!(候选.memory_type, MemoryKind::Project);
}

#[test]
fn 工具上下文归长期上下文() {
    let 候选 = 第一条(&[用户消息("m-1", "我在用 Rust 写命令行工具")]).expect("应当产出候选");

    assert_eq!(候选.rule, "工具上下文");
    assert_eq!(候选.memory_type, MemoryKind::Context);
}

#[test]
fn 反复做法归经验() {
    let 候选 = 第一条(&[用户消息("m-1", "我通常先看测试再改代码")]).expect("应当产出候选");

    assert_eq!(候选.rule, "反复做法");
    assert_eq!(候选.memory_type, MemoryKind::Experience);
}

#[test]
fn 自述属性归长期上下文() {
    let 候选 = 第一条(&[用户消息("m-1", "我的名字是周更")]).expect("应当产出候选");

    assert_eq!(候选.rule, "自述属性");
    assert_eq!(候选.memory_type, MemoryKind::Context);
}

#[test]
fn 置信度随规则强度不同() {
    let 强 = 第一条(&[用户消息("m-1", "记住我的工位在三层")]).expect("应当产出候选");
    let 弱 = 第一条(&[用户消息("m-1", "我的名字是周更")]).expect("应当产出候选");

    assert!(强.confidence > 弱.confidence, "强句式的置信度要高");
    assert!(强.confidence < 1.0, "置信度不能一律是 1.0");
    assert!(弱.confidence > 0.0);
}

#[test]
fn 长句降一档置信度() {
    let 短句 = 第一条(&[用户消息("m-1", "我喜欢简洁的回答")]).expect("应当产出候选");
    let 长句 = 第一条(&[用户消息(
        "m-2",
        "我喜欢写代码的时候先把整个项目的目录结构打印出来看一眼这样心里踏实一些再动手改代码",
    )])
    .expect("应当产出候选");

    assert!(
        长句.confidence < 短句.confidence,
        "长句里想记的那部分不明确，置信度要降：{} vs {}",
        长句.confidence,
        短句.confidence
    );
}

#[test]
fn 版本事实归知识库不产候选() {
    let 候选 = 提取候选(&[用户消息("m-1", "PostgreSQL 的版本是 16")]);

    assert!(候选.is_empty(), "外部事实不进记忆：{候选:?}");
}

#[test]
fn 官方文档说法归知识库不产候选() {
    let 候选 = 提取候选(&[用户消息("m-1", "官方文档说这个接口需要显式开启")]);

    assert!(候选.is_empty(), "外部事实不进记忆：{候选:?}");
}

#[test]
fn 第三方陈述归知识库不产候选() {
    let 候选 = 提取候选(&[用户消息("m-1", "据说下个版本会重写调度器")]);

    assert!(候选.is_empty(), "外部事实不进记忆：{候选:?}");
}

#[test]
fn 用户自述的工具链版本不是外部事实() {
    // 「我的」在触发词之前：说的是用户自己的工具链，是上下文不是外部事实。
    let 候选 = 提取候选(&[用户消息("m-1", "我的 Rust 版本是 1.80")]);

    assert_eq!(候选.len(), 1, "自述不是事实：{候选:?}");
    assert_eq!(候选[0].rule, "自述属性");
    assert_eq!(候选[0].memory_type, MemoryKind::Context);
}

#[test]
fn 只看用户消息() {
    let 候选 = 提取候选(&[助手消息("m-1", "记住我喜欢简洁的表达")]);

    assert!(
        候选.is_empty(),
        "数字人自己的话不是用户的记忆：{候选:?}"
    );
}

#[test]
fn 疑问句不产候选() {
    let 候选 = 提取候选(&[用户消息("m-1", "你喜欢我的回答风格吗？")]);

    assert!(候选.is_empty(), "提问不是陈述：{候选:?}");
}

#[test]
fn 短句不产候选() {
    let 候选 = 提取候选(&[用户消息("m-1", "好的")]);

    assert!(候选.is_empty(), "短句没有可记的内容：{候选:?}");
}

#[test]
fn 候选带来源消息标识() {
    let 候选 = 第一条(&[用户消息("msg-42", "我喜欢先给结论")]).expect("应当产出候选");

    assert_eq!(候选.source_message_id, "msg-42");
    assert_eq!(候选.source_conversation_id, "conv-1");
    assert!(候选.occurred_at.is_some());
}

#[test]
fn 同一句话重复出现只产一条候选() {
    let 候选 = 提取候选(&[
        用户消息("m-1", "我喜欢先给结论"),
        用户消息("m-2", "我喜欢先给结论"),
    ]);

    assert_eq!(候选.len(), 1, "重复内容不重复产候选：{候选:?}");
}

#[test]
fn 一条消息里的多句话分开判定() {
    let 候选 = 提取候选(&[用户消息(
        "m-1",
        "记住我住在北京。以后都用中文回答。PostgreSQL 的版本是 16。",
    )]);

    assert_eq!(候选.len(), 2, "三句话里两句是候选：{候选:?}");
    assert_eq!(候选[0].rule, "显式记住");
    assert_eq!(候选[1].rule, "长期要求");
}

#[test]
fn 提取出来的候选落在待确认态() {
    // 依据 `docs/kernel.md` §2.2.5：自动提取只产出候选，
    // 进长期记忆必须经人工确认。
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);

    let 提取 = runtime
        .从消息提取("v-people-growdu", &[用户消息("m-1", "我喜欢先给结论")])
        .expect("提取应当成功");

    assert_eq!(提取.len(), 1);
    assert_eq!(提取[0].item.status, MemoryStatus::Candidate);
    assert_eq!(提取[0].item.confirmed_by, None);
    assert_eq!(提取[0].rule, "偏好陈述");
    assert_eq!(提取[0].source_message_id, "m-1");
}

#[test]
fn 提取的候选记着来源消息() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);

    let 提取 = runtime
        .从消息提取("v-people-growdu", &[用户消息("m-1", "我喜欢先给结论")])
        .expect("提取应当成功");

    let 来源 = repo
        .list_sources(&提取[0].item.memory_id)
        .expect("读来源应当成功");
    assert_eq!(来源.len(), 1);
    assert_eq!(来源[0].kind, "conversation");
    assert_eq!(来源[0].reference.as_deref(), Some("m-1"));
}

#[test]
fn 提取的事件记着命中的规则名() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);

    let 提取 = runtime
        .从消息提取("v-people-growdu", &[用户消息("m-1", "我喜欢先给结论")])
        .expect("提取应当成功");

    let 事件 = repo
        .list_events(&提取[0].item.memory_id)
        .expect("读事件应当成功");
    assert_eq!(事件.len(), 1);
    assert_eq!(事件[0].payload.as_deref(), Some("偏好陈述"));
    assert_eq!(事件[0].actor.as_deref(), Some("auto"));
}

#[test]
fn 重复提取不堆重复候选() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);
    let 消息 = [用户消息("m-1", "我喜欢先给结论")];

    let 第一次 = runtime
        .从消息提取("v-people-growdu", &消息)
        .expect("第一次提取应当成功");
    let 第二次 = runtime
        .从消息提取("v-people-growdu", &消息)
        .expect("第二次提取应当成功");

    assert_eq!(第一次.len(), 1);
    assert_eq!(第二次.len(), 0, "同样的话不重复产候选");
}

#[test]
fn 提取不碰已确认的记忆() {
    let repo = 假记忆仓储::new();
    let runtime = MemoryRuntime::new(&repo);

    let 提取 = runtime
        .从消息提取("v-people-growdu", &[用户消息("m-1", "我喜欢先给结论")])
        .expect("提取应当成功");
    runtime
        .confirm(&提取[0].item.memory_id, "editor-1")
        .expect("确认应当成功");

    let 再提取 = runtime
        .从消息提取("v-people-growdu", &[用户消息("m-1", "我喜欢先给结论")])
        .expect("再次提取应当成功");

    assert_eq!(再提取.len(), 0, "已有同样内容的记忆不再重复提");
}
