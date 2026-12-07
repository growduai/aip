//! 架构布局守卫。
//!
//! 断言工作区结构与 crate 依赖方向符合 `docs/kernel.md` §8 的规定。
//!
//! 这些约束不是风格偏好，而是「人格治理不被绕过」「UI 不碰存储」
//! 「Runtime 走接口而不是具体实现」这三条安全属性的结构化表达。
//! 依赖一旦被破坏，相应的测试不会失败，但这里会。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// `docs/kernel.md` §8 规定的 crates/ 目录下的 crate 全集。
const EXPECTED_CRATES: &[&str] = &[
    "vp-common",
    "vp-domain",
    "vp-storage",
    "vp-provider",
    "vp-persona-runtime",
    "vp-agent-runtime",
    "vp-knowledge-runtime",
    "vp-memory-runtime",
    "vp-expression-runtime",
    "vp-governance-runtime",
    "vp-task-runtime",
    "vp-executor-runtime",
    "vp-application",
];

/// 八个运行时 crate。
const RUNTIME_CRATES: &[&str] = &[
    "vp-persona-runtime",
    "vp-agent-runtime",
    "vp-knowledge-runtime",
    "vp-memory-runtime",
    "vp-expression-runtime",
    "vp-governance-runtime",
    "vp-task-runtime",
    "vp-executor-runtime",
];

/// 具体存储实现的 crate，只有它允许直接依赖数据库驱动。
const STORAGE_CRATE: &str = "vp-storage";

/// 桌面端壳：仓库里唯一的组合根。
const DESKTOP_SHELL: &str = "apps/desktop/src-tauri";

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("定位工作区根目录")
}

fn parse_toml(path: &Path) -> toml::Value {
    let raw = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("读取 {} 失败: {e}", path.display()));
    toml::from_str(&raw).unwrap_or_else(|e| panic!("解析 {} 失败: {e}", path.display()))
}

fn workspace_members() -> Vec<String> {
    let doc = parse_toml(&workspace_root().join("Cargo.toml"));
    doc["workspace"]["members"]
        .as_array()
        .expect("workspace.members 必须是数组")
        .iter()
        .map(|v| v.as_str().expect("成员路径必须是字符串").to_string())
        .collect()
}

/// 某个 crate 声明的全部依赖名（含 dev/build 依赖）。
fn crate_deps(crate_name: &str) -> BTreeSet<String> {
    let manifest = workspace_root()
        .join("crates")
        .join(crate_name)
        .join("Cargo.toml");
    let doc = parse_toml(&manifest);
    let mut deps = BTreeSet::new();
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(table) = doc.get(section).and_then(|v| v.as_table()) {
            for (name, _) in table.iter() {
                deps.insert(name.clone());
            }
        }
    }
    deps
}

/// 生产依赖中的内部 crate。
///
/// 只看 `[dependencies]`：测试期的 dev-dependency 不构成运行时依赖方向。
fn internal_deps(crate_name: &str) -> BTreeSet<String> {
    let manifest = workspace_root().join("crates").join(crate_name).join("Cargo.toml");
    let doc = parse_toml(&manifest);
    let mut deps = BTreeSet::new();
    if let Some(table) = doc.get("dependencies").and_then(|v| v.as_table()) {
        for (name, _) in table.iter() {
            deps.insert(name.clone());
        }
    }
    deps.into_iter().filter(|d| d.starts_with("vp-")).collect()
}

/// 生产依赖 + 测试依赖中的内部 crate。
///
/// 「必要依赖」用这个口径判定：测试要能拿到真实实现。
fn all_internal_deps(crate_name: &str) -> BTreeSet<String> {
    crate_deps(crate_name)
        .into_iter()
        .filter(|d| d.starts_with("vp-"))
        .collect()
}

#[test]
fn 工作区声明了十三个crate() {
    let members = workspace_members();
    let declared: BTreeSet<String> = members
        .iter()
        .filter_map(|m| m.strip_prefix("crates/").map(|s| s.to_string()))
        .collect();

    let expected: BTreeSet<String> = EXPECTED_CRATES.iter().map(|s| s.to_string()).collect();

    assert_eq!(
        declared, expected,
        "workspace.members 与 docs/kernel.md §8 的 crate 清单不一致"
    );
}

#[test]
fn 每个crate都有清单与库根() {
    for name in EXPECTED_CRATES {
        let dir = workspace_root().join("crates").join(name);
        assert!(dir.join("Cargo.toml").exists(), "{name} 缺少 Cargo.toml");
        assert!(dir.join("src/lib.rs").exists(), "{name} 缺少 src/lib.rs");
    }
}

#[test]
fn 通用层不依赖任何内部crate() {
    assert!(
        internal_deps("vp-common").is_empty(),
        "vp-common 必须零内部依赖，实测 {:?}",
        internal_deps("vp-common")
    );
}

#[test]
fn 领域层不依赖界面与具体供应商() {
    let deps = internal_deps("vp-domain");

    assert!(
        !deps.contains("vp-provider"),
        "vp-domain 不得直接依赖具体模型供应商（docs/kernel.md §8.1 约束 2）"
    );
    assert!(
        !deps.contains("vp-storage"),
        "vp-domain 不得依赖具体存储实现"
    );
    assert!(
        !crate_deps("vp-domain").contains("tauri"),
        "vp-domain 不得依赖界面框架（docs/kernel.md §8.1 约束 1）"
    );
}

