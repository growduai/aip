# CI 流水线结果

- 提交：`a0f1d7baa7d2091a6a69c39e0a80cb7f9a96d17c`
- 分支：`1/merge`
- 运行：46449637310（第 1 次尝试）
- 时间：2026-11-30T15:26:28Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success |
| 静态检查 | failure | clippy = failure / rustfmt = failure（差异 633 处，只报告不拦截） |
| 依赖审计 | success | cargo audit = success / npm audit = success |
| 桌面安装包打包 | success | tauri build = success |

## 安装包

- `target/release/bundle/deb/v-people_0.1.0_amd64.deb`

## cargo-audit.log
```
[0m[0m[1m[32m    Fetching[0m advisory database from `https://github.com/RustSec/advisory-db.git`
[0m[0m[1m[32m      Loaded[0m 1591 security advisories (from /home/runner/.cargo/advisory-db)
[0m[0m[1m[32m    Updating[0m crates.io index
[0m[0m[1m[32m    Scanning[0m Cargo.lock for vulnerabilities (524 crate dependencies)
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

[0m[0m[1m[33mCrate:    [0m glib
[0m[0m[1m[33mVersion:  [0m 0.18.5
[0m[0m[1m[33mWarning:  [0m unsound
[0m[0m[1m[33mTitle:    [0m Unsoundness in `Iterator` and `DoubleEndedIterator` impls for `glib::VariantStrIter`
[0m[0m[1m[33mDate:     [0m 2024-03-30
[0m[0m[1m[33mID:       [0m RUSTSEC-2024-0429
[0m[0m[1m[33mURL:      [0m https://rustsec.org/advisories/RUSTSEC-2024-0429
[0m[0m[1m[31mSolution: [0m Upgrade to >=0.20.0 (patched)

[0m[0m[1m[33mCrate:    [0m sha2
[0m[0m[1m[33mVersion:  [0m 0.11.2
[0m[0m[1m[33mWarning:  [0m yanked

[0m[0m[1m[33mwarning:[0m 5 allowed warnings found
```

## clippy.log
```
[1m[92m   Compiling[0m markup5ever v0.39.0
[1m[92m   Compiling[0m url v2.5.9
[1m[92m   Compiling[0m servo_arc v0.4.3
[1m[92m   Compiling[0m serde_derive_internals v0.29.1
[1m[92m   Compiling[0m memoffset v0.9.1
[1m[92m   Compiling[0m powerfmt v0.2.1
[1m[92m   Compiling[0m web-time v1.1.0
[1m[92m   Compiling[0m deranged v0.5.9
[1m[92m   Compiling[0m bit-vec v0.8.0
[1m[92m   Compiling[0m schemars v0.8.22
[1m[92m   Compiling[0m fnv v1.0.7
[1m[92m   Compiling[0m hashbrown v0.12.3
[1m[92m   Compiling[0m rustc-hash v2.1.3
[1m[92m   Compiling[0m time v0.3.55
[1m[92m   Compiling[0m cfb v0.14.0
[1m[92m   Compiling[0m bit-set v0.8.0
[1m[92m   Compiling[0m schemars_derive v0.8.22
[1m[92m   Compiling[0m regex v1.13.2
[1m[92m   Compiling[0m html5ever v0.39.0
[1m[92m   Compiling[0m brotli-decompressor v6.4.0
[1m[92m    Checking[0m pango v0.18.3
[1m[92m    Checking[0m gdk-pixbuf v0.18.5
[1m[92m   Compiling[0m jsonptr v0.7.1
[1m[92m    Checking[0m cairo-rs v0.18.5
[1m[92m   Compiling[0m field-offset v0.3.6
[1m[92m   Compiling[0m quick-xml v0.42.0
[1m[92m   Compiling[0m toml_edit v0.19.15
[1m[92m   Compiling[0m cargo-platform v0.1.9
[1m[92m   Compiling[0m same-file v1.0.6
[1m[92m   Compiling[0m tauri-utils v2.10.4
[1m[92m   Compiling[0m foldhash v0.2.0
[1m[92m   Compiling[0m dunce v1.0.5
[1m[92m   Compiling[0m dyn-clone v1.0.20
[1m[92m   Compiling[0m plist v1.10.4
[1m[92m   Compiling[0m dom_query v0.28.0
[1m[92m   Compiling[0m proc-macro-crate v1.3.1
[1m[92m   Compiling[0m walkdir v2.5.1
[1m[92m   Compiling[0m cargo_metadata v0.19.2
[1m[92m    Checking[0m gdk v0.18.2
[1m[92m   Compiling[0m json-patch v4.2.0
[1m[92m   Compiling[0m brotli v9.1.3
[1m[92m   Compiling[0m serde-untagged v0.1.9
[1m[92m   Compiling[0m urlpattern v0.6.0
[1m[92m   Compiling[0m infer v0.22.0
[1m[92m   Compiling[0m serde_with v3.25.0
[1m[92m   Compiling[0m javascriptcore-rs-sys v1.1.1
[1m[92m   Compiling[0m soup3-sys v0.5.0
[1m[92m   Compiling[0m gtk v0.18.2
[1m[92m   Compiling[0m ctor v1.0.14
[1m[92m   Compiling[0m glob v0.3.4
[1m[92m   Compiling[0m gtk3-macros v0.18.2
[1m[92m    Checking[0m atk v0.18.2
[1m[92m   Compiling[0m time-macros v0.2.32
[1m[92m   Compiling[0m webkit2gtk-sys v2.0.2
[1m[92m   Compiling[0m x11 v2.21.0
[1m[92m   Compiling[0m hybrid-array v0.4.15
[1m[92m   Compiling[0m gdkx11-sys v0.18.2
[1m[92m    Checking[0m bitflags v1.3.2
[1m[92m   Compiling[0m crossbeam-utils v0.8.23
[1m[92m   Compiling[0m x11-dl v2.21.0
[1m[92m   Compiling[0m libdbus-sys v0.2.7
[1m[92m    Checking[0m dpi v0.1.2
[1m[92m   Compiling[0m cookie v0.18.3
[1m[92m    Checking[0m javascriptcore-rs v1.1.2
[1m[92m    Checking[0m soup3 v0.5.0
[1m[92m   Compiling[0m block-buffer v0.12.1
[1m[92m   Compiling[0m crypto-common v0.2.2
[1m[92m   Compiling[0m miniz_oxide v0.8.9
[1m[92m   Compiling[0m fdeflate v0.3.7
[1m[92m    Checking[0m option-ext v0.2.0
[1m[92m    Checking[0m raw-window-handle v0.6.2
[1m[92m   Compiling[0m const-oid v0.10.3
[1m[92m   Compiling[0m dirs-sys v0.5.0
[1m[92m   Compiling[0m digest v0.11.3
[1m[92m   Compiling[0m png v0.18.1
[1m[92m    Checking[0m webkit2gtk v2.0.2
[1m[92m    Checking[0m crossbeam-channel v0.5.17
[1m[92m   Compiling[0m embed-resource v3.0.12
[1m[92m   Compiling[0m dlopen2_derive v0.4.3
[1m[92m   Compiling[0m byteorder v1.5.0
[1m[92m   Compiling[0m tauri-runtime v2.12.4
[1m[92m   Compiling[0m wry v0.57.4
[1m[92m   Compiling[0m sha2 v0.11.2
[1m[92m    Checking[0m dlopen2 v0.8.2
[1m[92m   Compiling[0m ico v0.6.0
[1m[92m   Compiling[0m tauri-winres v0.3.7
[1m[92m    Checking[0m dbus v0.9.12
[1m[92m    Checking[0m dirs v7.0.0
[1m[92m    Checking[0m gdkx11 v0.18.2
[1m[92m   Compiling[0m tauri v2.12.7
[1m[92m   Compiling[0m cargo_toml v1.0.1
[1m[92m    Checking[0m gdkwayland-sys v0.18.2
[1m[92m   Compiling[0m muda v0.20.0
[1m[92m   Compiling[0m getrandom v0.3.4
[1m[92m   Compiling[0m static_vcruntime v3.0.0
[1m[92m   Compiling[0m tauri-runtime-wry v2.12.5
[1m[92m    Checking[0m tao v0.37.3
[1m[92m   Compiling[0m tauri-build v2.7.6
[1m[92m   Compiling[0m tauri-codegen v2.7.6
[1m[92m    Checking[0m keyboard-types v0.8.3
[1m[92m   Compiling[0m serialize-to-javascript-impl v0.1.2
[1m[92m    Checking[0m serialize-to-javascript v0.1.2
[1m[92m   Compiling[0m tauri-macros v2.7.6
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m    Checking[0m tokio v1.54.1
[1m[92m   Compiling[0m serde_repr v0.1.21
[1m[92m    Checking[0m mime v0.3.18
[1m[92m    Checking[0m base64 v0.22.1
[1m[91merror[0m[1m: redundant reference in `println!` argument[0m
   [1m[94m--> [0mapps/desktop/src-tauri/examples/vpeople_live.rs:147:21
    [1m[94m|[0m
[1m[94m147[0m [1m[94m|[0m                     &一条.content.chars().take(28).collect::<String>()
    [1m[94m|[0m                     [1m[91m^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^[0m [1m[91mhelp: remove the redundant `&`: `一条.content.chars().take(28).collect::<String>()`[0m
    [1m[94m|[0m
    [1m[94m= [0m[1mhelp[0m: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#useless_borrows_in_formatting
    [1m[94m= [0m[1mnote[0m: `-D clippy::useless-borrows-in-formatting` implied by `-D warnings`
    [1m[94m= [0m[1mhelp[0m: to override `-D warnings` add `#[allow(clippy::useless_borrows_in_formatting)]`

[1m[91merror[0m: could not compile `v-people-desktop` (example "vpeople_live") due to 1 previous error
[1m[33mwarning[0m: build failed, waiting for other jobs to finish...
```

## docs-guard.log
```
  PASS  README: 「任务列表、进度、取消、重试和恢复」标成已完成
  PASS  代码: 「任务列表、进度、取消、重试和恢复」有 task::cancel_task（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「任务列表、进度、取消、重试和恢复」有 task::retry_task（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「任务列表、进度、取消、重试和恢复」有 task::recover_tasks（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「Artifact 管理和 Provenance」标成已完成
  PASS  代码: 「Artifact 管理和 Provenance」有 studio::get_artifact_provenance（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「Artifact 管理和 Provenance」有 studio::list_artifacts（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「Feedback Event 与 Change Proposal」标成已完成
  PASS  代码: 「Feedback Event 与 Change Proposal」有 governance::record_governance_feedback（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「Feedback Event 与 Change Proposal」有 governance::create_governance_proposal（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「基础评测和人工审批」标成已完成
  PASS  代码: 「基础评测和人工审批」有 governance::submit_proposal_evaluation（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「基础评测和人工审批」有 governance::approve_governance_proposal（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「Provider 配置和隐私控制」标成已完成
  PASS  代码: 「Provider 配置和隐私控制」有 settings::save_provider_config（apps/desktop/src-tauri/src/lib.rs）
  PASS  代码: 「Provider 配置和隐私控制」有 settings::set_capability_switch（apps/desktop/src-tauri/src/lib.rs）
  PASS  README: 「完整备份、恢复和迁移」标成已完成
  PASS  代码: 「完整备份、恢复和迁移」有 pub fn stage_restore（crates/vp-storage/src/backup.rs）
  PASS  代码: 「完整备份、恢复和迁移」有 pub fn apply_migrations（crates/vp-storage/src/sqlite/migrate.rs）
  PASS  README: 「自动化测试、安装说明和用户手册」标成已完成
  PASS  代码: 「自动化测试、安装说明和用户手册」有 环境准备（docs/ui-debugging-guide.md）
  PASS  代码: 「自动化测试、安装说明和用户手册」有 "test"（apps/desktop/package.json）

[24] 真实供应方与向量检索（代码里有、文档里写着）
  PASS  README: 写了「MINIMAX_API_KEY」
  PASS  README: 写了「RRF」
  PASS  README: 写了「词袋」
  PASS  手册: 写了嵌入端点怎么接
  PASS  手册: 写了怎么查连通性
  PASS  代码: 有 MiniMax 对话适配器
  PASS  代码: 对话走 Anthropic 形状的 /messages
  PASS  代码: 有 MiniMax 嵌入适配器
  PASS  代码: 有本机确定性嵌入兜底
  PASS  代码: 嵌入请求用 MiniMax 的 texts 形状
  PASS  代码: 嵌入出错时 vectors 为 null 也读得出来
  PASS  代码: 存储层能按向量检索
  PASS  代码: 知识检索走共用的混合检索

[25] 开放平台供应方（两种形状都在、文档说清怎么接）
  PASS  README: 写了「开放平台」
  PASS  README: 写了「OpenAI 形状」
  PASS  README: 写了「MINIMAX_API_SHAPE」
  PASS  手册: 写了开放平台的端点
  PASS  手册: 两种形状的路径都写了
  PASS  代码: 供应方支持两种协议形状
  PASS  代码: 两种形状都实现了
  PASS  代码: OpenAI 形状打 chat/completions
  PASS  代码: 壳按端点选协议形状

[26] 凭据文件（桌面用户配一次就长期用）
  PASS  手册: 写了「credentials.toml」
  PASS  手册: 写了「chmod 600」
  PASS  README: 讲了凭据文件
  PASS  代码: 凭据文件能读出 api_key
  PASS  代码: 凭据文件是 TOML
  PASS  代码: 凭据文件不在实例目录里

[27] 站点与凭据（key 与站点要对上）
  PASS  README: 写了「api.minimaxi.com」
  PASS  README: 写了「api.minimax.io」
  PASS  手册: 写了站点不对时的报错
  PASS  手册: 写了余额不足时的报错
  PASS  手册: 写了活体验证怎么跑
  PASS  代码: 活体验证工具读凭据文件
  PASS  代码: 活体验证与应用走同一条解析路
  PASS  代码: 测试夹具用本地 mock
  PASS  代码: 测试夹具覆盖了选出来的供应方

[28] 备份包格式与恢复校验
  PASS  手册: 写了「checksums.sha256」
  PASS  手册: 写了「manifest.json」
  PASS  手册: 写了备份包的结构（vpeople-backup.zip）
  PASS  README: 说了备份包的格式
  PASS  代码: 备份包里写校验和清单
  PASS  代码: 恢复前核对校验和
  PASS  代码: 恢复后检查产物引用的文件

[29] 运维卫生（日志轮转与目录权限）
  PASS  README: 说了日志会轮转
  PASS  README: 说了目录权限
  PASS  手册: 说了日志会轮转
  PASS  手册: 说了目录权限
  PASS  代码: 日志有单文件大小上限
  PASS  代码: 日志有保留份数上限
  PASS  代码: 日志会轮转
  PASS  代码: 实例目录会收紧权限

[30] 密钥存钥匙串（§11 的首选方案）
  PASS  README: 写了钥匙串引用
  PASS  手册: 写了怎么把密钥存进钥匙串
  PASS  手册: 写了引用怎么写
  PASS  代码: 能从钥匙串读密钥
  PASS  代码: 用 security 命令行读钥匙串

[31] 向量检索（两路口径一致、对话里也生效）
  PASS  手册: 写了嵌入模型名 embo-01
  PASS  手册: 写了嵌入维度 1536
  PASS  README: 写了嵌入模型名
  PASS  README: 说了对话里也走向量那路
  PASS  代码: 有共用的混合检索
  PASS  代码: 应用层把两路结果融合
  PASS  代码: 用了 RRF 融合
  PASS  代码: 对话里的知识检索走混合检索
  PASS  代码: 向量检索也按知识分类过滤
  PASS  代码: 向量检索也按核验状态过滤

[32] 重排（接进检索了、默认不开、坏了不致命）
  PASS  README: 写了怎么开重排
  PASS  手册: 写了怎么开重排
  PASS  手册: 说了 MiniMax 没有重排端点
  PASS  代码: 有重排适配器接口
  PASS  代码: 有用对话模型重排的实现
  PASS  代码: 有本机确定性重排的实现
  PASS  代码: 应用层有重排这一步
  PASS  代码: 召回池比返回条数大
  PASS  代码: 重排坏了就退回原来的顺序
  PASS  代码: 桌面壳会选重排器
  PASS  代码: 重排有开关

OK: 288 项检查全部通过
```

## rust-test.log
```

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.05s

[1m[92m     Running[0m unittests src/lib.rs (target/debug/build/vp-task-runtime/719505b67e900586/out/vp_task_runtime-719505b67e900586)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_lifecycle.rs (target/debug/build/vp-task-runtime/f0a05f929be4be5a/out/task_lifecycle-f0a05f929be4be5a)

running 9 tests
test 保存步骤会推进当前步骤并落库 ... ok
test 保存步骤要求步骤属于该任务 ... ok
test 创建任务会落库 ... ok
test 取消任务会记下取消状态 ... ok
test 推进状态会落库 ... ok
test 暂停任务会记下暂停状态 ... ok
test 重试任务会计上重试次数 ... ok
test 运行时错误能透出仓储失败 ... ok
test 非法转移不改变状态也不落库 ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/task_recovery.rs (target/debug/build/vp-task-runtime/94c8739917baa55b/out/task_recovery-94c8739917baa55b)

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
     assert!(读回.created_at <= Utc::now());
Diff in /home/runner/work/v-people/v-people/crates/vp-storage/tests/upgrade.rs:46:
 fn 迁移失败要说清数据是好的() {
     let (_dir, root) = 会失败的实例();
 
-    let 错误 = ensure_instance(&root, "v-people")
-        .unwrap_err()
-        .to_string();
+    let 错误 = ensure_instance(&root, "v-people").unwrap_err().to_string();
 
-    assert!(
-        错误.contains("回滚"),
-        "要告诉用户数据没坏：{错误}"
-    );
+    assert!(错误.contains("回滚"), "要告诉用户数据没坏：{错误}");
 }
 
 #[test]
Diff in /home/runner/work/v-people/v-people/crates/vp-storage/tests/upgrade.rs:65:
     let 备份 = create_backup(&root, &conn).expect("建备份");
     drop(conn);
 
-    let 错误 = ensure_instance(&root, "v-people")
-        .unwrap_err()
-        .to_string();
+    let 错误 = ensure_instance(&root, "v-people").unwrap_err().to_string();
 
-    assert!(
-        错误.contains(&备份.path),
-        "要说清该回哪份备份：{错误}"
-    );
+    assert!(错误.contains(&备份.path), "要说清该回哪份备份：{错误}");
 }
 
 #[test]
Diff in /home/runner/work/v-people/v-people/crates/vp-storage/tests/upgrade.rs:79:
 fn 没有备份时也不能装作没事() {
     let (_dir, root) = 会失败的实例();
 
-    let 错误 = ensure_instance(&root, "v-people")
-        .unwrap_err()
-        .to_string();
+    let 错误 = ensure_instance(&root, "v-people").unwrap_err().to_string();
 
-    assert!(
-        错误.contains("备份"),
-        "没有备份也要说清楚：{错误}"
-    );
+    assert!(错误.contains("备份"), "没有备份也要说清楚：{错误}");
 }
 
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
[32m✓[39m 91 modules transformed.
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-Bq9epdF6.css  [39m[1m[2m 26.91 kB[22m[1m[22m[2m │ gzip:   4.45 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DEMZoFIj.js   [39m[1m[2m349.04 kB[22m[1m[22m[2m │ gzip: 105.99 kB[22m
[32m✓ built in 1.60s[39m
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 59.21s
       Built application at: /home/runner/work/v-people/v-people/target/release/v-people-desktop
        Info Patching /home/runner/work/v-people/v-people/target/release/v-people-desktop with bundle type information: deb
    Bundling v-people_0.1.0_amd64.deb (/home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb)
    Finished 1 bundle at:
        /home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb (7.34 MiB)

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
[32m✓[39m 91 modules transformed.
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-Bq9epdF6.css  [39m[1m[2m 26.91 kB[22m[1m[22m[2m │ gzip:   4.45 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DEMZoFIj.js   [39m[1m[2m349.04 kB[22m[1m[22m[2m │ gzip: 105.99 kB[22m
[32m✓ built in 1.64s[39m
```

## vitest.log
```
act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 memory 渲染对应页面
[22m[39mAn update to MemoryPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act
An update to MemoryPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 studio 渲染对应页面
[22m[39mAn update to StudioPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act
An update to StudioPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m路径 evolution 渲染对应页面
[22m[39mAn update to EvolutionPage inside a test was not wrapped in act(...).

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

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m未知路径回落到首页
[22m[39mAn update to HomePage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act
An update to HomePage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

[90mstderr[2m | src/app/router.test.tsx[2m > [22m[2m页面路由[2m > [22m[2m首页不会在其它路径上误命中
[22m[39mAn update to SettingsPage inside a test was not wrapped in act(...).

When testing, code that causes React state updates should be wrapped into act(...):

act(() => {
  /* fire events that update state */
});
/* assert on the output */

This ensures that you're testing the behavior the user would see in the browser. Learn more at https://react.dev/link/wrap-tests-with-act

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 209[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 5[2mms[22m[39m

[2m Test Files [22m [1m[32m27 passed[39m[22m[90m (27)[39m
[2m      Tests [22m [1m[32m230 passed[39m[22m[90m (230)[39m
[2m   Start at [22m 15:23:11
[2m   Duration [22m 24.79s[2m (transform 965ms, setup 1.74s, import 3.08s, tests 7.88s, environment 8.92s)[22m

```

