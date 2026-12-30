import json
import hashlib
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

tool = Path(__file__).resolve().parents[1] / "tools/registry.py"
aip = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as tmp:
    base = Path(tmp)
    ws = base / "workspace"

    def run(*args, fail=False):
        result = subprocess.run(args, cwd=base, capture_output=True, text=True)
        assert (result.returncode != 0) == fail, result.stderr
        return result.stdout

    run(aip, "--workspace", ws, "workspace", "init", "--path", ws)
    run(aip, "capability", "scaffold", base, "--id", "fixture", "--name", "Fixture", "--operation", "sample.count=Count")
    run("openssl", "genrsa", "-out", "key", "2048")
    run("openssl", "rsa", "-in", "key", "-pubout", "-out", "public")
    cmd = [sys.executable, tool, base, "public"]
    for version, action in [("0.1.0","install"),("0.1.1","upgrade")]:
        path = base / "fixture/capability.toml"
        path.write_text(path.read_text().replace("0.1.0",version))
        package = Path(shutil.make_archive(str(base / "fixture"), "zip", base / "fixture"))
        item = dict(id="fixture", version=version, file=package.name, sha256=hashlib.sha256(package.read_bytes()).hexdigest())
        (base / "index.json").write_text(json.dumps([item]))
        run("openssl", "dgst", "-sha256", "-sign", "key", "-out", "index.sig", "index.json")
        assert json.loads(run(*cmd,"search","fix")) == [item]
        run(*cmd,action,"fixture","--aip",aip,"--workspace",ws)
        package.write_bytes(b"bad")
        run(*cmd,action,"fixture","--aip",aip,"--workspace",ws,fail=True)
        (base / "index.json").write_text("[]")
        run(*cmd,"search",fail=True)
    run(aip, "--workspace",ws,"capability","rollback","fixture","--apply")
    print("PASS signed catalog, package digest, upgrade and rollback")
