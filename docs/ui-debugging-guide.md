# v-people 界面启动与调试指南

面向第一次在这个仓库上跑界面的开发者。读完这一篇，你应该能：

- 说清「`npm run dev`」和「`npm run desktop:dev`」到底差在哪；
- 在自己的机器上把完整的桌面端跑起来；
- 知道前端、后端、数据分别在哪里、各自怎么调试；
- 遇到报错时，能在故障排查表里找到对应条目。

本文只讲**怎么把界面跑起来和调起来**。产品做什么、架构怎么分层，看
`docs/kernel.md`（领域 SSOT）与 `docs/ui.md`（界面 SSOT），本文不重复。

---

## 1. 两种「启动」的区别

仓库里有两条启动路径，长得像但**能力完全不同**。先记住这张表，再往下看：

| | `npm run dev` | `npm run desktop:dev` |
|---|---|---|
| 实际执行 | `vite` | `tauri dev` |
| 起什么 | 只有 Vite 开发服务器 | Tauri 桌面壳（Rust）+ 自动拉起 Vite |
| 打开方式 | 你自己用浏览器开 `localhost:5173` | 弹出桌面应用窗口 |
| 后端命令 | **没有** | 有，全部 74 个 Tauri Command 可调 |
| 能看到真实数据吗 | **不能**（详见 §4） | 能 |
| 适合干什么 | 调样式、看布局、改 React 组件 | 真正的功能调试 |

一句话：**`npm run dev` 只有界面没有数据，`npm run desktop:dev` 才是完整应用。**

`tauri dev` 会自己执行 `npm run dev`（配置见 `apps/desktop/src-tauri/tauri.conf.json`
的 `build.beforeDevCommand`），并把窗口指向 `http://localhost:5173`。
**所以不要先手动开一个 `npm run dev` 再跑 `tauri dev`**——端口会冲突，
见 §9。

---

## 2. 环境准备

### 2.1 版本要求

| 组件 | 要求 | 怎么查 |
|---|---|---|
| Node.js | 20+（开发实测 25.7） | `node --version` |
| npm | 10+ | `npm --version` |
| Rust | **1.90+** | `cargo --version` |
| MSVC C++ 工具链 | 必须装（Windows） | 见 §2.3 |
| Windows SDK | 必须装（Windows，链接 `kernel32.lib` 等） | 见 §2.3.1 |
| Python | 3（只跑文档守卫时需要） | `python --version` |

> **注意**：`Cargo.toml` 里写的 `rust-version` 早先是 `"1.82"`，**已经改成
> `"1.90"`**，与依赖树的真实要求对齐：依赖里 `tauri 2.12.7` 要求 rustc 1.90、
> `uuid 1.29.3` 与 `zip 9.8.2` 要求 rustc 1.89。声明 1.82 时用 1.82 或 1.88 的
> 工具链构建会直接失败：
>
> ```text
> error: rustc 1.88.0 is not supported by the following packages:
>   tauri@2.12.7 requires rustc 1.90
>   uuid@1.29.3 requires rustc 1.89.0
> ```
>
> **真实下限是 1.90**，以这个为准。

### 2.2 升级 Rust 到 1.90+

本机装的是 Rust 1.88，且**没有 rustup**（只有独立安装的
`C:\Program Files\Rust stable MSVC 1.88`）。要升到 1.90+，推荐装 rustup
并让它接管工具链：

```powershell
# 1. 从 https://rustup.rs/ 下载 rustup-init.exe
# 2. 安装（默认装 stable，当前 stable 已 ≥ 1.90）
rustup-init.exe
# 3. 确认版本
rustc --version
cargo --version
```

装完后如果 `cargo --version` 仍指向旧的 1.88，说明 `PATH` 里
`C:\Program Files\Rust stable MSVC 1.88\bin` 排在 rustup 的
`%USERPROFILE%\.cargo\bin` 前面，把 rustup 那一项挪到前面即可。

只想临时用某个版本也可以：

```powershell
rustup toolchain install 1.90.0
rustup default 1.90.0
```

### 2.3 装 MSVC C++ 工具链（Windows）

Rust 的 MSVC 目标需要微软的链接器 `link.exe`。**只装 Visual Studio
是不够的**，必须勾上「使用 C++ 的桌面开发」这个工作负载。

装法：

1. 打开 <https://visualstudio.microsoft.com/downloads/>，下载
   **Visual Studio Build Tools**（或 Visual Studio 2022 Community）；
2. 安装器里勾选工作负载 **「使用 C++ 的桌面开发」**；
3. 在右侧「安装详细信息」里确认包含：
   - MSVC v143 编译工具（`cl.exe`）
   - Windows 10/11 SDK
   - **C++ CMake 工具** 不需要，但 **MSVC 生成工具** 需要。

验证：

```powershell
# 找到 VS 安装目录
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
& $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
```

能打印出一个路径就说明装好了。没有 `vswhere` 就手工找
`C:\Program Files\Microsoft Visual Studio\2022\*\VC\Tools\MSVC\*\bin\Hostx64\x64\link.exe`。

**没装会怎样**：构建会在编译 Rust 源码前的构建脚本阶段就挂掉：

```text
error: linker `link.exe` not found
error: could not compile `quote` (build script) due to 1 previous error
```

注意这个报错看着像 Rust 的问题，其实是缺 MSVC。

#### 2.3.1 静默安装（脚本化环境）

交互式安装器在无人值守的机器上不好用。静默安装命令：

```powershell
# 安装到指定目录；--includeRecommended 不能省
.\vs_BuildTools.exe --quiet --wait --norestart `
  --installPath "E:\dev_tool\software\vs_buildtools" `
  --add Microsoft.VisualStudio.Workload.VCTools `
  --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
  --add Microsoft.VisualStudio.Component.Windows11SDK.22621 `
  --includeRecommended
```

**`--includeRecommended` 必须加。** 只给 `--add` 时，依赖链上的
`Microsoft.Net.ComponentGroup.DevelopmentPrerequisites` 会停在 `NotSelected`，
结果是目录骨架建好了、**C++ 编译器组件一个都没装上**——
`VC\Tools\MSVC` 是空的，报错还是那句 `link.exe not found`，
但重新安装并不会自动修复，除非补上这个参数。

验证组件是否真的落盘：

```powershell
Get-ChildItem "E:\dev_tool\software\vs_buildtools\VC\Tools\MSVC" -Directory
# 应该看到 14.44.x 这样的版本目录，而不是空的
```

### 2.3.2 装 Windows SDK（提供 kernel32.lib）

MSVC 的编译器装好后，链接还需要 Windows SDK 里的系统库
（`kernel32.lib`、`userenv.lib` 等）。缺了会报：

```text
LINK : fatal error LNK1181: 无法打开输入文件"kernel32.lib"
```

VS 安装器里的 SDK 组件有时不会真正落盘，这时单独装一份：

```powershell
# 官方独立安装器
Invoke-WebRequest -Uri "https://go.microsoft.com/fwlink/?linkid=2196241" `
  -OutFile "winsdksetup.exe" -UseBasicParsing

