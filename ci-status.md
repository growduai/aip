# CI 流水线结果

- 提交：`824ed55b83e40c579adeb4d57a316016e6222e83`
- 分支：`1/merge`
- 运行：46443730597（第 1 次尝试）
- 时间：2026-11-30T15:02:55Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success |
| 静态检查 | failure | clippy = failure / rustfmt = skipped（差异 0 处，只报告不拦截） |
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

[0m[0m[1m[33mwarning:[0m 4 allowed warnings found
```

## clippy.log
```
[1m[92m  Downloaded[0m markup5ever v0.39.0
[1m[92m  Downloaded[0m png v0.18.1
[1m[92m  Downloaded[0m smallvec v1.16.6
[1m[92m  Downloaded[0m serde_with v3.25.0
[1m[92m  Downloaded[0m rustix v1.1.6
[1m[92m  Downloaded[0m regex-automata v0.4.19
[1m[92m  Downloaded[0m pkg-config v0.3.34
[1m[92m  Downloaded[0m jiff v1.0.3
[1m[92m  Downloaded[0m simd-adler32 v0.3.10
[1m[92m  Downloaded[0m libdbus-sys v0.2.7
[1m[92m  Downloaded[0m regex-syntax v0.8.12
[1m[92m  Downloaded[0m linux-raw-sys v0.12.1
[1m[92m  Downloaded[0m libsqlite3-sys v0.35.0
[1m[92m   Compiling[0m proc-macro2 v1.0.107
[1m[92m   Compiling[0m unicode-ident v1.0.27
[1m[92m   Compiling[0m quote v1.0.47
[1m[92m   Compiling[0m libc v0.2.191
[1m[92m   Compiling[0m syn v3.0.10
[1m[92m   Compiling[0m serde_core v1.0.229
[1m[92m   Compiling[0m version_check v0.9.5
[1m[92m    Checking[0m memchr v2.8.3
[1m[92m    Checking[0m cfg-if v1.0.5
[1m[92m   Compiling[0m autocfg v1.5.1
[1m[92m   Compiling[0m zmij v1.0.23
[1m[92m   Compiling[0m thiserror v2.0.21
[1m[92m   Compiling[0m serde v1.0.229
[1m[92m   Compiling[0m syn v2.0.119
[1m[92m   Compiling[0m serde_derive v1.0.229
[1m[92m   Compiling[0m thiserror-impl v2.0.21
[1m[92m   Compiling[0m pkg-config v0.3.34
[1m[92m   Compiling[0m generic-array v0.14.7
[1m[92m   Compiling[0m getrandom v0.4.3
[1m[92m    Checking[0m typenum v1.20.1
[1m[92m    Checking[0m itoa v1.0.19
[1m[92m    Checking[0m rand_core v0.10.1
[1m[92m   Compiling[0m serde_json v1.0.154
[1m[92m    Checking[0m crypto-common v0.1.7
[1m[92m    Checking[0m uuid v1.29.3
[1m[92m    Checking[0m block-buffer v0.10.4
[1m[92m   Compiling[0m num-traits v0.2.19
[1m[92m    Checking[0m digest v0.10.7
[1m[92m    Checking[0m cpufeatures v0.2.17
[1m[92m    Checking[0m sha2 v0.10.9
[1m[92m    Checking[0m iana-time-zone v0.1.65
[1m[92m    Checking[0m chrono v0.4.45
[1m[92m    Checking[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m    Checking[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m smallvec v1.16.6
[1m[92m   Compiling[0m equivalent v1.0.3
[1m[92m   Compiling[0m hashbrown v0.17.2
[1m[92m   Compiling[0m indexmap v2.14.2
[1m[92m    Checking[0m bitflags v2.13.2
[1m[92m    Checking[0m once_cell v1.21.4
[1m[92m   Compiling[0m crc32fast v1.5.6
[1m[92m   Compiling[0m shlex v2.0.1
[1m[92m   Compiling[0m find-msvc-tools v0.1.16
[1m[92m    Checking[0m log v0.4.35
[1m[92m   Compiling[0m cc v1.12.0
[1m[92m   Compiling[0m toml_datetime v0.6.3
[1m[92m   Compiling[0m winnow v0.5.40
[1m[92m   Compiling[0m heck v0.5.0
[1m[92m   Compiling[0m zeroize_derive v1.5.0
[1m[92m    Checking[0m simd-adler32 v0.3.10
[1m[92m    Checking[0m zeroize v1.9.2
[1m[92m   Compiling[0m serde_spanned v0.6.9
[1m[92m    Checking[0m adler2 v2.0.1
[1m[92m   Compiling[0m toml_edit v0.20.2
[1m[92m    Checking[0m miniz_oxide v0.9.1
[1m[92m    Checking[0m zlib-rs v0.6.9
[1m[92m   Compiling[0m target-lexicon v0.12.16
[1m[92m    Checking[0m flate2 v1.1.11
[1m[92m   Compiling[0m cfg-expr v0.15.8
[1m[92m   Compiling[0m toml v0.8.2
[1m[92m   Compiling[0m version-compare v0.2.1
[1m[92m   Compiling[0m rustversion v1.0.23
[1m[92m   Compiling[0m system-deps v6.2.2
[1m[92m   Compiling[0m constant_time_eq v0.6.2
[1m[92m    Checking[0m bumpalo v3.20.4
[1m[92m    Checking[0m zopfli v0.8.4
[1m[92m   Compiling[0m synstructure v0.14.0
[1m[92m   Compiling[0m rustix v1.1.6
[1m[92m    Checking[0m typed-path v0.13.0
[1m[92m    Checking[0m linux-raw-sys v0.12.1
[1m[92m    Checking[0m zip v9.8.2
[1m[92m   Compiling[0m zerofrom-derive v0.1.8
[1m[92m    Checking[0m fastrand v2.5.0
[1m[92m    Checking[0m tempfile v3.27.0
[1m[92m   Compiling[0m vcpkg v0.2.15
[1m[92m   Compiling[0m libsqlite3-sys v0.35.0
[1m[92m   Compiling[0m yoke-derive v0.8.4
[1m[92m    Checking[0m percent-encoding v2.3.2
[1m[92m    Checking[0m foldhash v0.1.5
[1m[92m    Checking[0m hashbrown v0.15.5
[1m[92m    Checking[0m bytes v1.12.2
[1m[92m    Checking[0m hashlink v0.10.0
[1m[92m    Checking[0m fallible-iterator v0.3.0
[1m[92m    Checking[0m fallible-streaming-iterator v0.1.9
[1m[92m    Checking[0m http v1.5.0
[1m[92m    Checking[0m base64 v0.23.1
[1m[92m   Compiling[0m ring v0.17.14
[1m[92m   Compiling[0m zerovec-derive v0.11.7
[1m[92m    Checking[0m rusqlite v0.37.0
[1m[92m    Checking[0m rustls-pki-types v1.16.0
[1m[92m   Compiling[0m displaydoc v0.2.7
[1m[92m    Checking[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Checking[0m getrandom v0.2.17
[1m[92m   Compiling[0m httparse v1.10.1
[1m[92m    Checking[0m untrusted v0.9.0
[1m[91merror[0m[1m: using `chunks_exact` with a constant chunk size[0m
   [1m[94m--> [0mcrates/vp-storage/src/repository/embedding.rs:150:10
    [1m[94m|[0m
[1m[94m150[0m [1m[94m|[0m         .chunks_exact(4)
    [1m[94m|[0m          [1m[91m^^^^^^^^^^^^^^^[0m [1m[91mhelp: consider using `as_chunks` instead: `as_chunks::<4>().0.iter()`[0m
    [1m[94m|[0m
    [1m[94m= [0m[1mhelp[0m: for further information visit https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#chunks_exact_to_as_chunks
    [1m[94m= [0m[1mnote[0m: `-D clippy::chunks-exact-to-as-chunks` implied by `-D warnings`
    [1m[94m= [0m[1mhelp[0m: to override `-D warnings` add `#[allow(clippy::chunks_exact_to_as_chunks)]`

[1m[91merror[0m: could not compile `vp-storage` (lib) due to 1 previous error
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

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s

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
test 运行时错误能透出仓储失败 ... ok
test 重试任务会计上重试次数 ... ok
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

## tauri-build.log
```
[1m[92m   Compiling[0m untrusted v0.9.0
[1m[92m   Compiling[0m crossbeam-utils v0.8.23
[1m[92m   Compiling[0m constant_time_eq v0.6.2
[1m[92m   Compiling[0m encoding_rs v0.8.44
[1m[92m   Compiling[0m dpi v0.1.2
[1m[92m   Compiling[0m cookie v0.18.3
[1m[92m   Compiling[0m libdbus-sys v0.2.7
[1m[92m   Compiling[0m x11-dl v2.21.0
[1m[92m   Compiling[0m cpufeatures v0.3.1
[1m[92m   Compiling[0m tinyvec v1.13.3
[1m[92m   Compiling[0m rustls v0.23.46
[1m[92m   Compiling[0m unicode-normalization v0.1.26
[1m[92m   Compiling[0m chacha20 v0.10.2
[1m[92m   Compiling[0m rustls-webpki v0.103.17
[1m[92m   Compiling[0m javascriptcore-rs v1.1.2
[1m[92m   Compiling[0m soup3 v0.5.0
[1m[92m   Compiling[0m block-buffer v0.12.1
[1m[92m   Compiling[0m crypto-common v0.2.2
[1m[92m   Compiling[0m miniz_oxide v0.8.9
[1m[92m   Compiling[0m fdeflate v0.3.7
[1m[92m   Compiling[0m option-ext v0.2.0
[1m[92m   Compiling[0m simdutf8 v0.1.5
[1m[92m   Compiling[0m const-oid v0.10.3
[1m[92m   Compiling[0m bumpalo v3.20.4
[1m[92m   Compiling[0m unicode-properties v0.1.5
[1m[92m   Compiling[0m vcpkg v0.2.15
[1m[92m   Compiling[0m core_detect v1.0.0
[1m[92m   Compiling[0m subtle v2.6.1
[1m[92m   Compiling[0m multiversion_no_op v1.0.0
[1m[92m   Compiling[0m pom v1.1.0
[1m[92m   Compiling[0m raw-window-handle v0.6.2
[1m[92m   Compiling[0m unicode-bidi v0.3.18
[1m[92m   Compiling[0m stringprep v0.1.5
[1m[92m   Compiling[0m libsqlite3-sys v0.35.0
[1m[92m   Compiling[0m zopfli v0.8.4
[1m[92m   Compiling[0m digest v0.11.3
[1m[92m   Compiling[0m dirs-sys v0.5.0
[1m[92m   Compiling[0m webkit2gtk v2.0.2
[1m[92m   Compiling[0m png v0.18.1
[1m[92m   Compiling[0m crossbeam-channel v0.5.17
[1m[92m   Compiling[0m ureq-proto v0.7.1
[1m[92m   Compiling[0m rand v0.10.4
[1m[92m   Compiling[0m webpki-roots v1.0.12
[1m[92m   Compiling[0m aes v0.8.4
[1m[92m   Compiling[0m ecb v0.1.2
[1m[92m   Compiling[0m cbc v0.1.2
[1m[92m   Compiling[0m embed-resource v3.0.12
[1m[92m   Compiling[0m md-5 v0.10.6
[1m[92m   Compiling[0m nom v8.0.0
[1m[92m   Compiling[0m dlopen2_derive v0.4.3
[1m[92m   Compiling[0m utf8-zero v0.8.1
[1m[92m   Compiling[0m typed-path v0.13.0
[1m[92m   Compiling[0m tauri-runtime v2.12.4
[1m[92m   Compiling[0m byteorder v1.5.0
[1m[92m   Compiling[0m rangemap v1.9.0
[1m[92m   Compiling[0m weezl v0.1.12
[1m[92m   Compiling[0m foldhash v0.1.5
[1m[92m   Compiling[0m ttf-parser v0.25.1
[1m[92m   Compiling[0m wry v0.57.4
[1m[92m   Compiling[0m hashbrown v0.15.5
[1m[92m   Compiling[0m lopdf v0.42.0
[1m[92m   Compiling[0m sha2 v0.11.2
[1m[92m   Compiling[0m ico v0.6.0
[1m[92m   Compiling[0m zip v9.8.2
[1m[92m   Compiling[0m ureq v3.5.2
[1m[92m   Compiling[0m dlopen2 v0.8.2
[1m[92m   Compiling[0m tauri-winres v0.3.7
[1m[92m   Compiling[0m dbus v0.9.12
[1m[92m   Compiling[0m dirs v7.0.0
[1m[92m   Compiling[0m type1-encoding-parser v0.1.1
[1m[92m   Compiling[0m adobe-cmap-parser v0.4.1
[1m[92m   Compiling[0m gdkx11 v0.18.2
[1m[92m   Compiling[0m tauri v2.12.7
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m cargo_toml v1.0.1
[1m[92m   Compiling[0m gdkwayland-sys v0.18.2
[1m[92m   Compiling[0m euclid v0.20.14
[1m[92m   Compiling[0m tauri-runtime-wry v2.12.5
[1m[92m   Compiling[0m postscript v0.14.1
[1m[92m   Compiling[0m muda v0.20.0
[1m[92m   Compiling[0m getrandom v0.3.4
[1m[92m   Compiling[0m static_vcruntime v3.0.0
[1m[92m   Compiling[0m cff-parser v0.2.0
[1m[92m   Compiling[0m pdf-extract v0.12.1
[1m[92m   Compiling[0m tauri-build v2.7.6
[1m[92m   Compiling[0m tao v0.37.3
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m tauri-codegen v2.7.6
[1m[92m   Compiling[0m hashlink v0.10.0
[1m[92m   Compiling[0m keyboard-types v0.8.3
[1m[92m   Compiling[0m roxmltree v0.21.2
[1m[92m   Compiling[0m serialize-to-javascript-impl v0.1.2
[1m[92m   Compiling[0m fallible-iterator v0.3.0
[1m[92m   Compiling[0m fallible-streaming-iterator v0.1.9
[1m[92m   Compiling[0m serialize-to-javascript v0.1.2
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m tauri-macros v2.7.6
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m rusqlite v0.37.0
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m tokio v1.54.1
[1m[92m   Compiling[0m toml_datetime v0.7.5+spec-1.1.0
[1m[92m   Compiling[0m serde_repr v0.1.21
[1m[92m   Compiling[0m mime v0.3.18
[1m[92m   Compiling[0m winnow v0.7.15
[1m[92m   Compiling[0m toml v0.9.12+spec-1.1.0
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m   Compiling[0m base64 v0.22.1
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 5m 42s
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
[32m✓ built in 2.11s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 289[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 8[2mms[22m[39m

[2m Test Files [22m [1m[32m27 passed[39m[22m[90m (27)[39m
[2m      Tests [22m [1m[32m230 passed[39m[22m[90m (230)[39m
[2m   Start at [22m 14:52:25
[2m   Duration [22m 32.80s[2m (transform 1.19s, setup 2.46s, import 4.03s, tests 10.50s, environment 11.84s)[22m

```

