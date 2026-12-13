# CI 流水线

这份文档说明 `.github/workflows/ci.yml` 现在实际跑什么、覆盖到哪里、哪里还有缺口。

它是一份**说明**，不是事实来源。流水线本身的定义以 `.github/workflows/ci.yml` 为准；
两者对不上时，以 yml 为准，并且回来改这份文档。

## 触发条件

| 事件 | 条件 |
|---|---|
| `push` | 推到 `main` |
| `pull_request` | 目标分支是 `main` |
| `workflow_dispatch` | 手动触发 |

**并发**：并发组按 `github.workflow` + `github.ref` 划分，`cancel-in-progress: true`。
同一个分支上有新推送时，旧的运行会被掐掉，不排队。

**权限**：工作流默认 `contents: read`；只有 `report` 这个 job 单独提到 `contents: write`
（它要往 `ci/status` 分支推报告）。其余 job 没有写权限。

**环境变量**：全流程 `CARGO_TERM_COLOR=always`、`RUST_BACKTRACE=1`。

**仓库秘密**：`ENGINE_REPOS_TOKEN`——`engine-contract` job 要拉 aid 与 aiv
两个私有引擎仓，没有它这个 job 就红（读权限即可的 personal access token）。
在仓库的 `Settings → Secrets and variables → Actions` 里加。
**没配会红，不是跳过**：跨仓契约没跑与跑过了，不能都长成绿的。

## 九个 job

```
push / PR → main
   ├─ rust             Rust 测试                       ~2 min
   ├─ frontend         前端类型检查与测试              ~1 min
   ├─ docs             文档一致性守卫                  ~7 s
   ├─ lint             clippy 门禁 + rustfmt 报告       ~5 min
   ├─ audit            依赖漏洞审计                    ~1 min
   ├─ release          桌面安装包打包（Linux）          ~10 min
   ├─ release-windows  桌面安装包打包（Windows）        ~20 min
   ├─ engine-contract  真引擎的跨仓契约                ~3 min
   └─ report           流水线结果汇总（等前八个跑完，无论成败）
```

八个检查互相独立，可以并行；`report` 等它们全跑完再汇总。

### rust —— Rust 测试

- runner：`ubuntu-latest`，超时 90 分钟。
- 装 Tauri 2 的 Linux 系统依赖：`build-essential`、`curl`、`wget`、`file`、
  `libwebkit2gtk-4.1-dev`、`libxdo-dev`、`libssl-dev`、
  `libayatana-appindicator3-dev`、`librsvg2-dev`。
  少了这些，桌面壳 crate（`apps/desktop/src-tauri`）编译不过。
- 工具链：`stable`（仓库声明 `rust-version = 1.90`）。
- 缓存：`Swatinem/rust-cache`，workspace 根目录 → `target`。
- **前端资源占位目录**：先建 `apps/desktop/dist/index.html`。
  Tauri 的 `generate_context!` 在 release 构建下会把前端产物嵌进去，
  放一个占位目录是为了让全新检出也能编译通过（CI 只跑 debug 测试）。
- **锁文件校验**：`cargo metadata --locked`——锁文件跟清单对不上就在这里报错。
- 跑 `cargo test --workspace --locked`。
- 日志 `tee` 到 `rust-test.log`，无论成败都作为 artifact 上传（保留 7 天）。

当前规模：**14 个 crate 全在 workspace 里**（含桌面壳）。本机跑得动的那部分
**112 个测试二进制、1683 个用例**全绿；**桌面壳另有 227 个用例**，
本机编不了它（缺 glib-2.0 与 webkit2gtk），由 CI 跑——每次运行的实际总数
见 `ci/status` 分支的 `ci-status.md`。

### frontend —— 前端类型检查与测试

- runner：`ubuntu-latest`，超时 30 分钟，工作目录 `apps/desktop`。
- Node.js 22，npm 缓存按 `apps/desktop/package-lock.json` 走。
- `npm ci` 装依赖（锁文件严格生效）。
- 三步依次跑，每步的结论单独记进 job 输出：`npm run typecheck`（`tsc --noEmit`）、
  `npm run test`（`vitest run`）、`npm run build`（`tsc --noEmit && vite build`）。
- 三份日志都 `tee` 出来上传。

当前规模：**37 个测试文件、415 个用例**全绿，生产构建产物约 402 kB（gzip 121 kB）。

