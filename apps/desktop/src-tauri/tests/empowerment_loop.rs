//! 「越攒越多」这条线的端到端测试。
//!
//! 把整条链走一遍：建人格 → 发消息 → 固化为技能 → 批准 → 发布 → 启用
//! → 再发消息（用沉淀的技能）→ 技能版本进了执行上下文。
//!
//! 单点都测过了，整链没测过——链子上哪一环断了，只有走一遍才知道。

use vp_domain::ports::TaskRepository;
use v_people_desktop_lib::chat::{
    create_conversation_of, send_message_of, send_message_with_skill_of,
};
use v_people_desktop_lib::governance::{
    approve_governance_proposal_of, propose_skill_from_task_of, publish_skill_proposal_of,
};
use v_people_desktop_lib::skill::toggle_skill_of;

mod common;

#[test]
fn 做完一件事能沉淀成技能并被选中() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    // 1. 建人格——没有生效的人格版本，对话跑不起来。
    common::发布人格(&state);

    // 2. 发一条消息，产生一次任务。
    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    let 结局 = send_message_of(
        &state,
        conversation.conversation_id.clone(),
        "逻辑解码怎么用？".into(),
    )
    .expect("发送应当成功");
    let 任务号 = 结局.task.task_id.clone();

    // 3. 固化为技能：生成一条提案（不自动入库）。
    let 提案 = propose_skill_from_task_of(&state, &任务号).expect("提出技能提案");
    assert_eq!(提案.scope, "skill", "提案落在技能这个范围上");

    // 4. 人批准。
    approve_governance_proposal_of(&state, &提案.proposal_id, "human:owner").expect("批准提案");

    // 5. 发布：技能与技能版本落库。
    let 发布 = publish_skill_proposal_of(&state, &提案.proposal_id).expect("发布技能提案");
    let 技能号 = 发布.skill_id.clone();

    // 6. 启用它——默认是停用的，启用了才会被挑中。
    let 启用 = toggle_skill_of(&state, &技能号, true).expect("启用技能");
    assert!(启用.enabled, "启用后该能用");

    // 7. 再发一条消息，明确指定用这个沉淀的技能。
    let 第二轮 = send_message_with_skill_of(
        &state,
        conversation.conversation_id.clone(),
        "再来一次".into(),
        Some(技能号.clone()),
    )
    .expect("发送应当成功");

    // 8. 执行上下文里记着这次用的是哪个技能的哪一版。
    let 上下文 = state
        .tasks
        .lock()
        .expect("锁住任务仓储")
        .load_context(&第二轮.task.task_id)
        .expect("读取应当成功")
        .expect("上下文已经落库");

    assert!(
        上下文.skill_versions.iter().any(|版本| 版本.skill_id == 技能号),
        "指定的技能要进执行上下文：{:?}",
        上下文.skill_versions
    );
}

#[test]
fn 沉淀的技能默认停用_不抢正常对话() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());
    common::发布人格(&state);

    let conversation = create_conversation_of(&state, None).expect("开一段对话");
    let 结局 = send_message_of(
        &state,
        conversation.conversation_id.clone(),
        "逻辑解码怎么用？".into(),
    )
    .expect("发送应当成功");

    let 提案 = propose_skill_from_task_of(&state, &结局.task.task_id).expect("提出技能提案");
    approve_governance_proposal_of(&state, &提案.proposal_id, "human:owner").expect("批准提案");
    let 发布 = publish_skill_proposal_of(&state, &提案.proposal_id).expect("发布技能提案");

    // 停用状态下，它不参与挑技能——正常对话还是用原来的做法。
    let 第二轮 = send_message_of(
        &state,
        conversation.conversation_id.clone(),
        "再来一次".into(),
    )
    .expect("发送应当成功");

    let 上下文 = state
        .tasks
        .lock()
        .expect("锁住任务仓储")
        .load_context(&第二轮.task.task_id)
        .expect("读取应当成功")
        .expect("上下文已经落库");

    assert!(
        !上下文.skill_versions.iter().any(|版本| 版本.skill_id == 发布.skill_id),
        "停用的沉淀技能不该被挑中：{:?}",
        上下文.skill_versions
    );
    assert!(
        !上下文.skill_versions.is_empty(),
        "正常对话还是要用原来的做法，不能谁都不用：{:?}",
        上下文.skill_versions
    );
}
