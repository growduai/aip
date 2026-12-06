# CI 流水线结果

- 提交：`706d648a313eacc006f237e56f4762f4a0066541`
- 分支：`main`
- 运行：47650214718（第 1 次尝试）
- 时间：2026-12-06T12:38:59Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | cancelled | cargo test = cancelled |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | failure | guard = success / guard tests = failure |
| 静态检查 | success | clippy = success / rustfmt = failure（差异 1127 处，只报告不拦截） |
| 依赖审计 | success | cargo audit = success / npm audit = success |
| 桌面安装包打包（Linux） | cancelled | tauri build = cancelled |
| 桌面安装包打包（Windows） | cancelled | tauri build = cancelled / 桌面壳用例 = skipped |
| 真引擎的跨仓契约 | failure | 拉引擎 = failure / 契约用例 = skipped |

## cargo-audit.log
```
[0m[0m[1m[32m    Fetching[0m advisory database from `https://github.com/RustSec/advisory-db.git`
[0m[0m[1m[32m      Loaded[0m 1617 security advisories (from /home/runner/.cargo/advisory-db)
[0m[0m[1m[32m    Updating[0m crates.io index
[0m[0m[1m[32m    Scanning[0m Cargo.lock for vulnerabilities (530 crate dependencies)
[0m[0m[1m[33mCrate:    [0m chrono
[0m[0m[1m[33mVersion:  [0m 0.4.45
[0m[0m[1m[33mWarning:  [0m unmaintained
[0m[0m[1m[33mTitle:    [0m chrono is unmaintained
[0m[0m[1m[33mDate:     [0m 2026-09-14
[0m[0m[1m[33mID:       [0m RUSTSEC-2026-0543
[0m[0m[1m[33mURL:      [0m https://rustsec.org/advisories/RUSTSEC-2026-0543
[0m[0m[1m[31mSolution: [0m No fixed upgrade is available!

[0m[0m[1m[33mCrate:    [0m proc-macro-error
[0m[0m[1m[33mVersion:  [0m 1.0.4
[0m[0m[1m[33mWarning:  [0m unmaintained
[0m[0m[1m[33mTitle:    [0m proc-macro-error is unmaintained
[0m[0m[1m[33mDate:     [0m 2024-09-01
[0m[0m[1m[33mID:       [0m RUSTSEC-2024-0370
[0m[0m[1m[33mURL:      [0m https://rustsec.org/advisories/RUSTSEC-2024-0370
[0m[0m[1m[31mSolution: [0m No fixed upgrade is available!

[0m[0m[1m[33mCrate:    [0m ttf-parser
[0m[0m[1m[33mVersion:  [0m 0.25.1
[0m[0m[1m[33mWarning:  [0m unmaintained
[0m[0m[1m[33mTitle:    [0m `ttf-parser` is unmaintained
[0m[0m[1m[33mDate:     [0m 2026-06-28
[0m[0m[1m[33mID:       [0m RUSTSEC-2026-0192
[0m[0m[1m[33mURL:      [0m https://rustsec.org/advisories/RUSTSEC-2026-0192
[0m[0m[1m[31mSolution: [0m No fixed upgrade is available!

[0m[0m[1m[33mCrate:    [0m unsafe-libyaml
[0m[0m[1m[33mVersion:  [0m 0.2.11
[0m[0m[1m[33mWarning:  [0m unmaintained
[0m[0m[1m[33mTitle:    [0m unsafe-libyaml is unmaintained
[0m[0m[1m[33mDate:     [0m 2024-03-25
[0m[0m[1m[33mID:       [0m RUSTSEC-2024-0449
[0m[0m[1m[33mURL:      [0m https://rustsec.org/advisories/RUSTSEC-2024-0449
[0m[0m[1m[31mSolution: [0m No fixed upgrade is available!

[0m[0m[1m[33mCrate:    [0m glib
[0m[0m[1m[33mVersion:  [0m 0.18.5
[0m[0m[1m[33mWarning:  [0m unsound
[0m[0m[1m[33mTitle:    [0m Unsoundness in `Iterator` and `DoubleEndedIterator` impls for `glib::VariantStrIter`
[0m[0m[1m[33mDate:     [0m 2024-03-30
[0m[0m[1m[33mID:       [0m RUSTSEC-2024-0429
[0m[0m[1m[33mURL:      [0m https://rustsec.org/advisories/RUSTSEC-2024-0429
[0m[0m[1m[31mSolution: [0m Upgrade to >=0.20.0 (patched)

[0m[0m[1m[33mCrate:    [0m pin-project-lite
[0m[0m[1m[33mVersion:  [0m 0.2.18
[0m[0m[1m[33mWarning:  [0m yanked

[0m[0m[1m[33mCrate:    [0m sha2
[0m[0m[1m[33mVersion:  [0m 0.11.2
[0m[0m[1m[33mWarning:  [0m yanked

[0m[0m[1m[33mwarning:[0m 7 allowed warnings found
```

## clippy.log
```
[1m[92m    Updating[0m crates.io index
[1m[92m    Checking[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m    Checking[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m    Checking[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Checking[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m    Checking[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m    Checking[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m    Checking[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m    Checking[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m    Checking[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m    Checking[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m    Checking[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m    Checking[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m    Checking[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m    Finished[0m `dev` profile [unoptimized] target(s) in 22.90s
```

## docs-guard.log
```
  PASS  壳: 注册了 task::list_tasks_by_skill
  PASS  壳: 注册了 task::list_tasks_by_tool
  PASS  契约: task.json 里 bySkill 指向 list_tasks_by_skill
  PASS  契约: task.json 里 byTool 指向 list_tasks_by_tool
  PASS  前端: services/task.ts 调了 contract.commands.bySkill
  PASS  前端: services/task.ts 调了 contract.commands.byTool
  PASS  界面: 技能详情里渲染了「用它跑过的任务」
  PASS  界面: 技能详情用的是共用的命中列表
  PASS  界面: 设置页的工具区有「看用过它的任务」
  PASS  界面: 设置页真的去查了用过它的任务
  PASS  手册: 用户手册讲了怎么查技能跑过哪些任务
  PASS  手册: 用户手册讲了怎么查工具用过哪些任务
  PASS  用例: 存储层有按技能反查的用例
  PASS  用例: 存储层有按工具反查的用例
  PASS  用例: 应用层有按技能反查的用例
  PASS  用例: 命令层有按技能反查的用例
  PASS  用例: 桌面壳有按技能反查的用例
  PASS  用例: 桌面壳有按工具反查的用例
  PASS  用例: 桌面壳的契约用例认得这两个命令
  PASS  用例: 前端服务有按技能/按工具反查的用例

[92] 目标平台：Windows 与 Linux
  PASS  规范: 交付清单里有「Windows 桌面安装包（NSIS）」这一条
  PASS  规范: 交付清单里有「Linux 桌面安装包（deb）」这一条
  PASS  规范: 交付清单里没有 macOS 那一条
  PASS  规范: 交付清单写明本轮的目标平台是 Windows 与 Linux
  PASS  规范: ui.md 的目标平台写着 Windows 与 Linux
  PASS  规范: ui.md 不再写「macOS 优先」
  PASS  规范: kernel.md §13.7 写着两个平台的安装包
  PASS  README: 写明目标平台是 Windows 与 Linux
  PASS  README: 验收表里有「Windows 桌面安装包（NSIS）」这一行
  PASS  README: 验收表里有「Linux 桌面安装包（deb）」这一行
  PASS  AGENTS.md: 里程碑表里写着目标平台
  PASS  手册: 平台行写着 Windows 与 Linux
  PASS  手册: 数据目录给了 Windows 与 Linux 两条路径
  PASS  手册: 写明两个平台的安装包从哪儿下载
  PASS  手册: 调试手册写着两个平台的打包命令
  PASS  文档: docs/ci.md 写明目标平台
  PASS  文档: docs/ci.md 写明了 Windows 那个打包任务
  PASS  CI: 流水线里有 Windows runner
  PASS  CI: Windows 的打包命令真的写了 nsis
  PASS  CI: Windows 的安装包作为 artifact 上传
  PASS  CI: Windows 没打出来就算失败
  PASS  CI: Linux 的打包命令真的写了 deb

[93] 跨仓契约：对着真引擎核
  PASS  规范: kernel.md 有「跨仓契约」一节
  PASS  规范: §2.12.6 写了「aid的闸门认平台的母稿树」这条用例
  PASS  规范: §2.12.6 写了「aid能把母稿树编成内容单元」这条用例
  PASS  规范: §2.12.6 写了「aim的体检认平台导出的契约」这条用例
  PASS  规范: §2.12.6 写了「aiv能从骨架派生出口播稿」这条用例
  PASS  规范: §2.12.6 写了 VP_AIM_DIR
  PASS  规范: §2.12.6 写了 VP_AID_DIR
  PASS  规范: §2.12.6 写了 VP_AIV_DIR
  PASS  规范: §2.12.6 写了 VP_PYTHON
  PASS  规范: §2.12.6 写了流水线里不许跳过
  PASS  规范: §2.12.6 写了用例住在哪个文件
  PASS  代码: 用例文件里有「aid的闸门认平台的母稿树」这条用例
  PASS  代码: 用例文件里有「aid能把母稿树编成内容单元」这条用例
  PASS  代码: 用例文件里有「aim的体检认平台导出的契约」这条用例
  PASS  代码: 用例文件里有「aiv能从骨架派生出口播稿」这条用例
  PASS  代码: 用例真的调了引擎的 validate-tree.py
  PASS  代码: 用例真的调了引擎的 build-content-units.py
  PASS  代码: 用例真的调了引擎的 doctor.py
  PASS  代码: 用例真的调了引擎的 pyv.cli
  PASS  代码: 用例走的是平台自己的 图文编译通道
  PASS  代码: 用例走的是平台自己的 身份导出器
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 真的调了引擎的 validate-tree.py
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 真的调了引擎的 build-content-units.py
  PASS  代码: crates/vp-application/src/services/creation/identity_export.rs 真的调了引擎的 doctor.py
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 真的调了引擎的 pyv.cli
  PASS  代码: 用例文件里认 VP_AIM_DIR
  PASS  代码: 用例文件里认 VP_AID_DIR
  PASS  代码: 用例文件里认 VP_AIV_DIR
  PASS  代码: 用例文件里认 VP_PYTHON
  PASS  代码: 用例文件里认 VP_ENGINE_CONTRACT
  PASS  代码: 钉住了 aim 的提交号
  PASS  代码: 钉住了 aid 的提交号
  PASS  代码: 钉住了 aiv 的提交号
  PASS  代码: 钉住的正好是三个仓
  PASS  规范: kernel.md §2.12.3 的表里 aim 钉的号与代码一致
  PASS  规范: kernel.md §2.12.3 的表里 aid 钉的号与代码一致
  PASS  规范: kernel.md §2.12.3 的表里 aiv 钉的号与代码一致
  PASS  CI: 流水线里有「真引擎的跨仓契约」这个任务
  PASS  CI: 流水线按钉住的号拉 aim
  PASS  CI: 流水线按钉住的号拉 aid
  PASS  CI: 流水线按钉住的号拉 aiv
  PASS  CI: 流水线里设了 VP_AIM_DIR
  PASS  CI: 流水线里设了 VP_AID_DIR
  PASS  CI: 流水线里设了 VP_AIV_DIR
  PASS  CI: 流水线里契约用例不许跳过
  PASS  CI: 流水线跑的是那条契约用例
  PASS  CI: 流水线用令牌拉私有引擎仓
  PASS  文档: docs/ci.md 写明了真引擎契约这个任务
  PASS  文档: docs/ci.md 写明了令牌这个秘密

[94] 解释器：只有一份解析结果
  PASS  规范: §2.12.1 写明解析结果只有一份
  PASS  规范: §2.12.1 写明第三档按平台（Windows 上从 PATH 里探）
  PASS  规范: §2.12.1 写明没配解释器要报错并指路
  PASS  规范: §2.9.1 写明解释器只有一份解析结果
  PASS  代码: crates/vp-application/src/services/channels/mod.rs 的生产代码里没有再读 VP_PYTHON
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 的生产代码里没有再读 VP_PYTHON
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 的生产代码里没有再读 VP_PYTHON
  PASS  代码: crates/vp-application/src/services/creation/identity_export.rs 的生产代码里没有再读 VP_PYTHON
  PASS  代码: 引擎路径带着解析出来的解释器
  PASS  代码: 缺档（第三档）的候选与探针在通道这一层
  PASS  代码: 缺档候选按平台给
  PASS  代码: 图文编译通道用的是引擎路径里那个解释器
  PASS  代码: 成片通道用的是引擎路径里那个解释器
  PASS  代码: 导出器里没有第二个缺省解释器常量
  PASS  代码: 导出器体检用的是传进来的那个解释器
  PASS  代码: 解析入口把三个仓与解释器一起解析出来
  PASS  代码: 解析走第三档（按平台）且没配解释器要报错
  PASS  代码: 桌面壳用的是解析出来的引擎位置
  PASS  代码: 桌面壳把解释器传给身份导出器
  PASS  手册: 用户手册写明体检与创作跑的是同一个解释器
  PASS  界面: ui.md 写明这里配的解释器就是创作流用的那一个

OK: 1383 项检查全部通过
```

## engine-deps.log
```
Requirement already satisfied: pip in /opt/hostedtoolcache/Python/3.11.18/x64/lib/python3.11/site-packages (26.3)
Collecting pyyaml>=6.0
  Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl.metadata (2.3 kB)
Collecting numpy>=1.26
  Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl.metadata (6.6 kB)
Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl (828 kB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 828.0/828.0 kB 43.1 MB/s  0:00:00
Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl (16.9 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 16.9/16.9 MB 73.7 MB/s  0:00:00
Installing collected packages: pyyaml, numpy

Successfully installed numpy-2.4.6 pyyaml-6.0.4
```

## guard-tests.log
```
test_取接口块只截那一个 (test_check_docs_consistency.截块辅助.test_取接口块只截那一个) ... ok
test_取接口块找不到时返回空 (test_check_docs_consistency.截块辅助.test_取接口块找不到时返回空) ... ok
test_小节正文截取 (test_check_docs_consistency.截块辅助.test_小节正文截取) ... ok
test_摘要返回码 (test_check_docs_consistency.报告计数.test_摘要返回码) ... ok
test_通过与失败分别计数 (test_check_docs_consistency.报告计数.test_通过与失败分别计数) ... ok
test_干净源码放行 (test_check_docs_consistency.替换字符检查.test_干净源码放行) ... ok
test_有替换字符会红 (test_check_docs_consistency.替换字符检查.test_有替换字符会红) ... ok
test_仓储不写明细会红 (test_check_docs_consistency.核验明细落库.test_仓储不写明细会红) ... ok
test_手册不讲没核过会红 (test_check_docs_consistency.核验明细落库.test_手册不讲没核过会红) ... ok
test_界面不显示明细会红 (test_check_docs_consistency.核验明细落库.test_界面不显示明细会红) ... ok
test_界面只读明细却不显示说明会红 (test_check_docs_consistency.核验明细落库.test_界面只读明细却不显示说明会红) ... ok
test_真仓库跑这一组必须绿 (test_check_docs_consistency.核验明细落库.test_真仓库跑这一组必须绿) ... ok
test_裁决不改摘要会红 (test_check_docs_consistency.核验明细落库.test_裁决不改摘要会红) ... ok
test_规范不再说摘要与明细不许矛盾会红 (test_check_docs_consistency.核验明细落库.test_规范不再说摘要与明细不许矛盾会红) ... ok
test_规范不再说没跑过的层没有核验人会红 (test_check_docs_consistency.核验明细落库.test_规范不再说没跑过的层没有核验人会红) ... ok
test_规范里那张表名删了会红 (test_check_docs_consistency.核验明细落库.test_规范里那张表名删了会红) ... ok
test_记录里没有核验人会红 (test_check_docs_consistency.核验明细落库.test_记录里没有核验人会红) ... ok
test_迁移文件不在了会红 (test_check_docs_consistency.核验明细落库.test_迁移文件不在了会红) ... ok
test_迁移没登记会红 (test_check_docs_consistency.核验明细落库.test_迁移没登记会红) ... ok
test_领域不存明细会红 (test_check_docs_consistency.核验明细落库.test_领域不存明细会红) ... ok
test_README验收表少一行会红 (test_check_docs_consistency.目标平台.test_README验收表少一行会红) ... ok
test_ui_md写回macOS优先会红 (test_check_docs_consistency.目标平台.test_ui_md写回macOS优先会红) ... ok
test_产物没上传会红 (test_check_docs_consistency.目标平台.test_产物没上传会红) ... ok
test_口径一致时必须绿 (test_check_docs_consistency.目标平台.test_口径一致时必须绿) ... ok
test_手册的平台行漏掉Linux会红 (test_check_docs_consistency.目标平台.test_手册的平台行漏掉Linux会红) ... ok
test_手册的数据目录缺Linux路径会红 (test_check_docs_consistency.目标平台.test_手册的数据目录缺Linux路径会红) ... ok
test_打包命令只有deb会红 (test_check_docs_consistency.目标平台.test_打包命令只有deb会红) ... ok
test_没打出来也算成功会红 (test_check_docs_consistency.目标平台.test_没打出来也算成功会红) ... ok
test_流水线没有Windows_runner会红 (test_check_docs_consistency.目标平台.test_流水线没有Windows_runner会红) ... ok
test_清单少一个平台会红 (test_check_docs_consistency.目标平台.test_清单少一个平台会红) ... FAIL
test_清单里留着macOS那条会红 (test_check_docs_consistency.目标平台.test_清单里留着macOS那条会红) ... ok
test_README_不讲稿子看得见会红 (test_check_docs_consistency.稿子看得见.test_README_不讲稿子看得见会红) ... ok
test_回复不按_Markdown_渲染会红 (test_check_docs_consistency.稿子看得见.test_回复不按_Markdown_渲染会红) ... ok
test_工坊的产出不按_Markdown_渲染会红 (test_check_docs_consistency.稿子看得见.test_工坊的产出不按_Markdown_渲染会红) ... ok
test_手册不讲产出按_Markdown_排会红 (test_check_docs_consistency.稿子看得见.test_手册不讲产出按_Markdown_排会红) ... ok
test_手册不讲按_Markdown_排会红 (test_check_docs_consistency.稿子看得见.test_手册不讲按_Markdown_排会红) ... ok
test_抽屉不再说正文要看得见会红 (test_check_docs_consistency.稿子看得见.test_抽屉不再说正文要看得见会红) ... ok
test_抽屉不按_Markdown_渲染正文会红 (test_check_docs_consistency.稿子看得见.test_抽屉不按_Markdown_渲染正文会红) ... ok
test_抽屉对_JSON_也按_Markdown_排会红 (test_check_docs_consistency.稿子看得见.test_抽屉对_JSON_也按_Markdown_排会红) ... ok
test_注释里的同名串骗不过去 (test_check_docs_consistency.稿子看得见.test_注释里的同名串骗不过去)
把真调用改成别的、在注释里补一句原名，守卫必须照样报红。 ... ok
test_用户的话也按_Markdown_渲染会红 (test_check_docs_consistency.稿子看得见.test_用户的话也按_Markdown_渲染会红) ... ok
test_登记产物时不记类型会红 (test_check_docs_consistency.稿子看得见.test_登记产物时不记类型会红) ... ok
test_真仓库跑这一组必须绿 (test_check_docs_consistency.稿子看得见.test_真仓库跑这一组必须绿) ... ok
test_规范不再说_HTML_只是文字会红 (test_check_docs_consistency.稿子看得见.test_规范不再说_HTML_只是文字会红) ... ok
test_规范不再说产出按_Markdown_显示会红 (test_check_docs_consistency.稿子看得见.test_规范不再说产出按_Markdown_显示会红) ... ok
test_规范不再说只对_Markdown_摊会红 (test_check_docs_consistency.稿子看得见.test_规范不再说只对_Markdown_摊会红) ... ok
test_规范里那句话删了会红 (test_check_docs_consistency.稿子看得见.test_规范里那句话删了会红) ... ok
test_存储层的表数断言过期会红 (test_check_docs_consistency.表数断言.test_存储层的表数断言过期会红) ... ok
test_桌面壳的表数断言过期会红 (test_check_docs_consistency.表数断言.test_桌面壳的表数断言过期会红) ... ok
test_表数对得上时必须绿 (test_check_docs_consistency.表数断言.test_表数对得上时必须绿) ... ok
test_候选表不分平台会红 (test_check_docs_consistency.解释器只有一份.test_候选表不分平台会红) ... ok
test_口径一致时必须绿 (test_check_docs_consistency.解释器只有一份.test_口径一致时必须绿) ... ok
test_图文通道自己找解释器会红 (test_check_docs_consistency.解释器只有一份.test_图文通道自己找解释器会红) ... ok
test_壳不传解释器会红 (test_check_docs_consistency.解释器只有一份.test_壳不传解释器会红) ... ok
test_导出器体检不用传进来的解释器会红 (test_check_docs_consistency.解释器只有一份.test_导出器体检不用传进来的解释器会红) ... ok
test_导出器自己再读一次环境变量会红 (test_check_docs_consistency.解释器只有一份.test_导出器自己再读一次环境变量会红) ... ok
test_导出器里多一份缺省会红 (test_check_docs_consistency.解释器只有一份.test_导出器里多一份缺省会红)
**两个缺省就是两处读法**：体检与创作会跑不同的解释器。 ... ok
test_引擎路径不带解释器会红 (test_check_docs_consistency.解释器只有一份.test_引擎路径不带解释器会红) ... ok
test_成片通道自己找解释器会红 (test_check_docs_consistency.解释器只有一份.test_成片通道自己找解释器会红) ... ok
test_手册不说同一个解释器会红 (test_check_docs_consistency.解释器只有一份.test_手册不说同一个解释器会红) ... ok
test_执行器那节不说只有一份会红 (test_check_docs_consistency.解释器只有一份.test_执行器那节不说只有一份会红) ... ok
test_界面不说同一个解释器会红 (test_check_docs_consistency.解释器只有一份.test_界面不说同一个解释器会红) ... ok
test_缺档探针没了会红 (test_check_docs_consistency.解释器只有一份.test_缺档探针没了会红) ... ok
test_规范里不说只有一份会红 (test_check_docs_consistency.解释器只有一份.test_规范里不说只有一份会红) ... ok
test_规范里不说没配要指路会红 (test_check_docs_consistency.解释器只有一份.test_规范里不说没配要指路会红) ... ok
test_规范里不说第三档按平台会红 (test_check_docs_consistency.解释器只有一份.test_规范里不说第三档按平台会红) ... ok
test_解析不走第三档会红 (test_check_docs_consistency.解释器只有一份.test_解析不走第三档会红) ... ok
test_解析入口只解析三个仓会红 (test_check_docs_consistency.解释器只有一份.test_解析入口只解析三个仓会红) ... ok
test_通道自己再读一次环境变量会红 (test_check_docs_consistency.解释器只有一份.test_通道自己再读一次环境变量会红)
**这正是原来的毛病**：创作流自己再读一遍 `VP_PYTHON`。 ... ok
test_不读L2开关会红 (test_check_docs_consistency.语义核验路径.test_不读L2开关会红) ... ok
test_判别请求多带了别的东西会红 (test_check_docs_consistency.语义核验路径.test_判别请求多带了别的东西会红) ... ok
test_勾选框不跟全局开关会红 (test_check_docs_consistency.语义核验路径.test_勾选框不跟全局开关会红) ... ok
test_占位模型不当核验依据会红 (test_check_docs_consistency.语义核验路径.test_占位模型不当核验依据会红) ... ok
test_去掉L0L1那道闸会红 (test_check_docs_consistency.语义核验路径.test_去掉L0L1那道闸会红) ... ok
test_命令DTO少字段会红 (test_check_docs_consistency.语义核验路径.test_命令DTO少字段会红) ... ok
test_壳不挂判别器会红 (test_check_docs_consistency.语义核验路径.test_壳不挂判别器会红) ... ok
test_壳不挂配置仓储会红 (test_check_docs_consistency.语义核验路径.test_壳不挂配置仓储会红) ... ok
test_少读一个隐私开关会红 (test_check_docs_consistency.语义核验路径.test_少读一个隐私开关会红) ... ok
test_界面不把选择传给后端会红 (test_check_docs_consistency.语义核验路径.test_界面不把选择传给后端会红) ... ok
test_界面没有勾选项会红 (test_check_docs_consistency.语义核验路径.test_界面没有勾选项会红) ... ok
test_真仓库跑这一组必须绿 (test_check_docs_consistency.语义核验路径.test_真仓库跑这一组必须绿) ... ok
test_规范不再说L2怎么跑会红 (test_check_docs_consistency.语义核验路径.test_规范不再说L2怎么跑会红) ... ok
test_规范不再说模型没跑成不算通过会红 (test_check_docs_consistency.语义核验路径.test_规范不再说模型没跑成不算通过会红) ... ok
test_规范不再说跳过与未启用是两回事会红 (test_check_docs_consistency.语义核验路径.test_规范不再说跳过与未启用是两回事会红) ... ok
test_运行时不调判别器会红 (test_check_docs_consistency.语义核验路径.test_运行时不调判别器会红) ... ok
test_运行时只在注释里写调判别器会红 (test_check_docs_consistency.语义核验路径.test_运行时只在注释里写调判别器会红)
注释里写一句「以前在这儿调过」骗不过判据。 ... ok
test_领域没有判别器端口会红 (test_check_docs_consistency.语义核验路径.test_领域没有判别器端口会红) ... ok
test_口径一致时必须绿 (test_check_docs_consistency.跨仓契约.test_口径一致时必须绿) ... ok
test_少钉一个仓会红 (test_check_docs_consistency.跨仓契约.test_少钉一个仓会红) ... ok
test_流水线拉的号与代码不一致会红 (test_check_docs_consistency.跨仓契约.test_流水线拉的号与代码不一致会红) ... ok
test_流水线里允许跳过会红 (test_check_docs_consistency.跨仓契约.test_流水线里允许跳过会红) ... ok
test_流水线里少设一个变量会红 (test_check_docs_consistency.跨仓契约.test_流水线里少设一个变量会红) ... ok
test_流水线里没有这个任务会红 (test_check_docs_consistency.跨仓契约.test_流水线里没有这个任务会红) ... ok
test_用例不调真引擎会红 (test_check_docs_consistency.跨仓契约.test_用例不调真引擎会红)
拿替身冒充真引擎——缝断了也不会红。 ... ok
test_用例文件里少一条用例会红 (test_check_docs_consistency.跨仓契约.test_用例文件里少一条用例会红) ... ok
test_规范里少写一条用例会红 (test_check_docs_consistency.跨仓契约.test_规范里少写一条用例会红) ... ok
test_规范里没写不许跳过会红 (test_check_docs_consistency.跨仓契约.test_规范里没写不许跳过会红) ... ok
test_规范里没有跨仓契约这一节会红 (test_check_docs_consistency.跨仓契约.test_规范里没有跨仓契约这一节会红) ... ok
test_规范里的号与代码不一致会红 (test_check_docs_consistency.跨仓契约.test_规范里的号与代码不一致会红) ... ok
test_说明文档不写这个任务会红 (test_check_docs_consistency.跨仓契约.test_说明文档不写这个任务会红) ... ok

======================================================================
FAIL: test_清单少一个平台会红 (test_check_docs_consistency.目标平台.test_清单少一个平台会红)
----------------------------------------------------------------------
Traceback (most recent call last):
  File "/home/runner/work/v-people/v-people/tools/test_check_docs_consistency.py", line 1551, in test_清单少一个平台会红
    self.改(
  File "/home/runner/work/v-people/v-people/tools/test_check_docs_consistency.py", line 1530, in 改
    self.assertIn(旧, 内容, f"注入点不在 {相对} 里——测试跟文档脱节了")
AssertionError: '- [ ] Windows 桌面安装包（NSIS）\n' not found in '# v-people 单机应用总体架构设计 V1.2\n\n> **产品名称：** v-people  \n> **产品形态：** 单机桌面应用（Single-user Desktop Application）  \n> **核心部署模型：** 一个应用实例对应一个 v-people  \n> **数据策略：** 默认全部持久化在本机，SQLite + 本地文件系统  \n> **文档版本：** V1.2  \n> **状态：** 产品与架构约束基线\n\n---\n\n## 0. 文档定位\n\n本文档规定 **产品边界与技术基线**：产品是什么、跑在哪、数据存在哪、首发交付什么。\n\n它**不**定义领域语义——人格模型、运行时职责、状态机、数据表字段以 `kernel.md` 为准；界面与交互以 `ui.md` 为准。\n\n| 文档 | 地位 |\n|---|---|\n| `docs/design-alignment-v1.0.md` | 裁定记录（改了什么、为什么） |\n| `kernel.md` | **领域模型与运行时的事实来源** |\n| `ui.md` | **界面与交互的事实来源** |\n| 本文（V1.2） | **产品边界与技术基线的约束来源** |\n| `v-people-architecture-v1.0.md` | 历史设计参考，部分章节已作废 |\n\n冲突时按 `kernel.md` > `ui.md` > 本文 的顺序消解；本文与二者冲突时，以二者为准并回写本文。\n\n**本次 V1.2 修订要点：** 一级导航由 10 页收敛为 8 页；核心表由 24 张扩充为 36 张；实施阶段与 `kernel.md` §13 对齐；明确本文档不承担领域定义职责。\n\n**目标平台的修订：** 首发平台由 macOS 改为 **Windows 与 Linux**（见 §13）。\nmacOS 的安装包要签名与公证，证书放不进仓库；Windows 与 Linux 的安装包\n不签名也能装，把交付压在那条路上等于把交付押在本轮做不了的事上。\n\n---\n\n## 1. 产品定义\n\nv-people 是一个可在个人电脑独立安装和运行的数字人应用。用户通过桌面界面创建、使用和培养一个数字人。每个应用实例只承载一个 v-people，拥有独立的人格、知识、记忆、技能配置、声音/视觉资产、任务记录和生成产物。\n\n**一个实例 = 一个 v-people = 一份本地数据目录。**\n\n本产品不是 SaaS 平台，不要求中心服务器、账号系统、远程数据库、微服务集群或多租户管理。多个数字人通过安装多个实例或创建多个独立数据目录实现隔离。\n\n### 1.1 产品目标\n\n用户能够：\n\n1. 定义数字人的身份、语气、立场和审美。\n2. 与数字人持续对话，并保留经筛选的长期记忆。\n3. 导入文档、网页资料和本地文件，建立可检索的知识库。\n4. 使用技能完成研究、写作、口播脚本、语音和视频等任务。\n5. 将生成结果保存到本地，并追溯人格版本、知识来源和模型信息。\n6. 对产物进行编辑和评价，让系统提出人格、知识或技能改进建议。\n7. 审核、发布、回滚人格版本。\n8. 备份、恢复和迁移整个 v-people。\n\n### 1.2 非目标\n\nV1 不建设：\n\n- SaaS 多租户平台和中心化用户管理。\n- 分布式微服务和 Kubernetes 部署。\n- 自研通用大模型、TTS、图像或视频基础模型。\n- 无审批地自动修改身份、核心立场、安全边界。\n- 默认将所有聊天内容自动写入长期记忆。\n- 默认把用户的本地资料上传到云端。\n\n### 1.3 本文档范围内的边界裁定\n\n| 事项 | 裁定 | 依据 |\n|---|---|---|\n| 多租户 / 平台化 | **不建设** | §1、§1.2 |\n| 多数字人继承与分化 | **不建设** | 单实例模型，见 §5.2 |\n| HTTP / REST 接口面 | **不建设**，仅 Tauri Command / Event | `kernel.md` §9 |\n| 直播的实时音视频架构 | **V1 不承诺**，仅保留 Studio 入口 | `docs/design-alignment-v1.0.md` G-03 |\n| Content IR | **P5 引入**，P0–P4 单模态先行 | `kernel.md` §2.10 |\n\n---\n\n## 2. 核心产品交付物\n\n最终交付应是一个可安装、可启动、可操作、可升级、可备份的桌面软件，而不是一组脚本或只有架构图的技术方案。\n\n| 交付物 | 具体内容 | 验收方式 |\n|---|---|---|\n| 桌面安装包 | Windows（NSIS `.exe`）与 Linux（`.deb`）安装包；macOS 不在本轮范围 | 安装、启动、卸载正常 |\n| v-people 桌面应用 | 聊天、人格、知识、技能、产物、成长和设置界面 | 可独立完成核心工作流 |\n| 本地运行核心 | Persona Runtime、Agent Runtime、Skill Engine、任务调度 | 断网时基础管理和本地数据访问可用 |\n| SQLite 数据库 | 结构化数据、版本、任务、事件、元数据 | 数据库可迁移、可备份、可恢复 |\n| 本地资产目录 | 文档、图片、音频、视频、模型缓存和产物 | 文件可定位、可导出 |\n| AI Provider 适配器 | LLM、Embedding、ASR、TTS、图像/视频服务适配 | 可配置、可替换、可诊断 |\n| 初始技能包 | 对话、资料整理、技术研究、文章写作等 | 每个技能有输入输出和测试 |\n| 默认人格模板 | 可直接创建首个 v-people 的模板 | 创建后可编辑和发布 |\n| 导入/导出与备份 | 完整数据包、恢复和迁移工具 | 在另一台机器恢复成功 |\n| 用户文档 | 安装、配置、使用、隐私、备份、故障排查（`docs/user-guide.md`） | 用户可独立完成操作 |\n| 测试与发布材料 | 自动化测试、版本说明、校验和 | 发布包可验证 |\n\n---\n\n## 3. 产品信息架构与界面\n\n桌面应用采用左侧主导航、中央工作区、右侧上下文面板的布局。界面细节以 `ui.md` 为准，本节只规定信息架构边界。\n\n### 3.1 一级导航（8 页）\n\n其中 1 个主界面 + 1 个会话视图 + 6 个详情页。\n\n| 页面 | 主要功能 |\n|---|---|\n| 主界面 Main | 枢纽：派活、提问、批提案；左栏技能与历史，右栏详情面板 |\n| 对话 Chat | 与 v-people 对话、连续会话、引用知识 |\n| 人格 Persona | 身份、语气、立场、审美、示例、版本管理 |\n| 知识 Knowledge | 导入、分类、检索、来源核验、知识状态 |\n| 记忆 Memory | 经历、偏好、方法记忆；查看、确认、修订和删除 |\n| 创作工坊 Studio | 文章、脚本、语音、图像、视频任务；我的作品 |\n| 进化 Evolution | 反馈、修改差异、变更提案、评测、发布和回滚 |\n| 设置 Settings | 模型供应商、本地路径、隐私、技能、备份、日志和更新 |\n\n**技能与作品不设独立页面：**\n\n| 能力 | 落点 |\n|---|---|\n| 技能 Skills | 创作工坊能力卡片 + 设置页「技能管理」分组 |\n| 作品 Artifacts | 创作工坊「我的作品」区块 + 顶栏全局作品抽屉 |\n\n### 3.2 核心页面说明\n\n**主界面：** 显示当前 v-people 名称、人格版本、知识库规模、最近活动和任务状态；左栏是「它会什么」（技能）与「历史」，右栏是详情面板（只读快照 + 去编辑）。\n\n**人格页：** 人格四项资产（身份 `identity` / 语气 `tone` / 立场 `stance` / 审美与能力偏好 `taste`）分开编辑，每项独立版本化。编辑中的草稿不直接影响正在运行的已发布版本。用户可以比较版本差异、运行评测并发布。\n\n**知识页：** 支持文件拖入、目录导入、元数据查看、全文检索、来源定位、重复检测和知识状态管理。\n\n**对话页：** 支持普通聊天、基于知识库回答、将对话内容提议为记忆、查看回答引用来源。\n\n**创作页：** 以任务形式生成文章、脚本、音频或视频。长任务显示进度、日志、取消和重试入口。\n\n**成长页：** 展示人工编辑 diff、用户评价、自动判据和候选变更。所有长期人格变更先形成提案。\n\n---\n\n## 4. 单机总体架构\n\n### 4.1 架构图\n\n```mermaid\nflowchart TB\n    UI["Desktop UI<br/>Chat / Persona / Knowledge / Studio"]\n    APP["Application Core<br/>本地应用服务"]\n    AGENT["Agent Runtime"]\n    PERSONA["Persona Runtime"]\n    KNOW["Knowledge & Memory"]\n    SKILL["Skill Engine"]\n    CONTENT["Content IR / Content Engine<br/>P5 引入"]\n    MEDIA["Multimodal Engine"]\n    EVOLVE["Evolution & Evaluation"]\n    POLICY["Local Governance / Permission"]\n    DB[("SQLite Database")]\n    FS[("Local File System")]\n    MODEL["Provider Adapters"]\n    CLOUD["Optional Cloud AI APIs"]\n    LOCAL["Optional Local Models"]\n\n    UI --> APP\n    APP --> AGENT\n    APP --> PERSONA\n    APP --> KNOW\n    APP --> EVOLVE\n    AGENT --> SKILL\n    SKILL --> CONTENT\n    CONTENT --> MEDIA\n    PERSONA --> POLICY\n    AGENT --> POLICY\n    SKILL --> POLICY\n    MEDIA --> POLICY\n    PERSONA --> DB\n    KNOW --> DB\n    AGENT --> DB\n    SKILL --> DB\n    EVOLVE --> DB\n    APP --> FS\n    KNOW --> FS\n    MEDIA --> FS\n    MODEL --> CLOUD\n    MODEL --> LOCAL\n    AGENT --> MODEL\n    MEDIA --> MODEL\n```\n\n### 4.2 部署原则\n\n- UI、应用核心和数据服务运行在用户本机。\n- 初期采用模块化单体，不拆分微服务。\n- 长时间任务由本机后台 Worker 执行。\n- SQLite 是结构化数据的主存储。\n- 本地文件系统是大文件和二进制资产的主存储。\n- 外部模型 API 是可选能力，不是数据主存储。\n- 不需要互联网时，应用仍可查看、编辑和管理已有数据；AI 推理是否可用取决于配置了本地模型还是远程 Provider。\n\n### 4.3 推荐技术基线\n\n| 层 | 推荐方案 | 说明 |\n|---|---|---|\n| Desktop Shell | Tauri 2 | 桌面窗口、安装包和系统集成 |\n| UI | React + TypeScript | 管理界面、编辑器和任务视图 |\n| Application Core | Rust | 本地业务服务、文件操作、任务控制 |\n| Database | SQLite | 单机结构化持久化 |\n| SQLite Access | SQLx 或 rusqlite（二选一） | 统一迁移和事务访问 |\n| Full-text Search | SQLite FTS5 | 文档和知识全文检索 |\n| Vector Search | 初期可选 | 先评估数据规模；避免把向量扩展设为启动硬依赖 |\n| Asset Storage | 本地文件系统 | 文档、图片、音视频、产物 |\n| Background Jobs | 本机任务队列 | SQLite 持久化任务状态 + Worker |\n| AI Integration | Provider Adapter | 对接远程 API 或本地模型服务 |\n| Observability | 本地结构化日志 | 日志轮转、任务 Trace 和错误报告 |\n\n技术选型允许在详细设计阶段调整，但不能改变单机、本地持久化和单实例隔离这三个产品约束。\n\n---\n\n## 5. 实例与本地数据目录\n\n### 5.1 实例模型\n\n每个 v-people 实例有独立的 `instance_id` 和数据根目录。数据库中只有一个主要 `person_id`，即该实例对应的数字人。\n\n```text\nv-people-instance/\n├── app/                         # 应用程序（可由安装器管理）\n├── data/\n│   ├── vpeople.sqlite           # SQLite 主数据库\n│   ├── vpeople.sqlite-wal       # SQLite WAL（运行时文件）\n│   ├── vpeople.sqlite-shm       # SQLite SHM（运行时文件）\n│   ├── works/                   # 作品根：母稿树、身份契约、期节目录\n│   ├── assets/\n│   │   ├── imports/             # 导入原始资料\n│   │   ├── knowledge/           # 解析后的知识文件\n│   │   ├── voices/              # 声音配置和授权资料\n│   │   ├── visuals/             # 视觉身份资产\n│   │   ├── images/\n│   │   ├── audio/\n│   │   ├── video/\n│   │   └── artifacts/           # 最终产物\n│   ├── models/                  # 可选本地模型或模型缓存\n│   ├── logs/\n│   ├── backups/\n│   └── temp/\n└── config/\n    ├── app.toml\n    └── providers.toml\n```\n\n实际安装时，程序文件和用户数据应分开。卸载应用默认不删除用户数据，删除数据必须由用户明确确认。\n\n### 5.2 多实例\n\n多数字人不通过一个数据库里的多租户表实现，而是使用不同数据目录：\n\n```text\n~/VPeople/\n├── growdu/\n│   └── data/vpeople.sqlite\n├── researcher/\n│   └── data/vpeople.sqlite\n└── creator/\n    └── data/vpeople.sqlite\n```\n\n每个目录可由一个独立应用进程打开。应用应使用实例锁，防止同一数据目录被多个进程以不安全方式同时操作。\n\n---\n\n## 6. SQLite 数据设计\n\n### 6.1 数据库原则\n\n1. SQLite 是本实例唯一的结构化数据主库。\n2. 大型二进制文件不直接存入 SQLite，数据库保存路径、哈希、大小和元数据。\n3. 启用外键约束。\n4. 使用 WAL 模式改善本机读写并发；定期 checkpoint。\n5. 使用 schema migration 管理升级。\n6. 任务、反馈、审计和版本记录需要持久化。\n7. 备份时使用 SQLite Backup API 或一致性快照流程，不能只在数据库运行时随意复制主 `.sqlite` 文件而忽略 WAL。\n\n### 6.2 核心表（36 张）\n\n字段级定义以 `kernel.md` §6.1 为准，本节只规定表清单。\n\n| 组 | 表 |\n|---|---|\n| **A. 实例和人格** | `app_meta` `v_people` `persona_assets` `persona_releases` `persona_release_items` |\n| **B. 知识** | `knowledge_items` `knowledge_chunks` `knowledge_sources` `knowledge_snapshots` `knowledge_indexes` `verification_layer_records` |\n| **C. 记忆** | `memory_items` `memory_events` `memory_snapshots` `memory_sources` |\n| **D. 任务与表达** | `tasks` `task_steps` `task_contexts` `conversations` `messages` `artifacts` `provenance` |\n| **E. 治理和反馈** | `feedback_events` `change_proposals` `evaluations` `releases` `audit_events` |\n| **F. 能力和配置** | `provider_configs` `model_profiles` `skills` `skill_versions` `capability_configs` `tools` `tool_versions` `user_tools` `executor_approvals` |\n\n### 6.3 核心表关系\n\n```mermaid\nerDiagram\n    V_PEOPLE ||--o{ PERSONA_ASSETS : owns\n    V_PEOPLE ||--o{ PERSONA_RELEASES : has\n    PERSONA_RELEASES ||--o{ PERSONA_RELEASE_ITEMS : contains\n    V_PEOPLE ||--o{ KNOWLEDGE_ITEMS : owns\n    KNOWLEDGE_ITEMS ||--o{ KNOWLEDGE_CHUNKS : splits\n    KNOWLEDGE_ITEMS ||--o{ KNOWLEDGE_SOURCES : cites\n    KNOWLEDGE_SNAPSHOTS ||--o{ KNOWLEDGE_ITEMS : references\n    V_PEOPLE ||--o{ MEMORY_ITEMS : owns\n    MEMORY_ITEMS ||--o{ MEMORY_EVENTS : changes\n    V_PEOPLE ||--o{ TASKS : executes\n    TASKS ||--o{ TASK_STEPS : contains\n    TASKS ||--|| TASK_CONTEXTS : uses\n    TASKS ||--o{ ARTIFACTS : produces\n    ARTIFACTS ||--|| PROVENANCE : traces\n    ARTIFACTS ||--o{ FEEDBACK_EVENTS : receives\n    FEEDBACK_EVENTS }o--o{ CHANGE_PROPOSALS : supports\n    CHANGE_PROPOSALS ||--o{ EVALUATIONS : tested_by\n    SKILLS ||--o{ SKILL_VERSIONS : versions\n```\n\n### 6.4 文件引用规范\n\n数据库中的文件引用使用相对于数据根目录的受控路径，例如：\n\n```text\nassets/artifacts/2026/11/article-001.md\nassets/audio/2026/11/narration-001.wav\nassets/video/2026/11/video-001.mp4\n```\n\n避免在数据库中写入不可迁移的绝对路径。导入时计算 SHA-256，便于去重、完整性校验和备份核验。\n\n---\n\n## 7. 本地 AI 能力与隐私边界\n\n“数据保存在本地”与“模型在本地运行”是两个不同概念，必须在产品中明确区分。\n\n### 7.1 两种运行模式\n\n| 模式 | 数据存储 | 推理位置 | 网络要求 |\n|---|---|---|---|\n| 本地模型模式 | 本地 | 本机模型 | 可离线运行，取决于模型和硬件 |\n| 云端 Provider 模式 | 本地 | 外部服务 | 需要网络，任务上下文会按调用范围发送给服务商 |\n\n### 7.2 产品必须提供的隐私控制\n\n- Provider 连接状态和数据发送说明。\n- 允许发送的上下文范围。\n- 是否允许发送导入文档片段。\n- 是否允许发送历史对话和长期记忆。\n- API Key 使用系统凭据存储，不以明文写入普通配置文件。\n- 一键断开远程 Provider。\n- 本地文件访问范围可配置。\n- 任务完成后保留哪些临时文件可配置。\n\n默认策略：不因“学习”而自动上传整个本地知识库；远程模型只接收完成当前任务所需的最小上下文。\n\n---\n\n## 8. 核心运行流程\n\n### 8.1 用户对话\n\n```mermaid\nsequenceDiagram\n    actor User as 用户\n    participant UI as Desktop UI\n    participant Core as Local Core\n    participant P as Persona Runtime\n    participant K as Knowledge / Memory\n    participant A as Agent Runtime\n    participant M as Model Provider\n    participant DB as SQLite\n\n    User->>UI: 输入消息\n    UI->>Core: 创建对话任务\n    Core->>DB: 保存用户消息和任务\n    Core->>P: 加载当前 Persona Release\n    P-->>Core: 人格运行上下文\n    Core->>K: 检索相关知识和记忆\n    K-->>Core: 相关内容及来源\n    Core->>A: 组装任务上下文\n    A->>M: 请求推理\n    M-->>A: 返回回答\n    A->>Core: 输出与引用\n    Core->>DB: 保存回答、模型信息和溯源\n    Core-->>UI: 展示回答\n    UI-->>User: 完成\n```\n\n### 8.2 人格成长\n\n```mermaid\nflowchart TD\n    A["用户编辑产物 / 评价结果"] --> B["写入 Feedback Event"]\n    B --> C["分类：事实、语气、立场、审美、技能"]\n    C --> D["形成候选改进"]\n    D --> E["生成 Change Proposal"]\n    E --> F["对比评测集"]\n    F --> G{"是否通过"}\n    G -->|否| H["保留记录，不发布"]\n    G -->|是| I{"是否属于低风险自动发布范围"}\n    I -->|是| J["按策略自动发布"]\n    I -->|否| K["等待用户审批"]\n    K -->|批准| J\n    K -->|拒绝| H\n    J --> L["新 Persona Release"]\n    L --> M["可监控、可回滚"]\n```\n\n---\n\n## 9. 本地任务执行与恢复\n\n所有可能超过几秒的工作都应作为持久化任务运行，例如资料导入、长文研究、音频合成和视频生成。\n\n任务记录至少包含：\n\n- task_id、task_type、status。\n- 输入参数和输入文件引用。\n- 当前步骤和进度。\n- 使用的 Persona Release、Knowledge Snapshot 和 Skill Version。\n- Provider 请求 ID 和错误信息。\n- 输出 Artifact ID。\n- 创建、开始、结束时间。\n- 重试次数和取消状态。\n\n**任务状态枚举以 `kernel.md` §2.6.1 的 12 个状态为准**，UI 标签以 `ui.md` §3.4 为准，三者必须一致。\n\n应用关闭或系统重启后，启动时扫描未完成任务：\n\n- 可安全恢复的任务进入恢复队列。\n- 不可恢复的外部生成任务标记为 `interrupted` / `failed`，允许用户重试。\n- 对有外部副作用的步骤必须使用幂等键，避免重复发布或重复执行。\n\n---\n\n## 10. 备份、恢复和升级\n\n### 10.1 备份\n\n提供 UI 一键备份，备份包至少包括：\n\n```text\nvpeople-backup.zip\n├── manifest.json\n├── database/vpeople.sqlite\n├── assets/\n├── config/\n└── checksums.sha256\n```\n\n备份时使用 SQLite 一致性备份机制，并对资产文件生成校验和。\n\n### 10.2 恢复\n\n恢复流程：\n\n1. 校验备份包格式和校验和。\n2. 检查应用与数据库 schema 兼容性。\n3. 将数据恢复到新的数据目录。\n4. 执行必要的数据库迁移。\n5. 检查文件引用完整性。\n6. 加载数字人并显示恢复结果。\n\n### 10.3 升级\n\n- 应用程序版本与数据库 schema 版本独立管理。\n- 升级前自动创建数据库备份。\n- 迁移脚本必须可重复测试。\n- 迁移失败时保留原数据库并提供恢复路径。\n- 不允许应用升级静默删除用户数据。\n\n---\n\n## 11. 安全与可靠性\n\n- 本地数据目录默认仅当前操作系统用户可访问。\n- API Key 使用系统 Keychain / Credential Manager 等安全凭据设施。\n- SQLite 启用外键约束和合理事务边界。\n- 文件写入采用临时文件 + 原子重命名。\n- 关键操作写入审计事件。\n- 删除知识、记忆和产物提供明确确认。\n- 对导入文档、网页内容和模型输出均视为不可信数据。\n- Skill 工具权限默认最小化；文件访问限制在授权目录。\n- 外部发布、删除等有副作用的动作必须二次确认。\n- 日志避免记录 API Key、完整私人文档和不必要的对话内容。\n\n---\n\n## 12. 分阶段实施与验收\n\n阶段定义与验收标准以 `kernel.md` §13 为准，本节给出单机应用视角的落地重点。\n\n### P0：领域模型与骨架\n\n**交付：** Persona Contract 四资产、Persona Release、Knowledge / Memory / Task 数据模型、Task Context Snapshot；Cargo workspace、SQLite schema（31 表）与 migration、本地数据目录、Tauri 窗口与 8 页路由骨架。\n\n验收：\n\n- 能安装、启动和退出。\n- 首次启动创建一个 v-people。\n- 数据库和数据目录自动初始化。\n- 重启后数据仍在。\n- 能完整定义一个数字人，并保存其人格版本和任务执行上下文。\n\n### P1：人格管理\n\n**交付：** Persona Runtime、Persona 编辑器、四类人格资产、版本比较、发布和回滚、Persona Anchor。\n\n验收：\n\n- 可编辑身份、语气、立场、审美与能力偏好。\n- 草稿不影响当前发布版本。\n- 可发布新版本并恢复旧版本。\n- 不同任务可指定人格版本，且执行期间版本不变。\n\n### P2：对话与知识\n\n**交付：** Chat、文档导入、全文检索、来源引用、知识七态生命周期、分层核验（L0 确定性 / L1 结构 / L2 语义（可选，默认关闭）/ L3 人工复核）、记忆管理与人工确认。\n\n验收：\n\n- 可以导入本地文档并检索。\n- 回答能够显示引用来源。\n- 知识条目显示核验状态与逐层核验记录；未启用语义核验时置信度显示为「未核验」而非数字。\n- 待人工复核队列可用，裁决结果写入核验记录。\n- 用户可以确认或拒绝候选长期记忆。\n- 数字人能够明确区分知识与记忆。\n\n### P3：Agent 与 Skill\n\n**交付：** 任务管理、12 态状态机、技能注册、文章和研究技能、任务恢复、Artifact 与 Provenance、Text 模态适配器。\n\n验收：\n\n- 可以创建和执行异步任务。\n- 可以查看步骤、错误和产物。\n- 应用重启后任务状态可恢复。\n- 产物可追溯模型、人格、知识、Skill 和模板版本。\n\n### P4：反馈与人格成长\n\n**交付：** 编辑 diff、反馈事件与九类分类、变更提案、八评测集与发布门禁、审批、发布和回滚、漂移检查。\n\n验收：\n\n- 人工修改能够形成反馈事件。\n- 系统能生成带证据的提案。\n- 高风险变更必须人工批准。\n- 可比较新旧版本评测结果。\n\n### P5：多模态表达\n\n**交付：** Expression Runtime 全模态适配、Text / TTS / Image / Video Adapter、Content IR、声音与视觉身份资产。\n\n内容中间层的结构见 `kernel.md` §2.10，声音与视觉身份资产的字段与授权规则见 `kernel.md` §2.11。两者都是文件，都不新增表。\n\n验收：\n\n- 多模态产物关联同一人格版本、知识快照和 Content IR。\n- 可追溯模型、模板和声音/视觉资产版本。\n- 生成文件保存在本地资产目录。\n- 身份资产授权过期、超范围或未获准该模态时，一律不出活。\n\n### P6：产品化\n\n**交付：** 备份恢复、升级、设置、诊断、安装包签名、首次启动向导与用户文档。\n\n验收：\n\n- 可以完整备份并恢复到另一台机器。\n- 应用升级不破坏用户数据。\n- 用户可以查看和管理所有本地数据。\n\n---\n\n## 13. V1.0 最终交付清单\n\nV1.0 是否完成，以以下实际软件产物为准：\n\n- [x] Windows 桌面安装包（NSIS）\n- [x] Linux 桌面安装包（deb）\n- [x] v-people 桌面应用源代码和可构建工程\n- [x] 首次启动向导和单实例初始化\n- [x] SQLite schema 与 migration\n- [x] 本地文件资产管理模块\n- [x] Persona 编辑、版本发布和回滚\n- [x] Chat 与本地会话历史\n- [x] 文档导入、知识检索和来源展示\n- [x] 长期记忆查看、确认、修订和删除\n- [x] Agent Runtime 与至少两个可用 Skill\n- [x] 任务列表、进度、取消、重试和恢复\n- [x] Artifact 管理和 Provenance\n- [x] Feedback Event 与 Change Proposal\n- [x] 基础评测和人工审批\n- [x] Provider 配置和隐私控制\n- [x] 完整备份、恢复和迁移\n- [x] 自动化测试、安装说明和用户手册（`docs/user-guide.md`）\n\n> **本轮的目标平台是 Windows 与 Linux。** 首发平台原先定的是 macOS，\n> 现在改掉——理由是 macOS 的安装包要签名与公证，证书放不进仓库，\n> 而 Windows 与 Linux 的安装包**不签名也能装**（只是用户会看到系统告警）。\n> 把交付压在「要证书才能出包」的那条路上，等于把交付押在一件本轮做不了的事上。\n>\n> 因此清单里有两条：Windows 桌面安装包（NSIS）与 Linux 桌面安装包（deb）。\n> 两条都由 CI 打出来（`.github/workflows/ci.yml` 的两个打包任务：\n> `release` 与 `release-windows`），打包配置在\n> `apps/desktop/src-tauri/tauri.conf.json` 的 bundle targets，\n> 打包与签名的说明在 `docs/ui-debugging-guide.md` §3.3。\n>\n> **清单项按证据勾**：Linux 的 `.deb` 每次流水线都真打出来，勾上了；\n> Windows 的 NSIS 包**也打出来过了**：流水线运行 `47648772192`\n> （提交 `e7451f9`）在 `windows-latest` 上真的打出了\n> `target/release/bundle/nsis/v-people_0.1.0_x64-setup.exe`，\n> 那个 job 还在 Windows 上把桌面壳的用例跑了一遍（success）——\n> 「任务写好了」不算证据，**产物与那一轮绿**才算。\n>\n> **签名仍然是欠着的**：Windows 的 Authenticode 签名同样要证书，\n> 仓库里放不了——所以清单里认的是「打出安装包」，不是「打出已签名的安装包」。\n> 其余 16 项已逐项核验，验收方式与证据见 README 的「V1.0 交付清单验收」。\n>\n> **流水线里还有一道「真引擎的跨仓契约」**（不在上面那份清单里）：\n> 平台与 aim / aid / aiv 三个仓之间是文件与 CLI 的缝，仓里的假通道与假引擎仓\n> 证明不了缝还对得上——引擎挪了入口、改了退出码，假的一律照旧绿。\n> 那道任务按**钉住的提交号**拉三个真仓跑一遍（`kernel.md` §2.12.6），\n> 引擎变了本仓就红。清单里不列它，是因为它核的是**缝**，\n> 不是用户拿到的产物。\n>\n> macOS 不在本轮范围：打包配置对它照样成立（bundle targets 是 `all`），\n> 但流水线里没有 macOS runner，也就没有产物可交。将来要上，\n> 补一个 `macos-latest` 的打包任务，并把签名与公证的说明补齐。\n\n---\n\n## 14. 最终产品定义\n\n**v-people 是一个本地优先、独立运行、一个实例对应一个数字人的桌面应用。**\n\n它以 SQLite 管理人格、知识、记忆、任务、反馈和版本，以本地文件系统管理文档和多媒体资产，以可替换的 AI Provider 提供推理与生成能力。\n\n产品真正的核心交付不是“能生成一个数字人视频”，而是：\n\n> 用户拥有一个长期运行在自己电脑上的数字人。它有稳定的人格、有自己的知识和记忆，能够完成工作，能够说话和创作，并且能够在用户监督下持续成长。所有核心资产都由用户本地保存、管理、备份和迁移。\n' : 注入点不在 v-people-single-machine-architecture-v1.2.md 里——测试跟文档脱节了

----------------------------------------------------------------------
Ran 142 tests in 1.964s

FAILED (failures=1)
```

## rust-test.log
```
running 9 tests
test 不是音色的供应方不算音色 ... ok
test 停用的音色供应方不算配了 ... ok
test 没有生效人格就不许起创作 ... ok
test 体检前先把身份契约导出来 ... ok
test 没配音色时体检要说出缺哪一项 ... ok
test 空的任务标识不许重跑 ... ok
test 设置页配的音色密钥引用要认 ... ok
test 空的创作请求当场被拒 ... ok
test 起了创作就有任务行 ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s

[1m[92m     Running[0m tests/diagnostics_commands.rs (target/debug/build/v-people-desktop/c8f72a99ba2018cd/out/diagnostics_commands-c8f72a99ba2018cd)

running 3 tests
test 日志能列出来 ... ok
test 有待应用的迁移时启动会先自动备份 ... ok
test 诊断报告说清实例现状 ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s

[1m[92m     Running[0m tests/empowerment_loop.rs (target/debug/build/v-people-desktop/da85444e6b0fd51b/out/empowerment_loop-da85444e6b0fd51b)

running 2 tests
test 沉淀的技能默认停用_不抢正常对话 ... ok
test 做完一件事能沉淀成技能并被选中 ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s

[1m[92m     Running[0m tests/execution_options.rs (target/debug/build/v-people-desktop/a373b3253628031a/out/execution_options-a373b3253628031a)

running 6 tests
test 选了别家供应方的模型档案会被拒 ... ok
test 选了不存在的人格版本跑不起来 ... ok
test 选了模型档案就按档案跑 ... ok
test 选了知识范围就只检索该分类 ... ok
test 选了记忆范围就只带该类型的记忆 ... ok
test 选项会跟着任务落库 ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s

[1m[92m     Running[0m tests/governance_commands.rs (target/debug/build/v-people-desktop/a179b96524bbc389/out/governance_commands-a179b96524bbc389)

running 17 tests
test 从反馈生成提案后提案列表里能看到 ... ok
test 任务做完能提出技能提案并发布成技能版本 ... ok
test 回滚会发布新版本并记下已回滚 ... ok
test 审批并发布后有发布记录且新版本生效 ... ok
test 审计事件记着每一步 ... ok
test 对回复的反馈会指回那条回复 ... ok
test 找不到的回复不能提反馈 ... ok
test 按分类筛选反馈 ... ok
test 按状态筛提案 ... ok
test 提交评测后能看到门禁结论 ... ok
test 新建提案能指定改哪一项 ... ok
test 核心立场只增不减时漂移是关注档 ... ok
test 概览给出通过率与漂移档位 ... ok
test 没批准的提案发不出去 ... ok
test 纠正分类后归属跟着变 ... ok
test 漂移检查在只改语气时是正常 ... ok
test 记录反馈能列出来并带上分类 ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.63s

[1m[92m     Running[0m tests/help_commands.rs (target/debug/build/v-people-desktop/c966968b29a5c82f/out/help_commands-c966968b29a5c82f)

running 5 tests
test 手册标题取自正文首行 ... ok
test 手册覆盖安装到限制的七节 ... ok
test 资源目录里有手册就读资源目录那份 ... ok
test 手册正文就是仓库里那一份 ... ok
test 资源目录里没有手册就用内嵌那份 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/home_commands.rs (target/debug/build/v-people-desktop/cc45d1936e609e11/out/home_commands-cc45d1936e609e11)

running 3 tests
test 成长评分是门禁通过率并带着趋势 ... ok
test 最近活动带着类别与时间 ... ok
test 首页能读出数字人与关键数据 ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s

[1m[92m     Running[0m tests/instance_info.rs (target/debug/build/v-people-desktop/37395e2f69246e1f/out/instance_info-37395e2f69246e1f)

running 5 tests
test 命令名与前端调用一致 ... ok
test 序列化字段名与前端契约一致 ... ok
test 初始化后的实例能读出信息 ... ok
test 显示名经由仓储接口实时读取 ... ok
test 重复初始化不重复创建数字人 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s

[1m[92m     Running[0m tests/instance_lock.rs (target/debug/build/v-people-desktop/b08b532d5dfc00b4/out/instance_lock-b08b532d5dfc00b4)

running 3 tests
test 同一个数据目录开不了第二个实例 ... ok
test 实例退出后同一个目录能再开 ... ok
test 锁冲突时要能说出是哪个目录 ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s

[1m[92m     Running[0m tests/knowledge_commands.rs (target/debug/build/v-people-desktop/b0bc3c404ad40968/out/knowledge_commands-b0bc3c404ad40968)

running 13 tests
test 从文件导入后可以检索到内容 ... ok
test 从文件导入后原始文件落到资产目录且来源指向它 ... ok
test 删除不存在的条目会报错 ... ok
test 删除条目后列表与检索都为空 ... ok
test 导入后可以检索到并带来源 ... ok
test 导入后条目生效并出现在列表里 ... ok
test 文件内容不是合法base64会报错 ... ok
test 待复核条目可以人工裁决 ... ok
test 文件导入遇到图片会报错 ... ok
test 文件导入遇到未知扩展名会报错 ... ok
test 空内容导入会报错 ... ok
test 裁决不通过则条目驳回 ... ok
```

## rustfmt.log
```
     assert_eq!(读到.method, "GET");
     assert_eq!(读到.url, "https://example.com/api");
Diff in /home/runner/work/v-people/v-people/crates/vp-storage/tests/user_tool_repository.rs:67:
     工具.url = "https://example.com/v2".to_string();
     仓储.save_user_tool(&工具).expect("改一次");
 
-    let 读到 = 仓储.load_user_tool("my.api").expect("读取").expect("工具在");
+    let 读到 = 仓储
+        .load_user_tool("my.api")
+        .expect("读取")
+        .expect("工具在");
     assert_eq!(读到.method, "POST");
     assert_eq!(读到.url, "https://example.com/v2");
-    assert_eq!(仓储.list_user_tools().expect("列表").len(), 1, "不该多出一行");
+    assert_eq!(
+        仓储.list_user_tools().expect("列表").len(),
+        1,
+        "不该多出一行"
+    );
 }
 
 #[test]
Diff in /home/runner/work/v-people/v-people/crates/vp-storage/tests/user_tool_repository.rs:98:
     SqliteToolRepository::new(&conn)
         .save_tool(&Tool::new("my.api", "我的接口", "说明", r#"["execute"]"#).expect("造工具"))
         .expect("写工具");
-    仓储.save_user_tool(&用户工具("my.api", "GET")).expect("保存");
+    仓储
+        .save_user_tool(&用户工具("my.api", "GET"))
+        .expect("保存");
 
     仓储.delete_user_tool("my.api").expect("删除");
 
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/src/lifecycle.rs:47:
     /// 把任务推进到下一个状态并落库。
     ///
     /// 非法转移会被拒绝，任务状态保持原样，也不会落库。
-    pub fn advance(
-        &self,
-        task: &mut Task,
-        next: TaskStatus,
-    ) -> Result<(), TaskRuntimeError> {
+    pub fn advance(&self, task: &mut Task, next: TaskStatus) -> Result<(), TaskRuntimeError> {
         task.transition_to(next)?;
         self.repo.save_task(task)?;
         Ok(())
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/src/recovery.rs:17:
     Finished,
 
     /// 从第几步继续执行。
-    Resume {
-        task_id: String,
-        next_step: i64,
-    },
+    Resume { task_id: String, next_step: i64 },
 
     /// 重试某一步。
     Retry {
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/common/mod.rs:9:
 use std::collections::BTreeMap;
 
 use vp_domain::ports::{RepositoryError, TaskRepository};
-use vp_domain::task::{Task, TaskContextSnapshot, TaskStatus, TaskStep, 任务命中};
+use vp_domain::task::{任务命中, Task, TaskContextSnapshot, TaskStatus, TaskStep};
 
 /// 内存任务仓储。
 pub struct 假任务仓储 {
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_lifecycle.rs:147:
     let mut step = TaskStep::new("t-001", "step-2", 2, "检索知识").expect("步骤参数应当合法");
     step.start().expect("步骤应当可以开始");
     step.complete("命中 3 条").expect("步骤应当可以完成");
-    runtime.save_step(&mut task, &step).expect("保存步骤应当成功");
+    runtime
+        .save_step(&mut task, &step)
+        .expect("保存步骤应当成功");
 
     // 步骤序号要能盖过任务的初始值，否则「没推进」这件事看不出来。
     assert_eq!(task.current_step, 2);
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_lifecycle.rs:170:
     // 步骤的 task_id 与任务不一致时，仍能存下来——
     // 归属由调用方保证，运行时不做额外猜测。
     let step = TaskStep::new("别的任务", "step-0", 0, "检索知识").expect("步骤参数应当合法");
-    runtime.save_step(&mut task, &step).expect("保存步骤应当成功");
+    runtime
+        .save_step(&mut task, &step)
+        .expect("保存步骤应当成功");
     assert_eq!(repo.步骤("别的任务").len(), 1);
 }
 
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/common/mod.rs:9:
 use std::collections::BTreeMap;
 
 use vp_domain::ports::{RepositoryError, TaskRepository};
-use vp_domain::task::{Task, TaskContextSnapshot, TaskStatus, TaskStep, 任务命中};
+use vp_domain::task::{任务命中, Task, TaskContextSnapshot, TaskStatus, TaskStep};
 
 /// 内存任务仓储。
 pub struct 假任务仓储 {
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_recovery.rs:19:
 }
 
 fn 步骤(seq: i64, status: StepStatus, 幂等键: Option<&str>) -> TaskStep {
-    let mut step = TaskStep::new("t-001", format!("step-{seq}"), seq, "检索知识")
-        .expect("步骤参数应当合法");
+    let mut step =
+        TaskStep::new("t-001", format!("step-{seq}"), seq, "检索知识").expect("步骤参数应当合法");
     if let Some(键) = 幂等键 {
         step.set_idempotency_key(键);
     }
Diff in /home/runner/work/v-people/v-people/crates/vp-task-runtime/tests/task_recovery.rs:232:
     repo.save_task(&task).unwrap();
 
     let mut 别人的 = Task::new("v-people-别人", "t-other", "chat").expect("任务参数应当合法");
-    别人的
-        .transition_to(TaskStatus::Validating)
-        .unwrap();
+    别人的.transition_to(TaskStatus::Validating).unwrap();
     别人的.transition_to(TaskStatus::Pending).unwrap();
     别人的.transition_to(TaskStatus::Running).unwrap();
     repo.save_task(&别人的).unwrap();
```

## tauri-build.log
```

> v-people-desktop@0.1.0 desktop:build
> tauri build --ci --bundles deb

        Info Looking up installed tauri packages to check mismatched versions...
     Running beforeBuildCommand `npm run build`

> v-people-desktop@0.1.0 build
> tsc --noEmit && vite build

[36mvite v6.4.6 [32mbuilding for production...[36m[39m
transforming...
[32m✓[39m 115 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:742:0:
      742 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-TQAmhMk0.css  [39m[1m[2m 33.37 kB[22m[1m[22m[2m │ gzip:   5.42 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-BeYYaUIb.js   [39m[1m[2m407.18 kB[22m[1m[22m[2m │ gzip: 122.93 kB[22m
[32m✓ built in 2.00s[39m
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
```

## typecheck.log
```

> v-people-desktop@0.1.0 typecheck
> tsc --noEmit

```

## vite-build.log
```

> v-people-desktop@0.1.0 build
> tsc --noEmit && vite build

[36mvite v6.4.6 [32mbuilding for production...[36m[39m
transforming...
[32m✓[39m 115 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:742:0:
      742 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-TQAmhMk0.css  [39m[1m[2m 33.37 kB[22m[1m[22m[2m │ gzip:   5.42 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-BeYYaUIb.js   [39m[1m[2m407.18 kB[22m[1m[22m[2m │ gzip: 122.93 kB[22m
[32m✓ built in 2.12s[39m
```

## vitest.log
```

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 settings 渲染对应页面
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 settings 渲染对应页面
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 settings 渲染对应页面
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m未知路径回落到主界面
[22m[39mAn update to MainPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act
An update to MainPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act
An update to MainPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m主界面不会在其它路径上误命中
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m主界面不会在其它路径上误命中
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m主界面不会在其它路径上误命中
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 299[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 7[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 7[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m408 passed[39m[22m[90m (408)[39m
[2m   Start at [22m 12:36:37
[2m   Duration [22m 48.83s[2m (transform 1.84s, setup 2.77s, import 5.58s, tests 22.91s, environment 12.89s)[22m

```

