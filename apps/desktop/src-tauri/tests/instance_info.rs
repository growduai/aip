//! 桌面端与前端之间的实例信息契约。
//!
//! 契约文件 `apps/desktop/contract/instance-info.json` 是唯一事实来源：
//! Rust 侧的序列化字段名与前端 `InstanceInfo` 接口都必须与它一致，
//! 任何一侧改动字段名，测试立刻变红。

use std::path::PathBuf;

use serde_json::Value;
use v_people_desktop_lib::InstanceInfoDto;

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
    let info = vp_storage::bootstrap::ensure_instance(root.path(), "v-people").expect("初始化实例失败");

    let dto = InstanceInfoDto::from(&info);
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
