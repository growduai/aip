# v-people CLI 设计

| 项目 | 说明 |
|---|---|
| 文档地位 | CLI 交互设计；不是已实现能力清单 |
| 领域规则 | [核心架构](kernel.md) |

CLI 是管理本地数字人工作区的入口。目标命令只有在代码具备对应能力后才开放；命令规划不代表当前已实现。

## 核心资源与命令

```text
vp person create|list|show|edit|export|import
vp persona show|edit|publish
vp asset add|list|remove
vp skill search|install|list|enable|disable|evaluate
vp learn start|status|review
vp task create|show|list|resume
vp model list|configure|test
vp workspace status|backup|restore
```

- `person` 管理完整数字人及其导出、导入。
- `persona` 管理身份、性格、立场、表达风格和偏好。
- `asset` 管理声音、形象、视频及其他身份素材。
- `skill` 管理细粒度技能，查看实现依赖、安装状态、掌握情况并执行评估。
- `learn` 记录学习目标、资料、练习和结果；学习结果由用户审核后写入。
- `task` 执行工作并查看所用数字人、技能和依赖版本。
- `model` 配置技能可用的模型供应方；模型是实现依赖，不是数字人本身。
- `workspace` 管理本地工作区、备份与恢复。

## 数字人导出

```text
vp person export <person> --output <file>
vp person import <file>
```

导出前显示包含内容与外部依赖：人格版本、声音和形象素材、知识/记忆、启用技能、学习记录及任务产物可分别选择。导出清单标明随包包含、可重新获取或需在目标环境配置的项目；不导出密钥。导入先检查格式、完整性和依赖，再说明恢复范围。

## 交互约定

- 默认面向阅读输出结果和下一步；`--json` 返回版本化结构，不进行交互提问。
- 只读操作不需确认；发布人格、写入学习结果、启停高权限技能、删除数据和覆盖恢复须说明对象与影响并确认。
- 密钥通过操作系统安全存储管理，不接受或回显明文密钥。
- 错误应区分无效输入、执行失败、需用户操作和超时/结果不确定。超时返回操作标识和查询方式，不自动重复执行。
- 默认使用当前本地工作区，不启动远程服务。远程模型调用遵循数字人的隐私设置与最小上下文原则。