> `npm run build` 本身已经含 `tsc --noEmit`，所以 `typecheck` 那一步等于跑了两遍。
> 多花十几秒，不是 bug。

### docs —— 文档一致性守卫

- runner：`ubuntu-latest`，超时 15 分钟。
- Python 3.12（脚本只用标准库，没有第三方依赖，也没有 `requirements.txt`）。
- 跑 `python tools/check-docs-consistency.py --cross`。
- **再跑守卫脚本自己的测试**：`python -m unittest discover -s tools -p 'test_*.py'`。
- 日志同样 `tee` 出来上传（两份：守卫的与测试的）。

这一道检查是本仓库的"文档测试"。仓库没有文档的单元测试，但设计文档之间存在大量
**跨文档契约**：同一个枚举在 `docs/kernel.md` 和 `docs/ui.md` 里必须同名同义，同一张表清单在两处
必须逐名对齐，章节交叉引用必须指向真实存在的章节，README 验收表里勾上的每一项在源码里
必须能找到对应的东西。

**守卫自己也要有人验**。守卫是 8000 行 Python，是仓库里最复杂的单个文件，
它一度零测试——它一旦有 bug，就变成"永远通过"的假守卫。2026-12-05 那次合并在 README
里留下一行冲突标记，1120 项守卫全绿，一点都没报，就是这么漏过去的。

> **测试这道不能省**：`unittest discover` 找不到用例时报的是 `Ran 0 tests` 加一个 `OK`
> ——**绿灯**。测试文件被删掉，跑测试照样"通过"。所以"跑测试"不等于"有测试"，
> 得由守卫的第 85 组判据盯住文件在不在、用例数够不够、关键用例还在不在。

**还有一半**：第 85 组查的是「测试在不在」，**没人查「有没有人跑它」**。
把 CI 里那条 `unittest discover` 删掉，测试文件照样在、照样有那几百条用例，
第 85 组照样绿——而一条用例都不会执行。这是假绿灯的另一张脸。
所以有第 86 组判据：它查 CI 的 docs job 里跑着
「`unittest discover ... | tee guard-tests.log`」、查 `guard-tests.log` 在上传清单里、
查 `docs/ci.md` 写着这道检查。

> 第 86 组自己踩过一次坑：一开始它全文搜 `unittest discover`，
> 结果 CI 文件里那句**注释**（"`unittest discover` 找不到用例时……"）
> 就把整条判据骗过了——命令删掉，守卫照样绿。
> 这正是本仓库早就记着的那个坑：**同名成员骗过全文搜索**。
> 现在它只认**命令行**（跳过注释），而且要求 `tee` 与 `unittest discover`
> **在同一行**——命令删了、tee 删了、日志不上传了，三种情况都报红。

当前规模：守卫有 122 组判据，一次跑完；项数见运行输出（`OK: N 项检查全部通过`）。

### lint —— 静态检查

- runner：`ubuntu-latest`，超时 45 分钟。
- 同样要装 Tauri 的 Linux 系统依赖、同样要放前端占位目录——
  clippy 也会编译桌面壳 crate，`generate_context!` 照样要前端产物。
- 工具链 `stable`，额外装 `clippy`、`rustfmt` 两个组件。
- **clippy 当门禁**：`cargo clippy --workspace --all-targets --locked -- -D warnings`，
  有告警直接红。仓库 14 个 crate 当前全部干净。
  这道门禁第一次跑就抓出 7 处告警（clippy 1.100 新增的 `chunks_exact_to_as_chunks`
  等），已经修掉了——所以**本地 clippy 版本要比 CI 老**也能过门禁：
  本机 1.91 干净，CI 的 1.100 会红。改代码前先 `rustup update stable`。
- **rustfmt 只报告不拦截**：`cargo fmt --all --check` 的差异写进 `rustfmt.log`，
  这一步 `continue-on-error`，不会让流水线变红，差异条数记进汇总报告。
- 两份日志一起上传（artifact 名 `lint-log`）。

> 为什么 fmt 不设门禁：仓库现在的写法是手写的，**跟 rustfmt 有 1085 处出入**
> （中文标识符按字宽算，rustfmt 按显示宽度算，两边对不齐；调 `max_width` 试过，
> 50–200 都没有能一次对上的值）。硬卡 fmt 会让流水线当场变红，收益不抵代价。
> 什么时候把这 1085 处重排掉、正式设门禁，单独排一次。
>
> 这个数是 CI 上的实测值（rustfmt 1.100）：每次运行的报告里都会带上当次的差异条数。
> 换工具链版本这个数会变，所以别把它当常量——以报告里的为准。

