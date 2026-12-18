# 培养实测：PostgreSQL 内核开发专家（领域迁移验证）

| 项目 | 说明 |
|---|---|
| 日期 | 2026-12-17 |
| Person | 墨白（PostgreSQL 内核开发专家，PG 17） |
| 供应商 | MiniMax（M3.1-Flash，对话+评测全链路） |
| 语料 | 5 篇内核学习笔记（WAL/MVCC/检查点/VACUUM/缓冲区，共 66 分块） |
| 结论 | 学习闭环在全新领域完整走通，训练前后增益可测量 |

## 培养流程实录

1. **导入语料**：5 篇笔记导入（71 分块）→ 时间线提交 `4f85c0ae`
2. **学习活动**：`aip learn start --skill pg-kernel-explainer`（learning）
3. **练习**：`aip skill practice` → practicing
4. **基线评测（训练前）**：`aip eval-auto --suite suite-pg-wal --model minimax`
   - pass，引用 6/6，但 **6 项参数默认值诚实标注「待确认」**（语料未含，模型拒绝编造）
5. **反馈教学**：对话中教 7 条 PG 17 参数默认值 → 模型经 `memory.propose` 工具提交 7 条 rule 候选
6. **审核激活**：`aip learn review --action accept` ×7 → 全部激活
7. **训练后评测**：pass，引用 **28/28**，默认值待确认项 **0**，默认值正确引用 9 处
8. **掌握门**：`aip skill evaluate`（pass）→ `aip skill master --eval <run>` → **mastered**（已审计）

## 训练增益（前后对比）

| 指标 | 训练前 | 训练后 |
|---|---|---|
| 评测判定 | pass | pass |
| 引用 | 6/6 | **28/28** |
| 参数默认值待确认项 | **6** | **0** |
| 参数默认值正确引用 | 0 处 | 9 处 |
| 技能状态 | practicing | **mastered**（审计依据 eval run） |

增益来源明确：7 条 rule 记忆激活后进入上下文（§6.2 段 5，rule 类优先），模型据此补全了语料中不存在的参数默认值知识——**知识经由学习闭环注入，而非编造**。

## 过程中修复的产品缺陷

1. MiniMax M3.1 要求 adaptive thinking：GLM 的 `thinking:disabled` 参数透传导致 400 → 按 profile 配置化（复用 D17 extra_json 机制）
2. MiniMax adaptive reasoning 消耗输出预算导致空回复 → `max_tokens` 可经 extra_json 提升（8192/16384）
3. 检索词不当死循环 → 评测提示词注入授权文档清单（消除发现失败面）

## 诚实边界

- 「专家」= 基座模型 + 语料 + 7 条已审核规则记忆 + mastered 技能记录；基础模型权重未被训练（kernel.md 约束）
- 语料为 5 篇合成笔记，覆盖面有限；真实专家培养需要更大语料与更多评测维度
- MiniMax-M3.1-Flash 在多步任务上存在行为波动（早轮次曾原地重复检索），文档清单注入后收敛

## 后续真机验证（2026-12-18 追加）

- **E2E-08（分支合并回滚）真机**：exp-voice 分支实验（规则候选分侧提交）→ 双父合并
  （`c491262c`，两父 `f856f9bf` + `1347a588`）→ revert 到首提交（回到学习前）→ revert 回
  学习后状态（技能恢复 mastered）——全程 fsck 通过
- **E2E-06（跨工作区迁移）真机**：`aip person export`（21 条目）→ 全新工作区导入 →
  Person 同 ID 恢复、5 篇知识文档恢复、**FTS 检索实测命中**（GLM 工具循环返回
  `01-wal.19bf@rev1 span 2-55`）、mastered 技能随导出状态迁移；模型 profile 按
  设计不迁移（外部依赖），导入侧需重新配置（D17 明文机制内一键完成）
- 联调修复：restore_tree documents 分支改为 upsert 语义（回滚↔前进双向安全，
  修复软删行复活时的 UNIQUE 冲突）
