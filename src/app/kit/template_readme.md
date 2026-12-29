# {{NAME}}

{{SUMMARY}}

> 用 AIP 脚手架生成。把这一段换成你的能力说明——能力市场会原样展示 `[meta].description`，README 作为补充。

## 操作

| 操作 | 说明 |
|---|---|
| `{{OP}}` | {{OPDESC}} |

## 权限

{{PERMS}}

## 本地自测

```
{{SELFTEST}}
```

## 安装

把本目录打成 ZIP（`capability.toml` 在压缩包根），到 AIF「能力市场」上传；或 `aip capability install <本目录>`。
安装后启用、授权，再用「试运行」跑一次 `examples/request.json`。

## 协议

见 AIF「能力市场 → 自己制作」页的协议说明，或 `aip capability protocol`。

## 机器可读契约

示例操作在 `operation_specs` 中登记，并由单阶段 `pipelines.example` 执行。其余操作只有待实现分支。启用前逐项补齐声明并按真实行为填写权限、外部影响和审核要求。涉及外部提交的操作必须声明 `external = "publish"`，使用带确认的任务入口。

安装后先授权、启用，再为目标人物加载。用 `aip capability pipelines --person Teacher` 检查可用性。交付时为流水线指定稳定名称。升级到独立的新目录时先执行 `aip capability upgrade <新目录>` 预检，核对受影响的制作数量后加 `--apply`。保留旧目录和工作区备份。
