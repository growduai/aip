"""Review changes to v1 ports and historical migrations against the committed baseline."""
import hashlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
seen=set()
for row in (ROOT/"tests/v1.sha256").read_text().splitlines():
    digest, name = row.split()
    if name in seen: raise SystemExit(f"duplicate baseline {name}")
    seen.add(name)
    content = (ROOT/name).read_bytes().replace(b"\r\n", b"\n")
    if hashlib.sha256(content).hexdigest() != digest:
        raise SystemExit(f"{name} changed. Review the public contract. Append migrations, never edit them.")
expected={p.relative_to(ROOT).as_posix() for pattern in ("migrations/*.sql","src/core/**/*.rs","src/ports/**/*.rs","crates/*/src/**/*.rs") for p in ROOT.glob(pattern)}
if expected != seen:
    raise SystemExit(f"review v1 baseline inventory: {sorted(expected ^ seen)}")
print("PASS v1 core, ports and migration baseline")

import runpy
runpy.run_path(str(ROOT / "tests/architecture.py"))
