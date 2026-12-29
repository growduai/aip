//! 能力操作登记由清单声明：宿主不内置能力、平台与外部影响。
#![cfg(unix)]

use aip::app::capability;
use sha2::{Digest, Sha256};
use std::{os::unix::fs::PermissionsExt, path::Path};

fn sha(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

fn fixture(root: &Path, id: &str) -> std::path::PathBuf {
    let cap = root.join(id);
    std::fs::create_dir_all(cap.join("bin")).unwrap();
    let output = b"fixture artifact\n";
    let output_hash = sha(output);
    let program = format!(
        "#!/bin/sh\npayload=$(cat)\nrid=$(printf '%s' \"$payload\" | sed -n 's/.*\"request_id\":\"\\([^\"]*\\)\".*/\\1/p')\nmkdir -p out\nprintf 'fixture artifact\\n' > out/result.txt\nprintf '{{\"protocol\":1,\"request_id\":\"%s\",\"ok\":true,\"artifacts\":[{{\"kind\":\"document\",\"path\":\"out/result.txt\",\"sha256\":\"{output_hash}\"}}]}}' \"$rid\"\n"
    );
    let entry = cap.join("bin/fixture");
    std::fs::write(&entry, program).unwrap();
    let mut perms = std::fs::metadata(&entry).unwrap().permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(&entry, perms).unwrap();
    std::fs::write(
        cap.join("capability.toml"),
        format!(
            "id=\"{id}\"\nversion=\"0.1.0\"\nprotocol=1\nentry=\"bin/fixture\"\noperations=[\"thing.publish\",\"thing.check\"]\npermissions=[\"input.read\",\"output.write\"]\n\n[operation_specs.\"thing.check\"]\ntitle=\"只读检查\"\nplatforms=[\"demo\"]\nexternal=\"none\"\n\n[operation_specs.\"thing.publish\"]\ntitle=\"提交\"\nplatforms=[\"demo\"]\nexternal=\"publish\"\nreview=true\naccount=true\naccount_prefix=\"dm\"\naccount_length=4\n"
        ),
    )
    .unwrap();
    cap
}

#[tokio::test]
async fn operation_specs_come_from_installed_manifest() {
    let temp = tempfile::tempdir().unwrap();
    let workspace = temp.path().join("ws");
    aip::app::workspace::init(&workspace, false).await.unwrap();
    let pool = aip::app::open_workspace(&workspace).await.unwrap();
    let dir = temp.path().join("extensions");
    std::fs::create_dir_all(&dir).unwrap();
    let cap = fixture(&dir, "thing");
    let installed = capability::load(&cap).unwrap();
    capability::install(&pool, &installed).await.unwrap();

    // 未启用时按操作找不到提供者。
    assert!(capability::provider_for(&pool, "thing.publish")
        .await
        .unwrap()
        .is_none());
    capability::set_enabled(&pool, "thing", true).await.unwrap();
    assert!(capability::provider_for(&pool, "thing.publish")
        .await
        .unwrap()
        .is_none());
    for perm in ["input.read", "output.write"] {
        capability::grant_installed(&pool, "thing", perm, "user")
            .await
            .unwrap();
    }
    let (id, version) = capability::ensure_provider(&pool, "thing.publish")
        .await
        .unwrap();
    assert_eq!(id, "thing");
    assert_eq!(version, "0.1.0");

    // 操作规格来自清单声明，宿主没有内置登记。
    let spec = aip::app::operations::spec(&pool, "thing", "thing.publish")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(spec.platforms, vec!["demo".to_string()]);
    assert_eq!(spec.external, "publish");
    assert!(spec.review);
    assert!(spec.account);
    assert_eq!(spec.account_prefix.as_deref(), Some("dm"));
    assert_eq!(spec.account_length, Some(4));

    // 平台与凭据规则同样来自声明。
    let platforms = aip::app::operations::platforms(&pool).await.unwrap();
    assert!(platforms.contains(&"demo".to_string()));
    let rule = aip::app::operations::account_rule(&pool, "demo")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(rule, (Some("dm".to_string()), Some(4)));

    // 平台不匹配时拒绝，说明限制由清单决定。
    assert!(aip::app::operations::platform_error(&spec, "other").is_some());
    assert!(aip::app::operations::platform_error(&spec, "demo").is_none());
    pool.close().await;
}

#[tokio::test]
async fn manifest_rejects_specs_without_declared_operation() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("extensions");
    std::fs::create_dir_all(&dir).unwrap();
    let cap = fixture(&dir, "broken");
    std::fs::write(
        cap.join("capability.toml"),
        "id=\"broken\"\nversion=\"0.1.0\"\nprotocol=1\nentry=\"bin/fixture\"\noperations=[\"thing.check\"]\n\n[operation_specs.\"thing.other\"]\ntitle=\"未声明\"\n",
    )
    .unwrap();
    let error = capability::load(&cap).unwrap_err().to_string();
    assert!(error.contains("未在 operations 中声明"), "{error}");
}
