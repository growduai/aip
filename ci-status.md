# CI 流水线结果

- 提交：`e952745cbc7bb4ee1bae806e4e429b64e13fafe9`
- 分支：`main`
- 运行：47499879138（第 1 次尝试）
- 时间：2026-12-05T08:44:50Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | success | cargo test = success |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success |
| 静态检查 | success | clippy = success / rustfmt = failure（差异 926 处，只报告不拦截） |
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
[1m[92m   Compiling[0m aho-corasick v1.1.5
[1m[92m   Compiling[0m derive_more-impl v2.1.1
[1m[92m   Compiling[0m cssparser-macros v0.7.1
[1m[92m   Compiling[0m indexmap v1.9.3
[1m[92m   Compiling[0m alloc-no-stdlib v3.0.0
[1m[92m   Compiling[0m camino v1.2.6
[1m[92m   Compiling[0m regex-syntax v0.8.12
[1m[92m   Compiling[0m alloc-stdlib v0.3.0
[1m[92m   Compiling[0m cssparser v0.37.0
[1m[92m   Compiling[0m derive_more v2.1.1
[1m[92m   Compiling[0m regex-automata v0.4.19
[1m[92m   Compiling[0m markup5ever v0.39.0
[1m[92m   Compiling[0m url v2.5.9
[1m[92m   Compiling[0m servo_arc v0.4.3
[1m[92m   Compiling[0m serde_derive_internals v0.29.1
[1m[92m   Compiling[0m memoffset v0.9.1
[1m[92m   Compiling[0m schemars v0.8.22
[1m[92m   Compiling[0m hashbrown v0.12.3
[1m[92m   Compiling[0m deranged v0.5.9
[1m[92m   Compiling[0m bit-vec v0.8.0
[1m[92m   Compiling[0m fnv v1.0.7
[1m[92m   Compiling[0m rustc-hash v2.1.3
[1m[92m   Compiling[0m powerfmt v0.2.1
[1m[92m   Compiling[0m web-time v1.1.0
[1m[92m   Compiling[0m cfb v0.14.0
[1m[92m   Compiling[0m time v0.3.55
[1m[92m   Compiling[0m bit-set v0.8.0
[1m[92m   Compiling[0m schemars_derive v0.8.22
[1m[92m   Compiling[0m regex v1.13.2
[1m[92m   Compiling[0m html5ever v0.39.0
[1m[92m   Compiling[0m brotli-decompressor v6.4.0
[1m[92m    Checking[0m pango v0.18.3
[1m[92m    Checking[0m gdk-pixbuf v0.18.5
[1m[92m   Compiling[0m jsonptr v0.7.1
[1m[92m   Compiling[0m field-offset v0.3.6
[1m[92m    Checking[0m cairo-rs v0.18.5
[1m[92m   Compiling[0m quick-xml v0.42.0
[1m[92m   Compiling[0m toml_edit v0.19.15
[1m[92m   Compiling[0m cargo-platform v0.1.9
[1m[92m   Compiling[0m dyn-clone v1.0.20
[1m[92m   Compiling[0m foldhash v0.2.0
[1m[92m   Compiling[0m dunce v1.0.5
[1m[92m   Compiling[0m same-file v1.0.6
[1m[92m   Compiling[0m tauri-utils v2.10.4
[1m[92m   Compiling[0m walkdir v2.5.1
[1m[92m   Compiling[0m plist v1.10.4
[1m[92m   Compiling[0m proc-macro-crate v1.3.1
[1m[92m   Compiling[0m dom_query v0.28.0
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
[1m[92m   Compiling[0m glob v0.3.4
[1m[92m   Compiling[0m ctor v1.0.14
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
[1m[92m   Compiling[0m crypto-common v0.2.2
[1m[92m   Compiling[0m block-buffer v0.12.1
[1m[92m   Compiling[0m miniz_oxide v0.8.9
[1m[92m   Compiling[0m fdeflate v0.3.7
[1m[92m   Compiling[0m option-ext v0.2.0
[1m[92m   Compiling[0m const-oid v0.10.3
[1m[92m    Checking[0m raw-window-handle v0.6.2
[1m[92m    Checking[0m dirs-sys v0.5.0
[1m[92m   Compiling[0m digest v0.11.3
[1m[92m   Compiling[0m png v0.18.1
[1m[92m    Checking[0m webkit2gtk v2.0.2
[1m[92m    Checking[0m crossbeam-channel v0.5.17
[1m[92m   Compiling[0m embed-resource v3.0.12
[1m[92m   Compiling[0m dlopen2_derive v0.4.3
[1m[92m   Compiling[0m tauri-runtime v2.12.4
[1m[92m   Compiling[0m wry v0.57.4
[1m[92m   Compiling[0m byteorder v1.5.0
[1m[92m   Compiling[0m ico v0.6.0
[1m[92m   Compiling[0m sha2 v0.11.2
[1m[92m    Checking[0m dlopen2 v0.8.2
[1m[92m   Compiling[0m tauri-winres v0.3.7
[1m[92m    Checking[0m dbus v0.9.12
[1m[92m   Compiling[0m dirs v7.0.0
[1m[92m    Checking[0m gdkx11 v0.18.2
[1m[92m   Compiling[0m tauri v2.12.7
[1m[92m   Compiling[0m cargo_toml v1.0.1
[1m[92m    Checking[0m gdkwayland-sys v0.18.2
[1m[92m   Compiling[0m muda v0.20.0
[1m[92m   Compiling[0m getrandom v0.3.4
[1m[92m   Compiling[0m tauri-runtime-wry v2.12.5
[1m[92m   Compiling[0m static_vcruntime v3.0.0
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
[1m[92m    Checking[0m http-range v0.1.6
[1m[92m    Finished[0m `dev` profile [unoptimized] target(s) in 2m 21s
```

## docs-guard.log
```
  PASS  代码: 恢复决策有 Finished 分支
  PASS  代码: 恢复决策有 Resume 分支
  PASS  代码: 恢复决策有 Retry 分支
  PASS  代码: 恢复决策有 NeedsHuman 分支
  PASS  代码: workflows/recovery.rs 有扫描与执行两件事
  PASS  规范: kernel.md §2.6.3 写了 finished 这条恢复决策
  PASS  规范: kernel.md §2.6.3 写了 resume 这条恢复决策
  PASS  规范: kernel.md §2.6.3 写了 retry 这条恢复决策
  PASS  规范: kernel.md §2.6.3 写了 needs_human 这条恢复决策
  PASS  规范: kernel.md §2.6.3 写明重试要退回 pending 且退回是幂等的
  PASS  代码: TaskStep::reset 允许退回 pending/running/failed 三态

[64] 运行时一致性（禁语检查、内容中间层、多模态任务）
  PASS  代码: PersonaRuntime 有检查产出这一步
  PASS  代码: AgentRuntime 调了人格一致性检查
  PASS  代码: AgentError 有 Consistency 分支
  PASS  规范: kernel.md §2.1.3 写明查禁语、且只查最后一步
  PASS  规范: kernel.md §7.3 的 content_ir_id 不再是「预留」
  PASS  规范: kernel.md §7.3 写清单体模态这一栏留空
  PASS  代码: 多模态表达把 IR 标识写进执行上下文快照
  PASS  代码: ExecutionRequest 带 content_ir_id
  PASS  代码: 多模态表达有自己的任务类型
  PASS  规范: kernel.md §5.2 写明多模态表达也是一个任务

[65] 语音合成（密钥从组合根来、没配就说没配、替换不碰原稿）
  PASS  规范: kernel.md 有 §2.5.4 语音合成适配器的契约
  PASS  规范: §2.5.4 写了密钥从组合根来
  PASS  规范: §2.5.4 写了没配就说没配
  PASS  规范: §2.5.4 写了替换只在独立成词时做
  PASS  规范: §2.5.4 写了返回的音频要验头
  PASS  代码: 有语音合成适配器接口
  PASS  代码: 有 MiniMax 语音合成实现
  PASS  代码: 有按显式配置选供应方的入口
  PASS  代码: 有十六进制解码
  PASS  代码: 构造器拒空白密钥
  PASS  代码: 适配器不读环境变量
  PASS  代码: 配置的调试输出遮住密钥
  PASS  代码: 供应方的调试输出遮住密钥
  PASS  代码: 多音字替换只在独立成词时做
  PASS  代码: 独立成词的词照抄 aiv 口径
  PASS  代码: 复合前缀照抄 aiv 口径
  PASS  代码: 选供应方分得清「没配」与「配错」
  PASS  代码: 适配器不改口播稿本身
  PASS  代码: vp-provider 释放了语音合成适配器

[66] 骨架形状（规范说 aiv 会炸的，平台得先炸）
  PASS  规范: 设计文档 §8.2.1 写了每段都要有 visual
  PASS  规范: §8.2.1 那条规矩点出了 aiv 的出处
  PASS  代码: 骨架错误里有「缺视觉」这一条
  PASS  代码: 骨架体检查「段压根没有 visual」
  PASS  代码: 骨架生成器调的是领域层那份体检
  PASS  代码: 骨架的路径由平台定
  PASS  代码: 骨架写盘落在 skeleton.yaml

[67] 创作通道清单（规范与代码各有一份，得对得上）
  PASS  规范: §2.9.1 的通道清单里有 draft.write
  PASS  规范: §2.9.1 里 draft.write 的权限含 write
  PASS  规范: §2.9.1 的通道清单里有 aid.compile
  PASS  规范: §2.9.1 里 aid.compile 的权限含 write
  PASS  规范: §2.9.1 的通道清单里有 aiv.render
  PASS  规范: §2.9.1 里 aiv.render 的权限含 write
  PASS  规范: §2.9.1 里 aiv.render 的权限含 execute

[68] 内置工具目录里的三条创作通道
  PASS  代码: 母稿工具名 就是 draft.write
  PASS  代码: 内置工具目录里有 draft.write 的权限声明
  PASS  代码: draft.write 的权限含 write
  PASS  代码: 图文工具名 就是 aid.compile
  PASS  代码: 内置工具目录里有 aid.compile 的权限声明
  PASS  代码: aid.compile 的权限含 write
  PASS  代码: 成片工具名 就是 aiv.render
  PASS  代码: 内置工具目录里有 aiv.render 的权限声明
  PASS  代码: aiv.render 的权限含 write
  PASS  代码: aiv.render 的权限含 execute

[69] creation 技能的工作流
  PASS  代码: 内置技能里有 creation
  PASS  代码: creation 的三步依次是写母稿、图文编译、成片

[70] 作品目录 data/works
  PASS  规范: kernel.md 的数据目录树里有 works/
  PASS  规范: docs/user-guide.md 的数据目录树里有 works/
  PASS  规范: docs/ui-debugging-guide.md 的数据目录树里有 works/
  PASS  规范: v-people-single-machine-architecture-v1.2.md 的数据目录树里有 works/
  PASS  代码: bootstrap 里有 WORKS_DIRECTORY 常量
  PASS  代码: DATA_DIRECTORIES 里有作品目录这一项

[71] 权限补写的语义写准了
  PASS  规范: §4.6 写了已有技能只在权限为空时补写
  PASS  规范: §4.6 写明「没有权限（None）」也算空
  PASS  规范: §4.6 写明空串也算空
  PASS  规范: §4.6 写明空数组 `[]` 也算空
  PASS  规范: §4.6 写明解析不出来就不动

[72] 种技能的顺序
  PASS  代码: 启动时种下内置技能
  PASS  代码: 启动时种下内置工具
  PASS  代码: 种技能排在种工具前面

[73] creation 那张表与工作流一致
  PASS  规范: §4.2 的表里三步依次是那三个工具
  PASS  规范与代码: §4.2 的表与 creation 的工作流逐项一致

[74] 资产协议：配置与特性对得上
  PASS  规范: kernel.md §9.3 写了资产协议这一节
  PASS  规范: §9.3 写明 Cargo.toml 要开 protocol-asset 特性
  PASS  规范: §9.3 写明配置里要开 assetProtocol 并给 scope
  PASS  代码: tauri.conf.json 的 assetProtocol 是开着的
  PASS  代码: tauri.conf.json 的 assetProtocol.scope 不是空的
  PASS  代码: Cargo.toml 里有 tauri 依赖
  PASS  代码: Cargo.toml 的 tauri 依赖开着 protocol-asset 特性

[75] 引擎解释器：用例里不写死路径
  PASS  规范: §2.9.1 写明用例里不写死解释器路径
  PASS  规范: §2.9.1 写明找不到解释器就跳过并说一声
  PASS  代码: channels 的测试模块里有找解释器的助手
  PASS  代码: 测试模块里只在助手与固定路径那条断言里出现缺省解释器
  PASS  代码: 三条跑解释器的用例都走那个助手

OK: 777 项检查全部通过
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
[1m[92m   Compiling[0m rustls v0.23.46
[1m[92m   Compiling[0m rustls-webpki v0.103.17
[1m[92m   Compiling[0m constant_time_eq v0.6.2
[1m[92m   Compiling[0m encoding_rs v0.8.44
[1m[92m   Compiling[0m dpi v0.1.2
[1m[92m   Compiling[0m cookie v0.18.3
[1m[92m   Compiling[0m libdbus-sys v0.2.7
[1m[92m   Compiling[0m x11-dl v2.21.0
[1m[92m   Compiling[0m cpufeatures v0.3.1
[1m[92m   Compiling[0m subtle v2.6.1
[1m[92m   Compiling[0m tinyvec v1.13.3
[1m[92m   Compiling[0m unicode-normalization v0.1.26
[1m[92m   Compiling[0m chacha20 v0.10.2
[1m[92m   Compiling[0m ureq-proto v0.7.1
[1m[92m   Compiling[0m javascriptcore-rs v1.1.2
[1m[92m   Compiling[0m soup3 v0.5.0
[1m[92m   Compiling[0m block-buffer v0.12.1
[1m[92m   Compiling[0m crypto-common v0.2.2
[1m[92m   Compiling[0m miniz_oxide v0.8.9
[1m[92m   Compiling[0m webpki-roots v1.0.12
[1m[92m   Compiling[0m fdeflate v0.3.7
[1m[92m   Compiling[0m raw-window-handle v0.6.2
[1m[92m   Compiling[0m core_detect v1.0.0
[1m[92m   Compiling[0m multiversion_no_op v1.0.0
[1m[92m   Compiling[0m pom v1.1.0
[1m[92m   Compiling[0m const-oid v0.10.3
[1m[92m   Compiling[0m option-ext v0.2.0
[1m[92m   Compiling[0m vcpkg v0.2.15
[1m[92m   Compiling[0m unicode-bidi v0.3.18
[1m[92m   Compiling[0m simdutf8 v0.1.5
[1m[92m   Compiling[0m bumpalo v3.20.4
[1m[92m   Compiling[0m unicode-properties v0.1.5
[1m[92m   Compiling[0m utf8-zero v0.8.1
[1m[92m   Compiling[0m stringprep v0.1.5
[1m[92m   Compiling[0m ureq v3.5.2
[1m[92m   Compiling[0m zopfli v0.8.4
[1m[92m   Compiling[0m dirs-sys v0.5.0
[1m[92m   Compiling[0m libsqlite3-sys v0.35.0
[1m[92m   Compiling[0m digest v0.11.3
[1m[92m   Compiling[0m png v0.18.1
[1m[92m   Compiling[0m webkit2gtk v2.0.2
[1m[92m   Compiling[0m crossbeam-channel v0.5.17
[1m[92m   Compiling[0m rand v0.10.4
[1m[92m   Compiling[0m aes v0.8.4
[1m[92m   Compiling[0m ecb v0.1.2
[1m[92m   Compiling[0m cbc v0.1.2
[1m[92m   Compiling[0m embed-resource v3.0.12
[1m[92m   Compiling[0m md-5 v0.10.6
[1m[92m   Compiling[0m nom v8.0.0
[1m[92m   Compiling[0m dlopen2_derive v0.4.3
[1m[92m   Compiling[0m rangemap v1.9.0
[1m[92m   Compiling[0m weezl v0.1.12
[1m[92m   Compiling[0m tauri-runtime v2.12.4
[1m[92m   Compiling[0m byteorder v1.5.0
[1m[92m   Compiling[0m ttf-parser v0.25.1
[1m[92m   Compiling[0m foldhash v0.1.5
[1m[92m   Compiling[0m typed-path v0.13.0
[1m[92m   Compiling[0m wry v0.57.4
[1m[92m   Compiling[0m lopdf v0.42.0
[1m[92m   Compiling[0m zip v9.8.2
[1m[92m   Compiling[0m hashbrown v0.15.5
[1m[92m   Compiling[0m sha2 v0.11.2
[1m[92m   Compiling[0m ico v0.6.0
[1m[92m   Compiling[0m dlopen2 v0.8.2
[1m[92m   Compiling[0m tauri-winres v0.3.7
[1m[92m   Compiling[0m dbus v0.9.12
[1m[92m   Compiling[0m dirs v7.0.0
[1m[92m   Compiling[0m adobe-cmap-parser v0.4.1
[1m[92m   Compiling[0m type1-encoding-parser v0.1.1
[1m[92m   Compiling[0m gdkx11 v0.18.2
[1m[92m   Compiling[0m tauri v2.12.7
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m cargo_toml v1.0.1
[1m[92m   Compiling[0m gdkwayland-sys v0.18.2
[1m[92m   Compiling[0m euclid v0.20.14
[1m[92m   Compiling[0m static_vcruntime v3.0.0
[1m[92m   Compiling[0m tauri-runtime-wry v2.12.5
[1m[92m   Compiling[0m cff-parser v0.2.0
[1m[92m   Compiling[0m muda v0.20.0
[1m[92m   Compiling[0m postscript v0.14.1
[1m[92m   Compiling[0m getrandom v0.3.4
[1m[92m   Compiling[0m pdf-extract v0.12.1
[1m[92m   Compiling[0m tauri-build v2.7.6
[1m[92m   Compiling[0m tao v0.37.3
[1m[92m   Compiling[0m tauri-codegen v2.7.6
[1m[92m   Compiling[0m hashlink v0.10.0
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m keyboard-types v0.8.3
[1m[92m   Compiling[0m roxmltree v0.21.2
[1m[92m   Compiling[0m serialize-to-javascript-impl v0.1.2
[1m[92m   Compiling[0m fallible-iterator v0.3.0
[1m[92m   Compiling[0m fallible-streaming-iterator v0.1.9
[1m[92m   Compiling[0m serialize-to-javascript v0.1.2
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m tauri-macros v2.7.6
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m rusqlite v0.37.0
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m tokio v1.54.1
[1m[92m   Compiling[0m toml_datetime v0.7.5+spec-1.1.0
[1m[92m   Compiling[0m serde_repr v0.1.21
[1m[92m   Compiling[0m base64 v0.22.1
[1m[92m   Compiling[0m http-range v0.1.6
[1m[92m   Compiling[0m mime v0.3.18
[1m[92m   Compiling[0m winnow v0.7.15
[1m[92m   Compiling[0m toml v0.9.12+spec-1.1.0
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 7m 59s
       Built application at: /home/runner/work/v-people/v-people/target/release/v-people-desktop
        Info Patching /home/runner/work/v-people/v-people/target/release/v-people-desktop with bundle type information: deb
    Bundling v-people_0.1.0_amd64.deb (/home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb)
    Finished 1 bundle at:
        /home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb (7.94 MiB)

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
[32m✓[39m 112 modules transformed.
[33m[esbuild css minify]
▲ [WARNING] Unexpected "}" [css-syntax-error]

    <stdin>:728:0:
      728 │ }
          ╵ ^

[39m
rendering chunks...
computing gzip size...
[2mdist/[22m[32mindex.html                 [39m[1m[2m  0.40 kB[22m[1m[22m[2m │ gzip:   0.27 kB[22m
[2mdist/[22m[2massets/[22m[35mindex-1RPvKmbq.css  [39m[1m[2m 32.66 kB[22m[1m[22m[2m │ gzip:   5.30 kB[22m
[2mdist/[22m[2massets/[22m[36mindex-DINg7zi2.js   [39m[1m[2m386.92 kB[22m[1m[22m[2m │ gzip: 116.93 kB[22m
[32m✓ built in 2.28s[39m
```

## vitest.log
```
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[33m 321[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 8[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 7[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 6[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 8[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m346 passed[39m[22m[90m (346)[39m
[2m   Start at [22m 08:35:35
[2m   Duration [22m 50.00s[2m (transform 1.81s, setup 3.54s, import 5.80s, tests 18.84s, environment 16.28s)[22m

```