#[test]
fn 运行时通过接口而非具体存储() {
    for name in RUNTIME_CRATES {
        let deps = internal_deps(name);
        assert!(
            !deps.contains(STORAGE_CRATE),
            "{name} 不得直接依赖 {STORAGE_CRATE}，必须通过 vp-domain 的仓储接口（docs/kernel.md §8.1 约束 3）"
        );
        assert!(
            !crate_deps(name).contains("tauri"),
            "{name} 不得依赖界面框架（docs/kernel.md §8.1 约束 6）"
        );
    }
}

#[test]
fn 供应商适配器不定义人格() {
    let deps = internal_deps("vp-provider");
    assert!(
        !deps.contains("vp-persona-runtime"),
        "vp-provider 不得依赖人格运行时，Provider Adapter 不定义人格（docs/kernel.md §8.1 约束 4）"
    );
    assert!(
        !deps.contains("vp-governance-runtime"),
        "vp-provider 不得依赖治理运行时，Provider 不参与人格发布"
    );
}

#[test]
fn 只有存储层可以直接依赖数据库驱动() {
    for name in EXPECTED_CRATES {
        let deps = crate_deps(name);
        let touches_db = deps.contains("rusqlite") || deps.contains("sqlx");
        if *name == STORAGE_CRATE {
            assert!(touches_db, "{STORAGE_CRATE} 应当依赖数据库驱动");
        } else {
            assert!(
                !touches_db,
                "{name} 不得直接依赖数据库驱动；只有 {STORAGE_CRATE} 可以（docs/kernel.md §8.1 约束 5）"
            );
        }
    }
}

#[test]
fn 编排层不依赖界面与具体存储() {
    let deps = internal_deps("vp-application");

    assert!(
        !deps.contains("vp-storage"),
        "vp-application 应通过接口与运行时协作，不直接依赖具体存储实现"
    );
    assert!(
        !crate_deps("vp-application").contains("tauri"),
        "vp-application 不得依赖界面框架"
    );
}

/// 必要的内部依赖：每条都对应 `docs/kernel.md` 里一条不可省略的依赖关系。
/// 空骨架不满足本断言，因此本守卫在「只有壳没有接线」时是红的。
const REQUIRED_INTERNAL_DEPS: &[(&str, &[&str])] = &[
    ("vp-domain", &["vp-common"]),
    ("vp-storage", &["vp-domain", "vp-common"]),
    ("vp-provider", &["vp-common"]),
    ("vp-persona-runtime", &["vp-domain", "vp-common"]),
    ("vp-agent-runtime", &["vp-domain", "vp-common", "vp-persona-runtime"]),
    ("vp-knowledge-runtime", &["vp-domain", "vp-common"]),
    ("vp-memory-runtime", &["vp-domain", "vp-common"]),
    ("vp-expression-runtime", &["vp-domain", "vp-common"]),
    ("vp-governance-runtime", &["vp-domain", "vp-common"]),
    ("vp-task-runtime", &["vp-domain", "vp-common"]),
    (
        "vp-application",
        &[
            "vp-domain",
            "vp-common",
            "vp-persona-runtime",
            "vp-task-runtime",
            "vp-governance-runtime",
        ],
    ),
];

#[test]
fn 必要的内部依赖齐备() {
    for (crate_name, required) in REQUIRED_INTERNAL_DEPS {
        let deps = all_internal_deps(crate_name);
        let missing: Vec<&&str> = required.iter().filter(|d| !deps.contains(**d)).collect();
        assert!(
            missing.is_empty(),
            "{crate_name} 缺少必要依赖 {missing:?}，实测依赖 {deps:?}"
        );
    }
}

#[test]
fn 人格运行时是智能体获取人格的唯一入口() {
    // docs/kernel.md §4.2：Agent Runtime 必须通过 Persona Runtime 获取人格上下文，
    // 不能自行构造另一套人格定义。
    let agent_deps = all_internal_deps("vp-agent-runtime");
    assert!(
        agent_deps.contains("vp-persona-runtime"),
        "vp-agent-runtime 必须依赖 vp-persona-runtime 获取人格上下文"
    );
}

#[test]
fn 桌面壳是唯一的组合根() {
    // 组合根要同时接住编排层与具体存储实现——这正是「编排层不依赖具体存储」
    // 这条约束得以成立的前提：这个接缝只允许存在一份。
    let manifest = workspace_root().join(DESKTOP_SHELL).join("Cargo.toml");
    assert!(manifest.exists(), "缺少桌面端壳 {DESKTOP_SHELL}");

    let doc = parse_toml(&manifest);
    let deps: BTreeSet<String> = doc["dependencies"]
        .as_table()
        .expect("桌面壳必须有依赖表")
        .keys()
        .cloned()
        .collect();

    assert!(
        deps.contains("vp-application"),
        "桌面壳必须依赖编排层 {DESKTOP_SHELL}"
    );
    assert!(
        deps.contains("vp-storage"),
        "桌面壳必须依赖具体存储实现，负责装配仓储 {DESKTOP_SHELL}"
    );
    assert!(
        !deps.contains("rusqlite") && !deps.contains("sqlx"),
        "桌面壳不得直接依赖数据库驱动，只能经由 vp-storage（docs/kernel.md §8.1 约束 5）"
    );

    // 其余 crate 都不得既依赖编排层又依赖具体存储，否则接缝会散落到多处。
    for name in EXPECTED_CRATES {
        let deps = internal_deps(name);
        assert!(
            !(deps.contains("vp-application") && deps.contains("vp-storage")),
            "{name} 同时依赖编排层与具体存储，组合职责只允许出现在 {DESKTOP_SHELL}"
        );
    }
}
