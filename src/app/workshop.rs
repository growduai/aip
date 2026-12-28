//! Embedded, file-oriented asset tools. No runtime checkout or script lookup.
use std::{fs, io, path::PathBuf, process::Command};

macro_rules! resources {
    ($($name:literal),* $(,)?) => {
        &[$(($name,include_bytes!(concat!("../../workshop/",$name)) as &[u8])),*]
    }
}
const RESOURCES: &[(&str, &[u8])] = resources![
    "workshopkit/__init__.py",
    "workshopkit/cli.py",
    "workshopkit/fonts.py",
    "workshopkit/look.py",
    "workshopkit/model.py",
    "workshopkit/paths.py",
    "workshopkit/run.py",
    "workshopkit/version.py",
    "assets/fonts/AIVMonoCJKSC-Regular.otf",
    "assets/fonts/AIVSansCJKSC-Bold.otf",
    "assets/fonts/AIVSansCJKSC-Regular.otf",
    "assets/fonts/SOURCE.json",
    "assets/fonts/extra_chars.txt",
    "entry.py",
    "rules/model-schema.json",
    "scripts/brand/generate_backgrounds.py",
    "scripts/brand/generate_poses.py",
    "scripts/brand/make_audio_brand.py",
    "scripts/brand/render_brand.py",
    "scripts/build_assets.py",
    "scripts/build_model.py",
    "workshopkit/provider.py",
    "scripts/character/_persona.py",
    "scripts/character/add_glasses.py",
    "scripts/character/clear_badge.py",
    "scripts/character/generate_character.py",
    "scripts/character/generate_source.py",
    "scripts/character/make_avatar.py",
    "scripts/character/make_white.py",
    "scripts/character/stamp_badge.py",
    "scripts/doctor.py",
    "scripts/from_bundle.py",
    "scripts/voice/prepare.py",
    "scripts/install_font.py",
    "scripts/voice/check_pronunciation.py",
    "scripts/voice/measure_voice.py",
    "scripts/voice/pronunciation.py",
];

use super::providers::invalid;
use crate::{
    adapters::{external, media},
    error::Result,
    ports::media::{ImageRequest, VoiceRequest},
};
use serde_json::{json, Value};
use std::{io::Write, path::Path};

fn supports(list: &Value, key: &str) -> bool {
    list.as_array().is_some_and(|a| a.iter().any(|v| v == key))
}

async fn bridge(root: &Path, id: &str, op: &str) -> Result<Vec<u8>> {
    let cfg = super::media::load_provider(root, id)?;
    let model = media::model_for(
        &cfg,
        if op == "voice.generate" {
            "tts"
        } else {
            "image"
        },
    )
    .ok_or_else(|| invalid("未配置模型"))?;
    let mut input: Value = serde_json::from_reader(io::stdin().lock())?;
    let fields = input
        .as_object_mut()
        .ok_or_else(|| invalid("需要 JSON 对象"))?;
    let failed = |_| invalid("服务调用失败，请检查供应商配置与适配器");
    let out = match op {
        "voice.generate" => {
            let text = fields
                .remove("text")
                .and_then(|v| v.as_str().map(str::to_owned))
                .ok_or_else(|| invalid("缺少文本"))?;
            fields.remove("output_file");
            media::voice(&cfg)?
                .synthesize(&VoiceRequest {
                    text,
                    voice_model: model,
                    params: json!({"voice_setting":input}),
                    remote_allowed: true,
                })
                .await
                .map_err(failed)?
        }
        "image.generate" => {
            let prompt = fields
                .remove("prompt")
                .and_then(|v| v.as_str().map(str::to_owned))
                .ok_or_else(|| invalid("缺少提示词"))?;
            if let Some(refs) = fields.get_mut("references").and_then(Value::as_array_mut) {
                for item in refs {
                    if !external::is_external(&cfg)
                        || !supports(&cfg.models["references"][&model], "portrait")
                        || item["role"] != "portrait"
                    {
                        return Err(invalid("模型不支持 portrait 参考图"));
                    }
                    item["sha256"] = json!(crate::ids::sha256_hex(&fs::read(
                        item["path"].as_str().ok_or_else(|| invalid("缺少路径"))?
                    )?));
                }
            }
            media::image(&cfg)?
                .generate(&ImageRequest {
                    prompt,
                    image_model: model,
                    params: input,
                    remote_allowed: true,
                })
                .await
                .map_err(failed)?
        }
        "image.describe" | "image.remove-background"
            if external::is_external(&cfg) && supports(&cfg.models["image_ops"], &op[6..]) =>
        {
            input["model"] = json!(model);
            let data = external::invoke(&cfg, op, input, 180)
                .await
                .map_err(failed)?;
            if op == "image.describe" {
                return Ok(data["description"]
                    .as_str()
                    .ok_or_else(|| invalid("缺少 description"))?
                    .as_bytes()
                    .to_vec());
            }
            external::media_ref_from(&data, "external:image").map_err(failed)?
        }
        _ => return Err(invalid("不支持该操作")),
    };
    match out.bytes {
        Some(b) => Ok(b),
        None => super::media::download(&out.provider_ref).await,
    }
}

