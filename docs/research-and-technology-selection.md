# 技术调研与选型：开源产品和可复用组件

| 项目 | 说明 |
|---|---|
| 文档地位 | 面向 v-people 当前目标的生态调研、复用评估和技术建议 |
| 调研日期 | 2026-12-17 |
| 产品约束 | Rust 本地优先 CLI；数字人对话/声音/图片/视频四通道；Person 私有学习；可提交、分支、合并、回滚 |
| 结论 | 没有单一开源项目覆盖完整目标；采用模块化组合，优先复用边界清晰的库/运行时，通过适配器接入，不把外部产品数据模型变成 v-people 核心模型 |

## 1. 调研结论摘要

1. **可借鉴的产品**：Open WebUI 在聊天、语音、知识、图像/视频生成方面覆盖较广，适合作为交互和通道体验参考；OpenAvatarChat 可参考实时数字人语音/视频对话链路。两者都不是 Person 私有成长、Git 式时间线和文档协作的完整替代品。
2. **版本历史**：DVC、Git LFS 和 lakeFS 分别展示 Git 元数据+大文件指针、数据对象内容寻址及大规模零拷贝分支等模式。v-people 是单机 Person 数据仓库，不需要直接引入 DVC/lakeFS 服务；可评估 Rust `gix`（gitoxide）复用 Git 对象/引用/提交算法，或采用更小的自有 manifest DAG。建议先定义 v-people 语义，避免直接暴露 Git 工作区兼容承诺。
3. **多模态基础**：语音识别可评估 `whisper-rs` / `transcribe-rs`；视频/音频编解码、缩放和封装可复用 FFmpeg 或 GStreamer；图片生成可通过服务端适配器，或研究 Hugging Face Candle Stable Diffusion。视频生成和一致性数字人模型变化较快，首期应将生成后端做成适配器，不能绑定单一权重/供应商。
4. **文档处理**：Rust 生态已有多格式解析/转换项目，但“读出文本”不等于保留 DOCX 修订、批注、布局并可安全编辑。先做 Markdown/TXT；DOCX 需针对 OOXML round-trip、修订和批注建立专项评测，再决定库或独立 Office 引擎。
5. **Agent 编排**：v-people 的任务、审批、分支和学习状态有强领域规则，核心工作流宜由 Rust 应用层状态机控制；模型/Agent 框架仅作为端口适配或原型，不让框架自身成为事实源。

## 2. 开源产品复用评估