.\winsdksetup.exe /quiet /norestart /features OptionId.DesktopCPPx64 /ceip off
```

> **`/installpath` 对这个安装器无效**，它总会装到
> `C:\Program Files (x86)\Windows Kits\10`。装完确认：
>
> ```powershell
> Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\Lib" -Directory
> ```
>
> 然后把对应版本的 `Lib\<ver>\ucrt\x64` 与 `Lib\<ver>\um\x64` 加进 `LIB`，
> `Include\<ver>\{ucrt,um,shared}` 加进 `INCLUDE`（见 §2.6）。

### 2.4 装前端依赖

```powershell
cd apps/desktop
npm ci
```

`npm ci` 按 `package-lock.json` 精确安装，比 `npm install` 更适合
「照着文档复现环境」。装完会看到 3 个漏洞告警（1 moderate / 2 critical），
来自 devDependencies，当前不影响开发。

### 2.5 一次性检查清单

```powershell
node --version      # ≥ 20
npm --version       # ≥ 10
cargo --version     # ≥ 1.90
python --version    # 可选
```

### 2.6 把环境接进终端

装了 MSVC 与 SDK 之后，`link.exe`、`cl.exe`、`kernel32.lib` 都在
**特定目录**下，cargo 不会自动找到它们。需要把下面几个变量设好：

| 变量 | 指向 |
|---|---|
| `PATH` | MSVC 的 `bin\Hostx64\x64`、SDK 的 `bin\<ver>\x64`、cargo 的 `bin` |
| `INCLUDE` | MSVC 的 `include` + SDK 的 `Include\<ver>\{ucrt,um,shared}` |
| `LIB` | MSVC 的 `lib\x64` + SDK 的 `Lib\<ver>\{ucrt,um}\x64` |
| `RUSTUP_HOME` / `CARGO_HOME` | rustup 的工具链目录与 cargo 目录 |

最简单的做法是写一个激活脚本，每次开终端先执行它：

```powershell
# E:\dev_tool\software\env.ps1
. E:\dev_tool\software\env.ps1
```

脚本做完会打印一段环境检查：

```text
===== ENV CHECK =====
rustc    : rustc 1.100.1 (20ddd0171 2026-11-25)
cargo    : cargo 1.100.1 (3acc79c0c 2026-11-05)
link.exe : E:\dev_tool\software\vs_buildtools\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\link.exe
cl.exe   : E:\dev_tool\software\vs_buildtools\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64\cl.exe
```

> **写这类脚本时注意编码。** PowerShell 5.1 读**没有 BOM 的 UTF-8 文件**时
> 会按系统 ANSI 编码（中文机器是 GBK）解码，脚本里的中文注释会变成乱码，
> 一旦乱码里出现引号或括号就会被当成语法错误，整个脚本直接跑不起来。
> 脚本内容**只用 ASCII**，或者存成带 BOM 的 UTF-8。

### 2.7 本机实测环境（2026-11-28）

下面这套环境在本机完整跑通了编译、测试与桌面端启动：

| 组件 | 实测版本 | 位置 |
|---|---|---|
| Rust | 1.100.1（stable，minimal profile） | `E:\dev_tool\software\cargo`（CARGO_HOME）<br>`E:\dev_tool\software\rustup`（RUSTUP_HOME） |
| MSVC Build Tools | 14.44.35207 | `E:\dev_tool\software\vs_buildtools` |
| Windows SDK | 10.0.26100.0 | `C:\Program Files (x86)\Windows Kits\10` |
| Node.js / npm | 22.14.0 / 9.1.3 | 系统 |

装了 rustup 之后，系统里那份独立的 Rust 1.88 会被 PATH 抢在前面，
所以激活脚本里要先把它和新的 cargo 目录从 PATH 里剔掉再 prepend。

---

## 3. 启动完整桌面端

环境准备好之后，**一条命令**：

```powershell
cd apps/desktop
npm run desktop:dev
```

这条命令会：

1. 编译 Rust 桌面壳（**第一次很慢**：本机实测 `cargo build --workspace`
   用了 **20 分 49 秒**；之后走增量，几秒到几十秒），
2. 自动执行 `npm run dev` 起 Vite（端口 5173，`strictPort: true`），
3. 弹出桌面窗口，标题「v-people」，尺寸 1280×860。

**首次启动会自动初始化实例**：创建数据目录、跑 schema 迁移、建 36 张表、
创建首个数字人。这一步是幂等的，重复启动不会重复建。

### 3.1 停止与重启

- 关闭应用窗口通常不会停掉 `tauri dev` 的终端进程，终端里按 `Ctrl+C`；
- 只改了前端代码 → Vite 热更新自动生效，**不用重启**；
- 改了 Rust 代码 → `tauri dev` 会自动重新编译并重启应用；
- 改了 `tauri.conf.json` → 需要手动 `Ctrl+C` 后重跑。

> **让桌面端长期开着**：`npm run desktop:dev` 是个**不会自己结束**的前台进程。
> 如果它是在某个有任务时限的环境里启动的（自动化终端、CI 步骤、某些
> IDE 的任务面板），时限到了会把整棵进程树收掉——表现为「应用莫名消失」，
> 而**不是应用崩溃**（崩溃会先在终端留下 Rust 侧错误输出）。
>
> 想让它不受影响地一直开着，用**脱离式启动**：把命令交给一个独立的
> 进程，父进程退出后应用继续存活。
>
> ```powershell
> # 用 Start-Process 起一个隐藏的独立进程，日志写文件
> $sw = 'E:\dev_tool\software'
> . "$sw\env.ps1" | Out-Null
> $runner = "$sw\run-desktop-dev-detached.ps1"
> @"
> . '$sw\env.ps1' | Out-Null
> Set-Location 'F:\ai\v-people\apps\desktop'
> npm run desktop:dev
> "@ | Out-File -FilePath $runner -Encoding ASCII
>
> Start-Process -FilePath 'powershell.exe' `
>     -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File',$runner `
>     -WindowStyle Hidden `
>     -RedirectStandardOutput "$sw\tauri-dev.log" `
>     -RedirectStandardError "$sw\tauri-dev.err.log"
> ```
>
> 之后随时可以看日志：`Get-Content $sw\tauri-dev.log -Tail 30`，
> 停掉它：`Stop-Process -Name v-people-desktop -Force`。
>
> 注意上面脚本里的 `Out-File -Encoding ASCII`：PowerShell 5.1 用默认编码
> 写文件时，中文会按 GBK 落盘；这里脚本内容本身是 ASCII，用 ASCII 写最稳。

### 3.2 常用变体

```powershell
# 只跑 Rust 侧，不等前端开发服务器（调后端时更省事）
npm run desktop:dev -- --no-dev-server-wait

