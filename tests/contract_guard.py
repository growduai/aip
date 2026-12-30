"""Review changes to v1 ports and historical migrations against the committed baseline."""
import hashlib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
for row in (ROOT/"tests/v1.sha256").read_text().splitlines():
    digest, name = row.split()
    content = (ROOT/name).read_bytes().replace(b"\r\n", b"\n")
    if hashlib.sha256(content).hexdigest() != digest:
        raise SystemExit(f"{name} changed. Review the public contract. Append migrations, never edit them.")
print("PASS v1 core, ports and migration baseline")