### audit —— 依赖漏洞审计

- runner：`ubuntu-latest`，超时 30 分钟。
- **Rust 侧**：`cargo audit`（用 `taiki-e/install-action` 装二进制），扫 `Cargo.lock`。
  忽略名单在 `.cargo/audit.toml`，每一条都写了原因。
  名单之外任何一条漏洞都会让 CI 变红。
- **前端侧**：`npm audit --registry=https://registry.npmjs.org --audit-level=high`。
  显式指定官方 registry 是因为部分镜像站不实现 audit 接口，走镜像只会报错不给结论。
  `npm audit` 需要装好的依赖树，所以这一步前面先跑 `npm ci`。
- 两份日志一起上传（artifact 名 `audit-log`）。

当前状态：Rust 侧 0 条漏洞（忽略名单外）、4 条警告（`chrono`、`proc-macro-error`、
`ttf-parser`、`glib` 未维护或 unsound，上游没给修复版本，只记录不拦截）；
前端侧 0 条漏洞。

> 忽略名单里现在有一条：`RUSTSEC-2026-0459`——`rusqlite 0.37` 带的
> `libsqlite3-sys 0.35` 内置 SQLite 命中 CVE-2026-119375（中危）。
> 修它要升 `rusqlite` 到 0.41，而上游在 0.41 删掉了 `u64` 的 `ToSql` 实现，
> 存储层得跟着改类型。这不是改一行依赖的事，等存储层迁移时一并处理。

### release —— 桌面安装包打包

- runner：`ubuntu-latest`，超时 60 分钟。
- Tauri 的 Linux 系统依赖 + Rust 工具链 + Node.js 22（npm 缓存照旧）。
- **锁文件校验**：`cargo metadata --locked`（`tauri build` 自己跑 cargo，
  不接受 `--locked`，所以在这里先确认锁文件是准的）。
- `npm ci` 装前端依赖，然后 `npm run desktop:build -- --ci --bundles deb`。
  `tauri build` 会先跑 `beforeBuildCommand`（`npm run build`），**真的**把前端产物
  构建出来再嵌进二进制——这正是这条 job 要验的东西。
- 产物在 `target/release/bundle/deb/*.deb`，作为 artifact `desktop-bundle-linux`
  上传（保留 14 天）。上传用 `if-no-files-found: error`，
  没打出安装包就当失败，不会悄悄放过。
- 打包日志单独上传（artifact 名 `release-log`）。

> 这条 job 是 2026-11-30 加的。在那之前，**交付给用户的二进制在 CI 里一次都没被构建过**：
> 图标缺失、bundle 配置写错、release 下 `generate_context!` 嵌前端出问题，
> 只能等装到机器上才炸。现在每次 PR 都会真的打一次包。
>
> 覆盖：Linux 的 `.deb` 与 Windows 的 NSIS 都在流水线里产出
> （`release` 与 `release-windows` 两个 job），README 验收表里两条都勾了。
> 本轮的目标平台是 Windows 与 Linux
> （首发平台由 macOS 改过来，见 `docs/v-people-single-machine-architecture-v1.2.md` §12），
> macOS 不在本轮范围。

### release-windows —— 桌面安装包打包（Windows）

- runner：`windows-latest`，超时 90 分钟。
- 工具链：`stable`（MSVC 主机工具链，runner 自带 Build Tools）、
  Node.js 22（npm 缓存照旧）。Windows 不装 apt 那套系统依赖——
  WebView2 与 MSVC 链接器 runner 上已经有了。
- **锁文件校验**：`cargo metadata --locked`（跟 Linux 那一路一样，
  `tauri build` 自己跑 cargo，不接受 `--locked`）。
- **前端资源占位目录**：跟 `rust` job 一样先放一个占位 `dist/index.html`——
  这一步是给桌面壳的用例用的，release 构建下 `generate_context!`
  会把前端产物嵌进去。
- **桌面壳的用例在 Windows 上跑一遍**（`cargo test -p v-people-desktop`）：
  那 227 个用例里有路径、权限与进程相关的断言，**Linux 上的绿不代表
  Windows 上的绿**——平台差异只有在本平台上跑才暴露。
  仓库其余 13 个 crate 的用例仍只在 Linux 上跑（见「已知缺口」第 2 条）。
