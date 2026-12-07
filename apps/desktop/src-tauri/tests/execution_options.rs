//! 创作任务的执行上下文选项的端到端测试。
//!
//! 依据 `docs/ui.md` §4.6.3：用户必须能看见并调整执行上下文。
//! 这一组断言的是「用户选的东西真的被用上了」：
//! 选了哪一版人格、哪几类知识、哪几种记忆、哪个模型档案，
//! 执行上下文里就应该是它们。

mod common;

use v_people_desktop_lib::knowledge::{
    import_knowledge_of, reindex_knowledge_of, ImportKnowledgeRequest,
};
use v_people_desktop_lib::memory::{confirm_memory_of, propose_memory_of, ProposeMemoryRequest};
use v_people_desktop_lib::settings::save_provider_config_of;
use v_people_desktop_lib::studio::{
    create_studio_task_of, get_artifact_provenance_of, run_studio_task_of,
};
use v_people_desktop_lib::task::get_task_detail_of;
use vp_domain::memory::MemoryKind;
use vp_domain::settings::{ModelProfile, ProviderConfig, ProviderKind};
use vp_domain::task::TaskExecutionOptions;

/// 导入一条知识，返回它落库后的标识。
fn 导知识(
    state: &v_people_desktop_lib::AppState,
    标识: &str,
    分类: &str,
    正文: &str,
) -> String {
    let 结果 = import_knowledge_of(
        state,
        ImportKnowledgeRequest {
            title: format!("{标识} 标题"),
            knowledge_type: 分类.to_string(),
            content: 正文.to_string(),
            source_uri: format!("file:///notes/{标识}.md"),
            source_locator: None,
            sensitivity: vp_domain::knowledge::Sensitivity::Normal,
            valid_from: None,
            valid_until: None,
            needs_human: None,
            // 语义核验（L2）默认关着：`None` 是「跟随全局默认」
            // （`docs/kernel.md` §2.7.4）。
            enable_semantic_verification: None,
        },
    )
    .expect("导入知识应当成功");

    // 检索走的是全文索引，导入之后要把索引建起来才检得到。
    reindex_knowledge_of(state).expect("重建索引应当成功");
    结果.item.knowledge_id
}

/// 落一条已确认的记忆。
fn 落记忆(
    state: &v_people_desktop_lib::AppState,
    类型: MemoryKind,
    内容: &str,
) -> String {
    let 候选 = propose_memory_of(
        state,
        ProposeMemoryRequest {
            memory_type: 类型,
            content: 内容.to_string(),
            confidence: Some(0.9),
            triage: vp_memory_runtime::MemoryTriage::Experience,
            source_kind: "conversation".to_string(),
            source_reference: None,
        },
    )
    .expect("提记忆候选应当成功");
    confirm_memory_of(state, 候选.memory_id.clone(), None).expect("确认记忆应当成功");
    候选.memory_id
}

#[test]
fn 选了知识范围就只检索该分类() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    // 全文检索按空白切词：中文整句就是一个 token，
    // 正文与提问得用同一个词才检得到。
    let 技术条目 = 导知识(&state, "kn-tech", "技术", "逻辑解码的执行器");
    let 生活条目 = 导知识(&state, "kn-life", "生活", "逻辑解码的执行器");

    let 选项 = TaskExecutionOptions {
        knowledge_scope: vec!["技术".to_string()],
        ..Default::default()
    };

    let task = create_studio_task_of(
        &state,
        "article".into(),
        "逻辑解码的执行器".into(),
        Some(选项),
    )
    .expect("建任务应当成功");
    run_studio_task_of(&state, task.task_id.clone()).expect("跑任务应当成功");

    let 详情 = get_task_detail_of(&state, task.task_id).expect("读任务详情");
    let 产物 = 详情.artifacts.first().expect("要有产物");
    let 溯源 = get_artifact_provenance_of(&state, 产物.artifact_id.clone())
        .expect("读溯源")
        .expect("产物要有溯源");

    let 引用: Vec<String> = 溯源
        .claim_refs
        .iter()
        .map(|条目| 条目.knowledge_id.clone())
        .collect();
    assert!(
        引用.contains(&技术条目),
        "范围内的知识要能被引用：{引用:?}"
    );
    assert!(
        !引用.contains(&生活条目),
        "范围外的知识不该混进来：{引用:?}"
    );
}

