# CI 流水线结果

- 提交：`4732ee3013ab3bc431b6b048295da6db0a73055b`
- 分支：`main`
- 运行：47686992509（第 1 次尝试）
- 时间：2026-12-06T18:49:41Z

| 任务 | 结论 | 关键步骤 |
|---|---|---|
| Rust 测试 | failure | cargo test = failure |
| 前端类型检查与测试 | success | typecheck = success / vitest = success / build = success |
| 文档一致性守卫 | success | guard = success / guard tests = success |
| 静态检查 | success | clippy = success / rustfmt = failure（差异 1179 处，只报告不拦截） |
| 依赖审计 | success | cargo audit = success / npm audit = success |
| 桌面安装包打包（Linux） | success | tauri build = success |
| 桌面安装包打包（Windows） | failure | tauri build = success / 桌面壳用例 = failure |
| 真引擎的跨仓契约 | failure | 拉引擎 = failure / 契约用例 = skipped |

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
[1m[92m    Finished[0m `dev` profile [unoptimized] target(s) in 25.23s
```

## docs-guard.log
```
  PASS  规范: §2.12.6 写了 tree_rules.rs
  PASS  规范: §2.12.6 写了 核对两份规则
  PASS  代码: 存在 crates/vp-application/src/services/tree_rules.rs
  PASS  代码: crates/vp-application/src/services/tree_rules.rs 里定义了 判据文件
  PASS  代码: crates/vp-application/src/services/tree_rules.rs 里定义了 读判据
  PASS  代码: crates/vp-application/src/services/tree_rules.rs 里定义了 核对两份规则
  PASS  代码: crates/vp-application/src/services/mod.rs 里注册了 tree_rules 模块
  PASS  代码: crates/vp-application/src/services/tree_rules.rs 里指着 "rules"
  PASS  代码: crates/vp-application/src/services/tree_rules.rs 里指着 "tree-rules.json"
  PASS  代码: 生产代码里没有再自己写死分类链里那一列的键名
  PASS  代码: crates/vp-application/src/services/channels/draft.rs 里没有写死分类链里那一列的键名
  PASS  代码: crates/vp-application/src/services/channels/draft.rs 用的是 读判据(
  PASS  代码: crates/vp-application/src/services/channels/draft.rs 用的是 核对两份规则(
  PASS  代码: crates/vp-application/src/services/channels/draft.rs 用的是 判据.链里的名(
  PASS  代码: crates/vp-application/src/services/channels/draft.rs 用的是 判据.分类链键(

[99] 发到微信的限额只有一处
  PASS  规范: kernel.md §2.12.6 写了「发到微信的限额只有一处」
  PASS  规范: §2.12.6 写了 platforms/wechat/capability.toml
  PASS  规范: §2.12.6 写了 channels/wechat.rs
  PASS  规范: §2.12.6 写了 读限额
  PASS  规范: §2.12.6 写了 按限额核
  PASS  代码: 存在 crates/vp-application/src/services/channels/wechat.rs
  PASS  代码: crates/vp-application/src/services/channels/wechat.rs 里定义了 能力文件
  PASS  代码: crates/vp-application/src/services/channels/wechat.rs 里定义了 读限额
  PASS  代码: crates/vp-application/src/services/channels/mod.rs 里注册了 wechat 模块
  PASS  代码: crates/vp-application/src/services/channels/wechat.rs 里指着 "platforms"
  PASS  代码: crates/vp-application/src/services/channels/wechat.rs 里指着 "wechat"
  PASS  代码: crates/vp-application/src/services/channels/wechat.rs 里指着 "capability.toml"
  PASS  代码: 生产代码里没有再自己写死微信的限额
  PASS  代码: crates/vp-executor-runtime/src/wechat.rs 里先按限额核再取令牌
  PASS  代码: crates/vp-executor-runtime/src/wechat.rs 里裁摘要时省略号算在上限里
  PASS  代码: crates/vp-application/src/commands/executor.rs 用的是读限额
  PASS  代码: crates/vp-application/src/commands/executor.rs 把限额交给通道
  PASS  代码: apps/desktop/src-tauri/src/executor.rs 解析出 aid 仓的路径

[100] 母稿的字段上限只有一处
  PASS  规范: kernel.md §2.12.6 写了「母稿的字段上限只有一处」
  PASS  规范: §2.12.6 写了 rules/content-contract.json
  PASS  规范: §2.12.6 写了 content_contract.rs
  PASS  规范: §2.12.6 写了 读上限
  PASS  代码: 存在 crates/vp-application/src/services/content_contract.rs
  PASS  代码: crates/vp-application/src/services/content_contract.rs 里定义了 规则文件
  PASS  代码: crates/vp-application/src/services/content_contract.rs 里定义了 读上限
  PASS  代码: crates/vp-application/src/services/mod.rs 里注册了 content_contract 模块
  PASS  代码: crates/vp-application/src/services/content_contract.rs 里指着 "rules"
  PASS  代码: crates/vp-application/src/services/content_contract.rs 里指着 "content-contract.json"
  PASS  代码: 生产代码里没有再自己写死母稿的字段上限
  PASS  代码: crates/vp-application/src/services/channels/draft.rs 用的是 读上限(
  PASS  代码: crates/vp-application/src/services/channels/draft.rs 用的是 上限.标题上限
  PASS  代码: crates/vp-application/src/services/channels/draft.rs 用的是 上限.描述上限
  PASS  代码: crates/vp-application/src/services/channels/draft.rs 把上限交给格式提示

[101] 期目录的产物名只有一处
  PASS  规范: kernel.md §2.12.6 写了「期目录的产物名只有一处」
  PASS  规范: §2.12.6 写了 rules/episode-shape.json
  PASS  规范: §2.12.6 写了 episode_shape.rs
  PASS  规范: §2.12.6 写了 读期目录形状
  PASS  代码: 存在 crates/vp-application/src/services/episode_shape.rs
  PASS  代码: crates/vp-application/src/services/episode_shape.rs 里定义了 规则文件
  PASS  代码: crates/vp-application/src/services/episode_shape.rs 里定义了 读期目录形状
  PASS  代码: crates/vp-application/src/services/episode_shape.rs 里写明了必需键
  PASS  代码: crates/vp-application/src/services/mod.rs 里注册了 episode_shape 模块
  PASS  代码: crates/vp-application/src/services/episode_shape.rs 里指着 "rules"
  PASS  代码: crates/vp-application/src/services/episode_shape.rs 里指着 "episode-shape.json"
  PASS  代码: 生产代码里没有再自己写死期目录的产物名
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 用的是 读期目录形状(
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 用的是 形状.口播稿名
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 用的是 形状.契约名
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 用的是 形状.配音名
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 用的是 形状.分镜名
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 用的是 形状.骨架名
  PASS  代码: crates/vp-application/src/services/creation/skeleton_writer.rs 收的是给定的骨架名

[102] model.json 的形状版本只有一处
  PASS  规范: kernel.md §2.12.6 写了「model.json 的形状版本只有一处」
  PASS  规范: §2.12.6 写了 rules/model-schema.json
  PASS  规范: §2.12.6 写了 model_schema.rs
  PASS  规范: §2.12.6 写了 读模型形状
  PASS  代码: 存在 crates/vp-application/src/services/model_schema.rs
  PASS  代码: crates/vp-application/src/services/model_schema.rs 里定义了 规则文件
  PASS  代码: crates/vp-application/src/services/model_schema.rs 里定义了 读模型形状
  PASS  代码: crates/vp-application/src/services/mod.rs 里注册了 model_schema 模块
  PASS  代码: crates/vp-application/src/services/model_schema.rs 里指着 "rules"
  PASS  代码: crates/vp-application/src/services/model_schema.rs 里指着 "model-schema.json"
  PASS  代码: crates/vp-application/src/services/creation/identity_export.rs 用的是 读模型形状(
  PASS  代码: crates/vp-application/src/services/creation/identity_export.rs 用的是 落盘.schema
  PASS  代码: crates/vp-application/src/services/creation/identity_export.rs 写进契约的号是读来的那个
  PASS  代码: 生产代码里没有再自己写死要写进 model.json 的版本号
  PASS  代码: crates/vp-application/src/services/creation/identity_export.rs 拿平台自己那版与 aim 声明的那版对
  PASS  代码: crates/vp-domain/src/creation/identity.rs 里写着平台自己写到第几版
  PASS  代码: crates/vp-domain/src/creation/identity.rs 指着 rules/model-schema.json
  PASS  代码: crates/vp-domain/src/creation/identity.rs 指着 model_schema.rs
  PASS  代码: 用例文件里有「契约的形状版本照aim声明的来」这条用例
  PASS  代码: 用例文件里有「aim改了形状版本平台当场就红」这条用例
  PASS  代码: 用例真的读 aim 仓里的形状规则文件

[103] 档位的词汇只有一处
  PASS  规范: kernel.md §2.12.6 写了「档位的词汇只有一处」
  PASS  规范: §2.12.6 写了 rules/episode-shape.json
  PASS  规范: §2.12.6 写了 episode_shape.rs
  PASS  规范: §2.12.6 写了 核档位
  PASS  规范: §2.12.6 写了 tiers
  PASS  代码: 存在 crates/vp-application/src/services/episode_shape.rs
  PASS  代码: crates/vp-application/src/services/episode_shape.rs 里写着 pub fn 核档位
  PASS  代码: crates/vp-application/src/services/episode_shape.rs 里写着 pub 档位集合
  PASS  代码: crates/vp-application/src/services/mod.rs 里注册了 episode_shape 模块
  PASS  代码: crates/vp-application/src/services/episode_shape.rs 里指着 "rules"
  PASS  代码: crates/vp-application/src/services/episode_shape.rs 里指着 "episode-shape.json"
  PASS  代码: crates/vp-application/src/services/episode_shape.rs 里指着 "tiers"
  PASS  代码: 生产代码里没有再自己写死档位名
  PASS  代码: crates/vp-application/src/services/channels/aiv.rs 里核了档位
  PASS  代码: crates/vp-domain/src/creation/episode.rs 里写着平台第一版要做哪一档
  PASS  代码: crates/vp-domain/src/creation/episode.rs 指着 rules/episode-shape.json
  PASS  代码: crates/vp-domain/src/creation/episode.rs 指着 episode_shape.rs
  PASS  代码: 用例文件里有「档位词汇照aiv声明的来」这条用例
  PASS  代码: 用例文件里有「aiv改了档位词汇平台当场就红」这条用例
  PASS  代码: 用例真的跟 aiv 自己的档位词汇对拍

OK: 1659 项检查全部通过
```

## engine-deps.log
```
Requirement already satisfied: pip in /opt/hostedtoolcache/Python/3.11.18/x64/lib/python3.11/site-packages (26.3)
Collecting pyyaml>=6.0
  Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl.metadata (2.3 kB)
Collecting numpy>=1.26
  Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl.metadata (6.6 kB)
Downloading pyyaml-6.0.4-cp311-cp311-manylinux2014_x86_64.manylinux_2_17_x86_64.manylinux_2_28_x86_64.whl (828 kB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 828.0/828.0 kB 5.6 MB/s  0:00:00
Downloading numpy-2.4.6-cp311-cp311-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl (16.9 MB)
   ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ 16.9/16.9 MB 62.0 MB/s  0:00:00
Installing collected packages: pyyaml, numpy

Successfully installed numpy-2.4.6 pyyaml-6.0.4
```

## guard-tests.log
```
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
test_代码里少那条参数探针会红 (test_check_docs_consistency.跨仓契约.test_代码里少那条参数探针会红) ... ok
test_代码里少那条退出码用例会红 (test_check_docs_consistency.跨仓契约.test_代码里少那条退出码用例会红) ... ok
test_体检不用平台那几处算入口会红 (test_check_docs_consistency.跨仓契约.test_体检不用平台那几处算入口会红) ... ok
test_体检里再写一遍入口路径会红 (test_check_docs_consistency.跨仓契约.test_体检里再写一遍入口路径会红)
体检里再写一遍：引擎挪了入口，体检就与真正调它的那条路对不上。 ... ok
test_参数函数里不是真入口会红 (test_check_docs_consistency.跨仓契约.test_参数函数里不是真入口会红) ... ok
test_口径一致时必须绿 (test_check_docs_consistency.跨仓契约.test_口径一致时必须绿) ... ok
test_图文编译通道手搓argv会红 (test_check_docs_consistency.跨仓契约.test_图文编译通道手搓argv会红)
定义了参数函数却不用——等于没有，用例核不到通道。 ... ok
test_少钉一个仓会红 (test_check_docs_consistency.跨仓契约.test_少钉一个仓会红) ... ok
test_平台少一个aim参数函数会红 (test_check_docs_consistency.跨仓契约.test_平台少一个aim参数函数会红)
aim 的 CLI 形状也得有唯一出处。 ... ok
test_平台少一个入口函数会红 (test_check_docs_consistency.跨仓契约.test_平台少一个入口函数会红) ... ok
test_平台那几处少一个aid参数函数会红 (test_check_docs_consistency.跨仓契约.test_平台那几处少一个aid参数函数会红) ... ok
test_平台那几处少一个参数函数会红 (test_check_docs_consistency.跨仓契约.test_平台那几处少一个参数函数会红)
CLI 形状要有唯一出处——散着拼迟早拼出两套。 ... ok
test_流水线拉的号与代码不一致会红 (test_check_docs_consistency.跨仓契约.test_流水线拉的号与代码不一致会红) ... ok
test_流水线里允许跳过会红 (test_check_docs_consistency.跨仓契约.test_流水线里允许跳过会红) ... ok
test_流水线里少设一个变量会红 (test_check_docs_consistency.跨仓契约.test_流水线里少设一个变量会红) ... ok
test_流水线里没有这个任务会红 (test_check_docs_consistency.跨仓契约.test_流水线里没有这个任务会红) ... ok
test_用例不调真引擎会红 (test_check_docs_consistency.跨仓契约.test_用例不调真引擎会红)
拿替身冒充真引擎——缝断了也不会红。 ... ok
test_用例不问真引擎的help会红 (test_check_docs_consistency.跨仓契约.test_用例不问真引擎的help会红)
不问真引擎，参数名对不对就没人核。 ... ok
test_用例手搓aid的编译参数会红 (test_check_docs_consistency.跨仓契约.test_用例手搓aid的编译参数会红)
手搓 argv 的话，通道把参数拼错了这个用例照样绿。 ... ok
test_用例手搓aiv的参数会红 (test_check_docs_consistency.跨仓契约.test_用例手搓aiv的参数会红)
手搓 argv 的话，通道把 CLI 形状拼错了用例照样绿。 ... ok
test_用例手搓对齐参数会红 (test_check_docs_consistency.跨仓契约.test_用例手搓对齐参数会红)
对齐/渲染/合成那几步平台自己拼参数，用例就核不到了。 ... ok
test_用例手搓闸门参数会红 (test_check_docs_consistency.跨仓契约.test_用例手搓闸门参数会红) ... ok
test_用例文件里少一条用例会红 (test_check_docs_consistency.跨仓契约.test_用例文件里少一条用例会红) ... ok
test_用例自己找流水线会红 (test_check_docs_consistency.跨仓契约.test_用例自己找流水线会红) ... ok
test_用例自己拼环境变量会红 (test_check_docs_consistency.跨仓契约.test_用例自己拼环境变量会红)
环境变量少一条，aiv 悄悄读错——缝断在通道里测不出来。 ... ok
test_规范里不说aid的形状会红 (test_check_docs_consistency.跨仓契约.test_规范里不说aid的形状会红) ... ok
test_规范里不说入口路径只有一处会红 (test_check_docs_consistency.跨仓契约.test_规范里不说入口路径只有一处会红) ... ok
test_规范里不说形状只有一处会红 (test_check_docs_consistency.跨仓契约.test_规范里不说形状只有一处会红) ... ok
test_规范里少写一条用例会红 (test_check_docs_consistency.跨仓契约.test_规范里少写一条用例会红) ... ok
test_规范里少写那条人格体检用例会红 (test_check_docs_consistency.跨仓契约.test_规范里少写那条人格体检用例会红) ... ok
test_规范里少写那条参数探针会红 (test_check_docs_consistency.跨仓契约.test_规范里少写那条参数探针会红) ... ok
test_规范里少写那条退出码用例会红 (test_check_docs_consistency.跨仓契约.test_规范里少写那条退出码用例会红) ... ok
test_规范里没写不许跳过会红 (test_check_docs_consistency.跨仓契约.test_规范里没写不许跳过会红) ... ok
test_规范里没有跨仓契约这一节会红 (test_check_docs_consistency.跨仓契约.test_规范里没有跨仓契约这一节会红) ... ok
test_规范里的号与代码不一致会红 (test_check_docs_consistency.跨仓契约.test_规范里的号与代码不一致会红) ... ok
test_说明文档不写这个任务会红 (test_check_docs_consistency.跨仓契约.test_说明文档不写这个任务会红) ... ok
test_通道手搓argv会红 (test_check_docs_consistency.跨仓契约.test_通道手搓argv会红)
定义了参数函数却不用——等于没有，用例核不到通道。 ... ok
test_口径一致时必须绿 (test_check_docs_consistency.退出码口径.test_口径一致时必须绿) ... ok
test_口径文件缺一个函数会红 (test_check_docs_consistency.退出码口径.test_口径文件缺一个函数会红) ... ok
test_失败说明不传口径会红 (test_check_docs_consistency.退出码口径.test_失败说明不传口径会红)
口径没传进来，那一步的报错就只剩一个数字。 ... ok
test_失败说明只报数字会红 (test_check_docs_consistency.退出码口径.test_失败说明只报数字会红) ... ok
test_模块没注册会红 (test_check_docs_consistency.退出码口径.test_模块没注册会红) ... ok
test_规范里不说退出码口径会红 (test_check_docs_consistency.退出码口径.test_规范里不说退出码口径会红) ... ok
test_规范里少写一份口径会红 (test_check_docs_consistency.退出码口径.test_规范里少写一份口径会红) ... ok
test_通道用错口径会红 (test_check_docs_consistency.退出码口径.test_通道用错口径会红)
用错一份比不用更糟：把「内容不合格」说成「命令写错了」。 ... ok

----------------------------------------------------------------------
Ran 260 tests in 3.539s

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
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m    Finished[0m `test` profile [unoptimized] target(s) in 51.28s
[1m[92m     Running[0m unittests src/lib.rs (target/debug/build/v-people-desktop/0a609f9117076e4f/out/v_people_desktop_lib-0a609f9117076e4f)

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

[1m[92m     Running[0m unittests src/main.rs (target/debug/build/v-people-desktop/23eb0a529e64d2a0/out/v_people_desktop-23eb0a529e64d2a0)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests/artifact_feedback.rs (target/debug/build/v-people-desktop/8e5f5ca34a5c98bc/out/artifact_feedback-8e5f5ca34a5c98bc)

running 3 tests
test 编辑不存在的产物会报错 ... ok
test 编辑作品不动原产物 ... ok
test 编辑作品会产生一条反馈事件 ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s

[1m[92m     Running[0m tests/backup_commands.rs (target/debug/build/v-people-desktop/66cb5ba2a835f4dc/out/backup_commands-66cb5ba2a835f4dc)

running 5 tests
test 恢复不存在的备份会报错 ... ok
test 备份里带着真实数据 ... ok
test 恢复新版本的备份会被挡住并说清原因 ... ok
test 恢复要重启之后才生效 ... ok
test 能建备份也能列出来 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.47s

[1m[92m     Running[0m tests/chat_commands.rs (target/debug/build/v-people-desktop/7840c21b0fa9a650/out/chat_commands-7840c21b0fa9a650)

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

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.63s

[1m[92m     Running[0m tests/creation_commands.rs (target/debug/build/v-people-desktop/988d38dfbe8ae809/out/creation_commands-988d38dfbe8ae809)

running 9 tests
test 不是音色的供应方不算音色 ... ok
test 停用的音色供应方不算配了 ... ok
test 没有生效人格就不许起创作 ... ok
test 体检前先把身份契约导出来 ... FAILED
test 空的任务标识不许重跑 ... ok
test 没配音色时体检要说出缺哪一项 ... FAILED
test 设置页配的音色密钥引用要认 ... ok
test 空的创作请求当场被拒 ... ok
test 起了创作就有任务行 ... ok

failures:

---- 体检前先把身份契约导出来 stdout ----

thread '体检前先把身份契约导出来' (7312) panicked at apps/desktop/src-tauri/tests/creation_commands.rs:115:5:
体检前要导出身份契约
stack backtrace:
   0: __rustc::rust_begin_unwind
   1: core::panicking::panic_fmt
   2: creation_commands::体检前先把身份契约导出来
   3: creation_commands::体检前先把身份契约导出来::{closure#0}
   4: <creation_commands::体检前先把身份契约导出来::{closure#0} as core::ops::function::FnOnce<()>>::call_once
note: Some details are omitted, run with `RUST_BACKTRACE=full` for a verbose backtrace.

---- 没配音色时体检要说出缺哪一项 stdout ----

thread '没配音色时体检要说出缺哪一项' (7315) panicked at apps/desktop/src-tauri/tests/creation_commands.rs:134:5:
身份契约导不出来：契约写不出去：读不到 aim 的模型形状规则 /tmp/不存在的-aim/rules/model-schema.json：No such file or directory (os error 2)（aim 仓配对了吗）
stack backtrace:
   0: __rustc::rust_begin_unwind
   1: core::panicking::panic_fmt
   2: creation_commands::没配音色时体检要说出缺哪一项
   3: creation_commands::没配音色时体检要说出缺哪一项::{closure#0}
   4: <creation_commands::没配音色时体检要说出缺哪一项::{closure#0} as core::ops::function::FnOnce<()>>::call_once
note: Some details are omitted, run with `RUST_BACKTRACE=full` for a verbose backtrace.


failures:
    体检前先把身份契约导出来
    没配音色时体检要说出缺哪一项

test result: FAILED. 7 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.41s

[1m[91merror[0m: test failed, to rerun pass `-p v-people-desktop --test creation_commands`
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
[32m✓ built in 2.03s[39m
[1m[92m   Compiling[0m vp-common v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-common)
[1m[92m   Compiling[0m v-people-desktop v0.1.0 (/home/runner/work/v-people/v-people/apps/desktop/src-tauri)
[1m[92m   Compiling[0m vp-domain v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-domain)
[1m[92m   Compiling[0m vp-persona-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-persona-runtime)
[1m[92m   Compiling[0m vp-provider v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-provider)
[1m[92m   Compiling[0m vp-expression-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-expression-runtime)
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-agent-runtime)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-governance-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-memory-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-task-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-executor-runtime)
[1m[92m   Compiling[0m vp-application v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-application)
[1m[92m   Compiling[0m vp-storage v0.1.0 (/home/runner/work/v-people/v-people/crates/vp-storage)
[1m[92m    Finished[0m `release` profile [optimized] target(s) in 1m 09s
       Built application at: /home/runner/work/v-people/v-people/target/release/v-people-desktop
        Info Patching /home/runner/work/v-people/v-people/target/release/v-people-desktop with bundle type information: deb
    Bundling v-people_0.1.0_amd64.deb (/home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb)
    Finished 1 bundle at:
        /home/runner/work/v-people/v-people/target/release/bundle/deb/v-people_0.1.0_amd64.deb (8.18 MiB)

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
[32m✓ built in 1.40s[39m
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

 [32m✓[39m src/app/router.test.tsx [2m([22m[2m10 tests[22m[2m)[22m[32m 180[2mms[22m[39m
 [32m✓[39m src/app/assetProtocol.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 3[2mms[22m[39m
 [32m✓[39m src/services/setup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/backup.test.ts [2m([22m[2m3 tests[22m[2m)[22m[32m 4[2mms[22m[39m
 [32m✓[39m src/services/diagnostics.test.ts [2m([22m[2m2 tests[22m[2m)[22m[32m 5[2mms[22m[39m
 [32m✓[39m src/services/home.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 3[2mms[22m[39m
 [32m✓[39m src/services/help.test.ts [2m([22m[2m1 test[22m[2m)[22m[32m 3[2mms[22m[39m

[2m Test Files [22m [1m[32m37 passed[39m[22m[90m (37)[39m
[2m      Tests [22m [1m[32m408 passed[39m[22m[90m (408)[39m
[2m   Start at [22m 18:43:33
[2m   Duration [22m 31.59s[2m (transform 1.24s, setup 1.76s, import 3.60s, tests 14.31s, environment 8.69s)[22m

```

## windows-test.log
```
[1m[92m   Compiling[0m vp-agent-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-agent-runtime)
[1m[92m   Compiling[0m vp-governance-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-governance-runtime)
[1m[92m   Compiling[0m vp-memory-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-memory-runtime)
[1m[92m   Compiling[0m vp-knowledge-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-knowledge-runtime)
[1m[92m   Compiling[0m vp-executor-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-executor-runtime)
[1m[92m   Compiling[0m vp-task-runtime v0.1.0 (D:\a\v-people\v-people\crates\vp-task-runtime)
[1m[92m   Compiling[0m vp-storage v0.1.0 (D:\a\v-people\v-people\crates\vp-storage)
[1m[92m   Compiling[0m vp-application v0.1.0 (D:\a\v-people\v-people\crates\vp-application)
[1m[92m    Finished[0m `test` profile [unoptimized] target(s) in 1m 01s
[1m[92m     Running[0m unittests src\lib.rs (target\debug\build\v-people-desktop/4b8357761fd63e01\out\v_people_desktop_lib-4b8357761fd63e01.exe)

running 7 tests
test credentials::tests::文件不存在不算错误 ... ok
test credentials::tests::格式不对要说清是哪个文件 ... ok
test credentials::tests::空的段落也能读 ... ok
test credentials::tests::读出_minimax_的凭据 ... ok
test provider::tests::环境变量形式的引用能解析出来 ... ok
test provider::tests::环境变量没设时解析不出来 ... ok
test provider::tests::钥匙串形式的引用不乱猜 ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

[1m[92m     Running[0m unittests src\main.rs (target\debug\build\v-people-desktop/c58f204cba916e02\out\v_people_desktop-c58f204cba916e02.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

[1m[92m     Running[0m tests\artifact_feedback.rs (target\debug\build\v-people-desktop/dccf506b87eff782\out\artifact_feedback-dccf506b87eff782.exe)

running 3 tests
test 编辑不存在的产物会报错 ... ok
test 编辑作品不动原产物 ... ok
test 编辑作品会产生一条反馈事件 ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.70s

[1m[92m     Running[0m tests\backup_commands.rs (target\debug\build\v-people-desktop/c3fdb2ec683ce1db\out\backup_commands-c3fdb2ec683ce1db.exe)

running 5 tests
test 恢复不存在的备份会报错 ... ok
test 备份里带着真实数据 ... ok
test 恢复新版本的备份会被挡住并说清原因 ... ok
test 恢复要重启之后才生效 ... ok
test 能建备份也能列出来 ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.08s

[1m[92m     Running[0m tests\chat_commands.rs (target\debug\build\v-people-desktop/7b4572d9683a09a5\out\chat_commands-7b4572d9683a09a5.exe)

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

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 6.77s

[1m[92m     Running[0m tests\creation_commands.rs (target\debug\build\v-people-desktop/99f4b7c77a8f5e38\out\creation_commands-99f4b7c77a8f5e38.exe)

running 9 tests
test 不是音色的供应方不算音色 ... ok
test 停用的音色供应方不算配了 ... ok
test 没有生效人格就不许起创作 ... ok
test 体检前先把身份契约导出来 ... FAILED
test 没配音色时体检要说出缺哪一项 ... FAILED
test 空的任务标识不许重跑 ... ok
test 设置页配的音色密钥引用要认 ... ok
test 空的创作请求当场被拒 ... ok
test 起了创作就有任务行 ... ok

failures:

---- 体检前先把身份契约导出来 stdout ----

thread '体检前先把身份契约导出来' (5720) panicked at apps\desktop\src-tauri\tests\creation_commands.rs:115:5:
体检前要导出身份契约
stack backtrace:
   0: std::panicking::panic_handler
             at /rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/library/std\src\panicking.rs:676
   1: core::panicking::panic_fmt
             at /rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/library/core\src\panicking.rs:80
   2: creation_commands::main
   3: std::rt::lang_start::<std::process::ExitCode>
   4: creation_commands::main
   5: core::ops::function::FnOnce::call_once
             at /rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/library/core\src\ops\function.rs:250
note: Some details are omitted, run with `RUST_BACKTRACE=full` for a verbose backtrace.

---- 没配音色时体检要说出缺哪一项 stdout ----

thread '没配音色时体检要说出缺哪一项' (2332) panicked at apps\desktop\src-tauri\tests\creation_commands.rs:134:5:
身份契约导不出来：契约写不出去：读不到 aim 的模型形状规则 /tmp/不存在的-aim\rules\model-schema.json：The system cannot find the path specified. (os error 3)（aim 仓配对了吗）
stack backtrace:
   0: std::panicking::panic_handler
             at /rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/library/std\src\panicking.rs:676
   1: core::panicking::panic_fmt
             at /rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/library/core\src\panicking.rs:80
   2: creation_commands::main
   3: std::rt::lang_start::<std::process::ExitCode>
   4: creation_commands::main
   5: core::ops::function::FnOnce::call_once
             at /rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/library/core\src\ops\function.rs:250
note: Some details are omitted, run with `RUST_BACKTRACE=full` for a verbose backtrace.


failures:
    体检前先把身份契约导出来
    没配音色时体检要说出缺哪一项

test result: FAILED. 7 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.28s

[1m[91merror[0m: test failed, to rerun pass `-p v-people-desktop --test creation_commands`
```

