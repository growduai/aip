//! 实例服务的契约测试。
//!
//! 应用层只依赖 `vp-domain` 的仓储接口，不接触具体存储实现。

use vp_application::services::instance::InstanceService;
use vp_domain::ports::{PersonRepository, VPerson};
use vp_storage::repository::SqlitePersonRepository;
use vp_storage::sqlite::{apply_migrations, open_database};

fn 数字人() -> VPerson {
    VPerson {
        person_id: "v-people-growdu".into(),
        display_name: "Growdu".into(),
        positioning: "技术型数字人".into(),
        instance_id: "inst-001".into(),
        created_at: chrono::Utc::now(),
        updated_at: chrono::Utc::now(),
    }
}

#[test]
fn 首次创建数字人会被识别为新建() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");

    let repo = SqlitePersonRepository::new(&conn);
    let service = InstanceService::new(&repo);

    let person = 数字人();
    assert!(
        service.ensure_person(&person).expect("确保数字人存在"),
        "首次写入应报告为新建"
    );
}

#[test]
fn 已存在的数字人不会被重复报告为新建() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");

    let repo = SqlitePersonRepository::new(&conn);
    let service = InstanceService::new(&repo);

    let person = 数字人();
    assert!(service.ensure_person(&person).expect("首次确保"));
    assert!(
        !service.ensure_person(&person).expect("再次确保"),
        "已存在的数字人不得再被报告为新建"
    );
}

#[test]
fn 可以查询当前数字人() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");

    let repo = SqlitePersonRepository::new(&conn);
    let service = InstanceService::new(&repo);
    let person = 数字人();
    service.ensure_person(&person).expect("确保数字人存在");

    let current = service.current_person("v-people-growdu").expect("查询当前数字人");
    assert_eq!(current, Some(person));
}

#[test]
fn 应用层不依赖具体存储实现() {
    // 本测试存在的意义：如果有人给 vp-application 加上了 vp-storage 依赖，
    // 架构守卫 crates/vp-application/tests/workspace_layout.rs 会失败。
    // 应用层必须能只靠 vp-domain 的接口工作。
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");

    let repo = SqlitePersonRepository::new(&conn);
    // 以接口形式使用仓储。
    let people: &dyn PersonRepository = &repo;
    let service = InstanceService::new(people);
    assert!(service.ensure_person(&数字人()).expect("确保数字人存在"));
}
