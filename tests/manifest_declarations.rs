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

/// 流水线声明自检：阶段顺序、阶段引用的操作与人工门都要与清单一致。
///
/// **为什么**：流水线由能力方描述，宿主只校验。若能力方漏声明、引用了不存在的操作，
/// 或流水线的审核门与 `operation_specs` 打架，宿主不会发现——流程就会在半路断掉。
fn check_pipelines(capability: &str) {
    let Some(path) = manifest_path(capability) else {
        eprintln!("[skip] {capability} 未检出，跳过流水线自检");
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
    let pipelines = value
        .get("pipelines")
        .and_then(|v| v.as_table())
        .unwrap_or_else(|| panic!("{} 未声明 pipelines", path.display()));
    assert!(
        !pipelines.is_empty(),
        "{} 的 pipelines 为空",
        path.display()
    );

    let mut covered: Vec<String> = Vec::new();
    for (name, pipeline) in pipelines {
        assert!(
            !name.is_empty()
                && name.bytes().all(|b| b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || b == b'-'
                    || b == b'_'),
            "{}: 流水线名非法：{name}",
            path.display()
        );
        let stages = pipeline
            .get("stages")
            .and_then(|v| v.as_array())
            .unwrap_or_else(|| panic!("{}: 流水线 {name} 没有 stages", path.display()));
        assert!(
            !stages.is_empty(),
            "{}: 流水线 {name} 没有阶段",
            path.display()
        );
        let mut ids: Vec<String> = Vec::new();
        for stage in stages {
            let id = stage.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let operation = stage
                .get("operation")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            assert!(
                !id.is_empty()
                    && id.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_'
                    }),
                "{}: 流水线 {name} 的阶段名非法：{id}",
                path.display()
            );
            assert!(
                !ids.contains(&id.to_string()),
                "{}: 流水线 {name} 的阶段名重复：{id}",
                path.display()
            );
            ids.push(id.to_string());
            assert!(
                operations.iter().any(|op| op == operation),
                "{}: 流水线 {name} 的阶段 {id} 引用了未声明的操作 {operation}",
                path.display()
            );
            covered.push(operation.to_string());
            // 阶段的人工门与操作声明必须一致：两处说法不同，宿主不知道听谁的。
            let declared_review = value
                .get("operation_specs")
                .and_then(|v| v.get(operation))
                .and_then(|v| v.get("review"))
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let stage_review = stage
                .get("review")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            assert_eq!(
                declared_review,
                stage_review,
                "{}: 流水线 {name} 的阶段 {id} 的审核门与 {operation} 的声明不一致",
                path.display()
            );
        }
    }
    for operation in &operations {
        assert!(
            covered.contains(operation),
            "{}: 操作 {operation} 没有出现在任何流水线阶段里",
            path.display()
        );
    }
}

#[test]
fn capability_manifests_declare_operations_consistently() {
    for capability in ["aid", "aiu", "aiv", "aik"] {
        check(capability);
    }
}

#[test]
fn capability_manifests_declare_pipelines_consistently() {
    for capability in ["aid", "aiu", "aiv", "aik"] {
        check_pipelines(capability);
    }
}
