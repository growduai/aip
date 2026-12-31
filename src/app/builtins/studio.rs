//! Per-person candidates. A draft never changes live bindings.
use crate::app::{media, presentation};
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
pub const ROLES: [&str; 7] = [
    "voice",
    "portrait",
    "brand",
    "logo",
    "intro",
    "outro",
    "presenter",
];

pub fn feature(role: &str) -> Result<&'static str> {
    match role {
        "voice" => Ok("aip.voice"),
        "portrait" => Ok("aip.image"),
        "brand" | "logo" => Ok("aip.brand"),
        "presenter" | "intro" | "outro" => Ok("aip.video"),
        _ => Err(bad("未知身份素材类型")),
    }
}
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    provider: String,
    #[serde(default)]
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
#[derive(clap::ValueEnum, Debug, Clone, Copy)]
pub enum Edit {
    White,
    ClearBadge,
    Avatar,
}

#[derive(clap::Subcommand, Debug)]
pub enum Action {
    /// 本地加工主图，白底和去铭牌生成主图候选，头像生成标识候选
    Refine {
        operation: Edit,
        /// 当前主图候选编号，防止加工过时的图片
        #[arg(long)]
        candidate: String,
    },
    /// 分析本人物的试音，不改变草稿和已提交设置
    Measure {
        #[arg(long)]
        chars: u32,
        #[arg(long)]
        candidate: Option<String>,
    },
    /// 使用当前候选的供应商和模型重新生成，可追加提示词
    Regenerate {
        role: String,
        candidate: String,
        #[arg(long)]
        feedback: Option<String>,
        #[arg(long)]
        allow_remote: bool,
    },
    /// 查看当前分支的候选、确认状态与最近保存的版本
    Status,
    /// 在本地编写首轮形象配方，或按反馈修订已有候选的文字配方
    PortraitRecipe {
        /// 首轮外观说明，UTF-8 文本
        #[arg(long, required_unless_present = "from", conflicts_with = "from")]
        brief: Option<PathBuf>,
        /// 继承本人物的候选配方，不上传原图
        #[arg(long, requires = "feedback")]
        from: Option<String>,
        /// 本轮只调整的细节
        #[arg(long, requires = "from")]
        feedback: Option<String>,
        /// 把已发布人格全文写入首轮提示词，生成前请检查隐私
        #[arg(long, requires = "brief")]
        include_persona: bool,
        #[arg(long)]
        provider: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        output: PathBuf,
    },
    /// 导出两张人物图和提示词的离线 HTML 对照页，不改变候选
    PortraitCompare {
        left: String,
        right: String,
        #[arg(long)]
        output: PathBuf,
    },
    /// 列出当前及历史候选和生成参数
    Candidates { role: String },
    /// 选回历史候选，等待重新确认
    Select { role: String, candidate: String },
    /// 按配方生成候选，调用供应商需要 --allow-remote
    Generate {
        role: String,
        recipe: PathBuf,
        #[arg(long)]
        allow_remote: bool,
    },
    /// 导入本地文件与配方，不调用供应商
    Import {
        role: String,
        recipe: PathBuf,
        file: PathBuf,
    },
    /// 导出当前或指定候选，不覆盖文件
    Preview {
        role: String,
        output: PathBuf,
        #[arg(long)]
        candidate: Option<String>,
    },
    /// 按预览编号确认当前候选
    Confirm { role: String, candidate: String },
    /// 提交全部六个已确认步骤与当前人物改动
    Save {
        #[arg(short)]
        message: String,
    },
}
fn bad(s: &str) -> AipError {
    AipError::Usage(s.into())
}
fn role_index(role: &str) -> Result<usize> {
    ROLES
        .iter()
        .position(|r| *r == role)
        .ok_or_else(|| bad("选择 voice/portrait/brand/logo/intro/outro/presenter"))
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
            let profile = crate::app::model::get(pool, &r.provider).await?;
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
            let cfg = crate::app::providers::media_config(pool, root, &r.provider).await?;
            let adapter = crate::adapters::media::voice(&cfg)?;
            let key = ids::sha256_hex(&serde_json::to_vec(&json!([
                r.provider,
                cfg.endpoint,
                r.prompt,
                r.model,
                settings(r)
            ]))?);
            let intent =
                crate::app::external_calls::begin(pool, id, "voice_candidate", &r.provider, &key)
                    .await?;
            let result = adapter
                .synthesize(&crate::ports::media::VoiceRequest {
                    text: r.prompt.clone(),
                    voice_model: r.model.clone(),
                    params: json!({"voice_setting":settings(r)}),
                    remote_allowed: true,
                })
                .await
                .map_err(media::media_err)?;
            let data = match result.bytes {
                Some(bytes) => Ok(bytes),
                None => media::download(&result.provider_ref).await,
            }?;
            objects::put_object(root, pool, &data, &result.media_type, "voice_candidate").await?;
            crate::app::external_calls::finish(pool, &intent).await?;
            return Ok(data);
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
    for key in &ROLES[index + 1..] {
        if verify_sources(steps, key).is_err() {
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
    let required = match &action {
        Action::Measure { .. } => "aip.voice",
        Action::Refine {
            operation: Edit::Avatar,
            ..
        } => "aip.brand",
        Action::PortraitRecipe { .. } | Action::PortraitCompare { .. } | Action::Refine { .. } => {
            "aip.image"
        }
        Action::Regenerate { role, .. }
        | Action::Candidates { role }
        | Action::Select { role, .. }
        | Action::Generate { role, .. }
        | Action::Import { role, .. }
        | Action::Preview { role, .. }
        | Action::Confirm { role, .. } => feature(role)?,
        Action::Status | Action::Save { .. } => "aip.studio",
    };
    crate::app::capability::ensure_person_feature(pool, id, required).await?;
    let mut history = d["history"].take();
    let steps = &mut d["steps"];
    match action {
        Action::Measure { chars, candidate } => {
            if chars == 0 {
                return Err(bad("字数必须为正数"));
            }
            let voice = match candidate {
                Some(key) => find_candidate(&steps["voice"], &history["voice"], &key)?,
                None => &steps["voice"],
            };
            let bytes = read(root, voice).await?;
            check("voice", &bytes)?;
            let temp = tempfile::tempdir()?;
            let path = temp.path();
            std::fs::write(path.join("model.json"), b"{}")?;
            let file = if bytes.starts_with(b"RIFF") {
                "voice.wav"
            } else {
                "voice.mp3"
            };
            std::fs::write(path.join(file), bytes)?;
            let data = crate::app::workshop::local(
                path,
                &[
                    "voice",
                    "measure",
                    "--path",
                    file,
                    "--chars",
                    &chars.to_string(),
                    "--json",
                ],
            )?;
            let mut profile: Value = serde_json::from_slice(&data)?;
            if let Some(obj) = profile.as_object_mut() {
                obj.remove("path");
            }
            return Ok(
                json!({"person":id,"candidate":voice["candidate"],"hash":voice["hash"],"measurement":profile}),
            );
        }
        Action::Refine {
            operation,
            candidate,
        } => {
            let source = &steps["portrait"];
            if source["candidate"] != candidate {
                return Err(bad("主图候选已变化，请重新预览"));
            }
            let (role, op, file) = match operation {
                Edit::White => ("portrait", "white", "person_character_2k.png"),
                Edit::ClearBadge => (
                    "portrait",
                    "clear-badge",
                    "person_character_2k_nobg_nobadge.png",
                ),
                Edit::Avatar => ("logo", "avatar", "person_avatar.png"),
            };
            let index = role_index(role)?;
            let input = read(root, source).await?;
            check("portrait", &input)?;
            let work = tempfile::tempdir()?;
            let dir = work.path().join("person");
            let images = dir.join("assets/character");
            std::fs::create_dir_all(&images)?;
            let portrait = "assets/character/person_character_2k_nobg.png";
            std::fs::write(dir.join(portrait), input)?;
            let voice = steps["voice"]["recipe"].clone();
            let model = json!({"schema":3,"person":"person","voice":voice,"assets":{"mascot":portrait,"avatar":"assets/character/person_avatar.png"}});
            std::fs::write(dir.join("model.json"), serde_json::to_vec(&model)?)?;
            crate::app::workshop::local(&dir, &["character", op])?;
            let bytes = std::fs::read(images.join(file))
                .map_err(|_| bad("没有产出新图片，请检查是否存在可识别的铭牌"))?;
            check(role, &bytes)?;
            let hash = ids::sha256_hex(&bytes);
            if steps[role]["hash"] == hash
                && verify_sources(steps, role).is_ok()
                && read(root, &steps[role]).await.is_ok()
            {
                let current = steps[role]["candidate"].clone();
                d["history"] = history;
                d["reused"] = json!({"role":role,"candidate":current});
                return Ok(d);
            }
            objects::put_object(root, pool, &bytes, "image/png", "studio").await?;
            let recipe = if role == "logo" {
                json!({"provider":"local","model":"avatar","prompt":"从已确认主图裁切头像"})
            } else {
                source["recipe"].clone()
            };
            let sources = if role == "logo" {
                json!({"portrait":source["hash"]})
            } else {
                json!({})
            };
            let next = json!({"candidate":ids::new_id(),"recipe":recipe,"hash":hash,"imported":false,"sources":sources,
                "processing":{"operation":op,"source_candidate":candidate,"source_hash":source["hash"]}});
            replace_candidate(steps, &mut history, role, index, next)?;
        }
        Action::PortraitRecipe {
            brief,
            from,
            feedback,
            include_persona,
            provider,
            model,
            output,
        } => {
            let mut r = if let Some(key) = from {
                let c = find_candidate(&steps["portrait"], &history["portrait"], &key)?;
                let mut r: Recipe = serde_json::from_value(c["recipe"].clone())?;
                let change = feedback.as_deref().unwrap_or_default().trim();
                if change.is_empty() {
                    return Err(bad("请说明本轮要调整的细节"));
                }
                r.prompt.push_str(&format!(
                    "\n本轮修订（冲突时以本轮为准，其余保持）：{change}"
                ));
                r
            } else {
                let text = std::fs::read_to_string(brief.ok_or_else(|| bad("请提供 --brief"))?)?;
                if text.trim().is_empty() {
                    return Err(bad("外观说明为空"));
                }
                let mut prompt = String::new();
                if include_persona {
                    let persona = crate::app::persona::export_published(pool, root, id).await?;
                    prompt.push_str(&format!("人格：{}\n", persona.content.trim()));
                }
                prompt.push_str(text.trim());
                serde_json::from_value(
                    json!({"provider":"local","model":"import","prompt":prompt}),
                )?
            };
            if let Some(p) = provider {
                r.provider = p
            }
            if let Some(m) = model {
                r.model = m
            }
            if r.provider.trim().is_empty() || r.model.trim().is_empty() {
                return Err(bad("供应商与模型不能为空"));
            }
            let recipe = json!({"provider":r.provider,"model":r.model,"prompt":r.prompt});
            std::fs::File::create_new(&output)?.write_all(&serde_json::to_vec_pretty(&recipe)?)?;
            return Ok(json!({"output":output,"provider":r.provider,"model":r.model}));
        }
        Action::PortraitCompare {
            left,
            right,
            output,
        } => {
            use base64::{engine::general_purpose::STANDARD, Engine};
            if left == right {
                return Err(bad("请选择两个不同的候选"));
            }
            let mut page = String::from(
                r#"<!doctype html><html lang="zh"><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>人物形象对照</title><style>body{font:16px/1.6 system-ui;margin:4%;color:#17334e}main{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:3%}section{overflow-wrap:anywhere}img{width:100%;height:40vh;object-fit:contain;background:linear-gradient(90deg,#162333 50%,#f2f4fa 50%)}img+img{width:64px;height:64px}p{white-space:pre-wrap}</style><h1>人物形象对照</h1><main>"#,
            );
            for key in [&left, &right] {
                let c = find_candidate(&steps["portrait"], &history["portrait"], key)?;
                let bytes = read(root, c).await?;
                check("portrait", &bytes)?;
                let data = STANDARD.encode(bytes);
                let escape = |s: &str| {
                    s.replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;")
                };
                let prompt = escape(c["recipe"]["prompt"].as_str().unwrap_or_default());
                let label = escape(key);
                page.push_str(&format!(r#"<section><b>{label}</b><img alt="原图" src="data:image/png;base64,{data}"><img alt="缩略图" src="data:image/png;base64,{data}"><p>{prompt}</p></section>"#));
            }
            page.push_str("</main></html>");
            std::fs::File::create_new(&output)?.write_all(page.as_bytes())?;
            return Ok(json!({"output":output,"left":left,"right":right}));
        }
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
            if !steps["presenter"].is_null() {
                if !valid_candidate(root, steps, "presenter").await {
                    return Err(bad("请先确认出镜视频"));
                }
                identity["assets"]["presenter"] = steps["presenter"]["hash"].clone();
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
            let mut parent = None;
            let (role, recipe, file) = match other {
                Action::Regenerate {
                    role,
                    candidate,
                    feedback,
                    allow_remote: true,
                } => {
                    role_index(&role)?;
                    if steps[&role]["candidate"] != candidate {
                        return Err(bad("候选已更新，请重新预览"));
                    }
                    let mut r: Recipe = serde_json::from_value(steps[&role]["recipe"].clone())?;
                    if r.provider == "local" {
                        return Err(bad("本地配方没有生成服务，请使用 init --from 选择供应商"));
                    }
                    if let Some(change) = feedback {
                        if role == "voice" {
                            return Err(bad(
                                "语音提示词是口播正文，修改声音请使用 init --from voice",
                            ));
                        }
                        if change.trim().is_empty() {
                            return Err(bad("反馈不能为空"));
                        }
                        r.prompt.push_str(&format!("\n本轮修订：{}", change.trim()));
                    }
                    parent = Some(candidate);
                    (role, r, None)
                }
                Action::Import { role, recipe, file } => (
                    role,
                    serde_json::from_slice(&std::fs::read(recipe)?)?,
                    Some(file),
                ),
                Action::Generate {
                    role,
                    recipe,
                    allow_remote: true,
                } => (role, serde_json::from_slice(&std::fs::read(recipe)?)?, None),
                _ => {
                    return Err(bad(
                        "生成会向所选供应商发送提示词，请显式指定 --allow-remote",
                    ))
                }
            };
            let index = role_index(&role)?;
            let mut r: Recipe = recipe;
            if file.is_some()
                && role == "voice"
                && r.voice_id.as_deref().is_none_or(|s| s.trim().is_empty())
            {
                r.provider = "local".into();
                r.model = "recording".into();
                r.voice_id = None;
            }
            if file.is_none()
                && role != "brand"
                && (r.model.trim().is_empty()
                    || role == "voice" && r.voice_id.as_deref().is_none_or(|v| v.trim().is_empty()))
            {
                let cfg = crate::app::providers::media_config(pool, root, &r.provider).await?;
                if r.model.trim().is_empty() {
                    let channel = match role.as_str() {
                        "voice" => "tts",
                        "portrait" | "logo" => "image",
                        _ => "video",
                    };
                    r.model = cfg.models[channel]
                        .as_str()
                        .unwrap_or("")
                        .split(',')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .into();
                }
                if role == "voice" && r.voice_id.as_deref().is_none_or(|v| v.trim().is_empty()) {
                    r.voice_id = Some(
                        if cfg.provider == "minimax" {
                            "male-qn-qingse"
                        } else {
                            "default"
                        }
                        .into(),
                    );
                }
            }
            if [&r.provider, &r.model, &r.prompt]
                .iter()
                .any(|s| s.trim().is_empty())
                || file.is_none()
                    && role == "voice"
                    && r.voice_id.as_deref().is_none_or(|s| s.trim().is_empty())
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
            let mut next = json!({"candidate":ids::new_id(),"recipe":r,"hash":hash,"imported":imported,"sources":sources});
            if let Some(key) = parent {
                next["regenerated_from"] = json!(key);
            }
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

pub async fn is_wave(root: &Path, candidate: &Value) -> Result<bool> {
    Ok(read(root, candidate).await?.starts_with(b"RIFF"))
}

#[test]
fn updating_portrait_only_invalidates_linked_versions() {
    let mut steps = json!({
        "portrait":{"candidate":"a","confirmed":true,"hash":"a"},
        "voice":{"confirmed":true},
        "brand":{"confirmed":true},
        "logo":{"confirmed":true,"hash":"logo","sources":{"portrait":"a"}},
        "intro":{"confirmed":true,"sources":{"logo":"logo"}},
        "outro":{"confirmed":true,"sources":{}},
        "presenter":{"confirmed":true}
    });
    let mut history = json!({});
    replace_candidate(
        &mut steps,
        &mut history,
        "portrait",
        role_index("portrait").unwrap(),
        json!({"candidate":"b","hash":"b"}),
    )
    .unwrap();
    for r in ["portrait", "logo", "intro"] {
        assert_eq!(steps[r]["confirmed"], false);
    }
    for r in ["voice", "brand", "outro", "presenter"] {
        assert_eq!(steps[r]["confirmed"], true);
    }
    assert_eq!(history["portrait"][0]["candidate"], "a");
}
