//! 技能注册与版本的契约测试。
//!
//! 对应 `docs/kernel.md` §13.4：P3 交付技能注册，
//! 产物要能追溯实际使用的 Skill 版本。

use vp_domain::skill::{Skill, SkillError, SkillVersion, SkillVersionError};

#[test]
fn 技能注册要有标识名与说明() {
    let skill = Skill::new("skill-article", "技术文章", "按大纲写一篇技术文章")
        .expect("技能参数应当合法");

    assert_eq!(skill.skill_id, "skill-article");
    assert_eq!(skill.display_name, "技术文章");
    assert!(skill.enabled);
}

#[test]
fn 技能缺项时被拒绝() {
    assert_eq!(
        Skill::new(" ", "名", "说明").unwrap_err(),
        SkillError::EmptySkillId
    );
    assert_eq!(
        Skill::new("s-1", "", "说明").unwrap_err(),
        SkillError::EmptyDisplayName
    );
    assert_eq!(
        Skill::new("s-1", "名", "").unwrap_err(),
        SkillError::EmptyDescription
    );
}

#[test]
fn 技能可以停用() {
    let mut skill = Skill::new("s-1", "名", "说明").unwrap();
    skill.disable();
    assert!(!skill.enabled);
}

#[test]
fn 技能版本能进执行上下文() {
    let version = SkillVersion::new("sv-1", "s-1", "1.2.0").expect("版本参数应当合法");

    let 引用 = version.as_ref();
    assert_eq!(引用.skill_id, "s-1");
    assert_eq!(引用.version, "1.2.0");
}

#[test]
fn 版本号按数字段比较() {
    let a = SkillVersion::new("sv-a", "s-1", "1.9.0").unwrap();
    let b = SkillVersion::new("sv-b", "s-1", "1.10.0").unwrap();
    assert!(b.is_newer_than(&a));
    assert!(!a.is_newer_than(&b));
}

#[test]
fn 版本缺项时被拒绝() {
    assert_eq!(
        SkillVersion::new("", "s-1", "1.0.0").unwrap_err(),
        SkillVersionError::EmptySkillVersionId
    );
    assert_eq!(
        SkillVersion::new("sv-1", "s-1", " ").unwrap_err(),
        SkillVersionError::EmptyVersion
    );
}

#[test]
fn 技能与版本可以序列化往返() {
    let skill = Skill::new("s-1", "名", "说明").unwrap();
    let json = serde_json::to_string(&skill).unwrap();
    let 读回: Skill = serde_json::from_str(&json).unwrap();
    assert_eq!(读回, skill);

    let version = SkillVersion::new("sv-1", "s-1", "1.0.0").unwrap();
    let json = serde_json::to_string(&version).unwrap();
    let 读回: SkillVersion = serde_json::from_str(&json).unwrap();
    assert_eq!(读回, version);
}
