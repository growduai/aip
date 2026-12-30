"""Single-direction dependency rules, also run by the contract CI."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
rules = {
    "crates/*/src/**/*.rs": r"\b(?:aip|reqwest)::",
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

# Cargo resolves renamed dependencies before validation. Include conditional dependencies.
import json
import subprocess

def check_packages(packages):
    graph = {
        "aip": {"aip-cli", "aip-application"},
        "aip-cli": {"aip-application"},
        "aip-application": {"aip-domain","aip-ports","aip-builtins","aip-autonomy","aip-runtime","aip-capability"},
        "aip-autonomy": {"aip-domain"},
        "aip-ports": set(), "aip-domain": set(), "aip-runtime": set(),
        "aip-builtins": set(), "aip-capability": set(),
    }
    if {p["name"] for p in packages} != set(graph):
        raise ValueError("review workspace membership")
    for package in packages:
        name = package["name"]
        deps = {d["name"] for d in package["dependencies"] if d["kind"] != "dev"}
        if deps.intersection(graph) != graph[name]:
            raise ValueError(f"review {name} internal edges {deps.intersection(graph)}")
        if name not in {"aip","aip-application","aip-cli"}:
            infra = {"sqlx","reqwest","clap","tokio","libc"}
            if name == "aip-runtime":
                infra -= {"tokio","libc"}
            if deps & infra:
                raise ValueError(f"{name} unexpected infrastructure {deps & infra}")

packages = json.loads(subprocess.check_output([
    "cargo","metadata","--offline","--locked","--no-deps","--format-version","1",
    "--manifest-path", str(ROOT / "Cargo.toml")
]))["packages"]
check_packages(packages)
domain = next(p for p in packages if p["name"] == "aip-domain")
domain["dependencies"].append({"name":"sqlx","kind":None})
try:
    check_packages(packages)
except ValueError:
    pass
else:
    raise AssertionError("domain storage dependency was accepted")
print("PASS workspace graph and negative control")
