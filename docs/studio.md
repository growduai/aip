# 从空白人物创建数字人

新用户不需要 AIP 示例、代码助手或聊天插件。先用 workspace init 和 person create 建立自己的工作区和人物。以下命令在工作区内运行，Teacher 是示例人物名。

第一次制作形象请看[人物形象训练实操](portrait.md)，从发布人格到两轮对照、确认和导出。

## 统一制作入口与模型配置

以下命令适用于带 models、open、make、collect 的本地开发版。先用 `aip provider list` 和 `aip provider capabilities` 查看工作区已登记的服务。下面的 text、speech、art、movie 是配置 ID，换成你的实际值。音色 ID 来自语音服务。

```bash
aip presentation studio Teacher models --chat text --voice speech --voice-id v1 --image art --video movie
aip presentation studio Teacher models
aip presentation studio Teacher doctor
aip presentation studio Teacher init
```

models 不带参数只查看。配置按人物和分支保存。对话用于品牌命名，语音用于样音与读音探针，图像用于主图和标识，视频用于片头和片尾。可以只改一个通道。更换模型会清空受影响配方的参考素材列表，切换语音服务时需重新指定音色。已确认版本保持原样。历史候选再生成沿用原配方。

首次制作请先发布人格，在 init 中逐步制作或导入并确认六项素材，保存后取得提交 ID。将下方的 COMMIT 替换为该 ID。open 从同一版本建立编辑目录，重复打开保留已有修改。make 在该目录运行，需安装制作依赖。

```bash
aip presentation studio Teacher open --commit COMMIT
aip presentation studio Teacher make character avatar
aip presentation studio Teacher collect logo
aip presentation studio Teacher preview logo ./new-logo.png
```

collect 支持 portrait、logo（头像）、intro 和 outro。它会读取编辑目录的当前文件，加入当前分支的候选区。先确认前置步骤，再预览并确认新候选。可用 status 查看候选 ID。确认后复核后续步骤并重新保存。

下列示例可能将描述、图片或文本发送给所选服务并产生费用。每次调用均须单独授权。原型图生成前应检查 open 返回的 model.json 中的外观描述。

```bash
aip presentation studio Teacher make --allow-remote character source
aip presentation studio Teacher make --allow-remote character generate
aip presentation studio Teacher make --allow-remote voice check --word 行锁 --samples 1
```

## 配置中心和初始化向导

已有工作区和人物后，可以直接使用向导，无需手写 JSON。只有现成文件时跳过供应商注册，选择导入并将配置 ID 填为 local。

```bash
aip provider add
aip provider list
aip provider capabilities --channel image
aip presentation studio Teacher init
aip presentation studio Teacher doctor
```

**注册服务**　每个配置使用不同的 ID。品牌名使用对话配置。语音、图像和视频可以共用一个媒体配置，也可以分别注册。命令支持交互输入和以下参数形式。示例中的名称、服务地址和文件路径需替换为实际值。

```bash
aip provider add --id text --provider ollama --model "$CHAT_MODEL"
aip provider add --id visual --provider studio --command "$ADAPTER" \
  --endpoint "$ENDPOINT" --image "$IMAGE_MODEL" --video "$VIDEO_MODEL" \
  --references portrait,brand,logo
aip provider add --id speech --provider minimax --endpoint "$VOICE_ENDPOINT" \
  --tts "$TTS_MODEL" --key-env VOICE_API_KEY
```

密钥提示处填写环境变量名。AIP 读取该变量的值并按原有工作区规则明文保存。列表只显示是否有凭据。请保护工作区和备份。--command 指向本机可信的外部程序绝对路径。--references 声明程序支持的素材，不会自动发送文件。

**检查配置**　capabilities 按 chat、tts、image、video 展示已配置模型。provider test 后跟配置 ID。对话测试可能发起短请求并产生费用。内置远程媒体测试只对基础地址发送无凭据的 HTTP HEAD，收到 401 或 405 也说明地址可达。外部程序和 Piper 只检查本地依赖。使用 --json 时查看 data.ok 和 data.check 判断检查结论。doctor 不调用供应商，列出下一步、缺少的配方或生成配置、候选完整性及渲染工具缺项。

