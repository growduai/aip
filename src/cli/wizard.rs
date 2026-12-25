use super::model::prompt;
use crate::{
    app::{
        providers::{self, invalid},
        studio::{self, Action, STEPS},
    },
    error::Result,
    ids,
};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::{
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Debug, clap::Subcommand)]
pub enum Command {
    /// 查看或统一设置当前分支的六步模型（参数为供应商 ID）
    Models {
        #[arg(long)]
        voice: Option<String>,
        #[arg(long)]
        voice_id: Option<String>,
        #[arg(long)]
        image: Option<String>,
        #[arg(long)]
        chat: Option<String>,
        #[arg(long)]
        video: Option<String>,
    },
    /// 从已保存版本创建或重新打开独立制作目录
    Open {
        #[arg(long)]
        commit: String,
    },
    /// 在已打开版本运行素材工具，参数顺序为 [--allow-remote] 组 动作 参数
    Make {
        #[arg(long)]
        allow_remote: bool,
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        args: Vec<String>,
    },
    /// 将制作结果加入候选区，支持 portrait、logo（头像）、intro、outro
    Collect { role: String },

    /// 创建六步配方，交互制作或使用 --templates 仅准备文件
    Init {
        #[arg(long, conflicts_with = "interactive")]
        templates: bool,
        #[arg(long)]
        interactive: bool,
        #[arg(long)]
        voice_id: Option<String>,
        /// 指定重新制作或切换供应商的步骤
        #[arg(long)]
        from: Option<String>,
    },
    /// 本地检查配置、素材及渲染依赖
    Doctor,
    #[command(flatten)]
    Standard(Action),
}
const PROMPTS: [&str; 6] = [
    "欢迎来到今天的课程。",
    "原创讲师半身像，透明背景，PNG。",
    "为课程起一个简短品牌名，只返回一行名称。",
    "设计简洁方形品牌标志，透明背景，PNG。",
    "讲师开场，三秒，带音轨 MP4。",
    "讲师告别，三秒，带音轨 MP4。",
];
fn channel(role: &str) -> &'static str {
    match role {
        "brand" => "chat",
        "voice" => "tts",
        "portrait" | "logo" => "image",
        _ => "video",
    }
}
fn choices<'a>(rows: &'a [Value], role: &str) -> Vec<&'a Value> {
    rows.iter()
        .filter(|p| p["issues"] == json!([]) && p["models"][channel(role)].is_string())
        .collect()
}
fn recipe(dir: &Path, role: &str) -> PathBuf {
    dir.join(format!("{role}.json"))
}
fn store(path: &Path, v: &Value) -> Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    f.write_all(&serde_json::to_vec_pretty(v)?)?;
    f.persist(path).map_err(|e| e.error)?;
    Ok(())
}
fn default_recipe(i: usize, row: Option<&Value>, voice: Option<&str>) -> Value {
    let mut r = json!({"provider":"local","model":"import","prompt":PROMPTS[i]});
    if let Some(p) = row {
        r["provider"] = p["id"].clone();
        r["model"] = p["models"][channel(STEPS[i])].clone();
    }
    if i == 0 {
        r["voice_id"] = json!(voice.unwrap_or(""));
        r["speed"] = json!(1.0);
        r["pitch"] = json!(0);
    }
    r
}
pub async fn run(
    pool: &SqlitePool,
    root: &Path,
    id: &str,
    branch: &str,
    cmd: Command,
    machine: bool,
) -> Result<Value> {
    let apply = |action| studio::run(pool, root, id, branch, action);
    if let Command::Standard(action) = cmd {
        return apply(action).await;
    }
    let dir = root
        .join("people")
        .join(id)
        .join(format!("recipes-{}", ids::sha256_hex(branch.as_bytes())));
    let rows = providers::list(pool, root).await?;
    let mut state = apply(Action::Status).await?;
    if matches!(
        &cmd,
        Command::Models { .. }
            | Command::Open { .. }
            | Command::Make { .. }
            | Command::Collect { .. }
    ) {
        use crate::app::{bundle, workshop};
        let mut recipes = json!({});
        let mut summary = json!({});
        let mut changed = false;
        for (i, role) in STEPS.iter().copied().enumerate() {
            let path = recipe(&dir, role);
            let options = choices(&rows, role);
            let mut r: Value = if path.try_exists()? {
                serde_json::from_slice(&std::fs::read(&path)?)?
            } else if state["steps"][role]["recipe"].is_object() {
                state["steps"][role]["recipe"].clone()
            } else {
                default_recipe(
                    i,
                    if options.len() == 1 {
                        Some(options[0])
                    } else {
                        None
                    },
                    None,
                )
            };
            if !r.is_object() {
                return Err(invalid("配方格式错误"));
            }
            if let Command::Models {
                voice,
                voice_id,
                image,
                chat,
                video,
            } = &cmd
            {
                let key = channel(role);
                if let Some(selected) = match key {
                    "tts" => voice,
                    "image" => image,
                    "chat" => chat,
                    _ => video,
                } {
                    let row = options
                        .iter()
                        .find(|p| p["id"] == selected.as_str())
                        .ok_or_else(|| invalid(&format!("{selected} 不支持 {key} 或配置异常")))?;
                    if r["provider"] != row["id"] || r["model"] != row["models"][key] {
                        r["references"] = json!([]);
                        if role == "voice" {
                            r["voice_id"] = json!("");
                        }
                    }
                    r["provider"] = row["id"].clone();
                    r["model"] = row["models"][key].clone();
                    changed = true;
                }
                if role == "voice" {
                    if let Some(v) = voice_id {
                        if v.trim().is_empty() {
                            return Err(invalid("音色不能为空"));
                        }
                        r["voice_id"] = json!(v);
                        changed = true;
                    }
                }
            }
            summary[role] = json!({"provider":r["provider"],"model":r["model"]});
            recipes[role] = r;
        }
        if let Command::Models { .. } = cmd {
            if changed {
                std::fs::create_dir_all(&dir)?;
                for role in STEPS {
                    store(&recipe(&dir, role), &recipes[role])?
                }
            }
            return Ok(
                json!({"steps":summary,"voice_id":recipes["voice"]["voice_id"],"updated":changed,"recipes":dir}),
            );
        }
        let active = dir.join("active.json");
        let revision = if let Command::Open { commit } = &cmd {
            commit.clone()
        } else {
            if !active.is_file() {
                return Err(invalid("请先用 open --commit 打开已保存版本"));
            }
            serde_json::from_slice::<String>(&std::fs::read(&active)?)?
        };
        let work = dir.join(ids::sha256_hex(revision.as_bytes()));
        let folder = work.join("models/studio");
        let model = folder.join("model.json");
        if matches!(cmd, Command::Open { .. }) && !model.exists() {
            let temp = tempfile::tempdir()?;
            let archive = temp.path().join("studio.zip");
            bundle::export(pool, root, id, &revision, &archive).await?;
            std::fs::create_dir_all(&work)?;
            workshop::make(
                root,
                &work,
                None,
                false,
                &[
                    "model".into(),
                    "unpack".into(),
                    archive.to_string_lossy().into_owned(),
                    "--person".into(),
                    "studio".into(),
                ],
                &recipes,
            )?;
        }
        let project: Value = serde_json::from_slice(&std::fs::read(&model)?)?;
        if project["aip"]["person_id"] != id || project["aip"]["person_revision"] != revision {
            return Err(invalid("制作目录人物或版本不匹配"));
        }
        match cmd {
            Command::Open { .. } => {
                store(&active, &json!(revision))?;
                return Ok(json!({"model":model,"commit":revision}));
            }
            Command::Make { args, allow_remote } => {
                if args.first().is_some_and(|s| s == "model" || s == "run") {
                    return Err(invalid("制作目录由 open 管理"));
                }
                return workshop::make(root, &work, Some(model), allow_remote, &args, &recipes);
            }
            Command::Collect { role } => {
                let asset = match role.as_str() {
                    "portrait" => "character/studio_character_2k_nobg.png",
                    "logo" => "character/studio_avatar.png",
                    "intro" => "brand/clips/studio_intro_3s_1080p.mp4",
                    "outro" => "brand/clips/studio_outro_3s_1080p.mp4",
                    _ => return Err(invalid("仅支持 portrait、logo、intro、outro")),
                };
                let file = folder.join("assets").join(asset);
                if !file.is_file() {
                    return Err(invalid("尚未生成对应素材"));
                }
                let temp = tempfile::tempdir()?;
                let recipe = temp.path().join("recipe.json");
                store(
                    &recipe,
                    &json!({"provider":"local","model":"import","prompt":format!("Studio {revision} / {asset}")}),
                )?;
                return apply(Action::Import { role, recipe, file }).await;
            }
            _ => unreachable!(),
        }
    }
    let mut paused = false;
    if let Command::Init {
        templates,
        interactive,
        voice_id,
        from,
    } = cmd
    {
        if machine && interactive {
            return Err(invalid("请移除 --json 进行交互"));
        }
        let start = from
            .as_deref()
            .map(|key| {
                STEPS
                    .iter()
                    .position(|s| *s == key)
                    .ok_or_else(|| invalid("未知步骤"))
            })
            .transpose()?;
        std::fs::create_dir_all(&dir)?;
        for (i, role) in STEPS.iter().enumerate() {
            let path = recipe(&dir, role);
            if !path.try_exists()? {
                let options = choices(&rows, role);
                let mut r = default_recipe(
                    i,
                    if options.len() == 1 {
                        options.first().copied()
                    } else {
                        None
                    },
                    voice_id.as_deref(),
                );
                if state["steps"][*role]["recipe"].is_object() {
                    r = state["steps"][*role]["recipe"].clone()
                }
                store(&path, &r)?;
            }
        }
        if !machine && !templates {
            for (i, role) in STEPS.iter().copied().enumerate() {
                if start.is_some_and(|s| i < s)
                    || state["steps"][role]["confirmed"] == true && start != Some(i)
                {
                    continue;
                }
                if STEPS[..i]
                    .iter()
                    .any(|s| state["steps"][*s]["confirmed"] != true)
                {
                    return Err(invalid("请先完成前面的步骤"));
                }
                println!("第 {}/6 步  {role}", i + 1);
                let path = recipe(&dir, role);
                let mut r: Value = serde_json::from_slice(&std::fs::read(&path)?)?;
                let options = choices(&rows, role);
                for p in &options {
                    println!("可用 {}  {}", p["id"], p["models"][channel(role)]);
                }
                if options.is_empty() {
                    println!(
                        "本步尚无可用生成服务。可导入本地文件，或用 provider add 注册后继续。"
                    );
                }
                let current = state["steps"][role]["candidate"]
                    .as_str()
                    .map(str::to_owned);
                if current.is_some() {
                    println!("r 按当前候选配方重新生成");
                    match role {
                        "portrait" => println!("w 合成白底 / c 去铭牌（本地）"),
                        "voice" => println!("m 测量当前样音（本地）"),
                        _ => (),
                    }
                }
                if role == "logo" {
                    println!("a 从已确认主图裁切头像作为标识（本地）");
                }
                let mode = prompt("g 生成 / i 导入 / p 查看当前候选 / q 暂停", Some("q"))?;
                if mode == "q" {
                    paused = true;
                    break;
                }
                if mode == "m" && role == "voice" {
                    let chars = prompt("实际口播字数", None)?
                        .parse::<u32>()
                        .map_err(|_| invalid("请输入字数"))?;
                    let result = apply(Action::Measure {
                        chars,
                        candidate: current,
                    })
                    .await?;
                    println!("{}", serde_json::to_string_pretty(&result)?);
                } else if mode == "r" {
                    let key = current.ok_or_else(|| invalid("还没有候选"))?;
                    let feedback = if role == "voice" {
                        None
                    } else {
                        Some(prompt("追加修改说明，可留空", None)?).filter(|x| !x.trim().is_empty())
                    };
                    println!(
                        "将使用以下配方，可能计费。\n{}\n追加说明 {}",
                        state["steps"][role]["recipe"],
                        feedback.as_deref().unwrap_or("")
                    );
                    if prompt("输入 send 发起本次生成", None)? != "send" {
                        paused = true;
                        break;
                    }
                    state = apply(Action::Regenerate {
                        role: role.into(),
                        candidate: key,
                        feedback,
                        allow_remote: true,
                    })
                    .await?;
                } else if (role == "portrait" && matches!(mode.as_str(), "w" | "c"))
                    || (role == "logo" && mode == "a")
                {
                    let operation = match mode.as_str() {
                        "a" => studio::Edit::Avatar,
                        "w" => studio::Edit::White,
                        _ => studio::Edit::ClearBadge,
                    };
                    let candidate = state["steps"]["portrait"]["candidate"]
                        .as_str()
                        .ok_or_else(|| invalid("缺少主图"))?
                        .to_owned();
                    state = apply(Action::Refine {
                        operation,
                        candidate,
                    })
                    .await?;
                } else if mode != "p" {
                    if !matches!(mode.as_str(), "g" | "i") {
                        return Err(invalid("请输入 g、i、p 或 q"));
                    }
                    let default = r["provider"].as_str().unwrap_or("local");
                    let selected = prompt("配置 ID，导入可填 local", Some(default))?;
                    let row = options.iter().copied().find(|p| p["id"] == selected);
                    if row.is_none() && (mode == "g" || selected != "local") {
                        return Err(invalid("该步骤缺少可用模型，请运行 provider add 或 doctor"));
                    }
                    let mut next = default_recipe(i, row, voice_id.as_deref());
                    next["prompt"] = json!(prompt("提示词或素材说明", r["prompt"].as_str())?);
                    if i == 0 {
                        let v = prompt("音色 ID", voice_id.as_deref().or(r["voice_id"].as_str()))?;
                        if v.is_empty() {
                            return Err(invalid("请填写音色 ID"));
                        }
                        next["voice_id"] = json!(v);
                        for (key, label) in [("speed", "语速"), ("pitch", "音高")] {
                            let old = r[key]
                                .as_number()
                                .unwrap_or_else(|| next[key].as_number().unwrap())
                                .to_string();
                            let n = prompt(label, Some(&old))?;
                            let num: Value =
                                serde_json::from_str(&n).map_err(|_| invalid("请输入数字"))?;
                            if key == "speed" && !num.as_f64().is_some_and(|n| n > 0.)
                                || key == "pitch"
                                    && num.as_i64().and_then(|n| i32::try_from(n).ok()).is_none()
                            {
                                return Err(invalid("语速应为正数，音高应为整数"));
                            }
                            next[key] = num;
                        }
                        let emotion = prompt("情绪，可留空", r["emotion"].as_str())?;
                        if !emotion.is_empty() {
                            next["emotion"] = json!(emotion)
                        }
                    }
                    if mode == "g" && i >= 3 {
                        let model = next["model"].as_str().unwrap_or("");
                        if let Some(refs) = row.and_then(|p| p["references"][model].as_array()) {
                            let allowed: Vec<_> = refs
                                .iter()
                                .filter_map(|x| x.as_str())
                                .filter(|x| {
                                    matches!(*x, "portrait" | "brand") || i > 3 && *x == "logo"
                                })
                                .collect();
                            let refs = prompt(
                                &format!(
                                    "随请求发送的素材，可选 {}，逗号分隔，默认不发送",
                                    allowed.join(",")
                                ),
                                None,
                            )?;
                            if !refs.is_empty() {
                                next["references"] =
                                    json!(refs.split(',').map(str::trim).collect::<Vec<_>>());
                            }
                        }
                    }
                    r = next;
                    store(&path, &r)?;
                    let action = if mode == "i" {
                        let file = prompt("导入文件路径", None)?;
                        Action::Import {
                            role: role.into(),
                            recipe: path,
                            file: file.into(),
                        }
                    } else {
                        println!("将发送给所选供应商，可能计费。\n{r}");
                        if prompt("输入 send 发起本次生成", None)? != "send" {
                            paused = true;
                            break;
                        }
                        Action::Generate {
                            role: role.into(),
                            recipe: path,
                            allow_remote: true,
                        }
                    };
                    state = apply(action).await?;
                }
                if state["reused"]["role"] == role {
                    println!("与当前候选相同，已保留原确认状态。");
                }
                let candidate = state["steps"][role]["candidate"]
                    .as_str()
                    .ok_or_else(|| invalid("还没有候选，请先导入或生成"))?
                    .to_string();
                let ext = match role {
                    "voice"
                        if studio::read(root, &state["steps"][role])
                            .await?
                            .starts_with(b"RIFF") =>
                    {
                        "wav"
                    }
                    "voice" => "mp3",
                    "brand" => "txt",
                    "portrait" | "logo" => "png",
                    _ => "mp4",
                };
                let output = dir.join(format!("{role}-{}.{ext}", ids::new_id()));
                apply(Action::Preview {
                    candidate: None,
                    role: role.into(),
                    output: output.clone(),
                })
                .await?;
                println!("请检查 {}（原始格式）", output.display());
                if prompt("确认此候选请输入 yes，其他输入暂停", None)? != "yes" {
                    paused = true;
                    break;
                }
                state = apply(Action::Confirm {
                    role: role.into(),
                    candidate,
                })
                .await?;
            }
            if !paused {
                let msg = prompt("提交人物当前工作态，输入版本说明保存，留空稍后保存", None)?;
                if !msg.is_empty() {
                    state = apply(Action::Save { message: msg }).await?;
                }
            }
        }
    }
    let mut checks = vec![];
    let mut next = None;
    for role in STEPS {
        let c = &state["steps"][role];
        let valid = studio::valid_candidate(root, &state["steps"], role).await;
        if next.is_none() && !valid {
            next = Some(role)
        }
        let file = recipe(&dir, role);
        let r = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        let options = choices(&rows, role);
        let ready = r.as_ref().is_some_and(|r| {
            options
                .iter()
                .any(|p| p["id"] == r["provider"] && p["models"][channel(role)] == r["model"])
                && r["prompt"].as_str().is_some_and(|v| !v.trim().is_empty())
                && (role != "voice" || r["voice_id"].as_str().is_some_and(|v| !v.trim().is_empty()))
        });
        checks.push(json!({"role":role,"recipe":file,"generation_configured":ready,"available":options.iter().map(|p|&p["id"]).collect::<Vec<_>>(),"candidate":c["candidate"],"confirmed_and_verified":valid}));
    }
    let mut deps: Vec<_> = ["python3", "ffmpeg", "ffprobe"]
        .into_iter()
        .filter(|s| !providers::executable(s))
        .collect();
    if !deps.contains(&"python3") {
        for (module, name) in [("PIL", "Pillow"), ("fontTools", "fontTools")] {
            if !std::process::Command::new("python3")
                .args(["-I", "-c", &format!("import {module}")])
                .output()
                .is_ok_and(|o| o.status.success())
            {
                deps.push(name);
            }
        }
    }
    Ok(
        json!({"directory":dir,"steps":checks,"next":next,"paused":paused,"saved":state["saved"],"missing_render_tools":deps,"providers":rows}),
    )
}

pub fn print_report(v: &Value) {
    println!("配方目录  {}", v["directory"].as_str().unwrap_or_default());
    for s in v["steps"].as_array().into_iter().flatten() {
        let state = if s["confirmed_and_verified"] == true {
            "已确认"
        } else if s["candidate"].is_null() {
            "待制作"
        } else {
            "待核对"
        };
        let config = if s["generation_configured"] == true {
            "已配置生成服务"
        } else {
            "可本地导入，生成配置待补充"
        };
        println!(
            "{:10}  {state}  {config}",
            s["role"].as_str().unwrap_or_default()
        );
    }
    for p in v["providers"].as_array().into_iter().flatten() {
        if p["issues"] != json!([]) {
            println!("配置 {}  {}", p["id"], p["issues"]);
        }
    }
    if v["missing_render_tools"] != json!([]) {
        println!("渲染依赖缺失 {}", v["missing_render_tools"]);
    }
    if let Some(key) = v["next"].as_str() {
        println!("下一步 {key}，再次运行 init 继续。");
    } else {
        println!("全部候选已确认。可通过 status 核对草稿，save -m 保存版本。");
    }
    if let Some(cid) = v["saved"].as_str() {
        println!("最近保存版本 {cid}");
    }
}