#[test]
fn 选了记忆范围就只带该类型的记忆() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 经验 = 落记忆(
        &state,
        MemoryKind::Experience,
        "用户研究逻辑解码的执行器实现",
    );
    let 偏好 = 落记忆(
        &state,
        MemoryKind::Preference,
        "用户偏好：逻辑解码的文章要简洁",
    );

    let 选项 = TaskExecutionOptions {
        memory_scope: vec![MemoryKind::Experience],
        ..Default::default()
    };

    let task = create_studio_task_of(
        &state,
        "article".into(),
        "逻辑解码的执行器".into(),
        Some(选项),
    )
    .expect("建任务应当成功");
    run_studio_task_of(&state, task.task_id.clone()).expect("跑任务应当成功");

    let 详情 = get_task_detail_of(&state, task.task_id).expect("读任务详情");
    let 上下文 = 详情.context.expect("执行上下文应当已经落库");

    let 选中: Vec<String> = 上下文
        .memory_selection
        .iter()
        .map(|条目| 条目.memory_id.clone())
        .collect();
    assert!(
        选中.contains(&经验),
        "范围内的记忆要进上下文：{选中:?}"
    );
    assert!(
        !选中.contains(&偏好),
        "范围外的记忆不该进上下文：{选中:?}"
    );
}

#[test]
fn 选了模型档案就按档案跑() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    save_provider_config_of(
        &state,
        ProviderConfig::new("local", "本机 mock", ProviderKind::Llm).expect("供应方参数应当合法"),
    )
    .expect("保存供应方应当成功");

    let mut 档案 = ModelProfile::new("mp-1", "local", "mock-text-tuned").expect("档案参数应当合法");
    档案.temperature = Some(0.3);
    v_people_desktop_lib::settings::save_model_profile_of(&state, 档案).expect("保存档案应当成功");

    let 选项 = TaskExecutionOptions {
        model_profile_id: Some("mp-1".to_string()),
        ..Default::default()
    };

    let task = create_studio_task_of(
        &state,
        "article".into(),
        "写一篇技术文章".into(),
        Some(选项),
    )
    .expect("建任务应当成功");
    run_studio_task_of(&state, task.task_id.clone()).expect("跑任务应当成功");

    let 详情 = get_task_detail_of(&state, task.task_id).expect("读任务详情");
    let 上下文 = 详情.context.expect("执行上下文应当已经落库");

    assert_eq!(上下文.model_id, "mock-text-tuned", "要按档案里的模型跑");
    assert_eq!(
        上下文.model_parameters.get("temperature").map(String::as_str),
        Some("0.3"),
        "档案里的参数也要跟着进上下文"
    );
}

#[test]
fn 选了别家供应方的模型档案会被拒() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    save_provider_config_of(
        &state,
        ProviderConfig::new("other", "别家供应方", ProviderKind::Llm).expect("供应方参数应当合法"),
    )
    .expect("保存供应方应当成功");
    v_people_desktop_lib::settings::save_model_profile_of(
        &state,
        ModelProfile::new("mp-other", "other", "别人的模型").expect("档案参数应当合法"),
    )
    .expect("保存档案应当成功");

    let 选项 = TaskExecutionOptions {
        model_profile_id: Some("mp-other".to_string()),
        ..Default::default()
    };

    let task = create_studio_task_of(
        &state,
        "article".into(),
        "写一篇技术文章".into(),
        Some(选项),
    )
    .expect("建任务应当成功");

    let 结果 = run_studio_task_of(&state, task.task_id);
    assert!(
        结果.is_err(),
        "挑了别家供应方的档案却让本机 mock 来生成，溯源就成了假话"
    );
}

#[test]
fn 选了不存在的人格版本跑不起来() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 选项 = TaskExecutionOptions {
        persona_release_id: Some("rel-不存在".to_string()),
        ..Default::default()
    };

    let task = create_studio_task_of(
        &state,
        "article".into(),
        "写一篇技术文章".into(),
        Some(选项),
    )
    .expect("建任务应当成功");

    assert!(
        run_studio_task_of(&state, task.task_id).is_err(),
        "选了不存在的人格版本就不该跑起来"
    );
}

#[test]
fn 选项会跟着任务落库() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    let 选项 = TaskExecutionOptions {
        persona_release_id: Some("rel-001".to_string()),
        knowledge_scope: vec!["技术".to_string()],
        ..Default::default()
    };

    let task = create_studio_task_of(
        &state,
        "article".into(),
        "写一篇技术文章".into(),
        Some(选项.clone()),
    )
    .expect("建任务应当成功");

    assert_eq!(
        task.execution_options,
        Some(选项.clone()),
        "选项要跟着任务落库，隔一会儿才跑还是同一份"
    );

    // 从库里再读一遍：真正落下去才算数。
    let 详情 = get_task_detail_of(&state, task.task_id.clone()).expect("读任务详情");
    assert_eq!(
        详情.task.execution_options,
        Some(选项),
        "选项要能从库里读回来"
    );
}
