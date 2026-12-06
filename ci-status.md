# CI 流水线结果

- 提交：`54c6536eca3ba16138e8f4d66f98cc7b74eee3a7`
- 分支：`main`
- 运行：47635984154（第 1 次尝试）
- 时间：2026-12-06T10:02:58Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | failure | cargo test = failure |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success / guard tests = success |
| 静态检查 | success | clippy = success / rustfmt = failure（差异 1092 处，只报告不拦截） |
| 依赖审计 | success | cargo audit = success / npm audit = success |
| 桌面安装包打包 | success | tauri build = success |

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
[1m[92m    Finished[0m `dev` profile [unoptimized] target(s) in 34.06s
```

## docs-guard.log
```
  PASS  代码: 前端的人格详情有逐类版本号字段
  PASS  代码: 前端的发布版本带着它引用的各类资产版本
  PASS  代码: 页签上显示每一类资产自己的版本号
  PASS  代码: 「当前人格版本」显示的是生效版本

[89] 稿子按 Markdown 看得见
  PASS  规范: ui.md §4.2.3 写明 Markdown 渲染只对数字人的回复生效
  PASS  规范: ui.md §4.2.3 写明正文里的 HTML 只是文字
  PASS  规范: ui.md §4.6.5 写明创作产出按 Markdown 显示
  PASS  规范: ui.md §5.6 写明文章类产物在抽屉里直接摊开正文
  PASS  规范: ui.md §5.6 写明只有 Markdown 那一类按 Markdown 摊
  PASS  规范: 手册讲明数字人的回复按 Markdown 排
  PASS  规范: 手册讲明创作产出按 Markdown 排
  PASS  README: 讲明稿子看得见——产物按扩展名记类型，回复与正文按 Markdown 摊开
  PASS  代码: 渲染器导出「渲染一段正文」
  PASS  代码: 渲染器不把正文当 HTML 插进去
  PASS  代码: 数字人的回复按 Markdown 渲染
  PASS  代码: 只有数字人的回复走 Markdown 渲染
  PASS  代码: 用户的消息原样摊着
  PASS  代码: 对话页不把回复当 HTML 插进去
  PASS  代码: 作品抽屉把正文按 Markdown 渲染
  PASS  代码: 抽屉只对 Markdown 那一类走 Markdown 渲染
  PASS  代码: 抽屉不把正文当 HTML 插进去
  PASS  代码: 创作工坊的产出按 Markdown 渲染
  PASS  代码: 工坊不把产出当 HTML 插进去
  PASS  代码: 产物类型按扩展名把母稿说成 Markdown
  PASS  代码: 登记产物时把类型记上

[90] 核验逐层明细落库
  PASS  规范: kernel.md §2.7.5 写明逐层明细表 verification_layer_records
  PASS  规范: kernel.md §2.7.5 写明没跑过的层没有核验人
  PASS  规范: kernel.md §2.7.5 写明摘要与明细不许互相矛盾
  PASS  规范: ui.md 写明核验面板显示的是逐层明细
  PASS  规范: ui.md 写明没跑过的层显示「没核过」
  PASS  规范: 手册讲明没跑过的层显示「没核过」
  PASS  规范: 手册讲明逐层有核验人与核验时间
  PASS  迁移: verification_layer_records 有 knowledge_id 列
  PASS  迁移: verification_layer_records 有 layer 列
  PASS  迁移: verification_layer_records 有 outcome 列
  PASS  迁移: verification_layer_records 有 note 列
  PASS  迁移: verification_layer_records 有 verifier 列
  PASS  迁移: verification_layer_records 有 verified_at 列
  PASS  代码: 迁移执行器登记了第 10 号迁移
  PASS  代码: 单层核验记录带核验人
  PASS  代码: 单层核验记录带核验时间
  PASS  代码: 知识条目带逐层明细
  PASS  代码: 核验结果连同明细一起存
  PASS  代码: 人工裁决把摘要一起改掉
  PASS  代码: 仓储把逐层明细写进库
  PASS  代码: 重写明细前先删旧的
  PASS  代码: 知识页读逐层明细
  PASS  代码: 知识页显示每一层的说明
  PASS  代码: 知识页显示每一层的核验时间
  PASS  代码: 知识页把核验人显示成人话
  PASS  契约: 前端条目类型带逐层明细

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

OK: 1245 项检查全部通过
```

## guard-tests.log
```
test_删掉tee会红 (test_check_docs_consistency.CI接线检查.test_删掉tee会红)
命令还在，但不 tee——跑了没留日志，等于没跑。 ... ok
test_删掉上传项会红 (test_check_docs_consistency.CI接线检查.test_删掉上传项会红)
日志跑出来了但没上传——事后没人看得见。 ... ok
test_删掉命令会红 (test_check_docs_consistency.CI接线检查.test_删掉命令会红)
命令删了，注释还留着——全文搜会被注释骗过。 ... ok
test_完整接线放行 (test_check_docs_consistency.CI接线检查.test_完整接线放行) ... ok
test_文档只在警告里提到命令不算 (test_check_docs_consistency.CI接线检查.test_文档只在警告里提到命令不算)
警告里那串命令不能顶替真正的说明。 ... ok
test_文档没写这道检查会红 (test_check_docs_consistency.CI接线检查.test_文档没写这道检查会红)
文档不写，下一个人会以为它不存在。 ... ok
test_仓储端口还是整份契约一个版本号会红 (test_check_docs_consistency.人格版本契约检查.test_仓储端口还是整份契约一个版本号会红) ... ok
test_前端详情少了逐类版本号字段会红 (test_check_docs_consistency.人格版本契约检查.test_前端详情少了逐类版本号字段会红) ... ok
test_存储层取全局最高版本会红 (test_check_docs_consistency.人格版本契约检查.test_存储层取全局最高版本会红) ... ok
test_应用层退回全局单一版本号会红 (test_check_docs_consistency.人格版本契约检查.test_应用层退回全局单一版本号会红) ... ok
test_当前人格版本拿草稿顶替会红 (test_check_docs_consistency.人格版本契约检查.test_当前人格版本拿草稿顶替会红) ... ok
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

----------------------------------------------------------------------
Ran 78 tests in 0.710s

OK
```

## rust-test.log
```
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m    Finished[0m `test` profile [unoptimized] target(s) in 51.24s
[1m[92m     Running[0m unittests src/lib.rs (target/debug/build/v-people-desktop/eb86ef17c16f113b/out/v_people_desktop_lib-eb86ef17c16f113b)

running 9 tests
test credentials::tests::文件不存在不算错误 ... ok
test credentials::tests::权限收紧就不提醒 ... ok
test credentials::tests::权限过宽要提醒 ... ok
test credentials::tests::格式不对要说清是哪个文件 ... ok
test credentials::tests::空的段落也能读 ... ok
test credentials::tests::读出_minimax_的凭据 ... ok
test provider::tests::环境变量形式的引用能解析出来 ... ok
test provider::tests::环境变量没设时解析不出来 ... ok
test provider::tests::钥匙串形式的引用不乱猜 ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m unittests src/main.rs (target/debug/build/v-people-desktop/d64f761b7143df97/out/v_people_desktop-d64f761b7143df97)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/artifact_feedback.rs (target/debug/build/v-people-desktop/8771b00548048bee/out/artifact_feedback-8771b00548048bee)

running 3 tests
test 编辑不存在的产物会报错 ... ok
test 编辑作品不动原产物 ... ok
test 编辑作品会产生一条反馈事件 ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s

[1m[92m     Running[0m tests/backup_commands.rs (target/debug/build/v-people-desktop/dbe79a01cc32a0d1/out/backup_commands-dbe79a01cc32a0d1)

running 5 tests
test 恢复不存在的备份会报错 ... ok
test 备份里带着真实数据 ... ok
test 恢复新版本的备份会被挡住并说清原因 ... ok
test 恢复要重启之后才生效 ... ok
test 能建备份也能列出来 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.35s

[1m[92m     Running[0m tests/chat_commands.rs (target/debug/build/v-people-desktop/19ebe7cb13085bff/out/chat_commands-19ebe7cb13085bff)

running 11 tests
test 契约文件里的命令与注册的命令一一对应 ... ok
test 对不存在的会话发消息会报错 ... ok
test 发一条消息会得到数字人回复并记下两条消息 ... ok
test 对话会建出任务并冻结执行上下文 ... ok
test 对话会检索到相关长期记忆并记进执行上下文 ... ok
test 开一段对话后会话出现在列表里 ... ok
test 引用到的知识会跟着回答一起记下 ... ok
test 提问不相关时不会硬塞记忆 ... ok
test 没有发布人格时发消息会报错 ... ok
test 空消息会被拒绝 ... ok
test 第一条消息会定下会话标题 ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.58s

[1m[92m     Running[0m tests/creation_commands.rs (target/debug/build/v-people-desktop/5f27a567bfade345/out/creation_commands-5f27a567bfade345)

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

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.32s

[1m[92m     Running[0m tests/diagnostics_commands.rs (target/debug/build/v-people-desktop/c8f72a99ba2018cd/out/diagnostics_commands-c8f72a99ba2018cd)

running 3 tests
test 日志能列出来 ... ok
test 有待应用的迁移时启动会先自动备份 ... ok
test 诊断报告说清实例现状 ... FAILED

failures:

---- 诊断报告说清实例现状 stdout ----

thread '诊断报告说清实例现状' (7300) panicked at apps/desktop/src-tauri/tests/diagnostics_commands.rs:19:5:
assertion `left == right` failed: 业务表 35 张
  left: 36
 right: 35
stack backtrace:
   0: __rustc::rust_begin_unwind
   1: core::panicking::panic_fmt
   2: core::panicking::assert_failed_inner
   3: core::panicking::assert_failed::<usize, usize>
   4: diagnostics_commands::诊断报告说清实例现状
   5: diagnostics_commands::诊断报告说清实例现状::{closure#0}
   6: <diagnostics_commands::诊断报告说清实例现状::{closure#0} as core::ops::function::FnOnce<()>>::call_once
note: Some details are omitted, run with `RUST_BACKTRACE=full` for a verbose backtrace.


failures:
    诊断报告说清实例现状

test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.43s

[1m[91merror[0m: test failed, to rerun pass `-p v-people-desktop --test diagnostics_commands`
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
[2mdist/[22m[2massets/[22m[35mindex-Yn4ZX4uT.css  [39m[1m[2m 33.29 kB[22m[1m[22m[2m │ gzip:   5.40 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DMe87DET.js   [39m[1m[2m405.54 kB[22m[1m[22m[2m │ gzip: 122.32 kB[22m
[32m✓ built in 2.21s[39m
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
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 1m 51s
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
[2mdist/[22m[2massets/[22m[35mindex-Yn4ZX4uT.css  [39m[1m[2m 33.29 kB[22m[1m[22m[2m │ gzip:   5.40 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DMe87DET.js   [39m[1m[2m405.54 kB[22m[1m[22m[2m │ gzip: 122.32 kB[22m
[32m✓ built in 2.65s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[33m 343[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 7[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m400 passed[39m[22m[90m (400)[39m
[2m   Start at [22m 09:59:35
[2m   Duration [22m 57.64s[2m (transform 1.98s, setup 3.37s, import 5.98s, tests 26.66s, environment 16.16s)[22m

```

