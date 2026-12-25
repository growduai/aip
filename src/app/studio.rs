//! Per-person candidates. A draft never changes live bindings.
use super::{media, presentation};
use crate::{
    adapters::objects,
    error::{AipError, Result},
    ids,
    ports::chat_model::*,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::{
    io::Write,
    path::{Path, PathBuf},
};

pub const STEPS: [&str; 6] = ["voice", "portrait", "brand", "logo", "intro", "outro"];
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    provider: String,
    model: String,
    prompt: String,
    #[serde(default)]
    references: Vec<String>,
    #[serde(default)]
    voice_id: Option<String>,
    #[serde(default)]
    speed: Option<f64>,
    #[serde(default)]
    pitch: Option<i32>,
    #[serde(default)]
    emotion: Option<String>,
}
#[derive(clap::Subcommand, Debug)]
pub enum Action {
    Status,
    /// 列出当前及历史候选和生成参数
    Candidates {
        role: String,
    },
    /// 选回历史候选，等待重新确认
    Select {
        role: String,
        candidate: String,
    },
    Generate {
        role: String,
        recipe: PathBuf,
        #[arg(long)]
        allow_remote: bool,
    },
    Import {
        role: String,
        recipe: PathBuf,
        file: PathBuf,
    },
    Preview {
        role: String,
        output: PathBuf,
        #[arg(long)]
        candidate: Option<String>,
    },
    Confirm {
        role: String,
        candidate: String,
    },
    Save {
        #[arg(short)]
        message: String,
    },
}
fn bad(s: &str) -> AipError {
    AipError::Usage(s.into())
}
fn role_index(role: &str) -> Result<usize> {
    STEPS
        .iter()
        .position(|r| *r == role)
        .ok_or_else(|| bad("选择 voice/portrait/brand/logo/intro/outro"))
}
fn check(role: &str, b: &[u8]) -> Result<()> {
    let valid = match role {
        "brand" => std::str::from_utf8(b).is_ok_and(|s| {
            !s.trim().is_empty() && s.trim().lines().count() == 1 && s.trim().chars().count() <= 40
        }),
        "voice" => {
            b.starts_with(b"ID3")
                || b.starts_with(b"RIFF")
                || (b.len() > 2 && b[0] == 255 && b[1] & 224 == 224)
        }
        "portrait" | "logo" => b.starts_with(b"\x89PNG\r\n\x1a\n"),
        _ => b.get(4..8) == Some(b"ftyp"),
    };
    if !valid {
        return Err(bad("候选格式错误，需要 WAV/MP3、PNG、单行品牌名或 MP4"));
    }
    Ok(())
}

fn verify_sources(steps: &Value, role: &str) -> Result<()> {
    if let Some(refs) = steps[role]["sources"].as_object() {
        for (key, hash) in refs {
            if steps[key]["confirmed"] != true || steps[key]["hash"] != *hash {
                return Err(bad(&format!(
                    "{key} 已变化，请重新生成 {role} 或选回匹配的素材"
                )));
            }
        }
    }
    Ok(())
}

