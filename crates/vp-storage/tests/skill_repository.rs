//! 技能与技能版本仓储的集成测试。
//!
//! 覆盖 P3-C7a：技能注册与版本。
//! 执行上下文固定的是技能版本，所以「取到哪个版本」必须准确
//! （`docs/kernel.md` §13.4）。

use vp_domain::skill::{Skill, SkillVersion};
use vp_domain::ports::SkillRepository;
use vp_storage::repository::SqliteSkillRepository;
use vp_storage::sqlite::{apply_migrations, open_database};

fn 数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");
    (dir, conn)
}

fn 技能(id: &str) -> Skill {
    Skill::new(id, "技术文章", "写一篇技术文章").expect("技能参数应当合法")
}

fn 版本(id: &str, skill_id: &str, version: &str) -> SkillVersion {
    SkillVersion::new(id, skill_id, version).expect("版本参数应当合法")
}

#[test]
fn 技能可以存取() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSkillRepository::new(&conn);

    let mut skill = 技能("skill-001");
    skill.input_schema = Some("{\"type\":\"object\"}".into());
    skill.output_schema = Some("{\"type\":\"string\"}".into());
    skill.permissions = Some("fs:read".into());
    repo.save_skill(&skill).expect("保存技能应当成功");

    let 读回 = repo
        .load_skill("skill-001")
        .expect("读取应当成功")
        .expect("技能还在");
    assert_eq!(读回.skill_id, "skill-001");
    assert_eq!(读回.display_name, "技术文章");
    assert_eq!(读回.description, "写一篇技术文章");
    assert_eq!(读回.input_schema.as_deref(), Some("{\"type\":\"object\"}"));
    assert_eq!(读回.output_schema.as_deref(), Some("{\"type\":\"string\"}"));
    assert_eq!(读回.permissions.as_deref(), Some("fs:read"));
    assert!(读回.enabled);
}

#[test]
fn 技能覆盖保存() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSkillRepository::new(&conn);

    repo.save_skill(&技能("skill-001")).expect("保存技能应当成功");

    let mut 新的 = 技能("skill-001");
    新的.display_name = "改过的名字".into();
    新的.disable();
    repo.save_skill(&新的).expect("覆盖保存应当成功");

    let 读回 = repo
        .load_skill("skill-001")
        .expect("读取应当成功")
        .expect("技能还在");
    assert_eq!(读回.display_name, "改过的名字");
    assert!(!读回.enabled);
}

#[test]
fn 找不到的技能读回为空() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSkillRepository::new(&conn);

    assert!(repo.load_skill("不存在").expect("读取应当成功").is_none());
}

#[test]
fn 技能列表可只看启用的() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSkillRepository::new(&conn);

    let mut 启用 = 技能("skill-001");
    启用.display_name = "启用的".into();
    repo.save_skill(&启用).expect("保存技能应当成功");

    let mut 停用 = 技能("skill-002");
    停用.display_name = "停用的".into();
    停用.disable();
    repo.save_skill(&停用).expect("保存技能应当成功");

    let 全部 = repo.list_skills(false).expect("列出应当成功");
    assert_eq!(全部.len(), 2);

    let 只启用 = repo.list_skills(true).expect("列出应当成功");
    assert_eq!(只启用.len(), 1);
    assert_eq!(只启用[0].skill_id, "skill-001");
}

#[test]
fn 技能版本可以存取() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSkillRepository::new(&conn);

    repo.save_skill(&技能("skill-001")).expect("保存技能应当成功");

    let mut version = 版本("sv-001", "skill-001", "1.0.0");
    version.workflow = Some("检索 → 写作".into());
    repo.save_version(&version).expect("保存版本应当成功");

    let 读回 = repo
        .load_version("sv-001")
        .expect("读取应当成功")
        .expect("版本还在");
    assert_eq!(读回.skill_version_id, "sv-001");
    assert_eq!(读回.skill_id, "skill-001");
    assert_eq!(读回.version, "1.0.0");
    assert_eq!(读回.workflow.as_deref(), Some("检索 → 写作"));
    assert!(读回.enabled);
}

