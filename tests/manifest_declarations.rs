//! 各能力包的清单声明自检：操作声明必须与 operations 一致且合法。
use std::path::Path;

fn manifest_path(capability: &str) -> Option<std::path::PathBuf> {
    let path = Path::new("..").join(capability).join("capability.toml");
    path.is_file().then_some(path)
}

fn check(capability: &str) {
    let Some(path) = manifest_path(capability) else {
        eprintln!("[skip] {capability} 未检出，跳过清单自检");
        return;
    };
    let body = std::fs::read_to_string(&path).unwrap();
    let value: toml::Value =
        toml::from_str(&body).unwrap_or_else(|e| panic!("{} 解析失败：{e}", path.display()));
    let operations: Vec<String> = value
        .get("operations")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|i| i.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    assert!(
        !operations.is_empty(),
        "{} 未声明 operations",
        path.display()
    );
    let specs = value.get("operation_specs").and_then(|v| v.as_table());
    for (operation, declaration) in specs.into_iter().flatten() {
        assert!(
            operations.iter().any(|op| op == operation),
            "{}: {operation} 未在 operations 中声明",
            path.display()
        );
        if let Some(external) = declaration.get("external").and_then(|v| v.as_str()) {
            assert!(
                matches!(external, "none" | "publish"),
                "{}: {operation} 的 external 非法：{external}",
                path.display()
            );
            if external == "publish" {
                assert!(
                    declaration.get("platforms").is_some(),
                    "{}: {operation} 属于发布类，必须声明 platforms",
                    path.display()
                );
                assert!(
                    declaration.get("account").and_then(|v| v.as_bool()) == Some(true),
                    "{}: {operation} 属于发布类，必须声明 account",
                    path.display()
                );
            }
        }
        if declaration.get("account").and_then(|v| v.as_bool()) == Some(true) {
            assert!(
                declaration.get("platforms").is_some(),
                "{}: {operation} 需要账号凭据，必须声明 platforms",
                path.display()
            );
        }
    }
}

#[test]
fn capability_manifests_declare_operations_consistently() {
    for capability in ["aid", "aiu", "aiv", "aik"] {
        check(capability);
    }
}
