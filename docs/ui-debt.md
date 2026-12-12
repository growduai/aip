# docs/ui.md 欠债清单

| 文档属性 | 内容 |
|---|---|
| 文档名称 | UI 欠债清单 |
| 文档地位 | [`docs/ui.md`](ui.md) 的附属清单：文档承诺过、界面上还没有的东西，以及实现自身的毛病 |
| 谁维护 | 改实现的人：欠债还上了，就把 `docs/ui.md` 原处的「尚未实现」标记与这里的一行一起删掉 |
| 编号 | 欠债 `UI-<切片字母><两位序号>`；实现问题 `UI-P<两位序号>` |

## 怎么读

- **欠债**（UI-A / UI-B / UI-C / UI-D）：`docs/ui.md` 承诺过、界面上还没有的。每一条在 `docs/ui.md` 原处都有「尚未实现」标记，标的是同一个 ID。
  - UI-A：第 1–3 章与第 9–10 章。
  - UI-B：第 4.1–4.2 章与第 5–8 章。
  - UI-C：第 4.3–4.5 章。
  - UI-D：第 4.6–4.9 章。
- **实现问题**（UI-P）：实现自身的毛病——文案过期、两处口径不一致、死代码、语义相反。**这一轮只记录，没有动代码。**

## 欠债

### UI-A｜第 1–3 章与第 9–10 章

| ID | 所在章节 | 文档原承诺 | 实现现状 |
|---|---|---|---|
| UI-A01 | 左侧导航栏 | 侧栏的「收起状态：78px」 | 侧栏固定 236px（`theme.css:53-57`），`AppShell.tsx:49-79` 没有折叠开关，全仓库搜不到 78px |
| UI-A02 | 任务状态 | 上表的「颜色」列 | 前端没有任何「状态 → 颜色」的映射，任务状态文字一律用次级文字色（theme.css:1165-1172、1455-1459、2352-2354），十二个状态在界面上颜色完全相同 |
| UI-A03 | 任务状态 | 上表的「状态类别」列 | 前端没有状态类别这个概念，`data-status` 与状态 class 都不存在，Pending / Processing / Running / Success / Failed / Archived 只在这一列里出现 |
| UI-A04 | 2.2 一级导航 | 技能 Skills 的落点原写「主界面左栏『它会什么』+ 创作工坊的能力卡片 + 设置页『技能管理』分组」 | 创作工坊的能力卡片是四种创作形式（`StudioPage.tsx:56-59`），不列技能；技能只在主界面左栏（MainPage.tsx:258-281）与设置页「技能管理」（`SettingsPage.tsx:992`） |
| UI-A05 | 9. 响应式与桌面适配 | 按窗口宽度分四档布局——1400px 以上完整三栏、1000～1400px 辅助面板可折叠、650～1000px 收起导航文字且辅助面板改抽屉、650px 以下紧凑布局 | `theme.css` 里 `@media` 数量为 0，`apps/desktop/src` 下没有 `matchMedia` / `useMediaQuery` / resize 监听，四档断点一条都没实现 |
| UI-A06 | 9. 响应式与桌面适配 | 「收起导航文字」与「辅助面板改为抽屉」 | 侧栏没有折叠开关（AppShell.tsx:49-79），也没有随断点出现的抽屉；界面上唯一的抽屉是全局作品抽屉（AppShell.tsx:93），与窗口宽度无关 |
| UI-A07 | 9. 响应式与桌面适配 | 「表格可以横向滚动」 | 样式表里没有任何 `overflow-x` |
| UI-A08 | 9. 响应式与桌面适配 | 「右侧上下文面板可以折叠」 | 对话页的上下文面板（`ChatPage.tsx:92-93`）与主界面的详情面板（MainPage.tsx:393）都没有折叠控件 |
| UI-A09 | 9. 响应式与桌面适配 | 「编辑器应保持合理的最小宽度」与「不允许核心操作按钮被隐藏」 | 没有编辑器最小宽度约束，也没有防止按钮被裁掉的横向保护 |
| UI-A10 | 10. 设计边界与非目标 | 「V1.1 UI 保留『直播』作为创作工坊的表达形式入口」 | `apps/desktop/src` 全库搜不到「直播」，创作工坊没有直播入口 |

### UI-B｜第 4.1–4.2 章与第 5–8 章

