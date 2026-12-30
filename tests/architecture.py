"""Single-direction dependency rules, also run by the contract CI."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
rules = {
    "crates/*/src/**/*.rs": r"\b(?:sqlx|aip|reqwest)::",
    "crates/domain/src/**/*.rs": r"\b(?:tokio|std::fs)::",
    "crates/ports/src/**/*.rs": r"\b(?:tokio|std::fs)::",
    "src/core/**/*.rs": r"\b(?:sqlx|crate::(?:services|adapters|app|cli))::",
    "src/ports/**/*.rs": r"\b(?:sqlx|crate::(?:app|services|adapters|cli|core))::",
    "src/app/task.rs": r"\bbuiltins::",
    "src/app/builtins/workflows.rs": r"\bapp::task::",
    "src/app/goal/**/*.rs": r"\b(?:builtins|capability_kit)::|text\.(?:frequency|word_count)",
}

for pattern, forbidden in rules.items():
    for f in ROOT.glob(pattern):
        for n, line in enumerate(f.read_text().splitlines(), 1):
            if not line.lstrip().startswith("//") and re.search(forbidden, line):
                raise SystemExit(f"{f}:{n} forbidden dependency {line.strip()}")
print("PASS dependency boundaries")
