# CI 流水线结果

- 提交：`43e98ec6658146ffe1c2567d1fc725b8810e1e90`
- 分支：`main`
- 运行：47536558205（第 1 次尝试）
- 时间：2026-12-05T15:33:50Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success / guard tests = success |
| 静态检查 | success | clippy = success / rustfmt = failure（差异 1074 处，只报告不拦截） |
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
[1m[92m    Finished[0m `dev` profile [unoptimized] target(s) in 14.75s
```

## docs-guard.log
```
  PASS  代码: 没有密钥时那个分支不发认证头
  PASS  代码: 模型列表真的发 GET {基址}/models
  PASS  代码: 对话走 {基址}/chat/completions
  PASS  代码: 端点不通时报错里带着那个地址
  PASS  代码: 模型列表走适配器的那一次请求
  PASS  代码: 状态检查给出连上与连不上两种结论
  PASS  代码: 没配地址就说没配
  PASS  代码: 选用本地模型的档案在应用层建
  PASS  代码: 档案标识的规矩只有一处写
  PASS  代码: 命令层有选用本地模型这一条
  PASS  代码: 壳层有本地供应方的解析口
  PASS  代码: 本地供应方的解析不问密钥
  PASS  代码: 本地供应方的解析认的是那个标识
  PASS  代码: 选供应方时本地优先
  PASS  前端: 本地供应方标识不在前端自己写一份
  PASS  前端: 有 fetchLocalModelEndpoint 的调用
  PASS  前端: 有 saveLocalModelEndpoint 的调用
  PASS  前端: 有 listLocalModels 的调用
  PASS  前端: 有 checkLocalModel 的调用
  PASS  前端: 有 selectLocalModel 的调用
  PASS  前端: 选用本地模型走契约里的命令
  PASS  前端: 生产代码里不写死本地供应方标识
  PASS  契约: settings.json 里有 local_model_get_endpoint
  PASS  契约: settings.json 里有 local_model_save_endpoint
  PASS  契约: settings.json 里有 local_model_list
  PASS  契约: settings.json 里有 local_model_status
  PASS  契约: settings.json 里有 local_model_select
  PASS  代码: 壳层有选用本地模型的薄壳与可测的变体
  PASS  壳: 注册了 settings::local_model_get_endpoint
  PASS  壳: 注册了 settings::local_model_save_endpoint
  PASS  壳: 注册了 settings::local_model_list
  PASS  壳: 注册了 settings::local_model_status
  PASS  壳: 注册了 settings::local_model_select
  PASS  界面: 设置页有「本地模型地址」
  PASS  界面: 设置页有「读模型列表」
  PASS  界面: 设置页有「状态检查」
  PASS  界面: 设置页有「用它」
  PASS  界面: 列表与状态走的是后端的调用
  PASS  界面: 选模型走的是后端那条命令
  PASS  界面: 选模型时界面自己不拼档案
  PASS  规范: ui.md 设置页有「本地模型」这一块
  PASS  规范: ui.md 写明本地模型有「地址」
  PASS  规范: ui.md 写明本地模型有「模型列表」
  PASS  规范: ui.md 写明本地模型有「状态检查」
  PASS  规范: ui.md 写明本地模型有「选用模型」
  PASS  规范: ui.md 写明本地模型没有密钥这一项
  PASS  规范: ui.md 写明发不出去就报错
  PASS  规范: ui.md 写明选模型时档案由后端建
  PASS  用例: openai.rs 有用例钉住「模型列表是真的发请求读出来的」
  PASS  用例: openai.rs 有用例钉住「对话能走通」
  PASS  用例: openai.rs 有用例钉住「本地供应方不要密钥」
  PASS  用例: openai.rs 有用例钉住「端点不通时如实报错不退回mock」
  PASS  用例: openai.rs 有用例钉住「本地供应方标识不与mock撞」
  PASS  用例: local_model.rs 有用例钉住「地址填进去存得下来读得回来」
  PASS  用例: local_model.rs 有用例钉住「模型列表是真的发请求读出来的」
  PASS  用例: local_model.rs 有用例钉住「端点不通时如实报错不静默」
  PASS  用例: local_model.rs 有用例钉住「状态检查说清楚连上了没有」
  PASS  用例: local_model.rs 有用例钉住「连不上时状态检查说不通」
  PASS  用例: local_model.rs 有用例钉住「没配地址就说没配」
  PASS  用例: local_model.rs 有用例钉住「选了模型就存成本地供应方的模型档案」
  PASS  用例: local_model.rs 有用例钉住「没选模型就存不下档案」
  PASS  用例: local_model.rs 有用例钉住「没配地址就选不了模型」
  PASS  用例: provider_selection.rs 有用例钉住「本地供应方启用时优先用本地」
  PASS  用例: provider_selection.rs 有用例钉住「本地供应方不借密钥」
  PASS  用例: provider_selection.rs 有用例钉住「本地供应方没选模型就不启用」
  PASS  用例: provider_selection.rs 有用例钉住「本地供应方停用时不用它」
  PASS  用例: provider_selection.rs 有用例钉住「后选的模型压过先选的」
  PASS  用例: SettingsPage.test.tsx 有用例钉住「本地模型地址能存下去」
  PASS  用例: SettingsPage.test.tsx 有用例钉住「本地供应方不填密钥」
  PASS  用例: SettingsPage.test.tsx 有用例钉住「模型列表是后端读出来的」
  PASS  用例: SettingsPage.test.tsx 有用例钉住「读不到模型清单时如实报错」
  PASS  用例: SettingsPage.test.tsx 有用例钉住「状态检查说清楚连上了没有」
  PASS  用例: SettingsPage.test.tsx 有用例钉住「选了模型就请后端存成本地供应方的模型档案」
  PASS  用例: SettingsPage.test.tsx 有用例钉住「存不下来的档案就说存不下来」

[83] 用户手册与现状收口
  PASS  用户手册: 有「配本机推理服务」这一节
  PASS  用户手册: 「配本机推理服务」写明 /v1
  PASS  用户手册: 「配本机推理服务」写明 读模型列表
  PASS  用户手册: 「配本机推理服务」写明 状态检查
  PASS  用户手册: 「配本机推理服务」写明 没有密钥这一项
  PASS  用户手册: 有「配声音」这一节
  PASS  用户手册: 「配声音」写明 音色标识
  PASS  用户手册: 「配声音」写明 音调
  PASS  用户手册: 「配声音」写明 语速
  PASS  用户手册: 「配声音」写明 情绪
  PASS  用户手册: 「配声音」写明 创作工坊
  PASS  用户手册: 有「设工具配额」这一节
  PASS  用户手册: 「设工具配额」写明 窗口内最多调
  PASS  用户手册: 「设工具配额」写明 窗口（秒）
  PASS  用户手册: 「设工具配额」写明 审计表
  PASS  用户手册: 引擎那一节写明了怎么体检
  PASS  用户手册: 引擎那一节写明了解释器要 3.7 以上
  PASS  README: 不再说配额与超时没做
  PASS  README: 不再说发布执行器整块没做
  PASS  README: 「未实施」里写明还剩 按技能或工具查执行过的任务
  PASS  README: 「未实施」里写明还剩 别的发布渠道
  PASS  README: 「未实施」里写明还剩 四类资产独立保存与独立版本化
  PASS  落地文档: 「发布执行器」的状态按现状改了
  PASS  落地文档: 「工具配额与超时」的状态按现状改了
  PASS  落地文档: 「用户自定义工具」的状态按现状改了
  PASS  落地文档: 「音色 / 语速 / 音调」的状态按现状改了
  PASS  落地文档: 「本地模型链路」的状态按现状改了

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

OK: 1129 项检查全部通过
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
test_取接口块只截那一个 (test_check_docs_consistency.截块辅助.test_取接口块只截那一个) ... ok
test_取接口块找不到时返回空 (test_check_docs_consistency.截块辅助.test_取接口块找不到时返回空) ... ok
test_小节正文截取 (test_check_docs_consistency.截块辅助.test_小节正文截取) ... ok
test_摘要返回码 (test_check_docs_consistency.报告计数.test_摘要返回码) ... ok
test_通过与失败分别计数 (test_check_docs_consistency.报告计数.test_通过与失败分别计数) ... ok
test_干净源码放行 (test_check_docs_consistency.替换字符检查.test_干净源码放行) ... ok
test_有替换字符会红 (test_check_docs_consistency.替换字符检查.test_有替换字符会红) ... ok

----------------------------------------------------------------------
Ran 25 tests in 0.220s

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
test 推进状态会落库 ... ok
test 取消任务会记下取消状态 ... ok
test 暂停任务会记下暂停状态 ... ok
test 运行时错误能透出仓储失败 ... ok
test 非法转移不改变状态也不落库 ... ok
test 重试任务会计上重试次数 ... ok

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
test 找不到当前步骤时退回最后一步 ... ok
test 扫描给出每个任务的恢复决策 ... ok
test 没有步骤时从当前步骤继续 ... ok
test 跳过的步骤之后从下一步继续 ... ok

test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m   Doc-tests[0m v_people_desktop_lib

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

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
+    assert!(错误.contains("备份"), "没有备份也要说清楚：{错误}");
 }
 
Diff in /home/runner/work/v-people/v-people/crates/vp-storage/tests/user_tool_repository.rs:42:
         .save_tool(&Tool::new("my.api", "我的接口", "说明", r#"["execute"]"#).expect("造工具"))
         .expect("写工具");
 
-    仓储.save_user_tool(&用户工具("my.api", "GET")).expect("保存用户工具");
+    仓储
+        .save_user_tool(&用户工具("my.api", "GET"))
+        .expect("保存用户工具");
 
-    let 读到 = 仓储.load_user_tool("my.api").expect("读取").expect("工具在");
+    let 读到 = 仓储
+        .load_user_tool("my.api")
+        .expect("读取")
+        .expect("工具在");
     assert_eq!(读到.tool_id, "my.api");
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
[32m✓[39m 114 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:728:0:
      728 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-D3i4pdo0.css  [39m[1m[2m 32.94 kB[22m[1m[22m[2m │ gzip:   5.32 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-BwFhLf-Y.js   [39m[1m[2m401.82 kB[22m[1m[22m[2m │ gzip: 121.10 kB[22m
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
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 1m 28s
       Built application at: /home/runner/work/v-people/v-people/target/release/v-people-desktop
        Info Patching /home/runner/work/v-people/v-people/target/release/v-people-desktop with bundle type information: deb
    Bundling v-people_0.1.0_amd64.deb (/home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb)
    Finished 1 bundle at:
        /home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb (8.08 MiB)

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
[32m✓[39m 114 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:728:0:
      728 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-D3i4pdo0.css  [39m[1m[2m 32.94 kB[22m[1m[22m[2m │ gzip:   5.32 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-BwFhLf-Y.js   [39m[1m[2m401.82 kB[22m[1m[22m[2m │ gzip: 121.10 kB[22m
[32m✓ built in 2.35s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[33m 357[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 10[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 7[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m381 passed[39m[22m[90m (381)[39m
[2m   Start at [22m 15:31:08
[2m   Duration [22m 57.30s[2m (transform 2.00s, setup 3.57s, import 6.34s, tests 24.90s, environment 16.70s)[22m

```