pub async fn run(
    root: &Path,
    model: Option<PathBuf>,
    allow_remote: bool,
    mut args: Vec<String>,
    json: bool,
    image: Option<String>,
    voice: Option<String>,
) -> i32 {
    if args.first().is_some_and(|v| v == "provider-call") {
        if !allow_remote || args.len() != 3 {
            eprintln!("需要 --allow-remote 和供应商、操作");
            return 2;
        }
        return match bridge(root, &args[1], &args[2]).await {
            Ok(b) if io::stdout().write_all(&b).is_ok() => 0,
            _ => {
                eprintln!("制作服务调用失败，请检查模型、能力与供应商配置");
                2
            }
        };
    }
    if json {
        args.push("--json".into())
    }
    match execute(
        root,
        model,
        allow_remote,
        args,
        image.as_deref(),
        voice.as_deref(),
    ) {
        Ok(exit) => exit,
        Err(e) => {
            eprintln!("素材制作失败：{e}");
            2
        }
    }
}
fn execute(
    root: &Path,
    model: Option<PathBuf>,
    remote: bool,
    args: Vec<String>,
    image: Option<&str>,
    voice: Option<&str>,
) -> Result<i32> {
    let (_tmp, mut cmd) = prepare(model, remote)?;
    configure(&mut cmd, root, remote, &args, image, voice)?;
    Ok(cmd.args(args).status()?.code().unwrap_or(1))
}

fn configure(
    cmd: &mut Command,
    root: &Path,
    remote: bool,
    args: &[String],
    image: Option<&str>,
    voice: Option<&str>,
) -> Result<()> {
    if !remote || args.len() < 2 || args.iter().any(|s| s == "--help" || s == "-h") {
        return Ok(());
    }
    let action = args[..2].join(" ");
    let cut = matches!(
        action.as_str(),
        "character generate" | "character glasses" | "brand poses" | "assets build"
    );
    let describe = matches!(action.as_str(), "brand backgrounds" | "assets build");
    if cut || describe || action == "character source" {
        let id =
            image.ok_or_else(|| invalid("请用 models --image 或 --image-provider 指定图像服务"))?;
        let cfg = super::media::load_provider(root, id)?;
        let model = media::model_for(&cfg, "image").ok_or_else(|| invalid("缺少 image 模型"))?;
        if cut
            && (!external::is_external(&cfg)
                || !supports(&cfg.models["references"][&model], "portrait")
                || !supports(&cfg.models["image_ops"], "remove-background"))
        {
            return Err(invalid("需要 portrait 参考图和 remove-background 能力"));
        }
        if describe
            && (!external::is_external(&cfg) || !supports(&cfg.models["image_ops"], "describe"))
        {
            return Err(invalid("需要 describe 能力"));
        }
        cmd.env("AIP_WORKSHOP_IMAGE", id);
    }
    if action == "voice check"
        && args
            .iter()
            .any(|s| s.starts_with("--word") || s.starts_with("--calibrate"))
    {
        let id =
            voice.ok_or_else(|| invalid("请用 models --voice 或 --voice-provider 指定语音服务"))?;
        media::model_for(&super::media::load_provider(root, id)?, "tts")
            .ok_or_else(|| invalid("缺少 tts 模型"))?;
        cmd.env("AIP_WORKSHOP_TTS", id);
    }
    cmd.env("AIP_WORKSHOP_ROOT", std::path::absolute(root)?)
        .env("AIP_WORKSHOP_BIN", std::env::current_exe()?);
    Ok(())
}

