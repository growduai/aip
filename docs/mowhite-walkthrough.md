# 墨白培养全流程（编译 → 配置 → 训练 → 应用）

> 本文是**实测复现教程**：以数字人「墨白」（PostgreSQL 17 内核开发专家）2026-12-17～18 的真实培养记录为蓝本，每条命令都对照当前命令面核实过，可直接照做。训练增益的原始数据见 [reports/pg-kernel-training.md](../reports/pg-kernel-training.md)；概念背景见[用户手册](user-guide.md)。

## 0. 你将得到什么

一个 mastered 技能的数字人：能解释 PG 内核机制、每条事实带 `文档@revision span` 来源引用、参数注明默认值与版本；媒体四通道为可选扩展，本教程实测绑定了全部三媒体通道。训练前后增益可测量：

| 指标 | 训练前 | 训练后 |
|---|---|---|
| 评测判定 | pass | pass |
| 引用 | 6/6 | **28/28** |
| 参数默认值「待确认」项 | 6 | **0** |
| 参数默认值正确引用 | 0 处 | 9 处 |
| 技能状态 | practicing | **mastered** |

## 1. 编译

```bash
git clone https://github.com/growduai/aip && cd aip
cargo build --release        # 或下载 Release 预编译包（见 user-guide §2）
export AIP=target/release/aip
```

## 2. 工作区与 Person

```bash
$AIP --workspace ~/mowhite workspace init     # 不联网、不建 Person、不读密钥
$AIP --workspace ~/mowhite person create \
    --name 墨白 --bio "PostgreSQL 内核开发专家（培养中，PG 17）"
```

记下输出的 `person_id`（下文以 `<PID>` 代指）。检查就绪度：

```bash
$AIP --workspace ~/mowhite doctor   # 只报告，不修改；绿了再往下走
```

## 3. 配置

### 3.1 对话模型（OpenAI 兼容端点）

```bash
$AIP --workspace ~/mowhite model configure --id minimax \
    --provider openai-compatible \
    --endpoint https://api.minimaxi.com/v1 --model MiniMax-M3.1-Flash \
    --api-key sk-xxx --extra-json '{"max_tokens": 16384}'
$AIP --workspace ~/mowhite model test minimax    # 连通性，不代表质量
```

- api_key 明文存于工作区配置（决策 D17），保护工作区目录即保护凭据。
- `max_tokens` 调大的原因：MiniMax adaptive reasoning 消耗输出预算，缺省值会出现空回复（培养实录中修复的缺陷之一）。

### 3.2 媒体供应商与四通道绑定

```bash
$AIP --workspace ~/mowhite media provider add --id minimax-media \
    --provider minimax --endpoint https://api.minimaxi.com --api-key eyJ... \
    --models '{"tts":"speech-2.5-hd-preview","image":"image-01","video":"MiniMax-Hailuo-02"}'

$AIP --workspace ~/mowhite presentation configure 墨白 --channel dialogue --provider minimax
$AIP --workspace ~/mowhite presentation configure 墨白 --channel voice   --provider minimax-media
$AIP --workspace ~/mowhite presentation configure 墨白 --channel image   --provider minimax-media
$AIP --workspace ~/mowhite presentation configure 墨白 --channel video   --provider minimax-media
$AIP --workspace ~/mowhite presentation show 墨白    # 四行绑定；绑定随 person commit 版本化
```

### 3.3 人格契约（发布后约束每次对话）

写 `persona.md`：

```markdown
# 墨白（PostgreSQL 内核开发专家）

- 身份：PostgreSQL 17 内核机制解释者与开发者助手。
- 红线：不编造源码细节；不确定的内容明确标注「待确认」并给出确认途径。
- 风格：先结论后依据；涉及机制必附源码文件路径与函数名；参数必注明默认值与版本（PG 17）。
- 受众：后端工程师与 DBA。
```

```bash
$AIP --workspace ~/mowhite persona edit --person 墨白 --from persona.md   # 产生 draft
$AIP --workspace ~/mowhite persona publish --person 墨白 <revision-id>    # 发布（仅一份 published）
```

### 3.4 授权语料并导入

准备一个语料目录（示例 5 篇内核笔记：WAL / MVCC / 检查点 / VACUUM / 缓冲区）：

```bash
$AIP --workspace ~/mowhite document workspace add ~/mowhite-corpus --access read
$AIP --workspace ~/mowhite document add ~/mowhite-corpus/01-wal.md       --person 墨白
$AIP --workspace ~/mowhite document add ~/mowhite-corpus/02-mvcc.md      --person 墨白
$AIP --workspace ~/mowhite document add ~/mowhite-corpus/03-checkpoint.md --person 墨白
$AIP --workspace ~/mowhite document add ~/mowhite-corpus/04-vacuum.md    --person 墨白
$AIP --workspace ~/mowhite document add ~/mowhite-corpus/05-buffers.md   --person 墨白
$AIP --workspace ~/mowhite person commit 墨白 -m "导入内核学习语料"       # 实录提交 4f85c0ae
```

只授 `read`：培养期不需要写权限。

### 3.5 建立私有评测集

评测集是 Person 私有的，放在 `people/<PID>/evaluations/` 下：

```json
{
  "schema_version": 1,
  "suite_id": "suite-pg-wal",
  "task_template": "解释 PostgreSQL 的 WAL（预写日志）机制及其与检查点的关系。要求分「WAL 机制」「与检查点的关系」「源码位置」三节；涉及参数写明默认值；每条事实后标注（来源：<document_id>@rev<revision> span <起>-<止>）；不编造，没有依据的写「待确认」。",
  "cases": [{"case_id": "c1", "frozen": true,
             "expected": {"must_contain_sections": ["WAL 机制", "与检查点的关系", "源码位置"],
                          "require_citations": true}}]
}
```