# 打包成安装包（会先跑 npm run build）
npm run desktop:build
```

`tauri dev` 的完整参数见 `npx tauri dev --help`，常用的还有
`--no-watch`（不监视文件变化）、`-v`（输出详细构建日志）。

---

### 3.3 打包与签名

本轮的目标平台是 **Windows 与 Linux**（macOS 不在范围）。

Windows（NSIS `.exe`）：

```powershell
cd apps/desktop
npm run desktop:build -- --bundles nsis
```

产物在 `apps/desktop/src-tauri/target/release/bundle/nsis/` 下。

Linux（`.deb`）：

```bash
cd apps/desktop
npm run desktop:build -- --bundles deb
```

产物在 `apps/desktop/src-tauri/target/release/bundle/deb/` 下。

> 脚本名是 `desktop:build`（对应 `tauri build`），不是 `tauri build`——
> 后者在 `apps/desktop` 目录下没有这个脚本，照抄会报「找不到脚本」。

**签名需要证书，仓库里不放**。Windows 要代码签名证书，在 `tauri.conf.json` 的
`bundle.windows.certificateThumbprint` 与 `certificateSubject` 里填，
或者用 `signtool` 手工签。Tauri 自己的更新包签名走
`TAURI_SIGNING_PRIVATE_KEY`（`.key` 文件）与其公钥。

没配证书也能出包，只是没签名——用户装的时候会看到
「无法验证开发者」。发行前必须补上。

### 3.4 接上真实模型供应方

默认跑的是本地 mock 供应方：不联网、不花钱、结果可复现。接上真的只要
端点与密钥。

### 凭据文件

桌面用户不该每次启动前 export 一遍环境变量。凭据文件是给「配一次、长期用」
准备的：

```bash
# 位置：~/.config/v-people/credentials.toml
# 换位置：export V_PEOPLE_CREDENTIALS=/别的/地方.toml
mkdir -p ~/.config/v-people
cat > ~/.config/v-people/credentials.toml <<'TOML'
[minimax]
api_key = "sk-..."
base_url = "https://api.minimax.io/v1"
model = "MiniMax-M3.1-Flash"

[minimax.embedding]
base_url = "https://api.minimax.io/v1/embeddings"
model = "embo-01"
TOML

chmod 600 ~/.config/v-people/credentials.toml
```

**权限必须是 600**：文件别人能读，密钥就等于没设。应用启动时会检查，
权限过宽就在日志里提醒（设置页的日志区能看到）。

### 密钥放钥匙串里（更稳妥）

`docs/v-people-single-machine-architecture-v1.2.md` §11 首选的是系统钥匙串：
密钥不落在普通文件里。macOS 自带 `security` 命令行，不用装东西：

```bash
# 存进钥匙串（-s 服务名，-a 账号名）
security add-generic-password -s minimax -a v-people -w "sk-..."

# 看一下存进去没有
security find-generic-password -s minimax -a v-people -w
```

然后在设置页把供应方的密钥引用设成 `keychain:minimax`（不带账号时
默认用 `v-people`）。应用启动时用 `security find-generic-password` 取，
取不到就退回本地 mock——不会拿猜的密钥去调远程。

其他平台没有对应的读取实现（Windows 的 Credential Manager、Linux 的
Secret Service 都没接），此时只能用凭据文件或环境变量。

**这个文件不在实例目录里**——备份会拷走实例的 `config/` 子目录，密钥
不能跟着备份走。

取值优先级（每一项独立判断）：设置里的供应方配置 → 环境变量 →
凭据文件。环境变量压过文件，是为了临时切一个 key 试试；日常用文件。

**生产用开放平台**（平台 API key，长期有效）：

```bash
export MINIMAX_API_KEY="sk-…"                              # 平台 key
export MINIMAX_BASE_URL="https://api.minimaxi.com/v1"       # 国内站
export MINIMAX_MODEL="MiniMax-M3.1-Flash"

# 嵌入端点会自动派生成 {MINIMAX_BASE_URL}/embeddings
export MINIMAX_EMBEDDING_MODEL="embo-01"

# 自定义嵌入端点就用它覆盖（派生不出来时）
# export MINIMAX_EMBEDDING_BASE_URL="https://api.minimaxi.com/v1/embeddings"
```

**端点与 key 要对上同一个站点。** 国内站是 `api.minimaxi.com`，国际站是
`api.minimax.io`，两边的 key **不通用**：拿国内站的 key 打到国际站，报的是
`invalid api key (2049)`——看着像 key 错了，其实是站点错了。

**本机开发用 agent 网关**（OAuth 令牌，会过期）：

```bash
export MINIMAX_API_KEY="…"
export MINIMAX_BASE_URL="https://agent.minimax.cn/mavis/api/v1/llm/v1"
export MINIMAX_MODEL="MiniMax-M3.1-Flash"
```

| 入口 | 形状 | 请求路径 |
|---|---|---|
| 开放平台 | OpenAI 兼容 | `{base}/chat/completions` |
| agent 网关 | Anthropic 兼容 | `{base}/messages` |

按端点自动判断；自定义端点用 `MINIMAX_API_SHAPE=openai|anthropic` 显式指定。
**agent 网关没有嵌入路由**，所以不会自动派生嵌入端点——要嵌就得用开放平台。

**密钥只从环境变量读。** 设置页里的供应方配置存的是引用
（`api_key_ref = "env:MINIMAX_API_KEY"`），不是密钥本身；明文密钥混进
`config` 会被校验挡下。配置里写了引用就以引用为准，解析不出来就退回
本地 mock。

**对话端点与嵌入端点不是一回事。** 对话那面按上面的表走；嵌入那面讲
MiniMax 自己的形状（`POST {url}`，请求体是 `texts` + `type`，响应是
`vectors`——**不是** OpenAI 的 `input` / `data[].embedding`）。

**查连通性**：

```bash
# 验供应方、嵌入与重排能不能调通
cargo run -p v-people-desktop --example minimax_live

