# CI 流水线结果

- 提交：`7e1b060cea51d192f809f0461c903e40996ef190`
- 分支：`main`
- 运行：47651224225（第 1 次尝试）
- 时间：2026-12-06T12:50:56Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success / guard tests = success |
| 静态检查 | success | clippy = success / rustfmt = failure（差异 1129 处，只报告不拦截） |
| 依赖审计 | success | cargo audit = success / npm audit = success |
| 桌面安装包打包（Linux） | cancelled | tauri build = success |
| 桌面安装包打包（Windows） | cancelled | tauri build = cancelled / 桌面壳用例 = skipped |
| 真引擎的跨仓契约 | failure | 拉引擎 = failure / 契约用例 = skipped |

## 安装包

- `target/release/bundle/deb/v-people_0.1.0_amd64.deb`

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
[1m[92m    Finished[0m `dev` profile [unoptimized] target(s) in 28.07s
```

## docs-guard.log
```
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
  PASS  规范: §2.12.6 写了「aiv能体检平台派生的口播稿」这条用例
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
  PASS  代码: 用例文件里有「aiv能体检平台派生的口播稿」这条用例
  PASS  代码: 用例真的调了引擎的 validate-tree.py
  PASS  代码: 用例真的调了引擎的 doctor.py
  PASS  代码: 用例走的是平台自己的 图文编译通道
  PASS  代码: 用例走的是平台自己的 身份导出器
  PASS  代码: 用例走的是平台自己的 编译器脚本
  PASS  代码: 用例走的是平台自己的 编译参数
  PASS  代码: 用例走的是平台自己的 aiv流水线
  PASS  代码: 用例走的是平台自己的 派生参数
  PASS  代码: 用例走的是平台自己的 体检参数
  PASS  代码: 用例走的是平台自己的 aiv环境
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 真的调了引擎的 validate-tree.py
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 真的调了引擎的 build-content-units.py
  PASS  代码: crates/vp-application/src/services/creation/identity_export.rs 真的调了引擎的 doctor.py
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 真的调了引擎的 pyv.cli
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 里定义了 pub fn aiv环境
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 里定义了 pub fn aiv流水线
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 里定义了 pub fn 派生参数
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 里定义了 pub fn 体检参数
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 里定义了 pub fn 对齐参数
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 里定义了 pub fn 渲染参数
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 里定义了 pub fn 合成参数
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 里有 aiv 的真实入口
  PASS  代码: 成片通道调的是 派生参数
  PASS  代码: 成片通道调的是 体检参数
  PASS  代码: 成片通道调的是 对齐参数
  PASS  代码: 成片通道调的是 渲染参数
  PASS  代码: 成片通道调的是 合成参数
  PASS  代码: 成片通道调的是 aiv流水线
  PASS  代码: 成片通道调的是 aiv环境
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 里定义了 pub fn 闸门脚本
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 里定义了 pub fn 编译器脚本
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 里定义了 pub fn 校验参数
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 里定义了 pub fn 编译参数
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 里真的有引擎的 validate-tree.py
  PASS  代码: crates/vp-application/src/services/channels/aid.rs 里真的有引擎的 build-content-units.py
  PASS  代码: 图文编译通道调的是 校验参数
  PASS  代码: 图文编译通道调的是 编译参数
  PASS  规范: §2.12.6 写了 aiv流水线
  PASS  规范: §2.12.6 写了 派生参数
  PASS  规范: §2.12.6 写了 体检参数
  PASS  规范: §2.12.6 写了 aiv环境
  PASS  规范: §2.12.6 写了 编译器脚本
  PASS  规范: §2.12.6 写了 编译参数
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

OK: 1418 项检查全部通过
```

## engine-deps.log
```
Requirement already satisfied: pip in /opt/hostedtoolcache/Python/3.11.18/x64/lib/python3.11/site-packages (26.3)
Collecting pyyaml>=6.0
  Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl.metadata (2.3 kB)
Collecting numpy>=1.26
  Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl.metadata (6.6 kB)
Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl (828 kB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 828.0/828.0 kB 114.6 MB/s  0:00:00
Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl (16.9 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 16.9/16.9 MB 342.6 MB/s  0:00:00
Installing collected packages: pyyaml, numpy

Successfully installed numpy-2.4.6 pyyaml-6.0.4
```

## guard-tests.log
```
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
test_清单少一个平台会红 (test_check_docs_consistency.目标平台.test_清单少一个平台会红) ... ok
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
test_aid的参数函数里没有真入口会红 (test_check_docs_consistency.跨仓契约.test_aid的参数函数里没有真入口会红) ... ok
test_代码里少那条人格体检用例会红 (test_check_docs_consistency.跨仓契约.test_代码里少那条人格体检用例会红) ... ok
test_参数函数里不是真入口会红 (test_check_docs_consistency.跨仓契约.test_参数函数里不是真入口会红) ... ok
test_口径一致时必须绿 (test_check_docs_consistency.跨仓契约.test_口径一致时必须绿) ... ok
test_图文编译通道手搓argv会红 (test_check_docs_consistency.跨仓契约.test_图文编译通道手搓argv会红)
定义了参数函数却不用——等于没有，用例核不到通道。 ... ok
test_少钉一个仓会红 (test_check_docs_consistency.跨仓契约.test_少钉一个仓会红) ... ok
test_平台那几处少一个aid参数函数会红 (test_check_docs_consistency.跨仓契约.test_平台那几处少一个aid参数函数会红) ... ok
test_平台那几处少一个参数函数会红 (test_check_docs_consistency.跨仓契约.test_平台那几处少一个参数函数会红)
CLI 形状要有唯一出处——散着拼迟早拼出两套。 ... ok
test_流水线拉的号与代码不一致会红 (test_check_docs_consistency.跨仓契约.test_流水线拉的号与代码不一致会红) ... ok
test_流水线里允许跳过会红 (test_check_docs_consistency.跨仓契约.test_流水线里允许跳过会红) ... ok
test_流水线里少设一个变量会红 (test_check_docs_consistency.跨仓契约.test_流水线里少设一个变量会红) ... ok
test_流水线里没有这个任务会红 (test_check_docs_consistency.跨仓契约.test_流水线里没有这个任务会红) ... ok
test_用例不调真引擎会红 (test_check_docs_consistency.跨仓契约.test_用例不调真引擎会红)
拿替身冒充真引擎——缝断了也不会红。 ... ok
test_用例手搓aid的编译参数会红 (test_check_docs_consistency.跨仓契约.test_用例手搓aid的编译参数会红)
手搓 argv 的话，通道把参数拼错了这个用例照样绿。 ... ok
test_用例手搓aiv的参数会红 (test_check_docs_consistency.跨仓契约.test_用例手搓aiv的参数会红)
手搓 argv 的话，通道把 CLI 形状拼错了用例照样绿。 ... ok
test_用例文件里少一条用例会红 (test_check_docs_consistency.跨仓契约.test_用例文件里少一条用例会红) ... ok
test_用例自己找流水线会红 (test_check_docs_consistency.跨仓契约.test_用例自己找流水线会红) ... ok
test_用例自己拼环境变量会红 (test_check_docs_consistency.跨仓契约.test_用例自己拼环境变量会红)
环境变量少一条，aiv 悄悄读错——缝断在通道里测不出来。 ... ok
test_规范里不说aid的形状会红 (test_check_docs_consistency.跨仓契约.test_规范里不说aid的形状会红) ... ok
test_规范里不说形状只有一处会红 (test_check_docs_consistency.跨仓契约.test_规范里不说形状只有一处会红) ... ok
test_规范里少写一条用例会红 (test_check_docs_consistency.跨仓契约.test_规范里少写一条用例会红) ... ok
test_规范里少写那条人格体检用例会红 (test_check_docs_consistency.跨仓契约.test_规范里少写那条人格体检用例会红) ... ok
test_规范里没写不许跳过会红 (test_check_docs_consistency.跨仓契约.test_规范里没写不许跳过会红) ... ok
test_规范里没有跨仓契约这一节会红 (test_check_docs_consistency.跨仓契约.test_规范里没有跨仓契约这一节会红) ... ok
test_规范里的号与代码不一致会红 (test_check_docs_consistency.跨仓契约.test_规范里的号与代码不一致会红) ... ok
test_说明文档不写这个任务会红 (test_check_docs_consistency.跨仓契约.test_说明文档不写这个任务会红) ... ok
test_通道手搓argv会红 (test_check_docs_consistency.跨仓契约.test_通道手搓argv会红)
定义了参数函数却不用——等于没有，用例核不到通道。 ... ok

----------------------------------------------------------------------
Ran 156 tests in 1.478s

OK
```

## rust-test.log
```

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_lifecycle.rs (target/debug/build/vp-task-runtime/ff74293de0689ab9/out/task_lifecycle-ff74293de0689ab9)

running 9 tests
test 保存步骤会推进当前步骤并落库 ... ok
test 保存步骤要求步骤属于该任务 ... ok
test 创建任务会落库 ... ok
test 取消任务会记下取消状态 ... ok
test 推进状态会落库 ... ok
test 暂停任务会记下暂停状态 ... ok
test 运行时错误能透出仓储失败 ... ok
test 重试任务会计上重试次数 ... ok
test 非法转移不改变状态也不落库 ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_recovery.rs (target/debug/build/vp-task-runtime/a1aae64979798919/out/task_recovery-a1aae64979798919)

running 12 tests
test 失败的步骤要重试 ... ok
test 完成的步骤之后从下一步继续 ... ok
test 已结束的任务不需要恢复 ... ok
test 待执行的步骤从该步继续 ... ok
test 执行中且有幂等键的步骤要重试 ... ok
test 执行中且没有幂等键的步骤要人工处理 ... ok
test 扫描只找可恢复的任务 ... ok
test 扫描只看当前数字人的任务 ... ok
test 扫描给出每个任务的恢复决策 ... ok
test 找不到当前步骤时退回最后一步 ... ok
test 没有步骤时从当前步骤继续 ... ok
test 跳过的步骤之后从下一步继续 ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m v_people_desktop_lib

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_agent_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_application

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_common

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_domain

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_executor_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_expression_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_governance_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_knowledge_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_memory_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_persona_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_provider

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_storage

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m vp_task_runtime

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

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
[32m✓ built in 2.29s[39m
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 1m 32s
       Built application at: /home/runner/work/v-people/v-people/target/release/v-people-desktop
        Info Patching /home/runner/work/v-people/v-people/target/release/v-people-desktop with bundle type information: deb
    Bundling v-people_0.1.0_amd64.deb (/home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb)
    Finished 1 bundle at:
        /home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb (8.12 MiB)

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
[32m✓ built in 1.57s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 223[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m408 passed[39m[22m[90m (408)[39m
[2m   Start at [22m 12:48:15
[2m   Duration [22m 37.96s[2m (transform 1.47s, setup 2.00s, import 4.49s, tests 17.43s, environment 10.13s)[22m

```

