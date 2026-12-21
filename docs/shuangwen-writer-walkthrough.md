# 网文写手培养全流程（大猫小猫32只：编译 → 配置 → 训练 → 应用）

> 本文是网文爽文写手的实测复现教程。**本地骨架已于 2026-12-21 实测建立**（工作区 `damao`：Person、发布契约、3 篇语料入库 38 分块、私有评测集、技能 practicing）；训练环节（评测 / 教学 / 掌握门）需要真实模型凭据，流程与墨白实测口径一致（见 [mowhite-walkthrough.md](mowhite-walkthrough.md)）。命令全部对照当前命令面核实。

## 0. 你将得到什么

一个 `shuangwen-writer` 技能的数字人「大猫小猫32只」：按契约写网络爽文章节——短句推进、开篇即冲突、每章一个爽点、结尾留钩子；设定一致性靠检索设定集并给出 `文档@rev span` 引用，查不到的写「待定」而不现编。训练前后用私有评测集对比增益（结构与契约遵从；文学性由你当编辑把关）。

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
  "task_template": "根据设定集与上章结尾写第 N 章正文（2000–3000 字，短句，开篇即冲突，结尾留钩子）。正文之后另起「创作说明」节，分「爽点」「钩子」「依据设定」三小节：「依据设定」逐条标注（来源：<document_id>@rev<revision> span <起>-<止>）；设定未覆盖处写「待定」，不许自行展开新设定。",
  "cases": [{"case_id": "c1", "frozen": true,
             "expected": {"must_contain_sections": ["创作说明", "爽点", "钩子", "依据设定"],
                          "require_citations": true}}]
}
```

断言是确定性的（分节齐全 + 引用存在），测契约遵从，不测文学性。

## 5. 训练闭环

### 5.1 学习活动与练习（已实测 ✓）

```bash
$AIP --workspace <ws> learn start "大猫小猫32只" --skill shuangwen-writer \
    "能稳定产出符合节奏契约的爽文章节：钩子、爽点密度与设定一致性达标"
# 实测：活动 01a296d7-1c38…，技能 shuangwen-writer.3e14（learning）
$AIP --workspace <ws> skill list "大猫小猫32只"        # 拿真实技能 id
$AIP --workspace <ws> skill practice "大猫小猫32只" shuangwen-writer.3e14   # → practicing
```

### 5.2 基线评测（待真机：需模型凭据）

```bash
$AIP --workspace <ws> model configure --id minimax \
    --provider openai-compatible --endpoint https://api.minimaxi.com/v1 \
    --model MiniMax-M3.1-Flash --api-key sk-xxx --extra-json '{"max_tokens": 16384}'
$AIP --workspace <ws> eval-auto "大猫小猫32只" --suite suite-shuangwen-chapter --model minimax
```

预期（参照墨白实测行为）：缺设定依据的条目会被人格红线压成「待定」而不是编造；断言若失败，差异就是训练目标。

### 5.3 反馈教学 → 审核激活（待真机）

```bash
$AIP --workspace <ws> chat "大猫小猫32只" --model minimax
> 记住黄金三章结构：第一章主角受辱压到底，第二章金手指现身，第三章当众打脸收尾。
> 记住：反派智商不下线，打脸前先给反派赢一场。
```

模型经 `memory.propose` 把规则提交为候选（不直接改记忆）；逐条审核：

```bash
$AIP --workspace <ws> learn list "大猫小猫32只"
$AIP --workspace <ws> learn review --person "大猫小猫32只" --action accept <candidate-id>
```

教学素材选**可判定**的规则（结构、密度、一致性），评测指标才动得了。

### 5.4 训练后评测 → 掌握门（待真机）

```bash
$AIP --workspace <ws> eval-auto "大猫小猫32只" --suite suite-shuangwen-chapter --model minimax
$AIP --workspace <ws> skill evaluate --artifact <doc-id> --suite suite-shuangwen-chapter \
    "大猫小猫32只" shuangwen-writer.3e14
$AIP --workspace <ws> skill master --eval <eval-run-id> "大猫小猫32只" shuangwen-writer.3e14
$AIP --workspace <ws> person commit "大猫小猫32只" -m "写作规则激活，技能 mastered"
```

`master` 必须引用一次 pass 评测（D10 掌握门）；掌握后 `skill regression` 失败会自动降级 practicing。

## 6. 日常使用

**约稿**：

```bash
$AIP --workspace <ws> chat "大猫小猫32只" --model minimax
> 写第二章。上章结尾：赵总限时九点签两万一的合同，母亲手术费被拿捏。
```

产物用 `artifact show` 追溯引用了哪几条设定；`task create`（draft → review → deliver 步骤 JSON）跑章节流水线，review 门处你当编辑。**剧情线实验**用 `person branch create` 开番外分支试写，`person diff` 对比，满意再合并；`revert` 不删历史。**周边输出**（需媒体供应商）：`image` 章节封面、`speak` 有声试读、`video` 推文短视频（异步，超时 `video-poll`）。

## 7. 当前状态与诚实边界

- 实测状态（2026-12-21）：doctor 8 绿 / 2 红——两红是模型 profile 未配（仅 mock）与媒体供应商未配（需凭据），契约 / 语料 / 评测集 / 技能 practicing 全就位。
- 「训练」= 语料 + 已审核规则记忆 + 技能记录，不是模型权重被训练（kernel.md 约束）。
- 断言保结构与一致性；爽不爽、文笔好不好是主观判断，由 review 门与人审兜底。
- 教程配套语料是合成样例（与墨白实测同口径）；实盘请用你自己的设定集。

## 8. 相关文档

- [墨白培养全流程](mowhite-walkthrough.md)：同一闭环的完整实测记录（含训练前后增益数据）
- [用户手册](user-guide.md)：全量命令与已知限制
- [详细设计](detailed-design.md)：学习闭环（§9/§10）、掌握门（D10）、评测断言的实现约定
