# 更新日志

格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)；版本遵循语义化版本。已实现能力以本日志与 [docs/detailed-design.md](docs/detailed-design.md) 头部实现状态行为准，预期设计不入本日志。

## [Unreleased]

### Changed

- **媒体通道改为可选**（设计修订，vai `docs/modules/aip.md` 同步）：对话是核心必需通道（CLI 对话与文档产出为主能力）；声音/图片/视频按需绑定，未绑定不影响就绪度。
- `doctor` 体检项语义调整：`channels_ready`（四通道全要求 ready）拆分为 `dialogue_ready`（必需，未绑定判红）与 `media_channels`（可选，恒为说明性）；`media_providers` 未配置供应商时不再判红，改为信息项。依赖 `doctor --json` 输出的脚本需要同步。

### Fixed

- `person history` 在有提交的分支上必现 `E_DB`（连接池在 `timeline::log` 查询前被提前关闭）——调整关闭时序，实测 damao 工作区恢复。

## [0.1.0] - 2026-12-21

首个公开发布版本：本地优先的数字人工作区 CLI——培养、呈现并导出数字人（Person）。

### 新增

- **对话运行时**：OpenAI 兼容 / Ollama / mock 三后端；5 个模型可调用工具与批量工具调用协议；会话管理（list / show / 软删）；REPL 本地控制指令（`:help` `:new` `:resume` `:quit`）。
- **文档工作区闭环**：授权目录（六级权限 `read,draft,edit-copy,overwrite,external-send,delete`）→ 导入（默认 `md,txt`）→ trigram 中文检索 → 草稿区（L1）→ PatchSet 提案 / 预览 / 应用（base 漂移即冲突）→ 外部修改检测（sync）→ 行级 diff。
- **审批协议**：nonce + 目标哈希绑定；分级 L0–L3；L3（覆盖源文件）须审批卡片确认，目标哈希漂移即失效。
- **任务状态机**：draft → review → deliver 步骤 JSON；run / pause / resume / cancel / accept；断点恢复。
- **学习闭环**：学习活动 → 候选规则（规则即记忆）→ 人工审核（accept / edit / reject / expire）；回归门 + 掌握门（D10：mastered 须引用一次 pass 评测，回归失败自动降级）。
- **版本时间线 DAG**：commit / branch（create / checkout / list）/ diff / merge（冲突须 `--decision` 逐条裁决）/ revert（生成新提交不删历史）/ tag / fsck；表现绑定随提交版本化。
- **四通道媒体**：可插拔供应商注册表——内置 minimax / glm / piper 编译期适配器 + 外部供应商进程信封（`--scope external --command`）；speak / image / video / video-poll（异步任务恢复）；身份素材登记入内容寻址对象库（`asset`，同 (person, 哈希) 幂等）。
- **人格契约**：Markdown 契约编辑 / 发布（同一时刻仅一份 published）/ 历史 / 导出正本（`persona export`）。
- **评测自动化**：`evaluate run` 确定性断言；`eval-auto` 全自动闭环（真实执行 → 草稿捕获 → 断言 → 指标报告，绑定四元组落库）。
- **导入导出与备份**：`.aip` 包导出导入（校验通过才写入，同 ID 冲突转新副本）；工作区备份（SQLite 一致副本 + 文件树 + 哈希清单）与恢复（预览换入，旧数据入安全区）。
- **可观测性**：`capabilities --json` 能力目录（契约四格：inputs / outputs / idempotency / approval）；`doctor` 就绪度体检（只报告不修改）；全局 `--json` 版本化信封。

### 对外契约（自本版起冻结）

- `--json` 信封与 `error` 段结构；`E_*` 错误码词表（41 个）；退出码八档（`0/1/2/3/4/5/6/7`）；审批分级 L0–L3；产物与溯源模型；Person 隔离不变量。后续版本按语义化版本演进，破坏性变更升主版本并给迁移期。

### 数据格式

- 工作区库 `aip.sqlite`（迁移 0001–0015）；对象存储 `objects/<sha256>`；交换格式 `.aip` 包（ZIP + 清单）。首版无历史格式迁移问题；升级 / 回滚以 `workspace backup` / `restore` 为准。

### 真实联调记录

- GLM（glm-4.6）对话全链路：工具循环、带 span 引用的来源纪要。
- MiniMax 四通道：对话（E2E-01）、语音（65KB MP3）、图片（160KB JPEG）、视频（MP4 提交 → 轮询 → 下载全流程）。
- PostgreSQL 内核专家培养实测：学习增益可测量（[reports/pg-kernel-training.md](reports/pg-kernel-training.md)）。
- 质量基线：双模型 4 轮全 pass、引用 25/25（[reports/baseline-2026-12.md](reports/baseline-2026-12.md)）。

### 已知限制

见[用户手册 §14](docs/user-guide.md#14-v010-已知限制)：`chat --offline` 未实现；REPL 无 `:model` / `:privacy`；`presentation preview` 未实现；内置适配器暂无 ASR（外部声音适配器可提供）；Piper 真机链路待验证；文档默认只收 `md,txt`；工作区按单机单用户设计。

### 验证

- `cargo test`：123 项自动化测试全绿（23 个集成测试套件 + 单元测试）。
- CI 门 `./ci.sh` 四步全过：fmt → clippy -D warnings → test → 文档一致性。

### 安装与升级

从 [GitHub Release](https://github.com/growduai/aip/releases/tag/v0.1.0) 下载预编译包（`x86_64-linux-gnu`、`aarch64-macos`、`x86_64-macos`、`universal2-macos`），解包后校验与运行：

```bash
sha256sum -c aip-0.1.0-checksums-sha256.txt   # 汇总校验和
tar xzf aip-0.1.0-x86_64-linux-gnu.tar.gz && ./aip-0.1.0/aip --help
```

包内含 `aip`、README、CHANGELOG、用户 / 配置手册与 `BUILD-INFO.txt`（版本 / commit / rustc 溯源）。**不提供 Windows 制品**：单写者锁未接入（非 unix 平台写操作报 Busy），跨平台随后续里程碑。

或从源码构建：

```bash
git clone https://github.com/growduai/aip && cd aip
cargo build --release   # 产物 target/release/aip
./target/release/aip --help
```

首版无升级路径；回滚即 checkout 对应 tag。升级或回滚前先 `aip workspace backup`。

[0.1.0]: https://github.com/growduai/aip/releases/tag/v0.1.0
