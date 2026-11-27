//! 桌面端与前端之间的实例信息契约。
//!
//! 契约文件 `apps/desktop/contract/instance-info.json` 是唯一事实来源：
//! Rust 侧的序列化字段名与前端 `InstanceInfo` 接口都必须与它一致，
//! 任何一侧改动字段名，测试立刻变红。

use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::Value;
use vp_domain::ports::{PersonRepository, VPerson};
use vp_storage::bootstrap::{database_path, ensure_instance};
use vp_storage::repository::{
    OwnedKnowledgeRepository, OwnedKnowledgeSearchRepository, OwnedMemoryRepository,
    OwnedPersonaRepository, OwnedPersonRepository, OwnedTaskRepository,
};
use v_people_desktop_lib::commands::instance_info;
use v_people_desktop_lib::{AppState, InstanceInfoDto};

fn contract_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../contract/instance-info.json")
}

fn contract() -> Value {
    let raw = std::fs::read_to_string(contract_path()).expect("读取实例信息契约失败");
    serde_json::from_str(&raw).expect("解析实例信息契约失败")
}

fn sample_dto() -> InstanceInfoDto {
    InstanceInfoDto {
        instance_id: "instance-1".to_string(),
        person_id: "v-people-abcd1234".to_string(),
        display_name: "v-people".to_string(),
        schema_version: 1,
        root: "/tmp/vpeople".to_string(),
        person_created: true,
    }
}

/// 按组合根的方式搭出应用状态：初始化实例 + 打开它的仓储。
fn 启动实例(root: &std::path::Path) -> AppState {
    let instance = ensure_instance(root, "v-people").expect("初始化实例失败");
    let db_path = database_path(root);
    AppState {
        instance,
        people: Mutex::new(OwnedPersonRepository::open(&db_path).expect("打开数字人仓储")),
        persona: Mutex::new(OwnedPersonaRepository::open(&db_path).expect("打开人格仓储")),
        tasks: Mutex::new(OwnedTaskRepository::open(&db_path).expect("打开任务仓储")),
        knowledge: Mutex::new(OwnedKnowledgeRepository::open(&db_path).expect("打开知识仓储")),
        knowledge_search: Mutex::new(
            OwnedKnowledgeSearchRepository::open(&db_path).expect("打开知识检索仓储"),
        ),
        memory: Mutex::new(OwnedMemoryRepository::open(&db_path).expect("打开记忆仓储")),
    }
}

#[test]
fn 命令名与前端调用一致() {
    assert_eq!(contract()["command"], "get_instance_info");
}

#[test]
fn 序列化字段名与前端契约一致() {
    let value = serde_json::to_value(sample_dto()).expect("序列化实例信息失败");

    let mut actual: Vec<String> = value
        .as_object()
        .expect("实例信息必须是对象")
        .keys()
        .cloned()
        .collect();
    actual.sort();

    let mut expected: Vec<String> = contract()["fields"]
        .as_array()
        .expect("契约里的 fields 必须是数组")
        .iter()
        .map(|item| item.as_str().expect("字段名必须是字符串").to_string())
        .collect();
    expected.sort();

    assert_eq!(actual, expected, "实例信息字段名与前端契约不一致");
}

#[test]
fn 初始化后的实例能读出信息() {
    let root = tempfile::tempdir().expect("创建临时目录失败");
    let state = 启动实例(root.path());

    let dto = instance_info(&state).expect("汇总实例信息");
    assert_eq!(dto.display_name, "v-people");
    assert!(!dto.instance_id.is_empty());
    assert!(dto.person_id.starts_with("v-people-"));
    assert_eq!(dto.schema_version, 1);
    assert!(dto.person_created, "首次启动应当创建数字人");
}

#[test]
fn 重复初始化不重复创建数字人() {
    let root = tempfile::tempdir().expect("创建临时目录失败");

    let first = vp_storage::bootstrap::ensure_instance(root.path(), "v-people").expect("首次初始化失败");
    let second = vp_storage::bootstrap::ensure_instance(root.path(), "v-people").expect("重复初始化失败");

    assert!(first.person_created);
    assert!(!second.person_created);
    assert_eq!(first.instance_id, second.instance_id);
    assert_eq!(first.person_id, second.person_id);
}

#[test]
fn 显示名经由仓储接口实时读取() {
    // 组合根不缓存显示名：改库之后，命令必须读到新值。
    // 这条断言保证桌面壳真的走了「编排层 → 仓储接口 → 适配器」这条接缝，
    // 而不是把启动时的快照原样回吐。
    let root = tempfile::tempdir().expect("创建临时目录失败");
    let state = 启动实例(root.path());
    let instance = state.instance.clone();

    let people = state
        .people
        .lock()
        .expect("获取数字人仓储");
    people
        .upsert_person(&VPerson {
            person_id: instance.person_id.clone(),
            display_name: "改名之后".into(),
            positioning: String::new(),
            instance_id: instance.instance_id.clone(),
            created_at: chrono::Utc::now(),
            updated_at: chrono::Utc::now(),
        })
        .expect("更新数字人");
    drop(people);

    let dto = instance_info(&state).expect("汇总实例信息");
    assert_eq!(dto.display_name, "改名之后");
}
