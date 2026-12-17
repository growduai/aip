# v-people

一个用于定义、培养、集成能力并导出数字人的本地 CLI 框架。每个数字人都以**对话、声音、图片和视频**对外呈现，并通过自然语言交互处理任务、学习成长。数字人的身份、人格、媒体资产、知识、记忆和私有技能沿版本时间线演进；用户可提交版本、创建分支、比较差异、合并或回滚，并导出迁移。

## 这是什么

| 维度 | 通用 AI 编程助手 | v-people |
|---|---|---|
| 交互 | 自然语言 + 直接改文件、跑命令 | **自然语言为主**，表单只用来改结构化数据 |
| 主体 | 一次任务、一段上下文 | **可持续成长的数字人**：身份、人格、素材、知识、记忆与技能 |
| 能力来源 | 通用，靠当次上下文给 | **内置通用能力 + 用户越攒越多**，两边都算 |
| 对外表现 | 通用聊天界面 | **对话、声音、图片、视频**；文档等任务产物带版本和来源 |
| 边界 | 多用户、多项目并行 | **本地工作区管理多个可导出的数字人** |

它的核心是可持续成长、可移植且有版本时间线的完整数字人：

| 对象 | 回答的问题 | 是什么 |
|---|---|---|
| **Person** | 一个数字人由什么组成？ | 身份、人格、声音、形象、知识、记忆、技能与成长记录 |
| **Skill** | 数字人能做什么？ | 有明确输入输出、实现依赖和评估方法的具体能力；可学习、集成、组合和替换 |
| **Learning & Export** | 如何成长并迁移？ | 记录学习证据与掌握状态；将数字人版本和依赖清单导出，在其他环境校验恢复 |

领域模型见 [`docs/kernel.md`](docs/kernel.md)，产品需求与验收章程见 [`docs/product.md`](docs/product.md)，版本与多模态架构见 [`docs/modules.md`](docs/modules.md)，实现级详细设计（字段、schema、状态机、协议与验收细化）见 [`docs/detailed-design.md`](docs/detailed-design.md)，技术选型见 [`docs/select.md`](docs/select.md)，开源产品与组件调研见 [`docs/research-and-technology-selection.md`](docs/research-and-technology-selection.md)，运行时见 [`docs/runtime.md`](docs/runtime.md)，产品化差距见 [`docs/product-gap.md`](docs/product-gap.md)。预期配置、使用和测试验收见[配置手册](docs/configuration.md)、[用户手册](docs/user-guide.md)与[测试手册](docs/testing.md)；命令草案见 [`docs/cli.md`](docs/cli.md)。当前文档描述目标设计，命令不代表已经实现。
