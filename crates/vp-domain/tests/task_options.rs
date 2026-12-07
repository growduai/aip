//! 任务执行上下文选项的领域测试。
//!
//! 依据 `docs/ui.md` §4.6.3：用户必须能看见并调整执行上下文，
//! 不让系统在后台隐式决定。这一组选项就是界面上能调的那几项。

use vp_domain::memory::MemoryKind;
use vp_domain::task::TaskExecutionOptions;

#[test]
fn 空选项就是没有选() {
    let 选项 = TaskExecutionOptions::default();

    assert!(选项.是空的());
    assert_eq!(选项.persona_release_id, None);
    assert!(选项.knowledge_scope.is_empty());
    assert!(选项.memory_scope.is_empty());
    assert_eq!(选项.model_profile_id, None);
}

#[test]
fn 选了什么就不算空() {
    let 选项 = TaskExecutionOptions {
        persona_release_id: Some("rel-001".to_string()),
        ..Default::default()
    };

    assert!(!选项.是空的());
}

#[test]
fn 知识范围按分类判包含() {
    let 选项 = TaskExecutionOptions {
        knowledge_scope: vec!["技术".to_string(), "经验".to_string()],
        ..Default::default()
    };

    assert!(选项.知识范围包含("技术"));
    assert!(!选项.知识范围包含("时事"));
}

#[test]
fn 空知识范围就是什么都算() {
    let 选项 = TaskExecutionOptions::default();

    assert!(
        选项.知识范围包含("任何分类"),
        "没选范围就不限制，不能把知识挡在外面"
    );
}

#[test]
fn 记忆范围按类型判包含() {
    let 选项 = TaskExecutionOptions {
        memory_scope: vec![MemoryKind::Experience],
        ..Default::default()
    };

    assert!(选项.记忆范围包含(MemoryKind::Experience));
    assert!(!选项.记忆范围包含(MemoryKind::Preference));
}

#[test]
fn 空记忆范围就是什么都算() {
    let 选项 = TaskExecutionOptions::default();

    assert!(选项.记忆范围包含(MemoryKind::Preference));
}

#[test]
fn 空白项会被校验挡下来() {
    let 空白版本 = TaskExecutionOptions {
        persona_release_id: Some("   ".to_string()),
        ..Default::default()
    };
    assert!(
        空白版本.校验().is_err(),
        "空白的版本标识不该被接受"
    );

    let 空白分类 = TaskExecutionOptions {
        knowledge_scope: vec!["  ".to_string()],
        ..Default::default()
    };
    assert!(空白分类.校验().is_err(), "空白的知识分类不该被接受");

    let 空白档案 = TaskExecutionOptions {
        model_profile_id: Some(" ".to_string()),
        ..Default::default()
    };
    assert!(
        空白档案.校验().is_err(),
        "空白的模型档案标识不该被接受"
    );

    assert!(TaskExecutionOptions::default().校验().is_ok());
}

#[test]
fn 选项能存成json再读回来() {
    let 选项 = TaskExecutionOptions {
        persona_release_id: Some("rel-001".to_string()),
        knowledge_scope: vec!["技术".to_string()],
        memory_scope: vec![MemoryKind::Experience],
        model_profile_id: Some("mp-1".to_string()),
    };

    let 文本 = serde_json::to_string(&选项).expect("序列化应当成功");
    let 读回: TaskExecutionOptions = serde_json::from_str(&文本).expect("反序列化应当成功");

    assert_eq!(读回, 选项);
}