| ID | 所在章节 | 文档原承诺 | 实现现状 |
|---|---|---|---|
| UI-B01 | 4.1.1 页面目标 | 主界面曾是「派活、提问、批提案」的枢纽，批提案也走唯一输入框 | 输入框只有「派活」与「聊天」两个去处（`apps/desktop/src/pages/main/MainPage.tsx:84`、`357-388`），提案的提交评测、批准与发布都在进化页（`apps/desktop/src/pages/evolution/EvolutionPage.tsx:285-318`） |
| UI-B02 | 左栏·历史 | 最近活动承诺包含「创建数字人、修改人格、创建记忆」三类 | **人格发布已落进最近活动**（`home.rs:186-197` 把发布映射为「人格已发布」）；还欠「创建数字人」与「创建记忆」两类（`crates/vp-application/src/services/home.rs:30-48`） |
| UI-B03 | 对话流 | 主界面的对话流与对话页「一致」，数字人的回复按 Markdown 渲染 | 主界面把回复当纯文本显示（`apps/desktop/src/pages/main/MainPage.tsx:331`），只有对话页走渲染器（`apps/desktop/src/pages/chat/ChatPage.tsx:62-69`） |
| UI-B04 | 消息交互 | 消息支持「图片和附件」「消息复制」「消息重新生成」 | 消息只有角色、正文与引用三项（`apps/desktop/src/pages/chat/ChatPage.tsx:56-80`），输入框只有一个文本框与发送按钮（`apps/desktop/src/components/layout/GlobalInput.tsx:39-50`） |
| UI-B05 | 记忆写入 | 候选记忆在对话右侧面板以「待确认」标签呈现，用户可逐条确认、编辑或拒绝 | 对话页右侧只显示上一次执行实际用到的长期记忆（`apps/desktop/src/pages/chat/ChatPage.tsx:112-117`），没有候选列表 |
| UI-B06 | 4.2.4 重要交互状态 | 等待模型响应、知识检索失败、上下文超限三种状态各有表现，且用户可以取消生成 | 只有「生成中」与失败提示，没有取消生成的入口（`apps/desktop/src/components/layout/GlobalInput.tsx:39-50`），失败也只有一条通用文案（`apps/desktop/src/pages/chat/useChat.ts:137-138`） |
| UI-B07 | 5.1 消息通知 | 统一使用 Toast 提示 | 没有 Toast 组件，反馈是各页面自己的提示段落（`apps/desktop/src/styles/theme.css` 里没有 toast 类） |
| UI-B08 | 5.1 消息通知 | 不可逆操作一律用确认对话框 | 删除知识条目（`apps/desktop/src/pages/knowledge/KnowledgePage.tsx:452-453`）、删除用户自定义工具（`apps/desktop/src/pages/settings/SettingsPage.tsx:1293-1295`）、删除任务记录（`apps/desktop/src/pages/studio/StudioPage.tsx:630`）、恢复备份（`apps/desktop/src/pages/settings/SettingsPage.tsx:719-721`）都是点一下直接执行 |
| UI-B09 | 5.2 弹窗规范 | 新增知识、新增记忆、新建任务、创建人格变更提案、删除数据、发布人格版本、恢复备份都用弹窗，并说明操作对象与后果 | 这七类操作全是页内表单或按钮，没有弹窗（`apps/desktop/src/pages/knowledge/KnowledgePage.tsx:520-572`、`apps/desktop/src/pages/evolution/EvolutionPage.tsx:320-357`、`apps/desktop/src/pages/persona/PersonaPage.tsx:355`、`apps/desktop/src/pages/settings/SettingsPage.tsx:706-727`） |
| UI-B10 | 5.3 加载状态 | 页面加载、文件解析、知识索引、模型调用、内容生成、备份恢复各有统一的加载状态 | 只有上面五处文字占位，文件解析、知识索引与备份恢复没有加载指示 |
| UI-B11 | 5.4 空状态 | 每个列表页面都有空状态，且提供下一步操作 | 知识条目列表（`apps/desktop/src/pages/knowledge/KnowledgePage.tsx:400-413`）、长期记忆列表（`apps/desktop/src/pages/memory/MemoryPage.tsx:292-295`）、变更提案列表（`apps/desktop/src/pages/evolution/EvolutionPage.tsx:287-318`）、作品抽屉的筛选结果（`apps/desktop/src/components/drawers/ArtifactDrawer.tsx:215-227`）、会话列表与消息列表（`apps/desktop/src/pages/chat/ChatPage.tsx:39-51`、`56-80`）都没有空状态 |
| UI-B12 | 5.5 错误状态 | 错误信息包含影响范围、是否可以重试与建议处理方式 | 只有原因，少数几处带下一步（见上） |
| UI-B13 | 8.2 远程模型调用提示 | 每次调用云端模型前给出「即将调用远程模型 · 本次可能发送 / 不会默认发送 / [取消] [确认发送]」的确认 | 只有上面两处一次性或静态说明（`apps/desktop/src/pages/settings/SettingsPage.tsx:1342-1365`、`apps/desktop/src/pages/knowledge/KnowledgePage.tsx:534-538`） |
| UI-B14 | 8.3 敏感配置 | 非 macOS 平台的系统钥匙串 | `钥匙串密钥` 只在 `target_os = "macos"` 下有实现，其他平台直接返回空（`apps/desktop/src-tauri/src/provider.rs:422-455`），`keychain:` 引用在那些平台上解析不出来 |

