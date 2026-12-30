"""Signed local or HTTPS catalog. Requires Python 3.11+, OpenSSL and aip."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib
import urllib.request
import zipfile


def fetch(base, name, limit):
    if not re.fullmatch(r"[a-zA-Z0-9_-][a-zA-Z0-9_.-]+", name):
        raise ValueError("invalid catalog filename")
    if base.startswith("https://"):
        response = urllib.request.urlopen(base.rstrip("/") + "/" + name, timeout=30)
        if not response.url.startswith("https://"):
            response.close()
            raise ValueError("HTTPS required")
    else:
        response = (Path(base) / name).open("rb")
    with response:
        data = response.read(limit + 1)
    if len(data) > limit:
        raise ValueError("size limit exceeded")
    return data


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("catalog")
    parser.add_argument("key", type=Path)
    parser.add_argument("action", choices=["search", "install", "upgrade"])
    parser.add_argument("query", nargs="?", default="")
    parser.add_argument("--aip", default="aip")
    parser.add_argument("--workspace", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        index = Path(tmp) / "index.json"
        sig = Path(tmp) / "index.sig"
        index.write_bytes(fetch(args.catalog, index.name, 2**20))
        sig.write_bytes(fetch(args.catalog, sig.name, 16384))
        subprocess.run(["openssl", "dgst", "-sha256", "-verify", args.key.resolve(),
                        "-signature", sig, index], check=True, stdout=subprocess.DEVNULL)
        items = json.loads(index.read_bytes())
        if args.action == "search":
            print(json.dumps([i for i in items if args.query.lower() in str(i).lower()], ensure_ascii=False))
            return
        if not args.workspace or not args.workspace.is_dir():
            parser.error("provide --workspace pointing to an initialized workspace")
        item, = [i for i in items if i["id"] == args.query]
        data = fetch(args.catalog, item["file"], 64 << 20)
        digest = hashlib.sha256(data).hexdigest()
        if digest != item["sha256"]:
            raise ValueError("package digest mismatch")
        archive = Path(tmp) / "package.zip"
        archive.write_bytes(data)
        base = args.workspace.resolve() / "registry"
        if base.is_symlink():
            raise ValueError("invalid registry directory")
        base.mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=base) as staging:
            root = Path(staging) / digest
            root.mkdir()
            with zipfile.ZipFile(archive) as z:
                if len(z.filelist) > 2048 or sum(f.file_size for f in z.filelist) > 256 << 20:
                    raise ValueError("archive limits exceeded")
                for f in z.filelist:
                    if f.is_dir():
                        continue
                    path = root / f.filename
                    if not path.resolve().is_relative_to(root) or ".." in path.parts or path.exists():
                        raise ValueError("invalid archive path")
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(z.read(f))
                    if f.external_attr >> 16 & 0o111:
                        path.chmod(0o755)
            manifest = tomllib.loads((root / "capability.toml").read_text(encoding="utf8"))
            if any(manifest[k] != item[k] for k in ("id", "version")):
                raise ValueError("manifest mismatch")
            target = base / digest
            if target.exists():
                def hashes(folder):
                    return {p.relative_to(folder): hashlib.sha256(p.read_bytes()).digest()
                            for p in folder.rglob("*") if p.is_file()}
                if target.is_symlink() or any(p.is_symlink() for p in target.rglob("*")) or hashes(target) != hashes(root):
                    raise ValueError("cached package changed")
            else:
                root.rename(target)
        cmd = [args.aip, "--workspace", args.workspace, "capability", args.action, target]
        subprocess.run(cmd + (["--apply"] if args.action == "upgrade" else []), check=True)


if __name__ == "__main__":
    main()
