# v-people

本机单机的数字人系统。当前已完成 **P0 工程骨架** 与 **P1 人格管理**：

- P0：领域契约、存储 schema、应用编排层与桌面端外壳
- P1：Persona Runtime、人格编辑器、四类资产、版本比较、发布与回滚、
  Persona Anchor

对话与知识属 P2，Agent 与 Skill 属 P3，反馈与人格成长属 P4——
里程碑边界以 `kernel.md` §13 与 V1.2 的里程碑表为准。

## 文档优先级

| 文档 | 角色 |
|---|---|
| `kernel.md` | 领域 SSOT：人格契约、任务状态机、数据表、架构约束 |
| `ui.md` | 界面 SSOT：一级导航、页面布局、视觉规范 |
| `v-people-single-machine-architecture-v1.2.md` | 产品约束：单机部署、数据目录、隐私 |
| `docs/design-alignment-v1.0.md` | 跨文档裁定记录（裁定 C-01~C-20、待拍板 D-1~D-5） |
| `v-people-architecture-v1.0.md` | 历史参考，已降级为非 SSOT |

改实现前先读对应 SSOT；改完跑一致性校验。

## 目录结构

```
crates/
  vp-common/              通用类型，零内部依赖
  vp-domain/              领域契约：人格四资产、任务 12 态、仓储接口
  vp-storage/             SQLite 适配器与 schema（唯一允许依赖数据库驱动的层）
  vp-provider/            模型供应商适配
  vp-persona-runtime/     人格运行时
  vp-agent-runtime/       智能体运行时
  vp-knowledge-runtime/   知识运行时
  vp-memory-runtime/      记忆运行时
  vp-expression-runtime/  表达运行时
  vp-governance-runtime/  治理运行时
  vp-task-runtime/        任务运行时
  vp-application/         编排层：命令入口、服务、工作流
apps/desktop/
  src/                    React + TypeScript 前端（8 页路由骨架，人格页已实现）
  src-tauri/              Tauri 2 桌面壳（仓库唯一的组合根）
  contract/               前后端共享的契约文件
migrations/               SQLite schema
tools/                    文档一致性校验脚本
```

依赖方向由 `crates/vp-application/tests/workspace_layout.rs` 守卫：
领域层不碰界面与供应商，运行时只走仓储接口而非具体存储，
只有存储层可以直接依赖数据库驱动，组合职责只允许出现在桌面壳。

## 人格（P1 已实现）

| 能力 | 位置 |
|---|---|
| 人格加载、版本解析、约束生成、运行上下文 | `crates/vp-persona-runtime` |
| Persona Anchor、漂移检查、一致性检查 | `crates/vp-persona-runtime/src/anchor.rs` |
| 字段级版本比较 | `crates/vp-persona-runtime/src/compare.rs` |
| 草稿、发布、回滚、任务版本绑定 | `crates/vp-application/src/services/persona.rs` |
| 编辑器、页签、变更等级、版本比较 | `apps/desktop/src/pages/persona` |

要点：

- 人格契约是声明式资产，按任务类型**选择性加载**，恒定层（身份、红线、禁语、
  安全约束）永远在场——不把所有资产无差别拼进上下文（`kernel.md` §2.1.3）。
- 发布必须留下审批人、评测记录与明确的回滚目标（`kernel.md` §2.4.4、§7.3）。
- 回滚不是抹掉历史，而是用目标版本的资产重新发布一个新版本。
- 任务启动时固定人格版本，执行期间人格怎么变都不影响这次任务。
- Persona Anchor 由首个发布确立、后续沿用，红线被删会被漂移检查发现。

## 环境要求

Rust 1.82+、Node.js 20+（开发实测 25.7）、npm 10+。

## 构建与测试

```bash
# Rust：全工作区测试
cargo test --workspace

# Rust：静态检查
cargo clippy --workspace --all-targets

# 文档契约校验（--cross 启用跨文档检查）
python3 tools/check-docs-consistency.py --cross

# 前端
cd apps/desktop
npm ci
npm run test          # vitest
npm run build         # tsc --noEmit && vite build

# 桌面端
npm run desktop:dev
npm run desktop:build
```

## 本机数据目录

一个应用实例对应一个独立的数据目录，首次启动自动创建 31 张表与首个数字人：

```
~/Library/Application Support/cn.growduai.vpeople/
  data/vpeople.sqlite     实例数据库
  data/assets/…           导入、知识、语音、图像、音视频与作品
  config/                 实例配置
```