**逐步制作**　向导依次处理音色、人物图、品牌、Logo、片头、片尾。输入 g 生成、i 导入、p 预览当前候选、q 暂停。生成前检查配方及参考素材，输入 send 才会调用服务。导入时填写本地路径。向导导出预览文件，打开核对后输入 yes 确认。最后输入提交说明保存人物，也可留空稍后保存。再次执行 init 从未完成步骤继续，已有候选可用 p 直接查看。

**更换模型**　先用新 ID 注册配置，再运行 `aip presentation studio Teacher init --from voice`，把 voice 换成要调整的步骤。重新选择供应商并确认后续素材。保存前，原版本仍可使用。只需要生成配方时运行 `aip presentation studio Teacher init --templates --voice-id "$VOICE_ID"`。每个角色只有一个可用配置时会预填，多个配置时请在向导中选择。再次初始化不会覆盖已有配方。--json init 只准备模板，不进行交互。

## 手动配置生成服务

用 `aip media provider add --help` 配置语音、图片和视频供应商，支持现有内置适配器和外部进程协议。用 `aip model configure --help` 配置品牌文案用的对话模型。密钥只放在工作区供应商配置中。每个步骤有一份 JSON 文件，provider 引用配置 ID，model 选择模型。品牌步骤的 model 应与对应对话配置一致。

按表中顺序逐项操作。每步可改提示词和模型，重复生成并导出试听或查看。每步保留当前候选和历史候选。用 candidates 对比提示词、模型、参数和摘要。

|步骤|生成内容|导入或预览格式|
|---|---|---|
|voice|用指定音色试读 prompt 中的句子|WAV 或 MP3|
|portrait|人物形象|PNG|
|brand|单行品牌名，最多 40 字|UTF-8 文本|
|logo|品牌标志|PNG|
|intro|形象片头|带音轨的 MP4|
|outro|形象片尾|带音轨的 MP4|

voice.json 示例中的配置 ID、引擎名和音色 ID 均需替换为实际值。供应商需支持所选参数。

```json
{"provider":"my-voice","model":"tts-model","voice_id":"speaker-id","speed":1.0,"pitch":0,"emotion":"neutral","prompt":"今天我们用一个例子介绍查询计划。"}
```

其他步骤仅需 provider、model、prompt。例如 portrait.json 可以写成以下形式。

```json
{"provider":"my-image","model":"image-model","prompt":"生成一个面向镜头的原创讲师半身像，透明背景，PNG 格式。"}
```

默认不发送上一步的素材。启用 references 后，生成会将所选文件交给配置的外部适配器，可能向远端传输。提示词会随人物保存，请勿包含凭据。

## 生成、调优与确认

```bash
aip presentation studio Teacher status
aip presentation studio Teacher generate voice voice.json --allow-remote
aip presentation studio Teacher preview voice take-01.wav
```

generate 会调用配置的服务，可能产生费用。未授权时不会调用。已有文件可用 `aip presentation studio Teacher import voice voice.json sample.wav` 代替生成。预览按原始字节导出，不会转码或覆盖文件。试听后将返回的 candidate 值传给 confirm。需要调优时先修改参数，再生成、预览并确认新编号。

```bash
aip presentation studio Teacher confirm voice "$CANDIDATE"
```

依次完成剩余步骤。调整前面的步骤会取消后续确认，已有文件仍可重新预览。全部确认后执行以下命令。save 会提交人物当前分支的工作态，包括其他未提交的人物修改。

```bash
aip presentation studio Teacher save -m "第一版形象和品牌"
aip presentation identity Teacher
aip person history Teacher
```

后续调整使用相同流程。草稿按人物和分支隔离，保存前继续使用当前提交。保存会更新 voice、image、video 绑定。普通 speak 使用已选语音引擎和音色参数。AIV 的分镜与视频任务需要与已审口播使用同一人物提交。录音仍需按任务接口导入，片头片尾会增加总时长。更换人物版本后不能把新形象直接套到旧任务。

