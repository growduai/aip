# aip 产品手册

开发版支持[统一制作入口与模型配置](workshop.md)。用 `aip presentation studio Teacher models` 查看当前分支的模型，open 打开已保存版本，make 制作素材，collect 回写候选。

> 本手册面向评估者与使用者，概述产品能力、通道矩阵、培养流程、质量证据与已知边界。操作细节见[用户手册](user-guide.md)，命令全集见 [CLI 设计](cli.md)，实现细节见[详细设计](detailed-design.md)。

## 1. 产品是什么

aip 是本地优先的 CLI 产品：在一台机器上**培养、呈现并导出数字人（Person）**。数字人以**对话为核心必需通道**，声音、图片、视频作为可选扩展通道按需绑定；在授权范围内处理文档协作任务；从示范与反馈中以可评测方式成长；历史形成可提交、分支、合并、回滚的版本时间线；最终导出为可校验恢复的 `.aip` 包。

三大价值支柱：

| 支柱 | 含义 | 证据要求 |
|---|---|---|
| 可成长 | 从示范与反馈中学出个人规则与技能 | 学习前后评测对照（`aip eval-auto`） |
| 可信 | 每个产物可溯源、可审阅、可回滚 | 引用回到原文 span；审批/工具调用/审计全落库 |
| 可携带 | 数字人与成长记录可迁移 | `.aip` 导入校验报告 + 缺依赖清单 |

## 2. 实现状态总览

| 能力域 | 状态 | 真机验证 |
|---|---|---|
| 对话运行时（流式/会话恢复/工具循环/多动作批量解析） | ✅ 已实现 | GLM glm-4.6 / MiniMax M3.1-Flash 实测 |
| 文档工作区（授权/解析/中文检索/草稿/PatchSet/冲突） | ✅ 已实现 | 真实语料导入 + 检索 + 引用回溯 |
| 审批与任务（风险分级/nonce 审批/状态机/断点恢复） | ✅ 已实现 | 真机越权拒绝 + 恢复实测 |
| 学习闭环（规则即记忆/回归门/掌握门） | ✅ 已实现 | PG 专家培养实测（增益可测量） |
| 时间线（commit/branch/merge/revert/fsck） | ✅ 已实现 | 双父合并 + 双向回滚 + fsck 全绿 |
| `.aip` 导入导出 | ✅ 已实现 | 跨工作区 roundtrip 实测（FTS/技能迁移） |
| 备份恢复（哈希清单/预览/换入） | ✅ 已实现 | 篡改拒绝 + roundtrip 实测 |
| 四通道媒体（可插拔：MiniMax/GLM/Piper） | ✅ 框架+联调 | MiniMax 语音/图片/视频/对话实测；Piper 框架就位 |
| 评测自动化（`aip eval-auto` 指标报告） | ✅ 已实现 | 双模型 4 轮基线（见质量证据） |
| 人格契约（edit/publish/show，对话读取发布版） | ✅ 已实现 | 真机验证契约约束行为 |
| ASR 语音输入（`chat --audio`） | ✅ 框架就位 | 真机联调待 ASR 模型配额 |
| Piper 真机联调 | ⏸ 待办 | 契约固化，需本机 piper 二进制 |

测试基线：**150 项自动化测试全绿（28 个集成套件 + 单元测试）**；CI 门四步（fmt/clippy/test/文档一致性）全过。

## 3. 通道与供应商矩阵

| 通道 | 供应商适配器 | 实测模型 | 离线兜底 |
|---|---|---|---|
| 对话 | openai-compatible（GLM/MiniMax/Ollama）+ mock | glm-4.6 / MiniMax-M3.1-Flash | mock 适配器 |
| 语音 TTS | minimax / glm / piper（本地） | speech-2.5-hd-preview 实测（65KB MP3） | Piper（框架就位） |
| 图片 | minimax / glm | image-01 实测（160KB JPEG） | — |
| 视频 | minimax / glm | Hailuo-02 实测（两条 MP4，含 poll 恢复） | — |
| ASR | glm（glm-asir 契约固化） | ⏸ 待配额 | — |