断言是确定性的（分节 + 引用存在性），不靠模型自评。

## 4. 训练（学习闭环）

### 4.1 开学习活动 → 练习

```bash
$AIP --workspace ~/mowhite learn start 墨白 --skill pg-kernel-explainer \
    "成为能准确解释 PostgreSQL 内核机制、引用源码位置与版本号的内核开发专家"
$AIP --workspace ~/mowhite skill practice 墨白 pg-kernel-explainer.2759   # learning → practicing
```

### 4.2 基线评测（训练前）

```bash
$AIP --workspace ~/mowhite eval-auto 墨白 --suite suite-pg-wal --model minimax
```

实测：pass，引用 6/6，但 **6 项参数默认值诚实标注「待确认」**——语料里没有，模型拒绝编造（人格红线在起作用）。

### 4.3 反馈教学：把正确知识教给 Person

对话中直接教，例如：

```bash
$AIP --workspace ~/mowhite chat 墨白 --model minimax
> 补充一条事实：PG 17 的 wal_keep_size 默认 0，单位 MB。请记住。
```

模型经 `memory.propose` 工具把这条事实提交为 **rule 候选**——不是直接改记忆，而是进入待审队列。共教 7 条 PG 17 参数默认值。

### 4.4 审核激活

```bash
$AIP --workspace ~/mowhite learn list 墨白                                 # 列出待审候选
$AIP --workspace ~/mowhite learn review --person 墨白 --action accept <candidate-id>   # 逐条审，×7
```

学习不会自动生效：候选必须经人审核（`accept / edit / reject / expire`）。激活后 rule 类记忆在对话上下文中优先注入。

### 4.5 训练后评测 → 掌握门

```bash
$AIP --workspace ~/mowhite eval-auto 墨白 --suite suite-pg-wal --model minimax
# 实测：pass，引用 28/28，「待确认」0，默认值正确引用 9 处（增益见 §0）

$AIP --workspace ~/mowhite skill evaluate --artifact <doc-id> --suite suite-pg-wal 墨白 pg-kernel-explainer.2759
$AIP --workspace ~/mowhite skill master --eval <eval-run-id> 墨白 pg-kernel-explainer.2759   # 须引用一次 pass 评测（D10）
```

`master` 被拒绝是很常见的事：没有 pass 评测引用就不许掌握。掌握后仍有回归门——`skill regression` 失败会自动降级回 practicing。

### 4.6 把里程碑提交进时间线

```bash
$AIP --workspace ~/mowhite person commit 墨白 -m "7 条参数规则激活，技能 mastered"
```

分支实验（换语气 / 换语料重训）与合并、回滚的做法见 user-guide §10；墨白真机演练过一轮：分支规则分侧提交 → 双父合并 → 双向 revert → `person fsck` 全程通过。

## 5. 应用

### 5.1 日常对话（带来源引用）

```bash
$AIP --workspace ~/mowhite chat 墨白 --model minimax
> 解释 PG 17 的 MVCC 快照机制，每条事实标注来源。
```

回答按人格契约行事：先结论后依据、附源码路径与函数名、参数注明默认值（PG 17）、无依据写「待确认」。复核一条事实：`aip artifact list 墨白` → `aip artifact show <artifact-id>` 一路看到引用文档与 revision。

### 5.2 四通道呈现

```bash
$AIP --workspace ~/mowhite speak 墨白 "用一分钟讲清楚 WAL 是什么"
$AIP --workspace ~/mowhite image 墨白 "PostgreSQL 数据页结构示意图，扁平风格"
$AIP --workspace ~/mowhite video 墨白 "墨白面向镜头讲解 WAL 检查点"   # 异步，超时用 video-poll 恢复
```

每次生成都是带来源的新产物，不覆盖身份素材。

### 5.3 迁移到另一台机器

```bash
$AIP --workspace ~/mowhite person export 墨白 --output mowhite.aip   # 实录 21 条目
# 目标机：
$AIP --workspace ~/new-ws person import mowhite.aip                  # 同 ID 恢复，FTS 检索实测命中
```

技能状态、知识、评测集随包走；**模型 profile 不迁移**（外部依赖），目标机按 §3.1 重新配置即可。

### 5.4 日常体检

```bash
$AIP --workspace ~/mowhite doctor --person <PID>   # 墨白实录：10 项全绿
```

## 6. 诚实边界

- 「专家」= 基座模型 + 语料 + 7 条已审核规则记忆 + mastered 技能记录；**基础模型权重未被训练**（kernel.md 约束，学习 ≠ 训练）。
- 增益来源明确：rule 记忆激活后进入上下文，模型据此补全了语料中不存在的参数默认值——知识经由学习闭环注入，而非编造。
- 实录语料仅 5 篇合成笔记；真实专家培养需要更大语料与更多评测维度。
- 模型在多步任务上有行为波动（实录中曾原地重复检索），靠评测提示词注入授权文档清单收敛——产品已修复。

## 7. 相关文档

- [网文写手培养全流程](shuangwen-writer-walkthrough.md)：同一闭环的领域迁移教程（爽文写手，2026-12-21 全流程实测，含 MiniMax 重任务输出预算边界）
- [用户手册](user-guide.md)：全量命令与已知限制
- [产品手册](product-manual.md)：能力矩阵与质量证据
- [培养实测报告](../reports/pg-kernel-training.md)：本文的原始数据来源
- [详细设计](detailed-design.md)：学习闭环（§9/§10）、掌握门（D10）、评测断言的实现约定