- **打包**：`npm run desktop:build -- --ci --bundles nsis`，
  产物在 `target/release/bundle/nsis/*.exe`（工作区在仓库根时）
  或 `apps/desktop/src-tauri/target/release/bundle/nsis/*.exe`，
  两个路径都写进上传清单。artifact 名 `desktop-bundle-windows`，
  保留 14 天，上传用 `if-no-files-found: error`——
  **没打出安装包就当失败**，不会悄悄放过。
- 打包日志与用例日志一起上传（artifact 名 `release-windows-log`）。

> **为什么单独一个 job 而不是矩阵**：矩阵里 Linux 与 Windows 的依赖、
> bundle 类型、产物路径全都不一样，用 `include` 塞进矩阵反而难读；
> 而且 Windows 这一段还要多跑一遍桌面壳的用例，那不是「同一件事的两种平台」。
>
> **NSIS 从哪儿来**：Tauri 打包时自己下载（`tauri` 的 bundler 会拉
> NSIS 工具链），runner 上不用预装。

### engine-contract —— 真引擎的跨仓契约

- runner：`ubuntu-latest`，超时 30 分钟。
- **它核什么**：平台与 aim / aid / aiv 的缝——平台写出的母稿树、
  身份契约与骨架，要能被**真的引擎**认；引擎的退出码，
  平台也得按各自那份口径说话。四十条用例：
  aid 的闸门认母稿树、aid 编得出内容单元、aid 的脚本认平台给的参数、
  aid 的闸门用契约层那套退出码、aim 的体检读得懂 `model.json`、
  aim 的体检有它自己那套退出码、aiv 派生得出口播稿、
  aiv 体检得过平台派生的口播稿、aiv 每条子命令都认平台给的参数、
  aiv 的派生用契约层那套退出码、aiv 的人格体检有它自己那套退出码、
  aiv 的能力目录说得出平台与适配命令、aiv 的适配命令探针要有依据、
  aid 的能力探针认平台真调的脚本、aim 的能力探针探得着体检命令、
  aid 的运行信封交得出状态与产物、
  aim 的运行信封交得出体检报告、
  平台的母稿树照着 aid 的形状写、平台写出来的稿子编得出内容单元、
  撞保留名的稿平台自己就拦住、aid 改了判据平台跟着改、
  两份规则对不上平台当场就停、平台写出来的稿子合 aid 声明的字段、
  发到微信的限额照 aid 声明的能力来、aid 改了限额平台跟着改、
  母稿的字段上限照 aid 声明的契约来、aid 改了字段上限平台跟着改、
  期目录的产物名照 aiv 声明的来、aiv 改了产物名平台跟着改、
  契约的形状版本照 aim 声明的来、aim 改了形状版本平台当场就红、
  档位词汇照 aiv 声明的来、aiv 改了档位词汇平台当场就红、
  骨架的形状照 aiv 声明的来、aiv 改了骨架的形状平台当场就红、
  字幕的宽度上限照 aiv 声明的来、aiv 改了字幕的宽度上限平台跟着改、
  平台写出来的稿子合 aid 声明的词表、aid 改了词表平台跟着改、
  钉住的地址就是钉住的那个仓
  （`docs/kernel.md` §2.12.6）。
- **用例跑的是平台自己那条路**：图文编译走 `图文编译通道`
  （通道已迁到 aid 的运行信封，§2.12.7——请求与 argv 走
  `编译请求` / `信封参数`）、身份体检走 `身份导出器`、
  aiv 那两步走通道自己的参数函数
  （`aiv流水线` / `派生参数` / `体检参数` / `aiv环境`），
  aid 两条脚本的行为用例走 `编译参数` / `校验参数` 直捣脚本。
  **手搓一遍 argv 的话，平台把参数拼错了这个用例照样绿**——
  缝断在通道里就测不出来。aid 与 aiv 的 CLI 形状因此各只有一处出处：
  通道与用例都从那儿取。
- **为什么不能只有假通道**：仓里的假通道与假引擎仓证明不了
  「平台与引擎的缝还对得上」——引擎挪了入口、改了退出码，
  假的一律照旧绿。引擎变了本仓要红，红在这里。
- **按钉住的地址与提交号拉引擎**：拉的是产品核对过的那一版
  （`docs/kernel.md` §2.12.3），不是各仓的 `main`——`main` 变了该由产品
  重新核对，不是本仓悄悄跟着变。地址与提交号在代码的常量、
  `docs/kernel.md` 的表、流水线里的 `git clone` 与 `git checkout` 四处必须一致
  （守卫第 93 与 107 组盯这个）。**地址与提交号是一对**：换地址就是换了仓，
  只换一半的话，契约跑的是另一个仓的同一段历史，看着一切正常，
  其实核的根本不是产品要用的那个引擎。