#[test]
fn 技能版本覆盖保存() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSkillRepository::new(&conn);

    repo.save_skill(&技能("skill-001")).expect("保存技能应当成功");
    repo.save_version(&版本("sv-001", "skill-001", "1.0.0"))
        .expect("保存版本应当成功");

    let mut 新的 = 版本("sv-001", "skill-001", "1.1.0");
    新的.disable();
    repo.save_version(&新的).expect("覆盖保存应当成功");

    let 读回 = repo
        .load_version("sv-001")
        .expect("读取应当成功")
        .expect("版本还在");
    assert_eq!(读回.version, "1.1.0");
    assert!(!读回.enabled);
}

#[test]
fn 版本按版本号从新到旧排列() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSkillRepository::new(&conn);

    repo.save_skill(&技能("skill-001")).expect("保存技能应当成功");
    for (id, version) in [
        ("sv-1", "1.0.0"),
        ("sv-2", "1.10.0"),
        ("sv-3", "1.2.0"),
        ("sv-4", "1.0.0-beta"),
    ] {
        repo.save_version(&版本(id, "skill-001", version))
            .expect("保存版本应当成功");
    }

    let 列表 = repo.list_versions("skill-001").expect("读取应当成功");
    let 版本号: Vec<&str> = 列表.iter().map(|v| v.version.as_str()).collect();
    assert_eq!(
        版本号,
        vec!["1.10.0", "1.2.0", "1.0.0", "1.0.0-beta"],
        "版本号要按点分数字比较，不是按字符串"
    );
}

#[test]
fn 版本列表只属于该技能() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSkillRepository::new(&conn);

    repo.save_skill(&技能("skill-001")).expect("保存技能应当成功");
    repo.save_skill(&技能("skill-002")).expect("保存技能应当成功");
    repo.save_version(&版本("sv-1", "skill-001", "1.0.0"))
        .expect("保存版本应当成功");
    repo.save_version(&版本("sv-2", "skill-002", "2.0.0"))
        .expect("保存版本应当成功");

    let 列表 = repo.list_versions("skill-001").expect("读取应当成功");
    assert_eq!(列表.len(), 1);
    assert_eq!(列表[0].skill_id, "skill-001");
}

#[test]
fn 最新版本取最新的可用版本() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSkillRepository::new(&conn);

    repo.save_skill(&技能("skill-001")).expect("保存技能应当成功");
    repo.save_version(&版本("sv-1", "skill-001", "1.0.0"))
        .expect("保存版本应当成功");
    repo.save_version(&版本("sv-2", "skill-001", "2.0.0"))
        .expect("保存版本应当成功");

    // 最新的 3.0.0 被停用，不该被选中。
    let mut 停用 = 版本("sv-3", "skill-001", "3.0.0");
    停用.disable();
    repo.save_version(&停用).expect("保存版本应当成功");

    let 最新 = repo
        .latest_version("skill-001")
        .expect("读取应当成功")
        .expect("应当有可用版本");
    assert_eq!(最新.version, "2.0.0");
}

#[test]
fn 没有可用版本时最新版本为空() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSkillRepository::new(&conn);

    repo.save_skill(&技能("skill-001")).expect("保存技能应当成功");

    let mut 停用 = 版本("sv-1", "skill-001", "1.0.0");
    停用.disable();
    repo.save_version(&停用).expect("保存版本应当成功");

    assert!(repo
        .latest_version("skill-001")
        .expect("读取应当成功")
        .is_none());
}

#[test]
fn 版本不能挂在不存在的技能上() {
    let (_dir, conn) = 数据库();
    let repo = SqliteSkillRepository::new(&conn);

    // skill_versions.skill_id 有外键。
    let 结果 = repo.save_version(&版本("sv-1", "不存在的技能", "1.0.0"));
    assert!(结果.is_err(), "外键不满足时应当报错");
}
