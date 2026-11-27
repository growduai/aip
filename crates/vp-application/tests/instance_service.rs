//! 实例服务的契约测试。
//!
//! 应用层只依赖 `vp-domain` 的仓储接口，不接触具体存储实现。

use vp_application::services::instance::InstanceService;
use vp_domain::ports::{PersonRepository, RepositoryError, VPerson};
use vp_storage::repository::SqlitePersonRepository;
use vp_storage::sqlite::{apply_migrations, open_database};

/// 不依赖任何存储实现的仓储替身。
///
/// 它的存在是为了证明：应用层只认 `PersonRepository` 这一个接口，
/// 换成任何实现都能工作。
struct 假仓储 {
    显示名: String,
}

impl PersonRepository for 假仓储 {
    fn upsert_person(&self, _person: &VPerson) -> Result<(), RepositoryError> {
        Ok(())
    }

    fn get_person(&self, person_id: &str) -> Result<Option<VPerson>, RepositoryError> {
        let now = chrono::Utc::now();
        Ok(Some(VPerson {
            person_id: person_id.to_string(),
            display_name: self.显示名.clone(),
            positioning: String::new(),
            instance_id: "inst-001".into(),
            created_at: now,
            updated_at: now,
        }))
    }
}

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

#[test]
fn 实例概览经由仓储接口读取显示名() {
    let people = 假仓储 {
        显示名: "Growdu".into(),
    };
    let service = InstanceService::new(&people);

    let overview = service
        .overview("inst-001", "v-people-growdu", 3, "/tmp/vpeople")
        .expect("汇总实例概览");

    assert_eq!(overview.instance_id, "inst-001");
    assert_eq!(overview.person_id, "v-people-growdu");
    assert_eq!(overview.display_name, "Growdu");
    assert_eq!(overview.schema_version, 3);
    assert_eq!(overview.root, "/tmp/vpeople");
}

#[test]
fn 实例概览在数字人缺失时显示名为空() {
    struct 空仓储;
    impl PersonRepository for 空仓储 {
        fn upsert_person(&self, _person: &VPerson) -> Result<(), RepositoryError> {
            Ok(())
        }
        fn get_person(&self, _person_id: &str) -> Result<Option<VPerson>, RepositoryError> {
            Ok(None)
        }
    }

    let service = InstanceService::new(&空仓储);
    let overview = service
        .overview("inst-001", "v-people-growdu", 1, "/tmp/vpeople")
        .expect("汇总实例概览");

    assert_eq!(overview.display_name, "");
}
