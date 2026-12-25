"""Use the same workspace providers as AIP Studio. Credentials remain in Rust."""
import io
import json
import os
from pathlib import Path
import subprocess


def request(operation, data):
    if os.environ.get("AIP_WORKSHOP_REMOTE") != "yes":
        raise RuntimeError("需要 --allow-remote")
    channel = "TTS" if operation == "voice.generate" else "IMAGE"
    provider = os.environ.get("AIP_WORKSHOP_" + channel)
    if not provider:
        raise RuntimeError("请在 Studio 选择 " + channel + " 供应商")
    if channel == "TTS" and os.environ.get("AIP_WORKSHOP_VOICE_SETTINGS"):
        data.update(json.loads(os.environ["AIP_WORKSHOP_VOICE_SETTINGS"]))
    proc = subprocess.run([os.environ["AIP_WORKSHOP_BIN"], "--workspace",
                           os.environ["AIP_WORKSHOP_ROOT"], "workshop",
                           "--allow-remote", "provider-call", provider, operation],
                          input=json.dumps(data).encode(), capture_output=True)
    if proc.returncode:
        raise RuntimeError(proc.stderr.decode(errors="replace").strip()[-300:])
    return proc.stdout


def upload(path, mime_type=None):
    return str(Path(path).resolve(strict=True))


def call(tool, args):
    if tool == "image.generate":
        spec = dict(args["requests"][0])
        refs = spec.pop("reference_images", [])
        spec["references"] = [{"path": r["url"], "role": "portrait",
                               "mime_type": r.get("mime_type", "image/png")} for r in refs]
        return {"success_items": [{"node_id": request(tool, spec)}]}
    if tool == "image.remove-background":
        return {"node_id": request(tool, {"path": args["image_url"]})}
    if tool == "image.describe":
        info = args["image_info"][0]
        result = request(tool, {"path": info["url"], "prompt": info["prompt"]})
        return {"results": [{"success": True, "description": result.decode()}]}
    raise ValueError("未知制作能力")


def download(node_id, dest):
    from PIL import Image
    with Image.open(io.BytesIO(node_id)) as image:
        image.load()
        dest.parent.mkdir(parents=True, exist_ok=True)
        image.save(dest, format="PNG")
    return dest
