# 从空白人物创建数字人

这是源码版的 CLI 流程。新用户不需要 AIM 示例、代码助手或聊天插件。先用 workspace init 和 person create 建立自己的工作区和人物。以下命令在工作区内运行，Teacher 是示例人物名。

## 配置生成服务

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

## 已有 AIM 实例

仅用于迁移已定稿的素材。先配置 voice 绑定的 model 为模型内的 voice_id，并配置 video 通道。执行 `aip presentation import-aim Teacher model.json --logo logo.png`，再执行 person commit。AIM v3 内已有 assets.logo 时可省略 --logo。导入读取 assets.mascot、品牌名、音色设置和片头片尾，不复制整个 AIM 项目，也不会自动建立六步调优草稿。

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
