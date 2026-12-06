# CI 流水线结果

- 提交：`c09415b50ae9a6073ebc593308b5f9192b467b50`
- 分支：`main`
- 运行：47646760575（第 1 次尝试）
- 时间：2026-12-06T12:23:28Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success / guard tests = success |
| 静态检查 | success | clippy = success / rustfmt = failure（差异 1114 处，只报告不拦截） |
| 依赖审计 | success | cargo audit = success / npm audit = success |
| 桌面安装包打包（Linux） | success | tauri build = success |
| 桌面安装包打包（Windows） | cancelled | tauri build = success / 桌面壳用例 = cancelled |

## 安装包

- `target/release/bundle/deb/v-people_0.1.0_amd64.deb`
- `target/release/bundle/nsis/v-people_0.1.0_x64-setup.exe`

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
[1m[92m    Finished[0m `dev` profile [unoptimized] target(s) in 22.56s
```

## docs-guard.log
```
  PASS  代码: 判别器要能说出自己是本地、远程还是占位
  PASS  代码: 判别请求带条目正文与来源正文
  PASS  代码: 判别请求只有条目正文与来源正文两个字段
  PASS  代码: 语义核验安排分未启用、跳过与判定三种
  PASS  代码: 导入主流程走语义核验
  PASS  代码: 运行时对外有带语义核验的导入入口
  PASS  代码: L2 只在 L0、L1 都通过后才调模型
  PASS  代码: 运行时真的调了判别器
  PASS  代码: 模型这一趟没成记成没跑成
  PASS  代码: 只把当前条目与它的来源正文发给判别器
  PASS  代码: 供应方性质分得清占位模型
  PASS  代码: 供应方性质分得清本地与远程
  PASS  代码: 应用层实现了语义判别器端口
  PASS  代码: 判别器真的发一次模型请求
  PASS  代码: 判别器只把两段正文拼给模型
  PASS  代码: 模型的三种结论都认得出来
  PASS  代码: L2 的全局开关在应用层读
  PASS  代码: 占位模型不许当核验依据
  PASS  代码: 不能跑的时候记跳过并说明原因
  PASS  代码: 远程模型要两个隐私开关都开
  PASS  契约: 导入 DTO 带这一批的语义核验开关
  PASS  代码: 导入把这一批的选择传下去
  PASS  代码: 文件导入把这一批的选择传下去
  PASS  代码: 壳的状态里挂着语义判别器
  PASS  代码: 壳造了一个模型语义判别器
  PASS  代码: 知识命令挂上了语义判别器
  PASS  代码: 知识命令挂上了能力配置仓储
  PASS  契约: 前端导入请求带语义核验开关
  PASS  代码: 前端把这一批的选择传给后端
  PASS  代码: 导入表单有语义核验勾选项
  PASS  代码: 勾选框的初始状态跟着全局开关走

[84] 仓库不许有残留的合并冲突标记
  PASS  仓库: 没有残留的合并冲突标记

[85] 守卫脚本自己有测试
  PASS  守卫: 测试用例不少于 15 条
  PASS  守卫: 测试里有「test_只有冲突头标记会红」
  PASS  守卫: 测试里有「test_Markdown的setext下划线放行」
  PASS  守卫: 测试里有「test_取接口块只截那一个」
  PASS  守卫: 测试里有「test_本仓跑守卫必须全绿」

[86] 守卫的测试要在 CI 里真的跑起来
  PASS  CI: 跑守卫脚本自己的测试，并把日志 tee 出来
  PASS  CI: 守卫测试的日志被上传
  PASS  文档: docs/ci.md 写着守卫测试这道检查

[87] 按技能/工具反查任务（八段都得在）
  PASS  规范: kernel.md 写了 §7.6 反查任务的口径
  PASS  规范: §7.6 写了两条口径（按技能查、按工具查）
  PASS  规范: §7.6 写明工具的第二个来源是任务步骤
  PASS  规范: §7.6 写明 JSON 列在 Rust 侧解析
  PASS  ui.md: 技能详情里有「用它跑过的任务」
  PASS  ui.md: 工具那一块有「看用过它的任务」
  PASS  ui.md: 旧口径「执行上下文刻意不做这种索引」已经作废
  PASS  代码: TaskRepository 有 list_tasks_by_skill
  PASS  代码: TaskRepository 有 list_tasks_by_tool
  PASS  代码: 存储层有 list_tasks_by_skill
  PASS  代码: 按技能查用的是执行上下文登记
  PASS  代码: 按技能查比的是技能标识
  PASS  代码: 存储层有 list_tasks_by_tool
  PASS  代码: 按工具查比的是工具标识
  PASS  代码: 按工具查还看步骤里有没有真调过
  PASS  代码: 执行上下文那条查询读的是 task_contexts
  PASS  代码: 执行上下文把技能版本与工具版本都读出来
  PASS  代码: 执行上下文那条查询按当前数字人筛
  PASS  代码: 步骤表那条查询真的按工具筛
  PASS  代码: 执行上下文的 JSON 列在 Rust 侧解析
  PASS  代码: commands/task.rs 有 按技能查任务
  PASS  代码: commands/task.rs 有 按工具查任务
  PASS  壳: task.rs 有 list_tasks_by_skill 命令
  PASS  壳: task.rs 有 list_tasks_by_skill_of 可测函数
  PASS  壳: task.rs 有 list_tasks_by_tool 命令
  PASS  壳: task.rs 有 list_tasks_by_tool_of 可测函数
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

OK: 1311 项检查全部通过
```

## guard-tests.log
```
test_注释里的同名串骗不过去 (test_check_docs_consistency.人格版本契约检查.test_注释里的同名串骗不过去)
把真函数改名、在注释里补一句原名，守卫必须照样报红。 ... ok
test_真仓库跑这一组必须绿 (test_check_docs_consistency.人格版本契约检查.test_真仓库跑这一组必须绿) ... ok
test_规范里那句话删了会红 (test_check_docs_consistency.人格版本契约检查.test_规范里那句话删了会红) ... ok
test_资产表唯一键不是逐类的会红 (test_check_docs_consistency.人格版本契约检查.test_资产表唯一键不是逐类的会红) ... ok
test_页签上看不见版本号会红 (test_check_docs_consistency.人格版本契约检查.test_页签上看不见版本号会红) ... ok
test_守卫文件自己不含坏字符 (test_check_docs_consistency.元测试.test_守卫文件自己不含坏字符) ... ok
test_本仓跑守卫必须全绿 (test_check_docs_consistency.元测试.test_本仓跑守卫必须全绿) ... ok
test_这个测试文件自己不含冲突标记 (test_check_docs_consistency.元测试.test_这个测试文件自己不含冲突标记)
测试文件里要造冲突样本，就得保证它自己不会被守卫判红。 ... ok
test_Markdown的setext下划线放行 (test_check_docs_consistency.冲突标记检查.test_Markdown的setext下划线放行)
`标题` 紧挨着 `=======` 是合法的 setext 下划线，不能误伤。 ... ok
test_Markdown里隔了空行的孤立等号会红 (test_check_docs_consistency.冲突标记检查.test_Markdown里隔了空行的孤立等号会红)
setext 下划线必须**紧挨着**标题文字。 ... ok
test_二进制与无关后缀不管 (test_check_docs_consistency.冲突标记检查.test_二进制与无关后缀不管)
扫的是文本文件；`.png` 这种不该被读进来。 ... ok
test_仓库里的每份文档都算 (test_check_docs_consistency.冲突标记检查.test_仓库里的每份文档都算)
不是只查 README——任何文件里的标记都得抓。 ... ok
test_冲突基标记会红 (test_check_docs_consistency.冲突标记检查.test_冲突基标记会红)
diff3 风格的基标记（`|||||||`）也是冲突。 ... ok
test_只有冲突头标记会红 (test_check_docs_consistency.冲突标记检查.test_只有冲突头标记会红)
2026-12-05 的真缺陷：内容全对，标记没删。 ... ok
test_完整冲突块会红 (test_check_docs_consistency.冲突标记检查.test_完整冲突块会红) ... ok
test_干净仓库放行 (test_check_docs_consistency.冲突标记检查.test_干净仓库放行) ... ok
test_非Markdown里的孤立等号会红 (test_check_docs_consistency.冲突标记检查.test_非Markdown里的孤立等号会红) ... ok
test_八段齐全时放行 (test_check_docs_consistency.反查契约检查.test_八段齐全时放行) ... ok
test_前端不调那个命令会红 (test_check_docs_consistency.反查契约检查.test_前端不调那个命令会红)
契约里有键、前端没调——这条命令就没有调用点。 ... ok
test_后端用例被删会红 (test_check_docs_consistency.反查契约检查.test_后端用例被删会红) ... ok
test_命令层少了按工具查会红 (test_check_docs_consistency.反查契约检查.test_命令层少了按工具查会红) ... ok
test_壳没注册会红 (test_check_docs_consistency.反查契约检查.test_壳没注册会红)
命令在、注册没了——前端调了没人接。 ... ok
test_契约里的命令名对不上会红 (test_check_docs_consistency.反查契约检查.test_契约里的命令名对不上会红) ... ok
test_存储层不比技能标识会红 (test_check_docs_consistency.反查契约检查.test_存储层不比技能标识会红)
光把上下文读出来不算反查——得真的比技能标识。 ... ok
test_存储层不看步骤会红 (test_check_docs_consistency.反查契约检查.test_存储层不看步骤会红)
工具的第二个来源没了，「真的调过」就永远查不出来。 ... ok
test_手册没写会红 (test_check_docs_consistency.反查契约检查.test_手册没写会红) ... ok
test_旧口径那句回来会红 (test_check_docs_consistency.反查契约检查.test_旧口径那句回来会红)
口径改了，正文里的旧句子也得跟着改。 ... ok
test_桌面壳的用例清单没跟上会红 (test_check_docs_consistency.反查契约检查.test_桌面壳的用例清单没跟上会红)
契约里加了命令，壳的用例清单没跟上——它会报红。 ... ok
test_界面不渲染命中列表会红 (test_check_docs_consistency.反查契约检查.test_界面不渲染命中列表会红) ... ok
test_端口少了按工具查会红 (test_check_docs_consistency.反查契约检查.test_端口少了按工具查会红) ... ok
test_规范里少了步骤这个来源会红 (test_check_docs_consistency.反查契约检查.test_规范里少了步骤这个来源会红) ... ok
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

----------------------------------------------------------------------
Ran 110 tests in 1.273s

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
[32m✓ built in 2.32s[39m
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 1m 40s
       Built application at: /home/runner/work/v-people/v-people/target/release/v-people-desktop
        Info Patching /home/runner/work/v-people/v-people/target/release/v-people-desktop with bundle type information: deb
    Bundling v-people_0.1.0_amd64.deb (/home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb)
    Finished 1 bundle at:
        /home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb (8.11 MiB)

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
[32m✓ built in 1.75s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 250[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 7[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 5[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m408 passed[39m[22m[90m (408)[39m
[2m   Start at [22m 12:00:14
[2m   Duration [22m 42.61s[2m (transform 1.42s, setup 2.43s, import 4.41s, tests 19.41s, environment 12.21s)[22m

```

## windows-test.log
```
[1m[92m   Compiling[0m windows v0.62.2
[1m[92m   Compiling[0m cipher v0.4.4
[1m[92m   Compiling[0m webview2-com-sys v0.39.1
[1m[92m   Compiling[0m raw-window-handle v0.6.2
[1m[92m   Compiling[0m crossbeam-utils v0.8.23
[1m[92m   Compiling[0m rustls v0.23.46
[1m[92m   Compiling[0m heck v0.5.0
[1m[92m   Compiling[0m rustls-webpki v0.103.17
[1m[92m   Compiling[0m constant_time_eq v0.6.2
[1m[92m   Compiling[0m encoding_rs v0.8.44
[1m[92m   Compiling[0m dpi v0.1.2
[1m[92m   Compiling[0m cookie v0.18.3
[1m[92m   Compiling[0m subtle v2.6.1
[1m[92m   Compiling[0m tinyvec v1.13.3
[1m[92m   Compiling[0m unicode-normalization v0.1.26
[1m[92m   Compiling[0m ureq-proto v0.7.1
[1m[92m   Compiling[0m vswhom v0.1.0
[1m[92m   Compiling[0m block-buffer v0.12.1
[1m[92m   Compiling[0m crypto-common v0.2.2
[1m[92m   Compiling[0m webpki-roots v1.0.12
[1m[92m   Compiling[0m fdeflate v0.3.7
[1m[92m   Compiling[0m miniz_oxide v0.8.9
[1m[92m   Compiling[0m chacha20 v0.10.2
[1m[92m   Compiling[0m rustc_version v0.4.1
[1m[92m   Compiling[0m winreg v0.56.0
[1m[92m   Compiling[0m webview2-com-macros v0.8.1
[1m[92m   Compiling[0m windows-version v0.1.7
[1m[92m   Compiling[0m pin-project-lite v0.2.18
[1m[92m   Compiling[0m utf8-zero v0.8.1
[1m[92m   Compiling[0m const-oid v0.10.3
[1m[92m   Compiling[0m core_detect v1.0.0
[1m[92m   Compiling[0m vcpkg v0.2.15
[1m[92m   Compiling[0m bumpalo v3.20.4
[1m[92m   Compiling[0m pkg-config v0.3.34
[1m[92m   Compiling[0m pom v1.1.0
[1m[92m   Compiling[0m simdutf8 v0.1.5
[1m[92m   Compiling[0m multiversion_no_op v1.0.0
[1m[92m   Compiling[0m unicode-bidi v0.3.18
[1m[92m   Compiling[0m unicode-properties v0.1.5
[1m[92m   Compiling[0m stringprep v0.1.5
[1m[92m   Compiling[0m webview2-com v0.39.1
[1m[92m   Compiling[0m libsqlite3-sys v0.35.0
[1m[92m   Compiling[0m zopfli v0.8.4
[1m[92m   Compiling[0m digest v0.11.3
[1m[92m   Compiling[0m ureq v3.5.2
[1m[92m   Compiling[0m embed-resource v3.0.12
[1m[92m   Compiling[0m rand v0.10.4
[1m[92m   Compiling[0m png v0.18.1
[1m[92m   Compiling[0m crossbeam-channel v0.5.17
[1m[92m   Compiling[0m aes v0.8.4
[1m[92m   Compiling[0m cbc v0.1.2
[1m[92m   Compiling[0m ecb v0.1.2
[1m[92m   Compiling[0m dirs-sys v0.5.0
[1m[92m   Compiling[0m md-5 v0.10.6
[1m[92m   Compiling[0m nom v8.0.0
[1m[92m   Compiling[0m tracing-core v0.1.36
[1m[92m   Compiling[0m weezl v0.1.12
[1m[92m   Compiling[0m rangemap v1.9.0
[1m[92m   Compiling[0m tauri-runtime v2.12.4
[1m[92m   Compiling[0m ttf-parser v0.25.1
[1m[92m   Compiling[0m typed-path v0.13.0
[1m[92m   Compiling[0m byteorder v1.5.0
[1m[92m   Compiling[0m foldhash v0.1.5
[1m[92m   Compiling[0m wry v0.57.4
[1m[92m   Compiling[0m hashbrown v0.15.5
[1m[92m   Compiling[0m lopdf v0.42.0
[1m[92m   Compiling[0m ico v0.6.0
[1m[92m   Compiling[0m zip v9.8.2
[1m[92m   Compiling[0m tracing v0.1.44
[1m[92m   Compiling[0m dirs v7.0.0
[1m[92m   Compiling[0m tauri-winres v0.3.7
[1m[92m   Compiling[0m sha2 v0.11.2
[1m[92m   Compiling[0m type1-encoding-parser v0.1.1
[1m[92m   Compiling[0m adobe-cmap-parser v0.4.1
[1m[92m   Compiling[0m tauri v2.12.7
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-persona-runtime)
[1m[92m   Compiling[0m cargo_toml v1.0.1
[1m[92m   Compiling[0m euclid v0.20.14
[1m[92m   Compiling[0m getrandom v0.3.4
[1m[92m   Compiling[0m cff-parser v0.2.0
[1m[92m   Compiling[0m postscript v0.14.1
[1m[92m   Compiling[0m static_vcruntime v3.0.0
[1m[92m   Compiling[0m unicode-segmentation v1.13.3
[1m[92m   Compiling[0m muda v0.20.0
[1m[92m   Compiling[0m tauri-runtime-wry v2.12.5
[1m[92m   Compiling[0m tao v0.37.3
[1m[92m   Compiling[0m tauri-build v2.7.6
[1m[92m   Compiling[0m pdf-extract v0.12.1
[1m[92m   Compiling[0m tauri-codegen v2.7.6
[1m[92m   Compiling[0m softbuffer v0.4.8
[1m[92m   Compiling[0m hashlink v0.10.0
[1m[92m   Compiling[0m vp-provider v0.1.0 (D:\a\v-people\v-people\crates\vp-provider)
[1m[92m   Compiling[0m keyboard-types v0.8.3
[1m[92m   Compiling[0m roxmltree v0.21.2
[1m[92m   Compiling[0m serialize-to-javascript-impl v0.1.2
[1m[92m   Compiling[0m fallible-streaming-iterator v0.1.9
[1m[92m   Compiling[0m fallible-iterator v0.3.0
[1m[92m   Compiling[0m serialize-to-javascript v0.1.2
[1m[92m   Compiling[0m rusqlite v0.37.0
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-expression-runtime)
[1m[92m   Compiling[0m tauri-macros v2.7.6
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (D:\a\v-people\v-people\apps\desktop\src-tauri)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-governance-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-agent-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-executor-runtime)
[1m[92m   Compiling[0m tokio v1.54.1
[1m[92m   Compiling[0m window-vibrancy v0.8.1
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-memory-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-task-runtime)
[1m[92m   Compiling[0m serde_repr v0.1.21
[1m[92m   Compiling[0m toml_datetime v0.7.5+spec-1.1.0
[1m[92m   Compiling[0m base64 v0.22.1
[1m[92m   Compiling[0m mime v0.3.18
[1m[92m   Compiling[0m winnow v0.7.15
[1m[92m   Compiling[0m http-range v0.1.6
[1m[92m   Compiling[0m toml v0.9.12+spec-1.1.0
[1m[92m   Compiling[0m vp-application v0.1.0 (D:\a\v-people\v-people\crates\vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (D:\a\v-people\v-people\crates\vp-storage)
[1m[92m   Compiling[0m tempfile v3.27.0
```

