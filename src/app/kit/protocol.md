# AIP 能力协议 v1

一个能力就是一个目录：一份 `capability.toml` 清单加一个可执行入口。宿主（AIP / AIF）把一次 JSON 请求写进入口的标准输入，入口把一次 JSON 响应写到标准输出，然后退出。没有常驻进程、没有网络端口、没有回掉宿主的 SDK。

## 清单 `capability.toml`

```toml
id = "my-cap"              # 小写字母、数字、-、_
version = "0.1.0"
protocol = 1
entry = "bin/my-cap"       # 目录内的相对路径；Windows 下通常是 bin/my-cap.cmd
operations = ["text.count"]         # 本能力声明可被调用的操作名（小写字母、数字、.、_）
permissions = ["input.read", "output.write"]   # 需要用户逐项授权的权限
# target_platform = "windows-x86_64"  # 可选：限制平台
# sha256 = "<入口文件的 sha256>"      # 可选：锁定入口内容

[meta]                     # 可选：供能力市场与管理界面展示
name = "我的能力"
summary = "一句话介绍"
description = """Markdown 详细说明"""
[meta.operations]            # 键含点号时要加引号
"text.count" = "统计字数"
[meta.permissions]
"input.read" = "读取输入文件"
```

安装时宿主校验：`protocol` 必须为 1；`entry` 必须在目录内且存在（类 Unix 还需可执行位）；`sha256` 若声明必须匹配；`target_platform` 若声明必须等于当前平台。安装后宿主记录清单摘要，清单被改动会提示重新安装。

## 请求（宿主 → 标准输入）

```json
{
  "protocol": 1,
  "capability": "my-cap",
  "operation": "text.count",
  "request_id": "01J...",
  "output_dir": "out",
  "inputs": [{ "path": "in/body.md", "sha256": "…" }],
  "options": { }
}
```

| 字段 | 必填 | 说明 |
|---|---|---|
| `protocol` / `capability` / `operation` | 是 | 必须与清单一致，否则宿主不会启动进程 |
| `request_id` | 是 | 非空字符串，响应必须原样带回 |
| `output_dir` | 是 | 相对任务目录的子目录，宿主已创建 |
| `inputs` | 否 | 数组，每项 `path`（任务目录内的相对路径）与 `sha256`；宿主已核对摘要 |
| 其他字段 | 否 | 操作自己的参数，宿主原样透传 |

进程的**工作目录是任务目录**，所有相对路径都相对于它。只能读 `inputs` 和写 `output_dir`，越界的产物会被拒绝。

账号类操作（宿主登记为需要账号）会通过环境变量拿到凭据，不要写进日志或产物。

## 响应（标准输出，单个 JSON 对象）

成功：

```json
{
  "protocol": 1,
  "request_id": "01J...",
  "ok": true,
  "artifacts": [{ "kind": "document", "path": "out/result.md", "sha256": "…" }]
}
```

失败：

```json
{
  "protocol": 1,
  "request_id": "01J...",
  "ok": false,
  "error": { "code": "INPUT_INVALID", "message": "缺少正文", "retryable": false }
}
```

| 规则 | 说明 |
|---|---|
| 退出码 | 必须为 0；非 0 一律视为 `PROCESS_FAILED`，即使 stdout 有内容 |
| stdout | 只能是这一个 JSON 对象，不能有其他输出；日志请写到 stderr（宿主会丢弃） |
| `artifacts[].path` | 相对任务目录，必须位于 `output_dir` 内 |
| `artifacts[].sha256` | 必须与文件内容一致，宿主逐个复核 |
| `kind` | 产物种类，如 `document`、`preview`、`article_bundle`；AIF 只对已登记的种类提供专门预览 |
| `ok:false` | 必须带 `error`；`retryable=true` 表示同样输入重试可能成功 |

## 权限、启用与加载

| 层级 | 谁决定 | 效果 |
|---|---|---|
| 安装 | 用户 | 登记到工作区，默认禁用 |
| 启用 | 用户 | 允许新调用；禁用不影响正在进行的任务 |
| 授权 | 用户，按清单逐项 | 缺任一项，宿主拒绝调用 |
| 加载给数字人 | 用户 | 没加载的能力不会出现在该人物的对话、任务与制作入口 |

常用权限名：`input.read`（读输入）、`output.write`（写产物）、`account.use`（使用已登记账号）。能力只需要自己用到的，不要多申请。

## 调用方式

| 入口 | 说明 |
|---|---|
| AIF「能力市场 → 试运行」 | 选操作、填请求 JSON，直接执行并查看响应与产物 |
| CLI `aip capability invoke <cap-dir> <task-dir> request.json` | 手动调用，适合调试 |
| 任务中的工具步骤 | `aip task create` 的 `tool` 步骤提供 `name` 与含 `operation` 的 JSON 请求 |
| 编排模板 | 只会自动使用 AIP 已登记的操作；未登记的能力不会进入自动流程，需要开发者按 `design/capabilities.md` §3 登记 |

## 超时与外部影响

调用有超时（由调用方指定，CLI `--timeout` 默认 120 秒），超时按 `Busy` 处理，进程被终止。会产生外部影响的操作（发布、删除）必须在说明中写清楚，并在 AIP 登记为 `external: publish`，以便宿主要求确认、记录意图、结果未知时转人工而不是重发。