- **令牌**：aim 是公开仓，匿名能拉；aid 与 aiv 是私有仓，靠仓库秘密
  **`ENGINE_REPOS_TOKEN`**（读权限即可）。令牌走 `GIT_ASKPASS`，
  不进 URL、不进命令行、不进日志。
  **秘密没配这个 job 就红，不是跳过**——「没跑」与「跑过」不能都长成绿的。
  秘密在仓库的 `Settings → Secrets and variables → Actions` 里配。
- **依赖**：只装契约用到的那两个（`pyyaml>=6.0`、`numpy>=1.26`）——
  引擎的 `requirements/` 里还有 pycairo、pillow，那些是画画面用的，
  契约这一步不画。装少了会红，红了正好说明引擎的依赖变了。
- **不许跳过**：`VP_ENGINE_CONTRACT=必须`，少配一个变量用例就红。
  本地跑的时候不设这个变量，用例会跳过并**打印一句「没跑」**——
  跳过与跑过在报告里要分得出来。

### report —— 流水线结果汇总

- `needs: [rust, frontend, docs, lint, audit, release, release-windows, engine-contract]`，
  `if: always()`：前八个无论成败都跑。
- `continue-on-error: true`：汇总本身出问题不拖累流水线结论。
- 流程：下载各 job 的日志 → 切到 `ci/status` 分支 → 生成 `ci-status.md` → 提交推送。
- `ci-status.md` 里有一张结论表（任务 / 结论 / 关键步骤），
  后面是安装包清单（如果有）和各日志尾部 120 行。

## 结果回写：ci/status 分支

每次运行都会把结论写回仓库里的 `ci/status` 分支（`ci-status.md`）。
好处是不打开 GitHub 网页也能读到流水线结果，事后复盘也方便。

报告里区分两个东西：

- **job 结论**（`needs.<job>.result`）：`success` / `failure` / `cancelled` / `skipped`。
- **关键步骤结论**（`needs.<job>.outputs.<step>`）：具体哪一步挂了。
  例如 `cargo test = success`、`typecheck = success / vitest = success / build = success`、
  `clippy = success / rustfmt = failure（已知差异，只报告不拦截）`、
  `guard = success / guard tests = success`（守卫本身与守卫的测试是两个步骤，都要在表里）。

**推送会重试**：并发组按 ref 划分，`main` 的 push 与某个 PR 的运行可能同时改
`ci/status`，后推的那个会被远端拒绝。现在推送失败会自动同步远端、变基、再推，
最多重试 5 次（间隔递增）。`continue-on-error: true` 还在，但静默丢报告的概率小了。

## 本地等价命令

CI 跑的就是这些，本地可以逐条复现：

```bash
# Rust：全工作区测试（CI 的 rust job）
cargo test --workspace --locked

# Rust：静态检查（CI 的 lint job）
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all --check          # 只报告，不拦截

# 前端：CI 的 frontend job 三步
cd apps/desktop
npm ci
npm run typecheck
npm run test
npm run build

# 依赖审计（CI 的 audit job）
cargo audit
cd apps/desktop && npm audit --registry=https://registry.npmjs.org --audit-level=high

# 文档：CI 的 docs job
python3 tools/check-docs-consistency.py --cross

# 桌面安装包（CI 的 release job，Linux）
cd apps/desktop
npm run desktop:build -- --ci --bundles deb

# 桌面安装包（CI 的 release-windows job，Windows）
cd apps/desktop
npm run desktop:build -- --ci --bundles nsis

# 真引擎的跨仓契约（CI 的 engine-contract job）
# 四个变量都配了才跑；缺了就跳过并打印一句「没跑」。
# 想要「缺了就红」，再加 VP_ENGINE_CONTRACT=必须。
# VP_PYTHON 得带引擎脚本要的依赖（PyYAML、numpy 等）——
# 缺依赖时引擎把 ImportError 退出 1 报成 usage，红得像是请求拼错了。
VP_AIM_DIR=/path/to/aim \
VP_AID_DIR=/path/to/aid \
VP_AIV_DIR=/path/to/aiv \
VP_PYTHON=/path/to/python3.11 \
cargo test -p vp-application --test engine_contract
```

