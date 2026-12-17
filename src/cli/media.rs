//! `vp media` / `vp speak` / `vp image` / `vp video` 渲染。

use crate::app::media::GenerationOutcome;
use crate::cli::print_ok;
use crate::config::MediaProviderConfig;
use crate::error::Result;
use crate::ids;

pub fn provider_masked(p: &MediaProviderConfig) -> serde_json::Value {
    let mut v = serde_json::to_value(p).expect("serialize");
    v["api_key"] = match p.api_key.as_ref() {
        Some(k) => serde_json::Value::String(format!("{}…", &k[..3.min(k.len())])),
        None => serde_json::Value::Null,
    };
    v
}

pub fn print_providers(ps: &[MediaProviderConfig], json: bool) {
    if json {
        print_ok(
            serde_json::Value::Array(ps.iter().map(provider_masked).collect()),
            true,
        );
        return;
    }
    if ps.is_empty() {
        println!("（未配置媒体供应商；vp media provider add）");
        return;
    }
    for p in ps {
        println!(
            "{}  {:<10}  {}  key:{}  models:{}",
            p.id,
            p.provider,
            p.endpoint,
            if p.api_key.is_some() {
                "已配置"
            } else {
                "无"
            },
            p.models.to_string()
        );
    }
}

pub fn print_generation(o: &GenerationOutcome, json: bool) {
    if json {
        print_ok(serde_json::to_value(o).expect("serialize"), true);
        return;
    }
    println!("已生成 {}（artifact {}）", o.channel, o.artifact_id);
    println!("内容哈希：{}", o.content_hash);
}

/// 生成随机供应商 id（用户未给 --id 时）。
pub fn auto_provider_id(provider: &str) -> String {
    format!("{provider}.{}", ids::short_suffix())
}