## 已有 AIP 实例

仅用于迁移已定稿的素材。先配置 voice 绑定的 model 为模型内的 voice_id，并配置 video 通道。执行 `aip presentation import-model Teacher model.json --logo logo.png`，再执行 person commit。AIP v3 内已有 assets.logo 时可省略 --logo。导入读取 assets.mascot、品牌名、音色设置和片头片尾，不复制整个 AIP 项目，也不会自动建立六步调优草稿。

## 比较和选回候选

运行 `aip presentation studio Teacher candidates voice`。第一项为当前候选，之后按最近替换顺序列出。将要试听的编号填入 CANDIDATE。

```bash
aip presentation studio Teacher preview voice earlier.wav --candidate "$CANDIDATE"
aip presentation studio Teacher select voice "$CANDIDATE"
aip presentation studio Teacher confirm voice "$CANDIDATE"
```

预览历史候选不改变草稿。切换候选会清除该步骤和后续步骤的确认，仍需逐项确认并保存。历史保存在人物当前分支的本地草稿中，选回时直接复用已保存的素材，无需调用供应商。

## 让生成模型参考已确认的素材

目前支持外部进程适配器。先在工作区 config/models.json 对应 media_providers 项的 models 对象中声明每个模型可接收的角色。例如保留原有字段并加入以下配置。

```json
{"references":{"logo-model":["portrait","brand"],"clip-model":["portrait","brand","logo"]}}
```

在片头或片尾步骤文件中按需选择已确认的参考素材。这里的 studio-adapter 和 clip-model 需要换成已配置的供应商 ID 和模型名。

```json
{"provider":"studio-adapter","model":"clip-model","prompt":"保持讲师形象和标志配色，制作三秒品牌片头","references":["portrait","brand","logo"]}
```

Logo 只能引用人物图、品牌名。片头和片尾还可引用 Logo。执行 generate 前核对授权范围，仍需显式指定 --allow-remote。模型未声明支持时会停止。文件导入不接受 references。

候选的 sources 记录所引用的文件摘要。若上游文件变化，旧候选仍可预览，但无法通过确认或保存。可以重新生成，或选回原素材并依次确认。旧候选没有引用记录时仍走原有人工确认流程。

## 导出同一版本的数字人

先通过 persona edit 和 persona publish 发布人格，再按顺序确认 Studio 的样音、形象、品牌名、标识、片头和片尾。执行 studio save，取返回的 saved 提交号。已有 Studio 素材时可在发布人格后重新保存。

```sh
aip presentation bundle Teacher --commit "$COMMIT" --output Teacher.zip
```

命令只读取指定人物的提交。缺少已发布人格、候选未确认、对象损坏或目标已存在时停止。旧版 import-model 只保存部分素材，需要用 Studio 补齐并保存。导出的 aip.presentation.v1 用于交付可查看的素材，不能替代工作区备份，也不声明兼容 AIP schema 3。

- persona.md 保存已发布的全文。分享前检查其中是否含有私人信息。
- model.json 记录人物和人格版本、品牌名、合成模型、音色参数和素材相对路径。
- assets 下有 WAV 或 MP3 样音、两张 PNG 和两段 MP4。视频是品牌片头片尾。
- manifest.json 记录提交、树摘要及其余各文件的 SHA-256。包中不复制供应商配置、候选提示词和对话历史。

口播生成按提交的 TTS 模型和音色参数分开发送。只有 MiniMax 通道绑定时，使用供应商配置的 tts 模型和通道绑定的音色 ID。修改音色设置后请生成新候选。

开发构建新增 [AIP 数字人素材制作](workshop.md)，可从 Studio ZIP 建立编辑模型，处理形象、声音和品牌片。

开发版 Studio 支持 refine、measure 和 regenerate，见[本地加工与配方复用](workshop.md)。