### UI-C｜第 4.3–4.5 章

| ID | 所在章节 | 文档原承诺 | 实现现状 |
|---|---|---|---|
| UI-C01 | 4.3.2 页面布局 | 每类资产独立保存 | **独立版本化已落地**：保存一次逐类比校验和、只升变过的那一类，页签带逐类版本号（`PersonaPage.tsx:86-103`、`250-268`；`docs/ui.md` §4.3.2 已按实现改口「只做到后半句」）。还欠的是「只存某一类」的入口——现在仍是整份契约一起存（`PersonaPage.tsx:176-188`） |
| UI-C02 | 4.3.4 人格版本管理 | 生成变更提案 | 人格页没有提案入口；提案在人格进化页（`apps/desktop/src-tauri/src/governance.rs:184,207`），与人格草稿没有关联 |
| UI-C03 | 4.3.4 人格版本管理 | 执行人格评测 | 人格页没有评测入口，评测在人格进化页（`apps/desktop/src-tauri/src/governance.rs:257`）；发布时评测记录是手填字符串 |
| UI-C04 | 4.3.4 人格版本管理 | 版本变更说明 | `PersonaRelease` 只有 release_id / person_id / status / previous_release_id / anchor_snapshot / evaluation_id / approved_by / created_at / published_at / items，没有变更说明字段（`crates/vp-domain/src/persona/release.rs:55-67`） |
| UI-C05 | 4.3.4 人格版本管理 | 任意两个版本互相比较 | 界面写死拿当前生效版本当左值（`PersonaPage.tsx:226-237`） |
| UI-C06 | 4.3.5 治理规则 | L4「直接配置，不走提案」 | L4 字段与其它字段在同一个表单、同一条「保存草稿 → 发布新版本」路径上，发布同样强制审批人与评测记录（`personaFields.ts:97-99`、`PersonaPage.tsx:190-210`） |
| UI-C07 | 知识导入 | 图片、音频、视频与 URL 导入 | 解析层 `is_supported` 只放行 Markdown / TXT / PDF / DOCX，其余返回 `UnsupportedFormat`（`crates/vp-knowledge-runtime/src/parser.rs:61-66,151`）；没有 URL 抓取入口 |
| UI-C08 | 知识条目 | 条目显示创建时间与更新时间 | 两个字段都在 `KnowledgeItem` 里（`apps/desktop/src/services/knowledge.ts:20-21`），列表不渲染 |
| UI-C09 | 知识核验展示 | 待复核条目的「修订」 | 只有「通过」与「驳回」两个按钮（`KnowledgePage.tsx:442-451`） |
| UI-C10 | 知识核验展示 | 裁决时指定复核人 | 界面不传裁决人，后端写死默认 `user`（`crates/vp-application/src/commands/knowledge.rs:28-29,393`） |
| UI-C11 | 知识详情 | 知识详情页 | 没有详情页或详情抽屉，条目只能就地展开「核验记录」面板（`KnowledgePage.tsx:456-493`）；后端也没有暴露切片、来源或索引状态的命令（`apps/desktop/src-tauri/src/knowledge.rs:28-149` 只有 list / import / importFile / search / delete / review / reindex 七个） |
| UI-C12 | 知识详情 | 编辑元数据 | 没有任何更新知识条目的命令，界面上也没有编辑入口 |
| UI-C13 | 知识详情 | 标记失效 / 归档 | `expired`、`archived`、`superseded` 三个状态只在枚举里（`crates/vp-domain/src/knowledge/lifecycle.rs:20-29`），没有任何命令或界面能让条目进入这三种状态 |
| UI-C14 | 搜索 | 搜索的分类过滤 | 领域层支持 `knowledge_types`（`crates/vp-domain/src/knowledge/search.rs:26,47-50`），但命令只收 `text` 与 `limit`（`apps/desktop/src-tauri/src/knowledge.rs:83-102`），界面也不传 |
| UI-C15 | 搜索 | 搜索的时间过滤与来源过滤 | 检索条件结构里没有这两个字段（`crates/vp-domain/src/knowledge/search.rs:16-29`） |
| UI-C16 | 搜索 | 相关度排序可见 | 命中项不显示分数；短词走子串扫描时按更新时间倒序（`crates/vp-storage/src/repository/search.rs:273`） |
| UI-C17 | 4.5.2 页面布局 | 右栏的「自动写入」开关 | 右栏没有任何开关，只有「从会话提取候选」「冲突候选」与新增记忆表单（`MemoryPage.tsx:394-517`） |
| UI-C18 | 4.5.2 页面布局 | 右栏的「来源追溯」入口 | 来源追溯在左栏每条记忆的「看来源」按钮里（`MemoryPage.tsx:325-327,353-366`），右栏没有 |
| UI-C19 | 4.5.2 页面布局 | 右栏的「治理设置」按钮 | 右栏标题就叫「治理设置」，没有可点的设置按钮（`MemoryPage.tsx:394-395`） |
| UI-C20 | 4.5.4 记忆治理 | 删除记忆 | 界面上没有删除按钮（`MemoryPage.tsx:305-339`）；服务、命令与契约都齐（`apps/desktop/src/services/memory.ts:144-152`、`apps/desktop/src-tauri/src/memory.rs:150-168`） |

