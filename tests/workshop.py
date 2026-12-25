"""Run with python3 tests/workshop.py /absolute/path/to/aip. No AIM checkout."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import zipfile

from PIL import Image


with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    binary = root / "aip"
    shutil.copy2(sys.argv[1], binary)

    def run(*args, fail=False):
        p = subprocess.run([binary, "workshop", *args], cwd=root, timeout=40,
                           capture_output=True, text=True, env=dict(os.environ, AIM_MODEL="/missing/model.json"))
        assert bool(p.returncode) == fail, (args, p.stderr, p.stdout)
        return p.stderr if fail else p.stdout

    catalog = json.loads(run("capabilities", "--json"))["capabilities"]
    assert len({i["id"] for i in catalog}) == 19
    for item in catalog:
        assert item["command"] == ["aip", "workshop", *item["id"].split()]
        if item["approval"] == "quota":
            assert "--allow-remote" in run(*item["id"].split(), fail=True)
    assert "--allow-remote" in run("voice", "check", "--word", "测试", fail=True)

    image = root / "example.png"
    Image.new("RGBA", (300, 300), "blue").save(image)
    data = {"persona.md": "讲师".encode(), "assets/portrait.png": image.read_bytes(),
            "assets/logo.png": image.read_bytes(), "assets/voice.wav": b"RIFF",
            "assets/intro.mp4": b"intro", "assets/outro.mp4": b"outro"}
    origin = dict(person_id="test", person_revision="rev")
    model = dict(**origin, format="aip.presentation.v1", persona_revision="p1",
                 brand="Teacher", tts="demo", voice=dict(voice_id="v1", speed=1.1, pitch=0,
                 pronunciation={"行锁":"航锁"}), assets={Path(f).stem:f for f in data if f.startswith("assets/")})
    data["model.json"] = json.dumps(model).encode()
    data["manifest.json"] = json.dumps(dict(**origin, files={
        f:hashlib.sha256(b).hexdigest() for f,b in data.items()})).encode()
    def save():
        with zipfile.ZipFile(root/"person.zip","w") as archive:
            for f,b in data.items():
                archive.writestr(f,b)
    save()
    args = ("model","unpack","person.zip","--person")
    run(*args, "../escape", fail=True)
    run(*args, "demo")
    run(*args, "demo", fail=True)
    data["persona.md"] = b"changed"
    save()
    run(*args, "tampered", fail=True)
    assert not (root/"models/tampered").exists()
    m = "models/demo/model.json"
    assert json.loads((root/m).read_text())["aip"]["person_revision"] == "rev"
    run("model","build","--person","demo","--check")
    run("--model",m,"character","avatar","--size","160")
    assert Image.open(root/"models/demo/assets/character/demo_avatar.png").size == (160,160)
    (root/"script.txt").write_text("行锁")
    assert run("--model",m,"voice","prepare","script.txt") == "航锁"
    assert (root/"script.txt").read_text() == "行锁"
    print("PASS: 19 commands, consent, ZIP integrity, isolation, avatar and pronunciation")
