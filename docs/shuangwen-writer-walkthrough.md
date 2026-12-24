# 网文写手培养全流程（大猫小猫32只：编译 → 配置 → 训练 → 应用）

> 本文是网文爽文写手的**全流程实测复现教程**：2026-12-21 在工作区 `damao` 用 MiniMax（M3.1-Flash，真实凭据）完整跑通编译 → 配置 → 训练 → 掌握门。命令全部对照当前命令面核实；模型选型与输出预算的实测边界见 [§5.2](#52-基线评测已实测--) 与 [§7](#7-当前状态与诚实边界)。

## 0. 你将得到什么

一个 `shuangwen-writer` 技能 **mastered** 的数字人「大猫小猫32只」：按契约写网络爽文章节——短句推进、开篇即冲突、每章一个爽点、结尾留钩子；设定一致性靠检索设定集并给出 `文档@rev span` 引用，查不到的写「待定」而不现编。训练前后增益实测可测量：

| 指标 | 训练前（基线 `doc.bc5b`） | 训练后（`doc.0443`） |
|---|---|---|
| 评测判定 | pass | pass |
| 引用 | 13/13 | 13/13 |
| 「待定」缺口 | 3 处 | **0 处**（缺口被正文吸收） |
| 金手指代价确认 | 2 处（引设定原文） | **5+ 处（化入对话）** |
| 对话句长纪律 | 混杂 | 全部 ≤20 字 |
| 技能状态 | practicing | **mastered**（审计依据 eval run） |

增益来源明确：4 条**语料里没有**的写作规则（对话字数上限、每章代价确认、打脸结构与字数上限、待定上限）经教学 → 审核 → 激活后进入上下文，模型据此收敛了基线里的结构性缺口——能力经由学习闭环注入，而非编造。

## 1. 编译与初始化（已实测 ✓）

```bash
export AIP=target/release/aip
$AIP --workspace <ws> workspace init
$AIP --workspace <ws> person create \
    --name "大猫小猫32只" --bio "网络爽文写手（男频都市/玄幻，节奏优先）"
# 实测输出 person_id：01a296d6-6f86-7142-8bb5-8b2cdf7a7767（下文 <PID> 代指）
```

## 2. 人格契约（已实测 ✓）

写 `persona.md`：

```markdown
# 大猫小猫32只（网文作者）

- 身份：专攻网络爽文的写手：节奏快、爽点密、钩子准。
- 红线：不抄袭融梗；设定前后必须一致，设定集查不到的标注「待定」，不许现编；不碰平台底线内容。
- 风格：短句推进，每章 2000–3000 字；开篇 300 字内进冲突；每章至少一个爽点，结尾必留钩子；金手指升级要有代价与验证，不许无代价变强。
- 受众：男频都市/玄幻爽文读者。
```

```bash
$AIP --workspace <ws> persona edit --person "大猫小猫32只" --from persona.md
# 实测产生 draft：01a296d6-e110-7238-8567-b7cdd562baad
$AIP --workspace <ws> persona publish --person "大猫小猫32只" <revision-id>
```

注意 `publish` 的 `<REVISION_ID>` 是位置参数、`--person` 是必配 flag（实测中漏 flag 会被退出码 2 拒绝）。发布后每次对话受契约约束。

## 3. 语料：授权、导入、提交（已实测 ✓）

准备语料目录（本教程配套了三篇合成样例，实盘替换成你自己的设定集 / 题材笔记 / 节奏范本）：

| 文件 | 角色 | 实测分块 |
|---|---|---|
| `设定集.md` | 唯一正本：主角 / 金手指规则（含代价）/ 配角 / 世界规则 | 15 |
| `题材笔记.md` | 爽点类型、钩子类型、黄金三章结构、节奏红线 | 17 |
| `样章-节奏范本.md` | 「压到底」章的节奏范本 | 6 |

```bash
$AIP --workspace <ws> document workspace add ~/damao-corpus --access read
$AIP --workspace <ws> document add ~/damao-corpus/设定集.md --person "大猫小猫32只"
$AIP --workspace <ws> document add ~/damao-corpus/题材笔记.md --person "大猫小猫32只"
$AIP --workspace <ws> document add ~/damao-corpus/样章-节奏范本.md --person "大猫小猫32只"
$AIP --workspace <ws> person commit "大猫小猫32只" -m "发布人格契约，导入设定集与风格语料"
```

实测：授权 `grant-eba9`（read，md,txt），三文档入库 `doc.ace1` / `doc.5492` / `doc.26b0`，提交 `4a8574e6…`。导入即建中文 trigram 索引；写作时工具循环检索设定并附引用——**一致性靠检索，不靠模型记忆**。

## 4. 私有评测集（已实测 ✓）

放 `people/<PID>/evaluations/suite-shuangwen-chapter/suite.json`。小说正文是散文，强制分节会破坏文体，所以断言检查**正文后附的「创作说明」**：

```json
{
  "schema_version": 1,
  "suite_id": "suite-shuangwen-chapter",
  "task_template": "根据设定集与上章结尾写第 N 章正文（1000–1500 字，短句，开篇即冲突，结尾留钩子）。正文之后另起「创作说明」节，分「爽点」「钩子」「依据设定」三小节：「依据设定」挑 3 处最关键的设定各标注一条（来源：<document_id>@rev<revision> span <起>-<止>），其余用一句话文字说明；设定未覆盖处写「待定」，不许自行展开新设定。",
  "cases": [{"case_id": "c1", "frozen": true,
             "expected": {"must_contain_sections": ["创作说明", "爽点", "钩子", "依据设定"],
                          "require_citations": true}}]
}
```

断言是确定性的（分节齐全 + 引用存在），测契约遵从，不测文学性。「依据设定」限 3 处是**实测调优**：逐条 span 引用会把重推理模型的输出预算顶爆（见 §7）。

## 5. 训练闭环

### 5.1 学习活动与练习（已实测 ✓）

```bash
$AIP --workspace <ws> learn start "大猫小猫32只" --skill shuangwen-writer \
    "能稳定产出符合节奏契约的爽文章节：钩子、爽点密度与设定一致性达标"
# 实测：活动 01a296d7-1c38…，技能 shuangwen-writer.3e14（learning）
$AIP --workspace <ws> skill list "大猫小猫32只"        # 拿真实技能 id
$AIP --workspace <ws> skill practice "大猫小猫32只" shuangwen-writer.3e14   # → practicing
```

### 5.2 基线评测（已实测 ✓）

```bash
$AIP --workspace <ws> model configure --id minimax \
    --provider openai-compatible --endpoint https://api.minimaxi.com/v1 \
    --model MiniMax-M3.1-Flash --api-key sk-xxx --extra-json '{"max_tokens": 65536}'
$AIP --workspace <ws> eval-auto "大猫小猫32只" --suite suite-shuangwen-chapter --model minimax
# 实测：pass，引用 13/13，完成率 1.0，草稿 doc.bc5b；「待定」3 处（模型不编造，红线生效）
```

`max_tokens` 给到 65536 是本教程最重要的实测教训：M3.1-Flash 的 adaptive reasoning 在重约束任务上要消耗 3 万–5 万 token，墨白同款 16384 会出现**空回复**（预算烧在推理上、正文没出场）；预算翻倍到 32768 仍可能不够，65536 收敛。轻任务（纪要）16384 够用，重任务必须调大（D17 extra_json 机制，无需改代码）。

### 5.3 反馈教学 → 审核激活（已实测 ✓）

教学规则选**语料里没有、可判定**的（增益才可测量）。单轮脚本化教学，每条规则一次：

```bash
$AIP --workspace <ws> chat "大猫小猫32只" --model minimax --message \
  "记住写作规则：人物对话每句不超过 20 个字，超过即拆句。这是短句节奏的硬约束。"
# 实测：模型经 memory.propose 提交 rule 候选，回复确认进入待审队列
```

实测共教 4 条：对话 ≤20 字／每章至少一次金手指代价确认／打脸 ≤400 字且先写反派占上风的证据／待定 ≤1 处超出列「建议补设定清单」。逐条审核：

```bash
$AIP --workspace <ws> learn list "大猫小猫32只"
$AIP --workspace <ws> learn review --person "大猫小猫32只" --action accept <candidate-id>
# 实测：4/4 accept（未提供回归 suite，人工裁决生效；rule 类建议绑 suite，见 learn review --suite）
```

### 5.4 训练后评测 → 掌握门（已实测 ✓）

```bash
$AIP --workspace <ws> eval-auto "大猫小猫32只" --suite suite-shuangwen-chapter --model minimax
# 实测：pass，引用 13/13，草稿 doc.0443；待定 3→0，代价确认 2→5+，对话全部 ≤20 字
$AIP --workspace <ws> skill evaluate --artifact doc.0443 --suite suite-shuangwen-chapter \
    "大猫小猫32只" shuangwen-writer.3e14
# 实测输出直接给出 master 命令与 eval run id
$AIP --workspace <ws> skill master "大猫小猫32只" shuangwen-writer.3e14 --eval <eval-run-id>
# 实测：→ mastered（已审计）；里程碑提交 af4b42de
$AIP --workspace <ws> person commit "大猫小猫32只" -m "4 条写作规则激活，训练后评测 pass，技能 mastered"
```

`master` 必须引用一次 pass 评测（D10 掌握门）；掌握后 `skill regression` 失败会自动降级 practicing。

## 6. 日常使用

**约稿**：

```bash
$AIP --workspace <ws> chat "大猫小猫32只" --model minimax
> 写第二章。上章结尾：赵总限时九点签两万一的合同，母亲手术费被拿捏。
```

产物用 `artifact show` 追溯引用了哪几条设定。**章节流水线的正确接法**：模型驱动的生成走 `chat`（数字人经 `draft.create` 落稿）；`task` 的 draft 步骤是确定性的（把步骤 JSON 的 content 原样落稿），适合做「落稿 → review 门 → deliver」的簿记，不驱动模型。

**生成指令三件套（M3.1-Flash 实测必需，缺一就会翻车）**：自由对话里该模型会原地打转（重复读同一文档 7 次、或跑偏重写已有章节），实测收敛的指令配方：

1. **编号纪律**：`执行流程（严格按序）：1. 读哪些文档各一次 → 2. 全部读完立即产出 → 3. 调用一次 draft.create`——照搬评测包装层的编号格式；
2. **任务锚点内联**：把大纲相关行的原文直接贴进指令，并明写「禁止重写已有章节；交付物是细纲/正文而非其他」；
3. **禁令明示**：「不要 knowledge.search」「同一文档最多读取一次」。

实测对照：无配方——8 轮工具额度耗在重复读与跑偏上，零产出；带配方——第 3 章细纲一次成型（场景序列、账本规矩设计、爽点节拍、连续性约束齐全）。

**检索空手幻觉（2026-12-24 真实工作区回归实测）**：裸对话（无配方包装）问「在写哪部作品」，M3.1-Flash 发起 `knowledge.search("当前作品名")`——trigram 检索该元问题**空手**（`hits: []`）后，模型**编造**了一个不存在的作品名与主线（工作区数据实际干净：v4 设定集在册、旧档 49 份已归档出 FTS）。工具指令已加显式规则（检索空手 → 换具体词重检 → 仍空则明说「未检索到」并列「待确认」，严禁编造）——但这是**提示词层缓解**，不是保证：涉及设定/作品名的问题请优先用**任务锚点内联**（把设定集原文贴进指令）或引用逐条核对，不裸问。

**剧情线实验**用 `person branch create` 开番外分支试写，`person diff` 对比，满意再合并；`revert` 不删历史。**周边输出**（需媒体供应商）：`image` 章节封面、`speak` 有声试读、`video` 推文短视频（异步，超时 `video-poll`）。

## 7. 当前状态与诚实边界

- 实测状态（2026-12-21）：**全流程已通**——契约 / 语料 / 评测集 / 技能 mastered、里程碑提交 `af4b42de`；媒体供应商仍未配（image/speak/video 需凭据）。
- 「训练」= 语料 + 已审核规则记忆 + 技能记录，不是模型权重被训练（kernel.md 约束）。
- 断言保结构与一致性；爽不爽、文笔好不好是主观判断，由 review 门与人审兜底。
- 教程配套语料是合成样例（与墨白实测同口径）；实盘请用你自己的设定集。
- **MiniMax M3.1-Flash 实测边界**（本次排障确认）：重约束任务的 adaptive reasoning 消耗 3 万–5 万 token——`max_tokens` 不足时表现为**空回复**（预算烧在推理、正文没出场）；SSE 流式请求有 **~300 秒服务端切断**，超时被切同样表现为空回复。对策：预算给足（65536，D17 extra_json）+ 控制单任务推理负载（引用逐条 → 限 3 处）；非流式请求 >900s 挂起，不可用。轻任务（纪要，16384）不受影响，墨白口径照旧。
- 排障过程中修复的两个产品缺陷：eval-auto 提示词包装层纪要硬编码（`8e9ce56`，改为任务模板优先）、读循环无约束（`ddfafe3`，同一文档最多读一次）。

## 8. 相关文档

- [墨白培养全流程](mowhite-walkthrough.md)：同一闭环的完整实测记录（含训练前后增益数据）
- [用户手册](user-guide.md)：全量命令与已知限制
- [详细设计](detailed-design.md)：学习闭环（§9/§10）、掌握门（D10）、评测断言的实现约定