| 项目 | 可复用/借鉴内容 | 与 v-people 的缺口 | 建议 |
|---|---|---|---|
| [Open WebUI](https://docs.openwebui.com/features/) | 自托管模型连接、聊天/会话、语音与音频、知识、图像/视频生成接入；可参考“说话并听回复”和通道设置交互。[语音模式](https://docs.openwebui.com/features/voice/voice-mode/) 会将输入转录后交给模型并朗读回复；其[聊天功能概览](https://docs.openwebui.com/features/chat-conversations/)列出语音、RAG、图像/视频等能力 | Web 应用而非 Rust CLI 核心；聊天记忆/模型配置不是 Person 有向版本历史；不定义私有技能学习和文档修订审批语义 | **借鉴交互和 adapter 设计，不作为核心依赖或数据真源**。若未来提供 UI，可评估作为独立客户端，不直接耦合其内部 schema |
| [OpenAvatarChat](https://github.com/HumanAIGC-Engineering/OpenAvatarChat) | 模块化数字人对话参考；公开说明涵盖文本/语音/视频互动及 VAD、ASR、LLM、TTS 组合链路 | 面向实时 avatar 对话，需评估其语言栈、模型授权、媒体管线、部署和代码许可证；不提供 Person 时间线、文档协作和学习闭环 | **参考实时语音/视频架构或作为可选外部服务实验**；先做许可证/模型权重/可移植性评估，不把它纳入首期必需依赖 |
| [Dify](https://github.com/langgenius/dify) | LLM 工作流画布、知识库 ingestion/RAG、模型和工具连接，适合快速验证任务工作流 | 面向服务化应用平台，技术栈和部署复杂度与本地 Rust CLI 不同；工作流/数据模型不等于 Person 私有成长 | **仅用于原型比较和流程体验调研**；不嵌入核心，不把 Dify dataset 当 Person 知识事实源 |
| OpenAI/兼容服务的 Web 客户端（例如 LibreChat） | 多模型连接和聊天体验 | 不具备本地 Person 生命周期、媒体资产提交 DAG、私有学习语义 | 可作为交互对照，不作为运行时依赖 |

开源产品的“开源”不自动意味着所有权重、媒体模型、字体、语音样本和依赖都可任意再分发。集成前分别核查代码许可证、模型权重许可证、数据/声音肖像许可和商业用途条件。

## 3. 库与技术组件评估

### 3.1 Git 式时间线与大对象

| 组件/模式 | 优势 | 限制/风险 | 建议 |
|---|---|---|---|
| 原生 Git CLI + Git LFS | 成熟 DAG、branch/merge/tag；LFS 用小指针代替 Git 中的大媒体 blob，[LFS 规范](https://github.com/git-lfs/git-lfs/blob/main/docs/spec.md)说明指针格式 | 要求系统 Git/LFS 与仓库操作知识；SQLite 业务记录和 Git 工作树需保持事务一致；本地媒体修改、敏感对象和导出过滤较复杂 | 不把外部 Git 仓库作为唯一数据库；可提供可选导出到 Git 的互操作能力 |
| [gitoxide / `gix`](https://github.com/GitoxideLabs/gitoxide) | Rust 原生 Git 实现，可作为库使用；可复用 Git 对象、提交和引用机制 | 完整 porcelain/merge 需求和 API 成熟度须按锁定版本验证；Git merge 对二进制媒体和领域规则仍需 v-people 自己定义 | **候选方案 A**：做 spike 验证对象库/引用/提交在单机上可行；业务元数据仍由 v-people 管理 |
| [DVC](https://doc.dvc.org/user-guide) | 文件哈希和远端 cache；数据文件通过元数据与 Git 分支关联，适合实验/大文件 | 依赖 Git 与 DVC CLI；目标偏 ML 数据流水线，不是 Person 产品时间线；Rust 集成成本 | 借鉴内容寻址、缓存和分支实验机制，不作为 Rust 核心依赖 |
| [Git LFS](https://github.com/git-lfs/git-lfs) | 以指针管理大二进制资产，和 Git commit 对齐 | 主要解决远端 Git 大文件存储，不提供人物资产元数据、派生关系、授权/合并语义 | 借鉴指针格式/远端对象思想；如做 Git 导出再集成 |
| [lakeFS](https://docs.lakefs.io/concepts/internals/) | 面向对象存储的大规模数据版本化；文档说明分支为零拷贝元数据操作，[版本指南](https://docs.lakefs.io/guides/version-data/)有分支和 merge | 以服务端/对象存储仓库为中心，远超单机 MVP 需求 | 借鉴 commit/branch/ref 和零拷贝设计，不部署为本地产品依赖 |
| 自有 manifest DAG + SHA-256 对象库 | 语义可按 Person、媒体、学习状态定制；与 SQLite、本地目录和 `.vpeople` 易集成 | 需自行实现提交完整性、图操作、GC、diff、三方合并、崩溃一致性 | **候选方案 B / 保底**：原型仅实现不可变快照、refs、diff 与回滚；合并算法严格限定范围 |

**建议决策**：先做一个小型技术验证比较 `gix` 和自有 manifest DAG：创建 10k 提交、100k 媒体引用对象，测创建分支、读取 timeline、树差异、快照导出、GC 和崩溃恢复。随后选择实现。无论后端是哪种，公开领域 API 固定为 `commit/branch/log/diff/merge/revert/tag`，并由 v-people 控制事务、Person 边界、冲突策略和 `.vpeople` 格式。不要承诺任意 Git repo 双向兼容。

媒体用 SHA-256 或其他标准内容摘要存不可变对象；提交树保存引用和元数据。提交和对象写入采用 staging -> fsync/校验 -> 原子 refs 更新，避免数据库指向不存在的媒体对象。对象 GC 仅清除不可达且超过保留期的对象；默认不自动清理有历史引用的资产。

### 3.2 对话与 Agent 编排

- 继续采用项目内 `ChatModel`、`ToolCatalog`、`ContextProvider` 端口；供应方 SDK 封装在适配器。
- 可参考 LangGraph 式持久化状态机、检查点和人工审批，也可以评估 Rust 的 `rusty-agent-runtime` / `langchainrust` 等项目；这些生态相对年轻，必须验证版本活跃度、工具调用安全、SQLite 支持和许可证。
- **不推荐**把开放式 Agent 循环作为任务事实状态。由 v-people 的 Task 状态机决定步骤、权限、暂停和恢复；模型只提出下一步和结构化参数。
- 外部工具协议（如 MCP）可以作为连接器，但每个工具仍经 v-people allowlist、schema、权限和审计层。

### 3.3 语音：输入、输出和身份声音

| 方向 | 候选 | 适用性 |
|---|---|---|
| Rust ASR | [`whisper-rs`](https://github.com/tazz4843/whisper-rs)（whisper.cpp binding）、[`transcribe-rs`](https://github.com/cjpais/transcribe-rs)（多引擎抽象） | 适配离线语音转文本；比较平台构建、模型体积、中文识别、时间戳/说话人分离和许可证 |
| TTS | Piper 生态/Rust wrapper、`tts-rs`、远程/本地 TTS adapter | 可作为文本回复的声音呈现；声音克隆必须管理本人授权、来源和模型许可 |
| 实时音视频 | GStreamer/Rust bindings、WebRTC 组件 | 适合实时采集、播放和媒体管线；CLI 第一版可先处理文件/按键语音，实时低延迟后续做 |

建议把 ASR/TTS 与“Person 学会技能”分离：ASR/TTS 是宿主通道能力；Person 的声音身份是选定、授权并版本化的 voice asset；Persona 决定语气和措辞。声音输出需保留文本转录、voice asset hash、TTS 模型/参数、音频 hash 和许可声明。

### 3.4 图片、视频及媒体管线

- **媒体 I/O/转换**：FFmpeg 提供广泛编解码、滤镜和封装；GStreamer 是可组合的媒体管线框架，官方介绍覆盖播放、流媒体、WebRTC、采集和编辑。推荐将其作为进程/库级基础设施适配器，统一 MIME 探测、转码、缩略图、时长/分辨率校验，不作为生成模型。
- **图像生成**：Candle 有 Stable Diffusion 示例；可作为本地 Rust 推理候选，但模型、硬件支持和质量/速度需实测。更通用的首期接口为 `ImageAdapter`，兼容本地推理服务和远程 API。
- **视频生成**：目前适配器化，不在核心绑定某一项目；视频涉及模型权重、GPU、许可、长耗时和非确定性。可用 FFmpeg/GStreamer 组合已有图像、语音、字幕、背景和片段制作可控短视频，生成式人物视频作为单独能力评估。
- **数字人端到端产品参考**：[OpenAvatarChat](https://github.com/HumanAIGC-Engineering/OpenAvatarChat)提供文本/语音/视频交互方向，但集成前需检查上游活跃性、依赖、权重许可和本地化成本。

统一 `MediaObject` 元数据至少包括 hash、MIME、大小、尺寸/时长、采样率、codec、父对象、生成器及版本、参数、来源、授权主体/许可、导入时间和敏感级别。视频组合对象还需保存片段顺序、字幕/转录和同步时间轴。

### 3.5 文档读取与编辑

- Markdown/TXT 首期可用 Rust 原生 parser，保留字符偏移、标题层级和来源定位。
- PDF/DOCX/XLSX/PPTX 可评估 Shiva、Omniparse、docx-rs 等解析/转换库；这些项目的解析覆盖不代表能无损 round-trip 编辑复杂 OOXML。
- 搜索结果要提供原文件 hash、revision、页/段落/单元格定位和解析器版本。
- 生成文档优先产出新文件/patch，不覆写原件。DOCX 产品化前以包含修订、批注、表格、链接、页眉页脚、图片的真实格式夹具验证损失报告。

调研候选：[omniparse Rust 内容提取库](https://docs.rs/omniparse/latest/omniparse/)、[CasualOffice core](https://github.com/CasualOffice/core)（自称纯 Rust 多格式读写转换；需核验项目成熟度、许可证和 round-trip 保真）。由于这些项目变化快且新兴，先做固定语料 spike，不直接定为核心不可替换依赖。

### 3.6 SQLite、索引和内容寻址存储

SQLite/sqlx、Serde JSON、FTS5 保持当前选型。SQLite 保存 Person 提交、branch refs、commit-parent 关系、对象元数据、Conversation/Task/Approval 和学习索引；大媒体放 filesystem content store。FTS5 对文档片段、转录和审核记忆建可重建索引。若未来需要语义检索，先做评测证明 FTS5 不足再加 embedding/vector index，并把 embedding model/version 纳入索引元数据。

## 4. 候选组合与推荐架构

```text
v-people Rust CLI / Task state machine / Person DAG
  ├── ChatModel adapter (本地/远端)
  ├── Voice: ASR/TTS adapter (whisper-rs/transcribe-rs + TTS backend)
  ├── ImageAdapter (Candle local / external endpoint)
  ├── Video pipeline (FFmpeg/GStreamer + optional generation adapter)
  ├── DocumentParser (Markdown/TXT first; evaluated office adapters)
  └── SQLite metadata + content-addressed media store
```

产品可以外观上像 Git，但不应仅用 Git 文件树表达领域事实。Person 版本包含结构化对象、私有学习状态、表现配置、资产引用、许可和生成依赖；文本 diff 与媒体 hash diff 使用不同算法。Git 可作为 commit DAG 后端候选，但领域提交仍需记录 Person identity、学习审核和多媒体产物来源。

## 5. 推荐分阶段复用策略

### 首期原型

- 自有 `Presentation` / `MediaObject` / `PersonCommit` API。
- 选一个 ChatModel 适配器、一个 TTS、一个图像生成器 adapter；视频先走可控合成管线（TTS + 静态/生成图片 + 字幕/转场），生成式视频作为可选 adapter。
- Markdown/TXT parsing + FTS5，文档产物另存为新版本。
- 对 `gix` 与自有 DAG 做短期 spike 后锁定时间线实现。

### 产品化

- 加入 ASR、实时语音、稳定语音身份；媒体生成、预览、许可和肖像授权流程。
- DOCX/PDF 等格式逐一通过 round-trip 测试后开放。
- 多模态任务纳入 Person 分支评测和合并冲突处理；导出包保存提交 DAG、选定媒体对象和依赖声明。

### 暂不引入

- Dify/lakeFS 服务端部署作为核心；会增加部署栈并把 Person 数据模型绑定外部产品。
- 任意插件市场或共享技能仓库；与 Person 私有技能原则冲突。
- 一个单体第三方 Avatar 产品作为所有对话、身份、学习和版本的事实源。
- 自研所有 codec、ASR/TTS/图像/视频模型，或把一种模型权重写死在领域层。

## 6. 许可证、供应链和维护评估清单

任何采用前必须在实际锁定版本复核：

1. 源码许可证及传递依赖许可证；是否允许静态链接、再分发和商业使用。
2. 模型权重、训练数据说明、声音/肖像素材和生成内容的独立许可，不与代码许可证混为一谈。
3. Rust API 稳定性、最近 release、维护者响应、平台支持（macOS/Linux/Windows）、GPU/Metal/CUDA/CPU 构建矩阵。
4. 二进制文件处理安全：大小/时长限额、畸形媒体解析、临时目录隔离、外部进程参数转义和资源限制。
5. 可替换性：通过项目定义的 trait 和版本化请求/结果 schema 集成；替换后历史产物仍可播放和验证哈希。
6. 隐私：本地/云端数据路径、上传范围、日志、缓存和删除行为。

本调研不能替代法律审查和版本锁定前的安全审查。生态项目、API 和许可证可能变化，依赖选型前必须针对实际 release 重新核实。

## 7. 决策记录

| 决策 | 当前结论 | 重新评估条件 |
|---|---|---|
| 多模态接口 | 统一 adapter ports；通道独立配置、共享 Person presentation snapshot | 某后端成为唯一可行实现且稳定后，可增加官方 adapter |
| 媒体存储 | SHA-256 内容寻址对象 + Person 级引用和派生关系 | 远端协作/超大媒体规模要求集中式对象存储时评估 lakeFS/S3 |
| 时间线 | 领域 API 自主；`gix` 与自有 DAG 通过 spike 决定后端 | 需跨工具完整 Git 兼容或多人远程协作时重新评估 Git 原生仓库 |
| 编排 | Rust 应用状态机是事实源，模型生成结构化建议 | 多步骤复杂度或可视化编排要求增长时评估状态图库 |
| 文档格式 | Markdown/TXT 优先，Office 逐格式验证 | 指定用户任务集证明 DOCX 保真能力达标后扩展 |

## 8. 资料链接

- [Open WebUI Features](https://docs.openwebui.com/features/)
- [Open WebUI Voice Mode](https://docs.openwebui.com/features/voice/voice-mode/)
- [OpenAvatarChat](https://github.com/HumanAIGC-Engineering/OpenAvatarChat)
- [Dify](https://github.com/langgenius/dify)
- [gitoxide / gix](https://github.com/GitoxideLabs/gitoxide)
- [Git LFS specification](https://github.com/git-lfs/git-lfs/blob/main/docs/spec.md)
- [DVC user guide](https://doc.dvc.org/user-guide)
- [lakeFS internals](https://docs.lakefs.io/concepts/internals/)
- [lakeFS versioning guide](https://docs.lakefs.io/guides/version-data/)
- [whisper-rs](https://github.com/tazz4843/whisper-rs)
- [transcribe-rs](https://github.com/cjpais/transcribe-rs)
- [GStreamer](https://gstreamer.freedesktop.org/)
- [Candle Stable Diffusion example](https://github.com/huggingface/candle/tree/main/candle-examples/examples/stable-diffusion)
- [omniparse](https://docs.rs/omniparse/latest/omniparse/)
- [CasualOffice core](https://github.com/CasualOffice/core)