pub fn make(
    root: &Path,
    dir: &Path,
    model: Option<PathBuf>,
    remote: bool,
    args: &[String],
    recipes: &Value,
) -> Result<Value> {
    let (_tmp, mut cmd) = prepare(model, remote)?;
    configure(
        &mut cmd,
        root,
        remote,
        args,
        recipes["portrait"]["provider"].as_str(),
        recipes["voice"]["provider"].as_str(),
    )?;
    for (key, role, channel) in [
        ("AIP_WORKSHOP_TTS", "voice", "tts"),
        ("AIP_WORKSHOP_IMAGE", "portrait", "image"),
    ] {
        if !cmd
            .get_envs()
            .any(|(name, value)| name == key && value.is_some())
        {
            continue;
        }
        let selected = &recipes[role];
        let cfg = super::media::load_provider(root, selected["provider"].as_str().unwrap_or(""))?;
        if media::model_for(&cfg, channel).as_deref() != selected["model"].as_str() {
            return Err(invalid("供应商模型已改变，请用 models 重新选择"));
        }
        if role == "voice" {
            if selected["voice_id"]
                .as_str()
                .is_none_or(|s| s.trim().is_empty())
            {
                return Err(invalid("请用 models --voice-id 设置音色"));
            }
            let mut settings = json!({});
            for field in ["voice_id", "speed", "pitch", "emotion"] {
                if !selected[field].is_null() {
                    settings[field] = selected[field].clone();
                }
            }
            cmd.env("AIP_WORKSHOP_VOICE_SETTINGS", settings.to_string());
        }
    }
    let output = cmd.current_dir(dir).args(args).output()?;
    if !output.status.success() {
        return Err(invalid(
            String::from_utf8_lossy(&output.stderr)
                .lines()
                .last()
                .unwrap_or("制作失败，请检查模型和依赖"),
        ));
    }
    Ok(json!({"output":String::from_utf8_lossy(&output.stdout),"workdir":dir}))
}

fn prepare(model: Option<PathBuf>, remote: bool) -> io::Result<(tempfile::TempDir, Command)> {
    let tmp = tempfile::tempdir()?;
    for (rel, bytes) in RESOURCES {
        let path = tmp.path().join(rel);
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(path, bytes)?;
    }
    fs::write(tmp.path().join("VERSION"), env!("CARGO_PKG_VERSION"))?;
    let mut cmd = Command::new("python3");
    for key in ["IMAGE", "TTS", "ROOT", "BIN", "VOICE_SETTINGS"] {
        cmd.env_remove(format!("AIP_WORKSHOP_{key}"));
    }
    cmd.env_remove("AIP_MODEL")
        .env_remove("AIP_MODELS_DIR")
        .env("AIP_WORKSHOP_REMOTE", if remote { "yes" } else { "no" })
        .env("PYTHONDONTWRITEBYTECODE", "1");
    if let Some(file) = model {
        let path = file.canonicalize()?;
        if !path.is_file() || path.file_name() != Some("model.json".as_ref()) {
            return Err(io::Error::other("需要 <人物>/model.json"));
        }
        let parent = path
            .parent()
            .and_then(|d| d.parent())
            .ok_or_else(|| io::Error::other("模型目录无效"))?;
        cmd.env("AIP_MODEL", &path).env("AIP_MODELS_DIR", parent);
    }
    cmd.arg(tmp.path().join("entry.py"));
    Ok((tmp, cmd))
}

/// The studio only invokes fixed offline operations inside an isolated directory.
pub(super) fn local(dir: &std::path::Path, args: &[&str]) -> crate::error::Result<Vec<u8>> {
    let (_tmp, mut cmd) = prepare(Some(dir.join("model.json")), false)?;
    let output = cmd.current_dir(dir).args(args).output()?;
    if !output.status.success() {
        let msg = String::from_utf8_lossy(&output.stderr);
        return Err(crate::error::AipError::Usage(format!(
            "本地素材加工失败：{}",
            msg.lines().last().unwrap_or("请检查 Python 依赖")
        )));
    }
    Ok(output.stdout)
}