async fn references(
    root: &Path,
    steps: &Value,
    role: &str,
    r: &Recipe,
    dir: &Path,
) -> Result<(Value, Value)> {
    if r.references.is_empty() {
        return Ok((json!({}), json!({})));
    }
    let cfg = media::load_provider(root, &r.provider)?;
    let supported = cfg.models["references"][&r.model]
        .as_array()
        .filter(|_| cfg.scope.as_deref() == Some("external"))
        .ok_or_else(|| bad("该模型未配置参考素材能力"))?;
    let mut files = Vec::new();
    let mut sources = json!({});
    for key in &r.references {
        let allowed = match role {
            "logo" => matches!(key.as_str(), "portrait" | "brand"),
            "intro" | "outro" => matches!(key.as_str(), "portrait" | "brand" | "logo"),
            _ => false,
        };
        if !allowed || !supported.contains(&json!(key)) || !sources[key].is_null() {
            return Err(bad("不支持或重复的参考素材"));
        }
        let c = &steps[key];
        if c["confirmed"] != true {
            return Err(bad("参考素材尚未确认"));
        }
        let bytes = read(root, c).await?;
        check(key, &bytes)?;
        let (ext, mime) = if key == "brand" {
            ("txt", "text/plain")
        } else {
            ("png", "image/png")
        };
        let path = dir.join(format!("{key}.{ext}"));
        std::fs::write(&path, bytes)?;
        files.push(json!({"role":key,"path":path,"media_type":mime,"sha256":c["hash"]}));
        sources[key] = c["hash"].clone();
    }
    Ok((json!({"references":files}), sources))
}
async fn generate(
    pool: &SqlitePool,
    root: &Path,
    id: &str,
    role: &str,
    r: &Recipe,
    params: Value,
) -> Result<Vec<u8>> {
    let out = match role {
        "brand" => {
            let profile = super::model::get(pool, &r.provider).await?;
            if profile.model != r.model {
                return Err(bad("品牌模型与配置不符"));
            }
            let adapter = crate::adapters::model::for_profile(&profile)?;
            let mut text = String::new();
            let end = adapter
                .complete(
                    &ModelRequest {
                        model_ref: r.model.clone(),
                        messages: vec![ChatMessage {
                            role: Role::User,
                            content: r.prompt.clone(),
                        }],
                        max_output_tokens: 128,
                        temperature: 0.6,
                    },
                    &mut |x| text.push_str(&x),
                )
                .await?;
            if !matches!(end, FinishReason::Stop) {
                return Err(bad("品牌生成未完成"));
            }
            return Ok(text.trim().as_bytes().to_vec());
        }
        "voice" => {
            let cfg = media::load_provider(root, &r.provider)?;
            let adapter = crate::adapters::media::voice(&cfg)?;
            let result = adapter
                .synthesize(&crate::ports::media::VoiceRequest {
                    text: r.prompt.clone(),
                    voice_model: r.model.clone(),
                    params: json!({"voice_setting":settings(r)}),
                    remote_allowed: true,
                })
                .await
                .map_err(media::media_err)?;
            return match result.bytes {
                Some(bytes) => Ok(bytes),
                None => media::download(&result.provider_ref).await,
            };
        }
        "portrait" | "logo" => {
            media::generate_image_with_params(
                pool,
                root,
                id,
                Some(&r.provider),
                &r.prompt,
                Some(r.model.clone()),
                params,
            )
            .await?
        }
        _ => {
            let (provider, task) = media::submit_video_with_params(
                pool,
                root,
                id,
                Some(&r.provider),
                &r.prompt,
                Some(r.model.clone()),
                params,
            )
            .await?;
            media::wait_video(pool, root, id, &provider, &task, 300).await?
        }
    };
    objects::read_object(root, &out.content_hash).await
}
fn settings(r: &Recipe) -> Value {
    let mut v =
        json!({"voice_id":r.voice_id,"speed":r.speed.unwrap_or(1.),"pitch":r.pitch.unwrap_or(0)});
    if let Some(e) = &r.emotion {
        v["emotion"] = json!(e)
    }
    v
}
pub(crate) async fn read(root: &Path, c: &Value) -> Result<Vec<u8>> {
    let h = c["hash"]
        .as_str()
        .filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| bad("缺少候选"))?;
    objects::read_object(root, h).await
}