### UI-D｜第 4.6–4.9 章

| ID | 所在章节 | 文档原承诺 | 实现现状 |
|---|---|---|---|
| UI-D01 | 4.6.1 页面目标 | 把「对话内容」作为创作工坊的一种表达形式 | 创作工坊没有对话内容入口——四张卡片与四个可勾选模态里都没有它（`StudioPage.tsx:50-68`），对话在主界面 |
| UI-D02 | 4.6.1 页面目标 | 把「歌声」作为创作工坊的一种表达形式 | 音频只有「音频生成」一张卡片（播客 · 数字人声音），模态里只有音频，没有歌声（`StudioPage.tsx:56-68`） |
| UI-D03 | 4.6.1 页面目标 | 把「直播」作为创作工坊的一种表达形式 | 卡片与模态都不含直播，全库搜不到直播入口（`StudioPage.tsx:50-68`） |
| UI-D04 | 4.6.3 创作任务流程 | 流程里的「确认模型与输出约束」——界面上没有「输出约束」这个字段 | 模型由「模型档案」下拉决定，输出约束（长度、格式之类）没有任何输入（`StudioPage.tsx:384-479`） |
| UI-D05 | 4.6.3 创作任务流程 | 流程里的「人工审核」 | 任务状态里有一个 `reviewing`（标签「待审核」，`apps/desktop/src/services/model.ts:24-36`），但复核是运行时自动做的——只检查最后一步有没有留下内容，没有人工审核界面（`crates/vp-agent-runtime/src/runtime.rs:473-500`） |
| UI-D06 | 4.6.4 任务管理 | 任务列表里直接显示「使用的模型」与「输出文件」 | 这两样只在「任务详情」里——模型来自执行上下文快照，产物是详情里那串可点的路径（`StudioPage.tsx:637-675`） |
| UI-D07 | 4.6.4 任务管理 | 任务的「执行日志」 | 任务详情里只有步骤的序号、名称与状态，`TaskDetail` 也没有日志字段（`apps/desktop/src/services/task.ts:21-26`），步骤的输出与错误在界面上看不到（`StudioPage.tsx:660-666`） |
| UI-D08 | 4.6.5 作品管理 | 「我的作品」以封面网格展示最近产物 | 网格里封面位置渲染的是模态文字标签（文本 / 图像 / 音频 / 视频），不是封面图；列表也没有「最近几条」的限制（`StudioPage.tsx:717-733`） |
| UI-D09 | 4.6.5 作品管理 | 在作品上「编辑」——改写产物本身 | 「编辑作品」里填的内容只会生成一条反馈（`submitArtifactFeedback`），提交后界面明说「反馈已生成，原作品没有被改写。」（`ArtifactDrawer.tsx:129-144`、`303-330`） |
| UI-D10 | 4.7.4 反馈来源与反馈分类 | 「反馈详情」——分类在反馈详情里展示与纠正 | 没有反馈详情页；分类下拉直接放在反馈列表的每一行，列表行只显示反馈内容、分类与「生成提案」按钮（`EvolutionPage.tsx:388-410`） |
| UI-D11 | 4.7.5 评测指标 | 给单条产物打分的六项评分维度（人格一致性、事实准确性、知识引用准确性、表达质量、指令遵循度、安全边界） | 代码与 `docs/kernel.md` 里都没有这六个维度；评测只落一个总分与门禁结论（`crates/vp-application/src/services/governance.rs:446-456`） |
| UI-D12 | 4.7.6 人格漂移检查 | 漂移检查里的「多模态表达是否仍保持身份一致」 | 漂移只比人格契约与锚点，没有任何多模态维度的检查（`crates/vp-governance-runtime/src/drift.rs:81-135`） |
| UI-D13 | 4.7.6 人格漂移检查 | 漂移检查里的「是否出现某种表达风格的异常放大」 | 五种差异里没有表达风格这一项（`crates/vp-governance-runtime/src/drift.rs:81-135`） |
| UI-D14 | 本地模型 | 这一块在界面上写明「本地供应方优先于远程供应方」 | 块内只写「选了模型之后本地供应方才启用——本机跑得快，也不用密钥」（`SettingsPage.tsx:896-901`）；「本机优先」这句话只出现在隐私配置里「允许远程模型调用」那一项的提示中（`SettingsPage.tsx:1385-1388`） |
| UI-D15 | 语音配置 | 设置页里单独配「声音模型」 | 语音配置没有任何声音模型字段；TTS 供应方要用的模型只能在「模型档案」那一组里建（`SettingsPage.tsx:794-846`、`903-915`） |
| UI-D16 | 引擎 | 引擎状态里同时显示「界面里配的值」与「环境变量里的值」 | 后端把四个值都给了（`apps/desktop/src/services/engine.ts:22-32`），界面只渲染生效值与来源那一档（`SettingsPage.tsx:956-981`） |
| UI-D17 | 技能管理 | 技能与工具的权限按「读 / 写 / 执行 / 发布」展示 | 两项都把权限字段原样打印成 JSON 文本（`SettingsPage.tsx:1013-1016`、`1071-1073`），用户得自己读 JSON |
| UI-D18 | API Key 管理 | 「API Key 管理」——增、删、改、查密钥的界面 | 设置页只有上面那段说明，没有任何可操作的入口；供应方与用户工具填的都是引用（`SettingsPage.tsx:783-789`、`1253-1263`） |
| UI-D19 | 备份恢复 | 导出实例 | 前后端都没有这个功能，备份相关的命令只有创建、列表、恢复与读恢复结果（`apps/desktop/src-tauri/src/backup.rs:14-57`） |
| UI-D20 | 备份恢复 | 迁移实例 | 前后端都没有这个功能（`apps/desktop/src-tauri/src/backup.rs:14-57`） |
| UI-D21 | 4.6.3 创作任务流程 | 计划预览与批准 / 驳回（kernel §2.6.4「批准了才跑」的界面） | 后端已齐（计划闸 `services/plan.rs`、命令 `预览计划 / 批准计划 / 驳回计划`），桌面壳与前端没接；创作三步全本地、按产品策略自动批，眼下不需要人点头——等有对外步骤的创作通道接上就得先做这块 |

