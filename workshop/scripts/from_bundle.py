"""Make an editable model from a verified AIP presentation bundle."""
import argparse
import hashlib
import json
from pathlib import Path
import sys
import tempfile
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from workshopkit import model, paths
from build_model import normalize


def convert(source, slug):
    dest = paths.model_dir(slug)
    if dest.exists() or dest.is_symlink():
        raise ValueError("目标人物目录已存在")
    dest.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(source) as z, tempfile.TemporaryDirectory(dir=dest.parent) as tmp:
        root = Path(tmp) / slug
        root.mkdir()
        if len(z.namelist()) != 8 or len(set(z.namelist())) != 8:
            raise ValueError("素材包文件数量异常")
        if any(i.compress_type != zipfile.ZIP_STORED for i in z.infolist()):
            raise ValueError("仅支持 AIP 原生素材包")
        manifest = json.loads(z.read("manifest.json"))

        def read(name):
            data = z.read(name)
            if hashlib.sha256(data).hexdigest() != manifest["files"][name]:
                raise ValueError("摘要错误 " + name)
            return data

        src = json.loads(read("model.json"))
        if src["format"] != "aip.presentation.v1" or any(
            not src.get(k) or src[k] != manifest[k] for k in ("person_id", "person_revision")
        ):
            raise ValueError("人物或版本不匹配")
        voice = src["assets"]["voice"]
        if voice not in ("assets/voice.wav", "assets/voice.mp3"):
            raise ValueError("样音格式错误")
        targets = {
            "portrait": f"assets/character/{slug}_character_2k_nobg.png",
            "logo": "assets/brand/logo.png",
            "voice": "assets/voice/sample" + Path(voice).suffix,
            "intro": f"assets/brand/clips/{slug}_intro_3s_1080p.mp4",
            "outro": f"assets/brand/clips/{slug}_outro_3s_1080p.mp4",
        }
        for key, rel in targets.items():
            name = "assets/" + key + Path(rel).suffix
            if src["assets"][key] != name:
                raise ValueError("素材路径错误 " + key)
            out = root / rel
            out.parent.mkdir(parents=True, exist_ok=True)
            out.write_bytes(read(name))
        data = normalize({
            "persona": read("persona.md").decode(),
            "voice": src["voice"],
            "brand": {"name": src["brand"], "clips": {k: targets[k] for k in ("intro","outro")}},
            "assets": {"mascot": targets["portrait"], "logo": targets["logo"],
                       "sample": targets["voice"], "avatar": f"assets/character/{slug}_avatar.png",
                       "source": f"assets/character/{slug}_source.png",
                       "mascot_plain": f"assets/character/{slug}_character_2k_nobg_nobadge.png",
                       "pose_sheet": f"assets/character/{slug}_pose_sheet.png"},
            "aip": {k: src[k] for k in ("person_id","person_revision","persona_revision","tts")},
        }, slug)
        out = root / "model.json"
        out.write_text(json.dumps(data, indent=2, ensure_ascii=False), encoding="utf-8")
        model.load(out)
        root.rename(dest)
    print(dest / "model.json")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="从 Studio ZIP 建立独立编辑目录，保留人物提交来源")
    parser.add_argument("bundle", type=Path)
    parser.add_argument("--person", required=True)
    args = parser.parse_args()
    try:
        convert(args.bundle, args.person)
    except (OSError, ValueError, KeyError, TypeError, zipfile.BadZipFile, model.ModelError) as exc:
        parser.error(str(exc))