## 已知缺口

按严重程度排：

1. **安装包没有签名。** Windows 的 Authenticode 签名要证书，仓库里放不了——
   不签名也能装，只是系统会弹一句「未知发布者」。macOS 的公证同样要证书，
   而 macOS 已经不在本轮范围了。
2. **Rust 全量测试仍只跑 ubuntu-latest。** 桌面壳的用例在 Windows 上也跑
   （`release-windows` job），但其余 13 个 crate 的用例只有 Linux 一份。
   前端测试跑在 jsdom 上，碰不到真实 WebView 的差异。
3. **rustfmt 没有门禁。** 仓库当前写法与 rustfmt 有 1085 处出入（CI 实测），lint job 只报告不拦截。
   这些出入大多是**中文标识符的排序**（rustfmt 想把 CJK 排到 ASCII 前面，
   仓库的写法是 ASCII 在前、CJK 在后）与**手工换行**——不是笔误，
   所以新代码照仓库的写法写，别为了 fmt 把全仓重排一遍。
   clippy 是门禁，fmt 不是。
4. **没有覆盖率统计。** 1583 个 Rust 用例（还不算桌面壳那 227 个）不少，
   但没人知道哪块没盖到。
5. **守卫的测试只覆盖了几处要害。** 守卫自己的用例有 459 条，
   但守卫有 122 组判据——测的是最容易被悄悄改坏的地方（冲突标记、
   替换字符、截块辅助、`Report` 计数、CI 接线），不是全部判据。
   （这两个数由守卫第 85 组盯着：文档里写的数与守卫自己数出来的一致。）
6. **没有端到端测试。** 前端测的是 service 层和部分页面，没有真正驱动 Tauri 窗口的测试。
7. **依赖审计里压着一条漏洞。** `RUSTSEC-2026-0459` 记在 `.cargo/audit.toml` 里，
   修它要动存储层的类型，不是改一行依赖的事。
8. **没有覆盖率之外的门禁元数据。** 仓库里看不到 required checks / 分支保护的配置，
   也就无法确认这些 job 是否真的挡住了合并。
9. **安装包里没有引擎。** aim / aid / aiv 三个仓在平台外面（`docs/kernel.md` §2.12），
   `.deb` 里只有二进制、图标与用户手册。装完应用的人要另外装这三个仓与
   一个 3.7 以上的解释器。跨仓契约已经在 `engine-contract` job 里跑了
   （按钉住的地址与提交号拉引擎），但**装到用户机器上的那一版引擎**对不对得上，
   本仓管不了——那要靠应用里的「体检」那一节（`docs/kernel.md` §2.12.2）。
   三个仓的地址在用户手册 §2.5 里（aim 公开，aid 与 aiv 私有、要令牌）。
   另外这个 job 依赖仓库秘密 `ENGINE_REPOS_TOKEN`：秘密没配，job 就红。

## 改流水线时的注意事项

- **加 `tee` 的教训**：日志一定要 `tee` 到文件再上传。
  `npm run build 2>&1 | vite-build.log` 会把日志文件当成命令去执行——
  2026-11-28 踩过一次，CI 当场红了。
- **step 必须有 `id`**：`report` 依赖 `steps.<id>.outcome` 汇总结论，
  新增步骤想要出现在报告里，得给它加 `id` 并在 job 的 `outputs` 里透出来。
- **占位目录**：新增前端产物依赖时，记得同步 `apps/desktop/dist` 占位那一步，
  否则全新检出编译不过。
- **日志文件名要互不相同**：`report` 用 `merge-multiple: true` 下载所有 `*-log`，
  两个 artifact 里同名文件会互相覆盖。
- **忽略名单要写原因**：`.cargo/audit.toml` 里每一条都得写清楚为什么先放着，
  否则过几个月没人知道还能不能拖。
- **`unused dependency` 警告别急着删**：每个 crate 都声明了 `vp-common`，
  `crates/vp-application/tests/workspace_layout.rs` 的守卫要求这些依赖关系存在
  （对应 `docs/kernel.md` §8.1）。`vp-common` 现在还是空壳，所以 cargo 会说它没用——
  这是预期的，别为了消警告把依赖删了，守卫会红。
- **改完跑一遍守卫**：`python3 tools/check-docs-consistency.py --cross`。
  守卫会检查文档里的相对链接目标和源码标记，改了文档结构容易撞上。