## 实现问题（只记录，不改代码）

| ID | 位置 | 问题 | 影响 |
|---|---|---|---|
| UI-P01 | `apps/desktop/src/styles/theme.css:373-382` + `apps/desktop/src/pages/main/MainPage.tsx:254` | 主页面挂 `page-layout page-layout-main`，样式表里没有 `.page-layout-main` 规则，只有 `.page-layout-home`；三个区域落到 `.page-layout` 的默认单列 `minmax(0, 1fr)` | §2.3 承诺的「左栏 + 对话流 + 详情面板」三栏并排在界面上不成立，主界面是一条从上到下的长条 |
| UI-P02 | `apps/desktop/src/styles/theme.css:373-382` + `apps/desktop/src/pages/settings/SettingsPage.tsx:645` | `.page-layout-settings` 同样没有样式规则 | 眼下靠默认单列，恰好与「分组配置表单」不冲突；但八个页面里只有它和主界面缺规则，改样式时会漏 |
| UI-P03 | `apps/desktop/src/styles/theme.css:380-382`、`:1825-1950` | `.page-layout-home` 与整块 `.home-identity` / `.home-metrics` / `.home-activities` / `.home-shortcuts`（注释写着「首页工作台（ui.md §4.1）」）在任何 `.tsx` 里都没有引用 | 死代码，与已作废的视觉稿一一对应；留着会让人以为首页有 hero 横幅、指标磁贴与快捷入口 |
| UI-P04 | `apps/desktop/src/pages/chat/ChatPage.tsx:92-93` | 区域的 `aria-label` 是「上下文面板」，可见标题写成「对话上下文」；§2.3 与 `pageLayouts.ts:30` 都叫「上下文面板」 | 读屏软件与肉眼看到的区域名不一致 |
| UI-P05 | `apps/desktop/src/styles/theme.css:808` | `.settings-skill-out` 用 11px，不在 §3.3 的字号表里 | 字号体系存在例外值 |
| UI-P06 | `apps/desktop/src/pages/main/MainPage.tsx:331` | 主界面的数字人回复当纯文本显示，对话页同一段回复按 Markdown 渲染 | 同一段对话在两页排版不同；主界面的代码块与表格读不了 |
| UI-P07 | `apps/desktop/src/components/layout/PageScaffold.tsx:1-35` | 组件在全仓没有任何引用（只有自身文件），是死代码 | 读代码的人会以为八个页面共用骨架，实际各页自己写 `page-header` / `page-region` |
| UI-P08 | `apps/desktop/src/services/instance.ts:32` | 硬编码命令名 `'get_instance_info'`，而 `apps/desktop/contract/instance-info.json` 里已有同一命令名 | 契约改名时这一处不会跟着变，是 21 个 service 里唯一的例外 |
| UI-P09 | `apps/desktop/src/pages/chat/ChatPage.tsx:99-100` | 「知识检索」只要有上下文就写死「已启用」，没有查过任何开关 | 界面上说了没核实过的事实；关掉知识检索时这句仍然是「已启用」 |
| UI-P10 | `apps/desktop/src/pages/settings/SettingsPage.tsx:520-523` | 用户自定义工具的密钥引用只认 `env:` 前缀，而供应方配置支持 `env:` 与 `keychain:`（`provider.rs:404-413`） | 同一套引用语法两处口径不同；用户自定义工具用不了钥匙串 |
| UI-P11 | `apps/desktop/src/components/drawers/ArtifactDrawer.tsx:65-86` | 抽屉每次打开拉全量作品列表，界面上却叫「最近作品」 | 作品多了之后每次打开都要拉全量；与文案不符 |
| UI-P12 | `apps/desktop/src/pages/main/MainPage.tsx:297-306` | 「进行中的任务」每行只显示 `task_type`，没有状态、进度与入口 | 看不出是哪个任务、跑到哪一步，也点不进去 |
| UI-P13 | `apps/desktop/src/pages/memory/MemoryPage.tsx:257` | 副标题写「并配置保留与遗忘策略」，界面上没有任何保留或遗忘配置 | 用户照副标题找配置找不到 |
| UI-P14 | `apps/desktop/src/pages/knowledge/KnowledgePage.tsx:156-162,231-240` | 「其他」分类没有 `type`，点它等于点「全部知识」 | 分类导航骗人 |
| UI-P15 | `KnowledgePage.tsx:156-162,201,205` | 导航叫「技术文档」，筛的是 `type === '技术笔记'`，两个导入表单的默认值也是「技术笔记」 | 分类名与实际 type 字符串两套 |
| UI-P16 | `apps/desktop/src/pages/knowledge/KnowledgePage.tsx:467-472` | 核验人那段只在 `verified_at` 非空时渲染，被跳过的层核验人与核验时间都是空的，「没核过」在真实数据下不可达 | `docs/ui.md` 与守卫都要求显示「没核过」，界面上真实数据下看不到它 |
| UI-P17 | `KnowledgePage.tsx:476-482` | 没有逐层明细的老条目走摘要兜底，`skip` 一律显示「未启用」，且没有核验人与核验时间 | 老条目上看不出「已跳过」与「未启用」的区别 |
| UI-P18 | `crates/vp-domain/src/persona/change_level.rs:148-149` + `crates/vp-persona-runtime/src/compare.rs:12-16` | `ContractField` 没有 `rename_all`，差异面板的 `field` 序列化出来是变体名（如 `TasteTopics`）；前端测试却断言 `taste_topics`（`PersonaPage.test.tsx:344,354`） | 测试与真实序列化对不上；用户在差异面板看到的是内部枚举名而不是 `taste.topics` 这样的字段路径 |
| UI-P19 | `crates/vp-persona-runtime/src/compare.rs:80-88` | 差异的左右值是 JSON 串（`["a","b"]`、`{"k":"v"}`） | 差异面板给的是原始 JSON，不是可读文本 |
| UI-P20 | `crates/vp-application/src/commands/persona.rs:151-155` | 「回滚目标」取自当前生效版本的 `previous_release_id`，发布前显示的不是「这次发布若出问题回滚到哪一版」 | 首次发布前显示「没有上一版」，与「发布新版本时必须显示回滚目标」的意图有落差 |
| UI-P21 | `crates/vp-memory-runtime/src/runtime.rs:204-215` vs `:252-278` | 「拒绝」候选是物理删除条目，「删除」是软删落到 `expired`，两条路语义相反，且「删除」在界面上没有入口 | 用户点「丢弃这条」后条目连同来源一起消失，无法回看 |
| UI-P22 | `crates/vp-domain/src/memory/item.rs:136-140` + `MemoryPage.tsx:211-221` | 修改已确认记忆会退回 `candidate` 并清空确认人，界面只提示「已修改」 | 用户改一个字，记忆就掉出长期记忆 |
| UI-P23 | `crates/vp-knowledge-runtime/src/runtime.rs:130-141` + `KnowledgePage.tsx:231-240,400-412` | 列表显示全部条目，搜索只返回 `active` 且 `passed`；两者口径不一致，且搜索结果一出现就整表替换 | 用户搜不到刚导入、待核验的条目；选了分类再搜，搜到的是全库结果 |
| UI-P24 | `apps/desktop/src/services/knowledge.ts:116-134` + `KnowledgePage.tsx:499-540` | 导入请求支持 `sensitivity` / `valid_from` / `valid_until` / `needs_human` / `source_locator`，界面一个都没暴露 | 「敏感条目触发 L3」「用户显式标记待核验」在界面上无法触发 |
| UI-P25 | `apps/desktop/src-tauri/src/memory.rs:236-254` + `apps/desktop/contract/memory.json` | `list_memory_events` 命令与契约都在，前端没有接（`MemoryPage.tsx:4-21` 未导入） | 记忆事件（谁在什么时候改的、合并的、删的）在界面上看不到 |
| UI-P26 | `apps/desktop/src/app/pageLayouts.ts:57-61` | 进化页只声明「评测概览、漂移检查、变更提案」三个区域，页面实际渲染六个（反馈、评测记录、发布记录未声明）；`EvolutionPage.test.tsx:140-146` 也只断言三个 | 布局契约与实现不符，后三个区域不在任何契约与测试覆盖里 |
| UI-P27 | `apps/desktop/src/pages/evolution/EvolutionPage.tsx:153-157` | 提交评测成功提示「已提交评测，门禁结论见下。」，但返回的 `GateReport` 被丢弃，界面任何地方都不渲染门禁逐项结论 | 用户被告知「见下」却找不到门禁结论 |
| UI-P28 | `EvolutionPage.tsx:248-251` + `crates/vp-application/src/commands/governance.rs:534-564` | 概览的「待评测提案」数的是 `Draft`，而状态标签把 `pending_approval` 显示成「待评测」（`EvolutionPage.tsx:43-50`） | 同一个词在同一个页面上指两种状态 |
| UI-P29 | `EvolutionPage.tsx:425-429` + `crates/vp-application/src/services/governance.rs:448-449` | 评测记录把 `proposal_id` 标成「候选人格版本」、把 `model_id` 标成「模型版本」，领域层 `Evaluation` 没有这两个语义（`apps/desktop/src/services/evolution.ts:79-92`）；`model_id` 与 `criteria_version` 由后端写死为 `local/mock-text` / `criteria-v1` | 「评测数据能追踪到」在界面上成立，但追到的不是真实跑评测的模型，字段名与含义也对不上 |
| UI-P30 | `apps/desktop/src/pages/settings/SettingsPage.tsx:1322-1334`、`562-565` | L2 语义核验的勾选框只会打开确认框，确认后只写 `true`，没有任何把它关掉的路径 | 开了就关不掉 |
| UI-P31 | `crates/vp-application/src/services/executor.rs:93-100` | 注释写「现在没有生产实现：本轮只有只读的浏览网页通道」，同文件 110-130 已有 `批准确认闸`，`commands/executor.rs:168-175` 已在发布到公众号这条路上挂上 | 注释与实现直接矛盾，读代码的人会被误导 |
| UI-P32 | `crates/vp-application/src/services/tools.rs:219-238`（调用点 `services/chat.rs:404`、`services/studio.rs:208`） | 用户工具执行器没有挂确认闸，写方法一律 `NeedsApproval`；确认闸本身已有生产实现 | 「只有 GET 能真跑起来」结论仍成立，但原因已经不是「点头的界面还没有」 |
| UI-P33 | `apps/desktop/src/pages/settings/SettingsPage.tsx:1445-1447` | 界面只按权限里含 `execute` 认执行通道，`draft.write` 与 `aid.compile`（`write` 权限的内置通道）既不被标记、也拿不到配额入口 | 内置四条通道里有两条在界面上看不出是通道 |
| UI-P34 | `apps/desktop/src/components/setup/SetupWizard.tsx:158` | 第 1 步写「目前只接了本机 mock 供应方，真实模型还没接上」，而真实供应方已经接线（`apps/desktop/src-tauri/src/provider.rs:198-230`） | 首装文案过期 |
| UI-P35 | `SetupWizard.tsx:236-239` | 第 4 步说「人格已经建好并发布，现在就能对话了」，但发布发生在点「开始使用」之后（`SetupWizard.tsx:83-107`） | 复述页把还没做的事说成做完了 |
| UI-P36 | `EvolutionPage.tsx:388-410` | 反馈列表行只渲染 `edits` 与分类下拉，`FeedbackEvent` 的 `source` / `owner` / `actor` / `occurred_at` 都不显示（`apps/desktop/src/services/evolution.ts:53-64`） | 一条反馈从哪来、归谁管、谁什么时候提的，界面上看不到 |
| UI-P37 | `EvolutionPage.tsx:290-294` | 提案行只显示 `target` / `value` / `status`，`ChangeProposal` 的 `scope` / `operation` / `evidence` / `rationale` / `risk` / `decided_by` 都不显示（`apps/desktop/src/services/evolution.ts:67-83`） | 批准与发布时看不到风险、证据与理由 |
| UI-P38 | `apps/desktop/src/pages/studio/StudioPage.tsx:660-666` | 任务详情只渲染步骤的序号、名称与状态，`TaskStep` 的 `output` / `error` / `tool` / 时间都不显示（`apps/desktop/src/services/model.ts:71-87`） | 某一步出错时界面上看不到原因 |
| UI-P39 | `StudioPage.tsx:225-242` | 执行上下文四项只随文本路建任务发出；多模态路（`expressMultimodal`）不收这四项、也不建任务（`crates/vp-application/src/commands/studio.rs:255`）；「使用范围」只发给多模态路 | 同一页上两套上下文口径：用户在多模态路上调的执行上下文不生效 |
| UI-P40 | `crates/vp-application/src/services/governance.rs:117-131` | 通过率与趋势对**全部**评测计算，存储层列评测没有条数上限（`crates/vp-storage/src/repository/governance.rs:97-114`），没有时间窗 | 评测攒得多了，很早以前的一次失败会一直把通过率往下拽。文档与守卫已按实现改成「全部评测」，这里只记这个口径本身 |
| UI-P41 | `apps/desktop/src/services/model.ts:213-227` + `ArtifactDrawer.tsx:337-360` | **缺口断在契约层，不只是界面**：存储层已落 `engine_id` / `engine_version` 两列（`crates/vp-storage/src/repository/artifact.rs:51-52`、`169`），但前端 `Provenance` 类型与契约 JSON 里都没有这两个字段，溯源面板自然也没法渲染 | 「这条片子是哪一版引擎做的」在界面上看不到，只能查库；接界面要先补契约与类型 |
| UI-P42 | `apps/desktop/src/services/model.ts:213-227` + `ArtifactDrawer.tsx:337-360` | **同上，断在契约层**：产物新记的 `source_step_id` / `parent_artifact_id`（哪一步做的、从哪件来的）存储层已落列（`artifact.rs:51-52`、`184`），前端 `Provenance` 类型与契约 JSON 里都没有；任务详情的步骤列表也没有产物引用（`StudioPage.tsx:660-666`） | 重跑之后同名的步骤有好几行，界面上认不出这件产物是哪一次跑出来的 |
| UI-P43 | `apps/desktop/contract/executor.json` + `docs/ui.md` §发布到渠道 | ui.md 承诺「批准要留痕：批准了什么、谁批的、什么时候批的」，批准记录也真落了库（`executor_approvals` 表），但契约只有 `approve` / `publishToWechat` 两条命令，前端没有任何查看批准记录的入口 | 留痕只落在库里；「谁批过什么」界面上无从核对，性质同 UI-P41/P42 |
