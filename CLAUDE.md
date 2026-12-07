# CLAUDE.md

本仓库的 AI 作业说明在 [`AGENTS.md`](AGENTS.md)。

开工前请读它，以及它指向的 `docs/kernel.md`（领域 SSOT）与 `docs/ui.md`（界面 SSOT）。

最要紧的三条：

1. **规范 + 守卫 + 实现，同批落地**——改了 `docs/kernel.md` / `docs/ui.md` / schema
   就要有对应实现，改了实现就要有对应规范。
2. **代码用中文标识符**，注释写**为什么**，不做全仓重排。
3. **提交前四道自检**：前端 typecheck + build + test、
   `cargo test --workspace --no-fail-fast` + `cargo clippy --workspace --all-targets`（0 警告）、
   `python3.11 tools/check-docs-consistency.py --cross`（本机 `python3` 是 3.6，跑不了）。