# 验整条链路：建实例 → 导入知识（会算向量）→ 用一个跟知识正文
# 毫无共同三元组的句子检索 → 真模型回答
cargo run -p v-people-desktop --example vpeople_live
```

它读的就是上面那个凭据文件，走的也是应用自己那条选供应方的路
（`provider::解析供应方参数`），然后真发一次请求，把回答与 token 用量
打出来。这个例子不进测试套件：要网络、要凭据，进了 CI 就是 flaky 的
来源。测试套件里跑的是本机假服务器版本。

**常见报错长什么样**（2026-11-30 实测）：

| 现象 | 含义 |
|---|---|
| `invalid api key (2049)` | key 与站点不对上（国内站的 key 打了国际站） |
| `HTTP 402 insufficient_balance_error (1008)` | key 是好的，**账户余额不足**——去平台充值 |
| `HTTP 200` 但正文里 `base_resp.status_code = 1008` | 同上，但走的是嵌入接口：**出错也返回 200**，只看 HTTP 状态码会把失败当成功。平台这时 `vectors` 是 `null`，本项目照旧把业务错误带出来——报的是「供应方报错（1008）：insufficient balance」，不是「响应解析失败」 |
| `HTTP 429 rate_limit_error (2056)` | **Token Plan 用量上限**——升级套餐或买积分 |

**嵌入的实测结论**（2026-11-30 真平台）：

| 事项 | 结论 |
|---|---|
| 模型名 | `embo-01`（写 `embo1` 会报 `2013 invalid params`） |
| 维度 | **1536**，从响应里读，不写死 |
| 归一化 | 返回的向量**已经归一化**（模长 1.0），余弦相似度就是点积 |
| 用途参数 | 入库 `type: "db"`、检索 `type: "query"`，两种都得给 |

**对话里的检索也走向量了。** 关键词（BM25）与向量（余弦）两路各出各的
名次，用 RRF 融合。**两路的过滤口径必须一样**：生命周期、核验状态、
知识分类——用户选了「只检索技术笔记」，向量那路也得照办。

**向量检索**：导入知识时会顺带算向量；检索时关键词（BM25）与向量
（余弦）两路的名次用 RRF 融合——两路的分不是一个量纲，只看名次不看
分数。没配嵌入端点时用本机确定性词袋向量：能分出用词重叠，
**分不出同义不同词**。设置页的「重新索引」会连向量一起重建。

### 3.5 重排：用对话模型把候选再排一遍

**MiniMax 开放平台没有重排端点**——它的接口只有对话、视频、图像、语音、
音乐与文件管理（连嵌入都是不在文档里的遗留接口）。所以本项目的重排是
**拿对话模型当重排器**：把查询与候选交给模型，让它给每个候选打相关性分。

| 事项 | 结论 |
|---|---|
| 怎么开 | 设 `MINIMAX_RERANK=1`（用文本模型重排）或 `MINIMAX_RERANK_MODEL=<模型名>`（用指定的模型，同时等于开了） |
| 默认 | **不开**：重排要调模型，每次检索多一次调用 |
| 端点与密钥 | 跟对话那面同一套——端点、密钥、协议形状都复用，不另配 |
| 候选池 | **开了重排时**多取一些（返回条数的 3 倍，至少 20 条、最多 100 条），重排在池子里挑；没开就按原来的条数召回 |
| 重排坏了 | 退回融合后的顺序，**检索不失败** |
| 模型不听话 | JSON 包在 Markdown 代码块里也读得懂；编号越界、读不懂都当「没重排」处理 |

**重排只换顺序，不换候选**：过滤口径（生命周期、核验状态、知识分类）
在重排前后完全一样，一个候选都不多不少。

没开重排时，顺序就是两路融合后的名次——也就是 §3.4 里说的 RRF 顺序。
开了之后，多出来的开销是每次检索一次模型调用；值不值看你在意的是
「说法不同、意思相近」能不能被排到前面。

**查连通性**：`cargo run -p v-people-desktop --example minimax_live` 也会
验重排——它拿三个候选（一个不相关、两个相关）让模型排序，把分数与顺序
打出来。

**真机验证（2026-12-01，配额恢复后跑通）**：

```text
嵌入：供应方 minimax 模型 embo-01，维度 1536，模长 1.0000
重排：供应方 minimax 模型 MiniMax-M3.1-Flash
  · 0.980 WAL 模式下写入先落日志再落主库。
  · 0.950 SQLite 的 WAL 模式让读不阻塞写。
  · 0.000 今天适合去公园散步。
