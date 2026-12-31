# aip 配置手册

> 本文描述配置约定。workspace/model/media provider 配置已实现（决策 D17：api_key 明文入工作区配置）；少量高级字段（备份保留策略、脱敏规则）仍属预期设计，已标注。

## 1. 配置层级

每个 Person 有版本仓库、分支、标签和媒体对象。工作区配置存储对象目录与备份策略；Person 的表现配置绑定对话、声音、图片、视频通道及资产版本；任务固定启动时的提交和分支快照。

配置按用途分层，避免把数字人个性、机器环境和机密凭据混在一起：

| 层级 | 适用范围 | 示例 | 迁移/导出 |
|---|---|---|---|
| 工作区配置 | 当前工作区所有 Person | 数据目录、默认模型 profile、日志级别 | 可选择迁移；不含密钥 |
| Person 配置 | 单个数字人 | 默认语言、人格版本、远程上下文策略 | 属于 Person，可随 `.aip` 选择导出 |
| 会话配置 | 当前对话 | 会话模型覆盖、临时隐私限制 | 会话历史可选择导出 |
| 任务配置 | 单项任务 | 读写根目录、自动化等级、超时和预算 | 记录在任务快照中 |
| 凭据 | 单机用户 | 模型 API 密钥、外部服务令牌 | 明文存于工作区配置（决策 D17），不导出；备份需自行保护 |

优先级：命令行显式参数 > 会话/任务覆盖 > Person 配置 > 工作区默认值 > 产品默认值。解析后的有效配置和隐私/授权策略快照应记入 RunContext，便于解释执行行为；机密值只记录凭据引用 ID。

## 2. 预期目录

默认位置遵循操作系统应用数据目录；用户也可通过 `--workspace` 或环境变量 `AIP_WORKSPACE` 显式指定。示意：

```text
<workspace>/
├── aip.sqlite
├── config/
│   ├── workspace.json
│   └── models.json
├── people/<person_id>/
│   ├── person.json
│   ├── persona/
│   ├── identity/
│   ├── documents/
│   ├── knowledge/
│   ├── memory/
│   ├── skills/
│   ├── learning/
│   ├── evaluations/
│   ├── conversations/
│   └── artifacts/
├── staging/
├── backups/
└── exports/
```

目录划分遵循[核心架构](kernel.md)的数据边界；documents/、evaluations/、conversations/、staging/、exports/ 是首期文档协作产品的细化。目录内容由 aip 管理。外部文档根目录需要通过授权操作加入工作区，不因路径可见就自动获得读写权。数据库和文件备份应作为一个一致快照处理。

## 3. 工作区初始化

预期流程：

```text
aip workspace init [--path <directory>]
aip workspace status
```

初始化创建 SQLite 数据库、目录骨架和 schema 版本，写入默认配置但不创建 Person、不连接模型、不索取密钥。若目录已有文件，先显示检测到的数据库/Person/导出包，禁止静默覆盖。`workspace status` 显示路径、schema 版本、可用空间、Person 数量、模型后端状态、备份时间和索引健康状态，不显示密钥。

## 4. 模型后端配置

模型 profile 是运行服务配置，不是 Person 的技能或人格。每个 profile 保存非敏感字段：

```json
{
  "schema_version": 1,
  "profiles": [{
    "id": "primary-chat",
    "provider": "<adapter-id>",
    "endpoint": "<optional-endpoint>" ,
    "model": "<model-id>",
    "capabilities": ["chat", "streaming", "tool_calls"],
    "credential_ref": "os-keychain:aip/primary-chat"
  }],
  "default_chat_profile": "primary-chat"
}
```

配置方法应由交互式命令引导。模型 API Key **明文写入工作区配置**（`config/models.json` 的 `api_key` 字段，决策 detailed-design D17）——交互时明示这一点；备份/同步工作区时请自行保护配置目录。仍禁止：用命令行参数传密钥（进入 shell 历史）、密钥入日志或 `.aip` 包；`aip model list` 展示面脱敏。`aip model test <profile>` 检查网络/本地服务连接、模型标识和声明能力；不得把连通性测试等同于质量评测。

本地模型 profile 另需模型目录、运行时适配器及资源限制；远程 profile 需提供方、区域/端点和隐私策略。若当前后端不支持可靠工具调用，可由宿主解析受约束的结构化动作；能力声明必须反映实际支持情况。

## 5. 隐私与远程上下文策略

工作区或 Person 可设置：

```json
{
  "remote_context": {
    "allowed": true,
    "include_conversation": true,
    "include_persona": true,
    "include_memory": "approved_only",
    "include_knowledge": "retrieved_snippets",
    "redact_patterns": [],
    "confirm_sensitive_sources": true
  }
}
```

预期默认值：远程模型只接收本轮所需片段；未审核记忆不发送；文件原文不整体上传；敏感来源在首次发送前提示。`--offline` 强制本地后端，没有本地模型就停止对话并解释原因。每次模型调用保留策略快照和来源 ID，但不在诊断日志写正文。

## 6. 多模态通道与版本仓库

目标产品要求对话、声音、图片、视频四种通道。每个 Person 的表现配置按通道选择适配器、默认媒体资产、语言/音色/画面风格、格式和隐私策略。绑定随 Person 提交版本化；替换身份媒体前预览，重生成媒体产生新内容对象并记录父资产、生成器和参数。

每个 Person 有不可变提交 DAG、分支和标签。任务快照固定提交；切换分支只影响之后的任务。合并时结构化配置提供三方合并候选，二进制媒体由用户选边或生成新派生物；记忆、学习状态和人格发布需显式裁决。回滚创建新提交，不删除历史。跨 Person 的技能仍不可合并。

