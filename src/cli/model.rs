//! `vp model` 命令（detailed-design §14.1）：configure/list/test。
//! 密钥不走参数：--credential-ref 只接受凭据引用，真实凭据库 M0 未实现。

use crate::app::model;
use crate::cli::print_ok;
use crate::config::ModelProfile;
use crate::error::{Result, VpeopleError};

pub fn prompt(field: &str, default: Option<&str>) -> Result<String> {
    use std::io::Write;
    let d = default.unwrap_or("");
    print!("{field} [{d}]：");
    std::io::stdout().flush()?;
    let mut line = String::new();
    std::io::stdin().read_line(&mut line)?;
    let v = line.trim().to_string();
    Ok(if v.is_empty() { d.to_string() } else { v })
}

pub async fn configure(
    pool: &sqlx::SqlitePool,
    id: Option<String>,
    provider: Option<String>,
    endpoint: Option<String>,
    model: Option<String>,
    credential_ref: Option<String>,
    json: bool,
) -> Result<()> {
    let id = match id {
        Some(v) => v,
        None => prompt("profile id", None)?,
    };
    let provider = match provider {
        Some(v) => v,
        None => prompt(
            "provider（mock/openai-compatible/ollama）",
            Some("ollama"),
        )?,
    };
    let endpoint = match endpoint {
        Some(v) => Some(v),
        None if provider == "mock" => None,
        None => Some(prompt("endpoint（到 /v1 的 base；ollama 可留空用默认）", None)?),
    };
    let endpoint = endpoint.filter(|s| !s.is_empty());
    let model = match model {
        Some(v) => v,
        None => prompt("模型 ID（如 qwen2.5:7b）", None)?,
    };
    if model.trim().is_empty() {
        return Err(VpeopleError::Usage("模型 ID 不能为空".into()));
    }
    let profile = ModelProfile {
        id,
        provider,
        endpoint,
        model,
        capabilities: vec!["chat".into(), "streaming".into()],
        credential_ref: credential_ref.filter(|s| !s.is_empty()),
    };
    model::upsert(pool, &profile).await?;
    if json {
        print_ok(serde_json::to_value(&profile).expect("serialize"), true);
    } else {
        println!("模型 profile 已保存：{}", profile.id);
        println!(
            "下一步：vp model test {}（连通性测试 ≠ 质量评测）",
            profile.id
        );
    }
    Ok(())
}

pub fn print_list(profiles: &[ModelProfile], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(
                profiles
                    .iter()
                    .map(|p| serde_json::to_value(p).expect("serialize"))
                    .collect(),
            ),
            true,
        );
        return;
    }
    if profiles.is_empty() {
        println!("（未配置任何模型 profile；vp model configure 创建，或使用默认 mock）");
        return;
    }
    println!(
        "{:<20}  {:<20}  {:<24}  {}",
        "profile", "provider", "模型", "endpoint"
    );
    for p in profiles {
        println!(
            "{:<20}  {:<20}  {:<24}  {}",
            p.id,
            p.provider,
            p.model,
            p.endpoint.as_deref().unwrap_or("-")
        );
    }
}

pub fn print_test(r: &model::TestReport, json: bool) {
    if json {
        print_ok(serde_json::to_value(r).expect("serialize"), true);
        return;
    }
    println!("profile：{}", r.profile_id);
    println!("provider：{}", r.provider);
    println!("可达：{}", if r.reachable { "是" } else { "否" });
    println!("说明：{}", r.note);
}