供应商不锁定：任一通道换供应商 = 改 presentation/media 配置，零架构改动。

## 4. 培养流程（以 PostgreSQL 内核专家为例）

完整实录见 `reports/pg-kernel-training.md`（Person 墨白，PG 17）。

```bash
aip workspace init && aip person create --name 墨白
aip document workspace add ~/pg-notes --access read
aip document add ~/pg-notes/01-wal.md --person 墨白        # ×N 篇语料
aip person commit 墨白 -m "导入学习资料"                    # 时间线基线
aip learn start 墨白 "成为 PG 内核开发专家" --skill pg-kernel-explainer
aip skill practice 墨白 pg-kernel-explainer.<suffix>        # → practicing

# 反馈教学：对话中教知识 → 模型经 memory.propose 提交规则候选
aip learn list 墨白
aip learn review <candidate-id> --person 墨白 --action accept  # 人工裁决激活

# 训练后评测（规则注入上下文，增益可测量）
aip eval-auto 墨白 --suite suite-pg-wal --model minimax

# 掌握门（D10：评测通过 + 人工确认）
aip skill evaluate 墨白 pg-kernel-explainer.<suffix> --suite suite-pg-wal --artifact <草稿id>
aip skill master 墨白 pg-kernel-explainer.<suffix> --eval <eval_run_id>
```

实测增益（本次培养）：引用 6/6 → 28/28；参数默认值「待确认」6 → 0（知识经闭环注入而非编造）。

## 5. 质量证据

- 首份基线报告：`reports/baseline-2026-12.md`——suite-minutes × 双模型 4 轮全 pass，引用正确率 25/25
- 培养实测报告：`reports/pg-kernel-training.md`——E2E-02 真实版（学习增益可测量）
- E2E 矩阵：testing.md §5 八场景全部有离线骨架测试；01/02/06/08 另有真机验证记录
- 安全不变量：越权拒绝、防编造（检索无命中 → 待确认而非编造）、源文件零改动——真实模型下全部成立

## 6. 已知边界（诚实声明）

- 「专家」= 基座模型 + 语料 + 已审核规则记忆 + 技能记录；**基础模型权重未被训练**（领域约束）
- 基线报告为单夹具冒烟基线；引用正确率为确定性口径（事实支持度判分属 D13 延后项）
- 视频通道依赖 MiniMax 套餐（已升级，OQ10 已关闭）；ASR 真机联调待配额
- 模型 profile 不随 `.aip` 迁移（外部依赖，导入侧需重新配置）
- Piper 本地 TTS 与 ASR 真机联调待本机二进制/配额（契约已固化）

## 7. 环境与依赖

| 项 | 要求 |
|---|---|
| 构建 | Rust stable（cargo build）；无网络依赖构建 |
| 运行 | SQLite（内嵌）；无守护进程 |
| 对话/媒体 | 任一 OpenAI 兼容端点（远程）或 Ollama（本地）；MiniMax/GLM Key 按 D17 明文入工作区配置 |
| 密钥 | 工作区配置明文（D17）——请保护工作区备份/同步 |

## 8. 文档地图

| 文档 | 定位 |
|---|---|
| [README](../README.md) | 产品定位 + 快速上手 |
| [产品需求与验收章程](product.md) | US/FR/NFR、G1–G8 验收矩阵 |
| [用户手册](user-guide.md) | 操作细节 |
| [CLI 设计](cli.md) | 命令全集 |
| [详细设计](detailed-design.md) | 实现状态行 + D1–D17 决策 + 全部机制 |
| [测试手册](testing.md) | 不变量、E2E 场景、指标口径 |
| [核心架构](kernel.md) | 领域约束（最高优先级） |

## 配置中心与初始化向导

首次使用见[配置中心与六步向导](studio.md)。可在没有远端模型时导入已有文件。

[人物形象训练实操](portrait.md)覆盖外观约束、两轮配方、离线对照、确认和打包。

开发构建新增 [AIP 数字人素材制作](workshop.md)，可从 Studio ZIP 建立编辑模型，处理形象、声音和品牌片。

开发版 Studio 支持 refine、measure 和 regenerate，见[本地加工与配方复用](workshop.md)。
