#!/usr/bin/env bash
# CI 门（testing.md §8「每次提交」）：fmt → clippy → 领域测试 → 文档一致性。
# 全部离线；任何一步失败即非零退出。
set -euo pipefail
cd "$(dirname "$0")"

echo "== 1/4 cargo fmt --check =="
cargo fmt --check

echo "== 2/4 cargo clippy -D warnings =="
cargo clippy --all-targets -- -D warnings

echo "== 3/4 cargo test（离线全量） =="
cargo test --quiet

echo "== 4/4 文档一致性检查（OQ9） =="
python3 tools/check-docs-consistency.py

echo "CI 门全部通过 ✓"
