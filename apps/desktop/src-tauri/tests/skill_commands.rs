//! 桌面端技能命令的集成测试。
//!
//! 覆盖 V1.2 §13 清单第 10 项「至少两个可用 Skill」：
//! 技能要能在界面上列出、启停，版本也要看得见。

mod common;

use v_people_desktop_lib::skill::{
    list_skill_versions_of, list_skills_of, save_skill_of, toggle_skill_of,
};
use vp_domain::skill::{Skill, SkillVersion};

fn 技能(id: &str, 显示名: &str) -> Skill {
    Skill::new(id, 显示名, "写一篇技术文章").expect("技能参数应当合法")
}

#[test]
fn 技能能列出来() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    save_skill_of(&state, 技能("skill-article", "文章创作")).expect("保存技能应当成功");
    save_skill_of(&state, 技能("skill-chat", "日常对话")).expect("保存技能应当成功");

    let 列表 = list_skills_of(&state, false).expect("列技能应当成功");
    assert_eq!(列表.len(), 2);
    assert!(列表.iter().any(|项| 项.skill_id == "skill-article"));
}

#[test]
fn 技能能启停() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    save_skill_of(&state, 技能("skill-article", "文章创作")).expect("保存技能应当成功");

    let 停用 = toggle_skill_of(&state, "skill-article", false).expect("停用应当成功");
    assert!(!停用.enabled);
    assert_eq!(list_skills_of(&state, true).unwrap().len(), 0);
    assert_eq!(list_skills_of(&state, false).unwrap().len(), 1);

    let 启用 = toggle_skill_of(&state, "skill-article", true).expect("启用应当成功");
    assert!(启用.enabled);
    assert_eq!(list_skills_of(&state, true).unwrap().len(), 1);
}

#[test]
fn 启停不存在的技能会报错() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    assert!(toggle_skill_of(&state, "不存在的技能", true).is_err());
}

#[test]
fn 技能版本能列出来() {
    let root = tempfile::tempdir().expect("创建临时目录");
    let state = common::状态(root.path());

    save_skill_of(&state, 技能("skill-article", "文章创作")).expect("保存技能应当成功");

    let 版本 = SkillVersion::new("sv-1", "skill-article", "1.1.0").expect("版本参数应当合法");
    v_people_desktop_lib::skill::save_skill_version_of(&state, 版本).expect("保存版本应当成功");

    let 列表 = list_skill_versions_of(&state, "skill-article").expect("列版本应当成功");
    assert_eq!(列表.len(), 1);
    assert_eq!(列表[0].version, "1.1.0");
}

/// 壳里实际注册的技能命令。
const REGISTERED_COMMANDS: &[&str] = &[
    "list_skills",
    "save_skill",
    "save_skill_version",
    "toggle_skill",
    "list_skill_versions",
];

fn contract_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../contract/skill.json")
}

#[test]
fn 契约文件里的命令与注册的命令一一对应() {
    let raw = std::fs::read_to_string(contract_path()).expect("读取技能契约文件失败");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("解析技能契约文件失败");
    let commands = value["commands"].as_object().expect("契约里必须有 commands");

    for (key, name) in commands {
        let name = name.as_str().expect("命令名必须是字符串");
        assert!(
            REGISTERED_COMMANDS.contains(&name),
            "契约里的 {key} 指向未注册的命令 {name}"
        );
    }

    for name in REGISTERED_COMMANDS {
        assert!(
            commands.values().any(|value| value.as_str() == Some(*name)),
            "已注册的命令 {name} 没有写进契约文件"
        );
    }
}