## 7. 文档工作区和自动化等级

文档连接由用户逐个授权：根路径、允许操作、文件格式、是否包含子目录、是否允许外部同步。路径必须规范化，拒绝通过符号链接逃逸授权目录。

| 等级 | 行为 | 风险层级 | 建议默认 |
|---|---|---|---|
| `read` | 只读、检索、引用 | L0 | 允许 |
| `draft` | 在 aip 草稿区生成新文件 | L1 | 允许或首次确认 |
| `edit-copy` | 修改授权目录中的副本 | L2 | 每任务确认 |
| `overwrite` | 覆盖源文件 | L3 | 每次明确确认 |
| `external-send` | 上传/发送给外部服务或协作者 | L3 | 每次明确确认 |
| `delete` | 删除源文件或产物 | L3 | 每次明确确认 |

风险层级定义见[模块设计](modules.md)：L0 默认允许，L1 需配置，L2/L3 逐次展示影响并确认；任何模型意图都不能提高授权层级。配置不可授予超出工作区所有者授权的权限；自然语言请求不能修改权限配置。任务使用权限快照，授权改变后只影响新任务。

## 8. 日志、保留与备份

- 日志等级默认 `info`，仅记录运行 ID、状态、耗时、模型/适配器标识和错误类别。
- 会话正文、提示词、检索片段、文档内容和凭据不进入普通日志。
- 会话正文、记忆候选、已审核记忆、学习证据和产物分别配置保留/删除策略；删除来源前显示依赖它的记忆、评测和产物。
- 备份需一致保存 SQLite 与 Person 文件；恢复先校验哈希与 schema，再写入隔离目录并提供预览。
- `aip workspace backup` 输出包含清单和校验和的备份，不自动包含模型权重或未授权的文档根目录；**注意（D17）**：备份含配置目录即含明文 api_key，请妥善保护备份。
- 备份同时覆盖提交 DAG、分支/标签、媒体对象及 SQLite 指针，保证引用一致。

## 9. 环境变量与 CLI 参数约定

预期支持少量非敏感环境变量：`AIP_WORKSPACE`、`AIP_LOG`。密钥环境变量不作为首选配置方式，避免泄漏到子进程和诊断信息。所有命令支持 `--workspace <path>`；对话支持 `--model <profile>`、`--offline`、`--json`。命令行参数优先级最高，但禁止把密钥值放入参数。

## 10. 故障排查

| 现象 | 检查方向 | 处理方式 |
|---|---|---|
| workspace 未找到 | 当前目录、`--workspace`、环境变量 | 运行初始化或指定正确路径 |
| 对话模型不可用 | profile、服务端点、api_key 配置、能力声明 | 运行模型连通测试；检查 api_key 是否已配置 |
| `--offline` 无可用后端 | 本地模型文件、运行时适配器、资源预算 | 配置本地模型或退出离线模式 |
| 文档拒绝访问 | 授权根目录、符号链接、文件权限 | 由用户重新授权目录；不要放宽路径检查 |
| 索引未更新 | 文档 revision、解析状态、FTS 索引状态 | 对源执行重新解析/重建索引，不修改原文 |
| 导入校验失败 | manifest 版本、路径、哈希、空间配额 | 查看验证报告；不要手工绕过校验 |
| 恢复或写入中断 | Run/Task ID、staging 和备份状态 | 查询任务状态，先恢复一致快照再重试 |
| 多模态通道未就绪 | profile、资产引用、格式与隐私策略 | 配置该通道依赖并预览资产 |
| 分支合并冲突 | 共同祖先、双方变更和媒体引用 | 查看差异，裁决后再提交 |

## 11. 相关文档

- [用户手册](user-guide.md)
- [对话与运行时设计](runtime.md)
- [模块设计](modules.md)
- [产品化差距评估](product-gap.md)

## 数字人生产交接

speak 的 --production 目录包含 manifest.json 与 model.json。核对 person_id、person_revision、tree_hash 和 files 中的模型摘要后，传入 voice.voice_id、speed、pitch。供应商凭据仍由本地工作区管理。

## MiniMax 对话绑定

chat 优先采用显式 --model，其次采用当前数字人的 dialogue 绑定，未绑定则使用 mock。macOS 可将 --api-key 设为 keychain:MINIMAX_API_KEY，运行时按当前用户读取同名钥匙串条目，仅用于 https://api.minimaxi.com/v1 或 https://api.minimax.cn/v1。配置命令通用的明文提示在此模式下指引用名。可用 model test 检查连接，再在空白工作区绑定 dialogue，省略 --model 发起单轮测试。

## 数字人制作（源码版）

步骤配置只引用供应商 ID 和模型名。voice_id 标识音色，model 选择 TTS 引擎。密钥由工作区管理。 参见[操作指南](studio.md)。

外部媒体供应商的 models.references 按模型名声明允许引用的素材角色，步骤文件的 references 选择其中的子集。见[配置示例](studio.md#让生成模型参考已确认的素材)。

## 配置中心与初始化向导

provider add 使用唯一 ID，--key-env 从环境变量读取密钥值并存入已有配置。对话配置仍在 SQLite，媒体配置仍在 config/models.json。分支配方位于 people 下，以 doctor 输出为准。

AIF 实验分段配音使用已提交身份的 tts、settings.voice_id 和语音通道供应商，当前支持 MiniMax。供应商按现有全局媒体配置解析，兼容官方地址的共享对话配置。声线样本本身不会自动注册为供应商音色。