fn replace_candidate(
    steps: &mut Value,
    history: &mut Value,
    role: &str,
    index: usize,
    mut next: Value,
) -> Result<()> {
    let previous = steps[role].clone();
    if !previous.is_null() {
        if history[role].is_null() {
            history[role] = json!([]);
        }
        let items = history[role]
            .as_array_mut()
            .ok_or_else(|| bad("候选记录损坏"))?;
        items.retain(|c| c["candidate"] != next["candidate"]);
        items.push(previous);
    }
    next["confirmed"] = json!(false);
    steps[role] = next;
    for key in &STEPS[index + 1..] {
        if !steps[*key].is_null() {
            steps[*key]["confirmed"] = json!(false);
        }
    }
    Ok(())
}
fn find_candidate<'a>(current: &'a Value, past: &'a Value, key: &str) -> Result<&'a Value> {
    std::iter::once(current)
        .chain(past.as_array().into_iter().flatten())
        .find(|c| c["candidate"] == key)
        .ok_or_else(|| bad("当前人物的此步骤没有该候选"))
}
pub async fn run(
    pool: &SqlitePool,
    root: &Path,
    id: &str,
    branch: &str,
    action: Action,
) -> Result<Value> {
    let dir = root.join("people").join(id);
    let path = dir.join(format!(
        "studio-{}.json",
        ids::sha256_hex(branch.as_bytes())
    ));
    let mut d: Value = if path.try_exists()? {
        serde_json::from_slice(&std::fs::read(&path)?)?
    } else {
        json!({"person":id,"steps":{}})
    };
    if d["person"] != id {
        return Err(bad("草稿人物不匹配"));
    }
    if matches!(action, Action::Status) {
        return Ok(d);
    }
    let mut history = d["history"].take();
    let steps = &mut d["steps"];
    match action {
        Action::Candidates { role } => {
            role_index(&role)?;
            let mut candidates = vec![];
            if !steps[&role].is_null() {
                candidates.push(steps[&role].clone());
            }
            if let Some(past) = history[&role].as_array() {
                candidates.extend(past.iter().rev().cloned());
            }
            return Ok(json!({"current":steps[&role]["candidate"],"candidates":candidates}));
        }
        Action::Select { role, candidate } => {
            let index = role_index(&role)?;
            let c = find_candidate(&steps[&role], &history[&role], &candidate)?.clone();
            check(&role, &read(root, &c).await?)?;
            if steps[&role]["candidate"] != candidate {
                replace_candidate(steps, &mut history, &role, index, c)?;
            }
        }
        Action::Preview {
            role,
            output,
            candidate,
        } => {
            role_index(&role)?;
            let c = match candidate {
                Some(key) => find_candidate(&steps[&role], &history[&role], &key)?,
                None => &steps[&role],
            };
            let bytes = read(root, c).await?;
            std::fs::File::create_new(output)?.write_all(&bytes)?;
            return Ok(c.clone());
        }
        Action::Confirm { role, candidate } => {
            for prior in &STEPS[..role_index(&role)?] {
                if steps[*prior]["confirmed"] != true {
                    return Err(bad(&format!("请先确认 {prior}")));
                }
            }
            if steps[&role]["candidate"] != candidate {
                return Err(bad("候选已更新，请重新预览"));
            }
            verify_sources(steps, &role)?;
            check(&role, &read(root, &steps[&role]).await?)?;
            steps[&role]["confirmed"] = json!(true);
        }
        Action::Save { message } => {
            for role in STEPS {
                if steps[role]["confirmed"] != true {
                    return Err(bad(&format!("请先确认 {role}")));
                }
                verify_sources(steps, role)?;
                check(role, &read(root, &steps[role]).await?)?;
            }
            let r: Recipe = serde_json::from_value(steps["voice"]["recipe"].clone())?;
            let voice = json!({"provider":r.provider,"model":r.voice_id});
            let brand = String::from_utf8(read(root, &steps["brand"]).await?)
                .map_err(|_| bad("品牌编码"))?;
            let mut identity = json!({"brand":brand.trim(),"settings":settings(&r),"voice":voice,"tts":r.model,"assets":{},"candidates":steps});
            for role in ["portrait", "logo", "intro", "outro"] {
                identity["assets"][role] = steps[role]["hash"].clone();
            }
            for (channel, role) in [
                ("voice", "voice"),
                ("image", "portrait"),
                ("video", "intro"),
            ] {
                let recipe = &steps[role]["recipe"];
                let mut b = json!({"provider":recipe["provider"],"model":recipe["model"]});
                if channel == "voice" {
                    b = voice.clone()
                }
                if channel == "video" {
                    b["identity"] = identity.clone()
                }
                presentation::bind_value(pool, id, channel, &b).await?;
            }
            let commit =
                crate::core::timeline::commit(pool, root, id, branch, &message, "user").await?;
            d["saved"] = json!(commit);
        }
        other => {
            let (role, recipe, file) = match other {
                Action::Import { role, recipe, file } => (role, recipe, Some(file)),
                Action::Generate {
                    role,
                    recipe,
                    allow_remote: true,
                } => (role, recipe, None),
                _ => {
                    return Err(bad(
                        "生成会向所选供应商发送提示词，请显式指定 --allow-remote",
                    ))
                }
            };
            let index = role_index(&role)?;
            for prior in &STEPS[..index] {
                if steps[*prior]["confirmed"] != true {
                    return Err(bad(&format!("请先确认 {prior}")));
                }
            }
            let r: Recipe = serde_json::from_slice(&std::fs::read(recipe)?)?;
            if [&r.provider, &r.model, &r.prompt]
                .iter()
                .any(|s| s.trim().is_empty())
                || role == "voice" && r.voice_id.as_deref().is_none_or(|s| s.trim().is_empty())
            {
                return Err(bad("缺少供应商、模型、提示词或音色 ID"));
            }
            let imported = file.is_some();
            if imported && !r.references.is_empty() {
                return Err(bad("导入文件不能声明模型生成引用"));
            }
            let work = tempfile::tempdir()?;
            let (params, sources) = references(root, steps, &role, &r, work.path()).await?;
            let bytes = match file {
                Some(f) => std::fs::read(f)?,
                None => generate(pool, root, id, &role, &r, params).await?,
            };
            check(&role, &bytes)?;
            let hash =
                objects::put_object(root, pool, &bytes, "application/octet-stream", "studio")
                    .await?;
            let next = json!({"candidate":ids::new_id(),"recipe":r,"hash":hash,"imported":imported,"sources":sources});
            replace_candidate(steps, &mut history, &role, index, next)?;
        }
    }
    d["history"] = history;
    std::fs::create_dir_all(&dir)?;
    let mut f = tempfile::NamedTempFile::new_in(dir)?;
    f.write_all(&serde_json::to_vec_pretty(&d)?)?;
    f.persist(path).map_err(|e| e.error)?;
    Ok(d)
}

pub async fn valid_candidate(root: &Path, steps: &Value, role: &str) -> bool {
    steps[role]["confirmed"] == true
        && verify_sources(steps, role).is_ok()
        && read(root, &steps[role])
            .await
            .is_ok_and(|b| check(role, &b).is_ok())
}