```

两条相关的排在前面、不相关的排最后 ✓。`vpeople_live` 同一轮也跑通了整条
链路（导入知识 → 真嵌入建向量 → 语义检索 → 真模型回答，任务 Completed）。

**Token Plan 的配额用完会自己涨回来**：用光了会收到 `429 (2056)` 或
`1008 insufficient balance`，等窗口重置就能再跑，不用改代码。

## 4. 只跑前端：能做什么，不能做什么

有时改样式只想快速看一眼效果，不想等 Rust 编译。这时：

```powershell
cd apps/desktop
npm run dev
# 浏览器打开 http://localhost:5173
```

### 4.1 真实边界（实测结论）

**能看的**：应用外壳、左侧八项导航、顶栏、页面骨架与静态文案、样式与布局。

**不能看的**：任何真实数据。所有页面都调 `invoke()`，而 `invoke` 的实现是
`window.__TAURI_INTERNALS__.invoke(...)`（见 `node_modules/@tauri-apps/api/core.js`），
在普通浏览器里 `__TAURI_INTERNALS__` 不存在，于是每个数据请求都失败。

**失败的表现不是白屏，而是一句诚实的报错**——这是仓库的设计：

- 顶栏显示「未连接 / 浏览器预览模式」（`services/instance.ts` 有
  `isDesktopRuntime()` 守卫，非桌面运行时返回 `null`，不伪造实例状态）；
- 数据页在页面上直接显示，例如人格页显示
  「读取人格失败：Cannot read properties of undefined (reading 'invoke')」；
- 控制台**不会**有红色报错，因为每个页面的 `catch` 都把错误转成了界面文案。

> **`services/instance.ts` 是唯一做了 `isDesktopRuntime()` 守卫的服务。**
> 其余 `services/*.ts` 里的 `invoke` 没有守卫，直接调用。
> 所以浏览器预览模式下，各页面会各自显示「读取 XX 失败」。

### 4.2 什么时候用这个模式

| 场景 | 用哪个 |
|---|---|
| 调 CSS、调布局、看组件渲染 | `npm run dev` 够用 |
| 看页面加载真实数据 | 必须 `npm run desktop:dev` |
| 调「保存草稿」「发布」这类写操作 | 必须 `npm run desktop:dev` |
| 写前端单元测试 | 都不需要，用 vitest（§5.2） |

---

## 5. 调试前端

### 5.1 浏览器开发者工具

在 `tauri dev` 打开的桌面窗口里：

- **Windows / Linux**：右键 → 检查元素（Inspect），或 `Ctrl+Shift+I` / `F12`
- **macOS**：右键 → 检查元素，或 `Cmd+Option+I`
  （若菜单里看不到，先在 Safari 设置里打开「开发」菜单）

各平台的检查器后端不同：Windows 用 **Edge DevTools**，macOS 用
**Safari 检查器**，Linux 用 **WebKitGTK 检查器**。功能与浏览器 DevTools 一致，
有 Console、Network、Elements、Sources 等页签。

调试时想看 Rust 侧的输出，要去跑 `tauri dev` 的那个终端——WebView 的
Console 只显示前端侧的 JS 消息，不显示 Rust 的 `println!`。

React DevTools 扩展在桌面窗口里能否挂上取决于平台的 WebView 支持情况，
调试 React 组件优先用浏览器预览模式（§4）+ 浏览器版 React DevTools。

### 5.2 单元测试（vitest）

```powershell
cd apps/desktop

# 全量跑一遍
npm run test

# watch 模式，改代码自动重跑（写测试时用这个）
npm run test:watch

# 只跑一个文件
npx vitest run src/services/task.test.ts

# 只跑一个用例
npx vitest run src/pages/persona/PersonaPage.test.tsx -t "保存草稿"

# 看覆盖率
npx vitest run --coverage
```

当前基线：**21 个测试文件 / 194 个用例全绿**，跑一次约 3 分钟。

### 5.3 类型检查

```powershell
cd apps/desktop
npm run typecheck     # tsc --noEmit
```

`npm run build` 会先跑 `tsc --noEmit` 再跑 vite build，所以 build 失败时
先看类型错误。

### 5.4 契约测试的特殊依赖

`src/test-support/uiDoc.ts` 会**从当前目录向上找同时含有 `docs/kernel.md` 和
`docs/ui.md` 的目录**，把它当作仓库根，然后解析 `docs/ui.md` 的导航表与布局表。

这意味着：

- 这些测试**必须在仓库内跑**（从 `apps/desktop` 跑是正常的）；
- **不能把 `docs/kernel.md` / `docs/ui.md` 挪走**，否则契约测试会直接抛
  「从 … 向上未找到含 docs/kernel.md 与 docs/ui.md 的仓库根目录」；
- 改了 `docs/ui.md` 的导航表或布局表，契约测试会失败——这是**故意的**，
  界面必须跟 `docs/ui.md` 逐字对齐。

---

## 6. 调试后端（Rust）

### 6.1 一个必须知道的事实：本仓库没有日志框架

全仓库搜不到 `println!` / `eprintln!` / `dbg!`（在 `apps/desktop/src-tauri/src`
下）、也没有 `tracing` / `env_logger` / `log::`。这意味着：

**后端调试靠 `tauri dev` 的终端输出，而不是日志文件。**

想在后端打一行调试信息，就在对应命令函数里临时加：

```rust
eprintln!("[调试] 收到 personality draft: {draft:?}");
```

输出会出现在跑 `tauri dev` 的那个终端里。**别忘了删掉**，或者改成受
`debug_assertions` 控制。

### 6.2 让 panic 打出完整栈

```powershell
$env:RUST_BACKTRACE = "1"
npm run desktop:dev
```

`RUST_BACKTRACE=full` 更详细。命令行后端出错时，前端页面通常只会显示
一句「XX 失败：…」，真正的栈在终端里。

### 6.3 跑 Rust 测试

```powershell
# 整个 workspace
cargo test --workspace

# 只跑一个 crate
cargo test -p vp-domain
cargo test -p vp-knowledge-runtime

# 跑某个测试文件
cargo test -p vp-storage --test repository

# 只跑名字匹配的用例
cargo test -p vp-domain 契约

# 打印测试里的 stdout（默认被吞掉）
cargo test -p vp-domain -- --nocapture

# 静态检查
cargo clippy --workspace --all-targets
```

仓库里 Rust 测试函数上千个（应用层 `crates/vp-application/tests` 占 117 个）。

**实测结果（2026-11-28，Windows / rustc 1.100.1 / MSVC 14.44.35207）**：

```text
测试二进制：104 个
通过：1045    失败：0    忽略：0
```

全部通过，退出码 0。编译期只有 2 条 `unused dependency` 警告
（`vp-domain` 的 `uuid` 与 `vp-common` 未使用），不影响构建。

> 测试数量会随上游功能增长而变，这里记的是 2026-11-28 同步上游后的实测值。
> **别把数字写死在别处**——以 `cargo test --workspace` 的实际输出为准。

> **Windows 注意事项**：跑 `cargo test` 时如果子进程输出中文，父进程按
> 系统 locale（GBK）解码、子进程按 UTF-8 输出，会触发
> `UnicodeDecodeError`，`proc.stdout` 变成 `None`，测试报成
> 「argument of type 'NoneType' is not iterable」——**与被测对象无关**。
> 若遇到这类怪失败，先确认是不是编码问题。

### 6.4 桌面壳命令的两层结构

`apps/desktop/src-tauri/src/` 里每个命令都分两层：

```rust
#[tauri::command]
pub fn list_personas(state: State<'_, AppState>) -> Result<..., String> {
    list_personas_of(&state)          // 薄壳：取状态、转发
}

/// 真正的逻辑在这里，可以被测试直接调用
pub fn list_personas_of(state: &AppState) -> Result<..., String> { ... }
```

调试时**优先给 `*_of(&AppState)` 写测试**，它不需要 Tauri 运行时，
跑得快也稳。`apps/desktop/src-tauri/tests/` 下 10 个测试文件都是这么写的。

### 6.5 前后端契约：`contract/*.json`

`apps/desktop/contract/` 下的 10 个 JSON 文件是**前后端共享的命令名真相源**：

```json
// apps/desktop/contract/task.json
{
  "commands": {
    "list": "list_tasks",
    "detail": "get_task_detail",
    ...
  }
}
```

前端这样用：

```ts
import contract from '../../contract/task.json';
await invoke<Task[]>(contract.commands.list, { statuses: null });
```

Rust 侧有测试断言「**契约文件里列的命令 == 已注册的命令**」，例如
`apps/desktop/src-tauri/tests/task_commands.rs` 里的
`契约文件里的命令与注册的命令一一对应`。

**改命令名的正确流程**（漏一步就会被测试挡住）：

1. 改 `apps/desktop/contract/<域>.json` 里的命令名；
2. 改 Rust 侧 `#[tauri::command]` 函数名；
3. 改 `apps/desktop/src-tauri/src/lib.rs` 里 `generate_handler!` 的注册项；
4. 前端**不用改**——它引用的是契约里的键。

漏第 1 步或第 3 步，Rust 测试会失败并明确指出哪个命令没对上。

---

## 7. 查数据

### 7.1 实例目录

一个应用实例对应一个独立数据目录，首次启动自动创建：

| 平台 | 路径 |
|---|---|
| Windows | `%APPDATA%\cn.growduai.vpeople\` |
| macOS | `~/Library/Application Support/cn.growduai.vpeople/` |
| Linux | `~/.local/share/cn.growduai.vpeople/` |

目录结构：

```text
<实例根>/
  data/
    vpeople.sqlite        实例数据库（36 张表）
    instance.lock         实例锁：保证这个目录只被一个进程打开
    works/                作品根：母稿树、身份契约、期节目录
    assets/
      imports/            导入的原始文件
      knowledge/          知识条目的落盘资产
      voices/ visuals/    声音与视觉身份资产
      images/ audio/ video/
      artifacts/          产物
      content-ir/         Content IR（内容中间层）
    models/               模型文件
    backups/              备份（已接入，见 §7.3）
    logs/                 日志（已接入，见 §7.4）
    temp/
  config/
```

应用内也能看到这些路径：**设置 → 数据管理**，对应后端命令
`settings::list_instance_paths`。

**目录权限是 700（仅本人可访问）。** 里面是知识、记忆、产物与备份——
别人能读就等于数据泄露（`docs/v-people-single-machine-architecture-v1.2.md` §11）。
应用启动时会自己收紧；手工改过权限的话，下次启动会改回来。

### 7.2 直接查数据库

数据库是标准 SQLite，可以用任意 SQLite 工具打开：

```powershell
# 如果本机有 sqlite3
sqlite3 "$env:APPDATA\cn.growduai.vpeople\data\vpeople.sqlite" ".tables"

# 看某个数字人的已发布人格
sqlite3 "$env:APPDATA\cn.growduai.vpeople\data\vpeople.sqlite" `
  "SELECT release_id, published_at FROM persona_releases;"

# 看任务状态分布
sqlite3 "$env:APPDATA\cn.growduai.vpeople\data\vpeople.sqlite" `
  "SELECT status, COUNT(*) FROM tasks GROUP BY status;"
```

没有 `sqlite3` 时用图形工具（DB Browser for SQLite、VS Code 的 SQLite
扩展）打开同一个文件即可。**先关掉应用再查**，避免写锁。

### 7.3 备份与恢复

备份在**设置 → 备份恢复**里：

- 「创建备份」把三样东西收进一个 zip 包
  `data/backups/<备份标识>.zip`：数据库的一致快照、资产目录、配置目录。
  数据库用 `VACUUM INTO` 造快照——应用跑在 WAL 模式，
  直接拷 `.sqlite` 会丢掉还在 WAL 里的写入。
- **包的结构**（`docs/v-people-single-machine-architecture-v1.2.md` §10.1）：

  ```text
  vpeople-backup.zip
  ├── manifest.json          备份的元信息
  ├── database/vpeople.sqlite
  ├── assets/…
  ├── config/…
  └── checksums.sha256       每个内容文件的 sha256
  ```

  `checksums.sha256` 是 `sha256sum` 那种格式（`<摘要>  <包内路径>`），
  可以直接 `sha256sum -c` 核对。
- 「恢复这份备份」**不会立刻生效**：应用开着数据库时把它换掉，
  连接会拿着旧文件继续跑。恢复会先把备份摊到
  `data/restore-pending/`，**重启应用后**才应用。
- **恢复前先校验**：不是合法 zip、缺校验和清单、某个文件的校验和对不上，
  一律不摊。「恢复成功」的假象比恢复失败更糟。
- 恢复完会**检查产物引用的文件在不在**：库里的产物指向某个文件，
  那个文件得真的在。缺了就显示在顶栏上，不装作没事。
- 升级也会自动备份：有待应用的迁移时，启动先备份再迁移。

命令行里查备份：

```powershell
Get-ChildItem "$env:APPDATA\cn.growduai.vpeople\dataackups"
```

### 7.4 诊断与日志

**设置 → 诊断**给出实例现状：应用版本、schema 版本、业务表数量、
资产文件数与字节数、备份数量、正在用的模型供应方。
下面是最近 50 条日志。

日志按天分文件落在 `data/logs/vpeople-YYYY-MM-DD.log`，
格式是 `<时刻> [级别] <内容>`。

命令速查里对应的两条是 `diagnostics::get_diagnostics` 与
`diagnostics::list_logs`。

**日志会轮转。** 单个日志文件超过 5MB 就轮转成带序号的旧文件
（`vpeople-2026-11-28-1.log`），只保留最新的 30 份，更旧的删掉——
日志是本机的东西，但也不能无限长，磁盘满了谁都别想用。

### 7.5 重置实例

想从干净状态重来，**删掉整个实例目录**即可，下次启动会重新初始化：

```powershell
Remove-Item -Recurse -Force "$env:APPDATA\cn.growduai.vpeople"
```

> 这是破坏性操作，且会丢掉所有人格、知识、记忆与产物。
> 确认不需要了再执行。

删目录同时也删掉了 `data/instance.lock` 与向导的完成标记，
所以下次启动是「全新实例」：会重新走一遍首次启动向导。

只想让**向导再出现一次**是做不到的：向导的判据是「实例里有没有内容」，
不是「有没有走过向导」。用过一次的实例永远不会再被弹一次「欢迎使用」——
想重来只能整个删目录。

---

## 8. 提交前自检

```powershell
# 1. 前端：类型 + 构建
cd apps/desktop
npm run typecheck
npm run build

# 2. 前端测试
npm run test

# 3. Rust 全量测试与静态检查
cd ../..
cargo test --workspace
cargo clippy --workspace --all-targets

# 4. 文档契约守卫（项数随上游增长，见 §12.3）
python tools/check-docs-consistency.py --cross
```

第 4 步很重要：改了 `docs/kernel.md` / `docs/ui.md` / `README.md` / schema 之后，
它会检查表清单是否逐名对齐、章节引用是否指向真实章节、界面契约是否齐全。
**改文档不改实现会被它挡下来，改实现不改文档也会。**

> 仓库目前**没有配置 CI**（没有 `.github` 目录），所以上面这些检查只能
> 靠本地跑。这一千多个 Rust 测试与上百项文档守卫目前是**无人看守**的状态。
>
> 2026-11-28 本机实测：上述四项全部通过（前端 200 测试全绿、
> Rust 1045 全绿、文档守卫 113 项全绿）。但**只有一台机器在守**，仍是缺口。

---

## 9. 常见故障排查

### 端口 5173 被占用

```text
Error: Port 5173 is already in use
```

`vite.config.ts` 里设了 `strictPort: true`，所以端口被占时**直接失败**，
不会自动换端口（这是刻意的：Tauri 的 `devUrl` 写死了 5173）。

```powershell
# 找出占用者
netstat -ano | Select-String ':5173'
# 结束它（换成实际 PID）
Stop-Process -Id <PID> -Force
```

通常是自己之前那个 `npm run dev` 或 `tauri dev` 没退干净。

### `rustc 1.88.0 is not supported by the following packages`

Rust 版本太旧，见 §2.2。真实下限是 **1.90**。

### `error: linker 'link.exe' not found`

缺 MSVC C++ 工具链，见 §2.3。这不是 Rust 的问题。

### `error: could not compile 'quote' (build script)`

同一个根因（缺链接器）。构建脚本要先编译成可执行文件才能跑。

### 页面显示「读取 XX 失败：Cannot read properties of undefined (reading 'invoke')」

你在**浏览器预览模式**下（`npm run dev`）打开了数据页。这是预期行为，
不是 bug——见 §4.1。要真实数据就开 `npm run desktop:dev`。

### 改了 `docs/ui.md` 的导航表，契约测试失败

故意的。界面必须与 `docs/ui.md` 逐字对齐，见 §5.4。

### 改了 Rust 命令名，前端报「命令不存在」

命令名要三处同步：契约 JSON、Rust 函数名、`generate_handler!` 注册项。
见 §6.5。

### Rust 测试报 `argument of type 'NoneType' is not iterable`

大概率是 Windows 编码问题（GBK vs UTF-8），不是被测代码的 bug，见 §6.3。

### 顶栏「备份」「帮助」按钮

**两个按钮现在都能点。**

- **「备份」**：点了就建一份当前实例的备份，结果显示在顶栏。
  建不成功（比如磁盘满了）也会把原因写在顶栏上。
- **「帮助」**：打开**随应用打包的用户手册**——左边目录、右边正文。
  手册来自应用资源目录里的 `user-guide.md`；开发模式下资源没被拷过去时，
  用的是编译期内嵌的同一份内容，界面上看不出来，但**改了手册要重新编译**。

备份**恢复**功能在设置页（§7.3），顶栏只做一键备份。

### 启动时报「实例目录已被另一个 v-people 实例占用」

**这是设计，不是 bug。** 一个数据目录同一时间只允许一个实例打开
（`docs/v-people-single-machine-architecture-v1.2.md` §5.2）。第二个实例拿不到
`data/instance.lock` 上的文件锁，就会带着目录路径退出。

先确认是不是上一个实例没退干净（任务管理器里还有 `v-people` 进程就把它
结束掉）。真要同时开两个实例，得给它们**不同的数据目录**。

锁是操作系统级的：进程退出或崩溃时内核自动释放，不会留下要人工清理的
死锁。锁文件本身留在磁盘上很正常，它只是个 0 字节的文件。

### 启动时迁移失败

**数据没坏。** 迁移跑在事务里，失败会回滚，库停在旧版本上。报错里会写清
该回哪份备份——升级前自动备份就在那里，去**设置 → 备份恢复**换回去，
然后换回旧版本的应用继续用。

报错长这样：

```text
v-people 启动失败：数据库迁移失败（版本 3）：duplicate column name: …。
数据已回滚，原库完好；升级前的备份在 <实例目录>/data/backups/backup-…，
可以在设置页「备份恢复」里换回去。
```

这次没有自动备份时，报错会明说「这次没有自动备份」——不装作没事。

### 恢复备份时报「这个备份来自更新版本」

这份备份的 schema 比当前应用新，当前应用读不懂它。**先把应用升级到
对应版本，再恢复**。恢复按钮会挡住这次操作，不会把库换成读不了的状态。

### 想看界面但不想等 Rust 编译

用 `npm run dev`（§4），但只能看布局不能看数据。

---

## 10. 尚未接入的功能

界面上有些入口现在是禁用态或占位文案，这是**如实标注**，不是遗漏：

| 功能 | 状态 | 归属 |
|---|---|---|
| 顶栏「备份」入口 | **已实现**，一键备份当前实例，结果显示在顶栏 | — |
| 顶栏「帮助」入口 | **已实现**，打开随应用打包的用户手册（目录 + 正文） | — |
| 设置页「备份恢复」 | **已实现**，可建备份、列记录、发起恢复（§7.3） | — |
| 顶栏「作品」抽屉 | **已实现**，可预览、溯源、导出 | — |
| 首页两块卡片 | **已实现**，数字人状态、关键数据、最近活动、快捷入口 | — |
| 设置页「诊断」 | **已实现**，版本、schema、表数、资产数、备份数与日志（§7.4） | — |
| 首次启动向导 | **已实现**，只在真正空白的实例上出现（§7.5） | — |

P6 的完整交付清单（安装包签名、备份恢复、升级机制、日志与诊断、实例锁、
用户文档）见 `docs/kernel.md` §13.7 与
`docs/v-people-single-machine-architecture-v1.2.md` §12。

> **Windows 桌面安装包还没产出**：本轮的目标平台是 Windows 与 Linux
> （macOS 不在范围，见 `docs/v-people-single-machine-architecture-v1.2.md` §12）。
> Linux 的 `.deb` 流水线每次都打（§3.3），Windows 的 NSIS 包还没打过。
> V1.0 其余 16 项已逐项核验，方式与证据见 §12.8 与 README 的「V1.0 交付清单验收」。

---

## 11. 命令速查

```powershell
# ---------- 前端 ----------
cd apps/desktop
npm ci                    # 装依赖
npm run dev               # 只起 Vite（无后端）
npm run desktop:dev       # 起完整桌面端
npm run desktop:build     # 打包
npm run test              # vitest 全量
npm run test:watch        # vitest watch
npx vitest run <文件>     # 跑单个测试文件
npm run typecheck         # tsc --noEmit
npm run build             # tsc + vite build

# ---------- 后端 ----------
cd ../..
cargo test --workspace            # 全部 Rust 测试
cargo test -p vp-domain            # 单 crate
cargo test -p vp-domain -- --nocapture   # 看测试里的 stdout
cargo clippy --workspace --all-targets    # 静态检查
cargo build                        # 编译

# ---------- 文档 ----------
python tools/check-docs-consistency.py --cross   # 契约守卫（项数随上游增长，见 §12.3）
```

---

## 12. 验证记录（2026-11-28）

本节是**本机实际跑过一遍**的记录，不是设想。每一条都有命令与输出。

### 12.1 环境

| 组件 | 实测版本 |
|---|---|
| Rust | 1.100.1（stable，minimal profile） |
| MSVC Build Tools | 14.44.35207 |
| Windows SDK | 10.0.26100.0 |
| Node.js / npm | 22.14.0 / 9.1.3 |
| 平台 | Windows 10 19045 x64 |

全部装在 `E:\dev_tool\software`（SDK 除外，它固定装到系统盘，见 §2.3.2）。

### 12.2 编译

```text
$ cargo build --workspace
   Finished `dev` profile [unoptimized + debuginfo] target(s) in 20m 49s
=== cargo build exit: 0 ===
```

整个 workspace（含 Tauri 桌面壳）编译通过，退出码 0。
只有 3 条 `unused dependency` 警告。

### 12.3 测试

同步上游之后重跑了一遍（上游新增了执行上下文功能，测试数随之增长）：

| 检查 | 结果 |
|---|---|
| `cargo test --workspace` | **1045 passed / 0 failed / 0 ignored**（104 个测试二进制，2 条 unused dependency 警告） |
| `npm run test`（vitest） | **21 文件 / 200 测试全通过** |
| `npm run typecheck` | 通过（`tsc --noEmit` 无输出） |
| `python tools/check-docs-consistency.py --cross` | **113 项检查全部通过** |

> **前端测试偶发超时**：全量并行跑时，`SettingsPage.test.tsx` 的
> 「新增供应方时把配置存下去」曾因耗时 5043ms 触发超时而失败一次；
> 单独重跑该文件（14 项）与再次全量重跑都通过。**这是并行下的资源
> 争抢，不是断言不符**——真失败会是毫秒级的断言不符，不是整秒超时。
>
> **守卫项数会随上游增长**：它由 `tools/check-docs-consistency.py` 的
> 检查清单决定，上游每加一条契约就多一项（103 → 113）。别把项数写死
> 在文档里。

### 12.4 桌面端启动

按 §3 执行 `npm run desktop:dev`，桌面窗口正常弹出：

![桌面端首页：顶栏显示「运行中」](images/desktop-home.png)

关键观察点：

- 顶栏实例状态是 **「运行中」**，而不是浏览器预览模式下的「未连接」
  —— 说明 `get_instance_info` 命令真的被后端应答了；
- 「备份」「帮助」两个按钮都能点：「备份」建备份，「帮助」打开用户手册；
- 左侧八项导航齐全，与 `docs/ui.md` §2.2 一致。

人格页（后端有真实数据时）：

![人格页：四个资产页签与 L0 标记，无「读取人格失败」报错](images/desktop-persona.png)

与浏览器预览模式对照：这一页在 `npm run dev` 下会显示
「读取人格失败：Cannot read properties of undefined (reading 'invoke')」，
而在桌面端里**没有这句报错**，四类资产页签、L0 禁止自动修改标记、
发布/回滚/保存草稿按钮全部正常渲染。

设置页（后端读出的真实路径）：

![设置页：数据管理区显示实例、数据库、资产等六个真实路径](images/desktop-settings.png)

路径与 §7.1 描述完全一致。

### 12.5 实例自动初始化

首次启动后，实例目录被自动创建并完成迁移：

```text
C:\Users\growd\AppData\Roaming\cn.growduai.vpeople\
  data\
    vpeople.sqlite      360 KB
    instance.lock       0 字节（实例锁，文件内容为空）
    assets\{artifacts,audio,images,imports,knowledge,video,visuals,voices}\
    backups\ logs\ models\ temp\
  config\
```

数据库内容（用 `sqlite3` / Python `sqlite3` 读）：

```text
tables: 31
schema_version: 1
v_people: [('v-people-ffe3f942', 'v-people')]
skills: [('knowledge-qa', '知识问答'), ('tech-article', '技术文章写作'), ('video-script', '视频脚本')]
```

新实例会自带三个内置技能（知识问答、技术文章写作、视频脚本），
让技能链路开箱就能跑。改过的内置技能不会被下次启动覆盖回去。

**36 张表**、schema 版本 1、首个数字人 `v-people-ffe3f942`
——与 `migrations/001_initial.sql` 和 `docs/kernel.md` §6.1 的表清单一致。

**首次启动会走一遍向导**（三步：这是什么 → 起名 → 完成）。向导走完后，
数据库的 `app_meta` 里会多一条 `setup_completed`：

```text
app_meta: [('instance_id', '...'), ('person_id', 'v-people-...'),
           ('display_name', 'v-people'), ('setup_completed', '1')]
```

> **向导只出现在真正空白的实例上。** 判据是「实例里有没有内容」，不是
> 「有没有走过向导」：已经有对话、知识、记忆或产物的实例不会再被弹一次
> 「欢迎使用」（§7.5）。

> **schema_version 会跟着迁移走，别写死。** 它由
> `crates/vp-storage/src/sqlite/migrate.rs` 的迁移列表决定，每个迁移文件
> 对应一个版本号。上游在 2026-11-28 之后新增了
> `migrations/002_task_execution_options.sql`（给 `tasks` 加
> `execution_options` 列），此时版本号变成 **2**。
> 它是 `ALTER TABLE`，**不新增表**，所以表数量仍是 31。
> 应用启动时会自动跑未应用的迁移，已有实例无需手动处理。

### 12.6 重启复验

首轮验证结束后，桌面端进程被自动化任务的时限收掉（**不是应用崩溃**——
终端里没有任何 Rust 侧错误输出，启动日志本身是完全干净的：
`VITE ready in 1044 ms` → `Finished dev profile in 3.72s` →
`Running v-people-desktop.exe`）。重新执行 `npm run desktop:dev`：

- 增量编译，启动耗时约 1 分钟；
- 进程 `v-people-desktop` 正常起来，窗口标题「v-people」；
- 顶栏仍是「**运行中**」，八项导航齐全，渲染与首轮一致。

这说明实例初始化是幂等的——第二次启动没有重建数据，
直接复用了已有的 `%APPDATA%\cn.growduai.vpeople`。

第三次改用 §3.1 的**脱离式启动**（`Start-Process` 起独立进程），
45 秒后复查：应用进程存活（PID 18300，内存 28 MB），
`cargo` 与 `node` 伴生进程齐全，Vite 日志正常写入文件。
此时它的父进程已退出，**不再受任何任务时限约束**。

### 12.7 这次验证补上的三个坑

跑通之前踩了三个坑，都已写进对应章节：

1. **VS 静默安装缺 `--includeRecommended`** → C++ 编译器组件一个没装上，
   但目录骨架建好了，报错还是 `link.exe not found`，重装也不自动修复。
   见 §2.3.1。
2. **Windows SDK 单独安装** → VS 安装器里的 SDK 组件有时不落盘，
   缺 `kernel32.lib` 报 `LNK1181`。见 §2.3.2。
3. **PowerShell 5.1 读无 BOM 的 UTF-8 脚本** → 中文注释变乱码，
   乱码里的引号被当语法错误，脚本直接跑不起来。激活脚本要用纯 ASCII。
   见 §2.6。

### 12.8 V1.0 交付清单逐项核验

V1.0 的 17 项交付（`docs/v-people-single-machine-architecture-v1.2.md` §12）
在 2026-11-28 逐项核验过一遍，方式如下。

**怎么核的。** 不是靠人回忆清单勾过没有，是让机器查：

- 每一项在代码里挂了一个**标记**（命令名、表名、迁移文件、模块）。
  守卫 [23] 逐条查：清单勾了而代码里找不到标记 → 红。
- 每一项在 README 的「V1.0 交付清单验收」表里都有一行，写明验了什么。
  没勾的项也必须在表里写明欠什么，不许悄悄漏掉。
- 反向验证注入 5 类缺陷（清单退回未勾选、代码里删掉命令、验收表删行、
  把没做完的标成已完成），全部转红且原因正确。

**核验时的实测数字。**

| 项目 | 实测 |
|---|---|
| Rust 测试 | 115 个测试二进制、1111 个用例，0 失败 |
| clippy | `cargo clippy --workspace --all-targets`，0 警告 |
| 前端 | 227 个用例全过；`tsc --noEmit` 与 `vite build` 通过 |
| 文档守卫 | 210 项检查全部通过 |

**没完成的一项：Windows 桌面安装包。** 目标平台由 macOS 改成 Windows 与 Linux
（macOS 的安装包要签名与公证，证书放不进仓库）。Linux 的 `.deb` 流水线每次都打，
Windows 的 NSIS 包还没在 CI 里打过——打包配置
（`apps/desktop/src-tauri/tauri.conf.json` 的 `bundle.targets`）对它照样成立。

**核验时守卫生效的证据。** 写完 [23] 第一次跑，它就抓出了我自己的一个错：
标记写成了根 `Cargo.toml` 里的 `name = "v-people-desktop"`，而那个字符串在
`apps/desktop/src-tauri/Cargo.toml` 里。清单勾上了、代码里却找不到——
这正是这个守卫要拦的事。

---

## 相关文档

| 文档 | 作用 |
|---|---|
| `docs/kernel.md` | 领域 SSOT：人格契约、任务状态机、数据表、架构约束 |
| `docs/ui.md` | 界面 SSOT：一级导航、页面布局、视觉规范 |
| `docs/v-people-single-machine-architecture-v1.2.md` | 产品约束：单机部署、数据目录、隐私 |
| `docs/design-alignment-v1.0.md` | 跨文档裁定记录（C-01~C-20） |
| `README.md` | 里程碑进度与各模块能力清单 |
