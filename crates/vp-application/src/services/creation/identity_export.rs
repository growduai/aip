//! 身份导出器：把平台的人格与身份资产导成 aim 的 `model.json`。
//!
//! **导出方向永远是平台 → 引擎仓**（设计的 §7.2）：事实来源是
//! v-people 的人格契约与身份资产，aim 只负责读与体检。
//!
//! 导出时**同批写一份机器可读的导出报告**（`identity.bundle/1`，
//! `layout::导出报告路径`）：来源人格的发布版本、落到契约的字段与出处、
//! 被省略的项及原因、生效资产的校验和与授权事实、契约内容摘要——
//! **没有报告不能称为「身份已同步」**（`aim-design` §7 的硬要求）。
//! 报告是平台自己的产物，aim 不读它；体检跑完把 doctor 的结论补进去，
//! 「同步过、体检齐不齐」一份账说清。
//!
//! 体检走的是 aim 的**运行信封**（`docs/kernel.md` §2.12.7）：写一份
//! `engine.run/1` 请求、跑 aim 统一入口的 `run`、读一份 `engine.result/1`
//! 结果——状态与退出码是两截（doctor 的码 0 与 1 都算 ok，码 1 是
//! 「缺素材、会降级」的体检结论不是跑挂），体检的产出从结果的 `report`
//! 取（引擎侧已截短）。这一层不 import 任何引擎仓的代码——跨仓的形状
//! 对不对，靠 aim 自己的 `validate()` 与信封的状态说话。

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use vp_domain::artifact::Modality;
use vp_domain::creation::identity::{身份契约, 身份契约版本};
use vp_domain::expression_asset::{
    AssetParams, IdentityAsset, 语速下限, 语速上限, 音调下限, 音调上限,
};
use vp_domain::persona::contract::PersonaContract;

use crate::services::channels::{失败说明, 跑python};
use crate::services::envelope::{信封请求版本, 信封结果, 解信封结果};
use crate::services::engine_capabilities::形象统一入口;
use crate::services::exit_code::{aim体检含义, 契约层含义};
use crate::services::layout::{导出报告路径, 身份契约路径, 素材路径};
use crate::services::model_schema::读模型形状;

/// 身份体检的时限。
///
/// **之前没有时限**（裸 `Command::output()` 等到天荒地老）——走信封
/// 之后跟通道同一责任：声明一个时限，`跑python` 里真中断。
const 体检时限: Duration = Duration::from_secs(5 * 60);

/// 身份体检的输入名——aim 按名字认输入（aim 目录的 `inputs` 声明），
/// 请求与体检的目录核对按同一份常量说话。
pub const 身份契约输入名: &str = "契约";

/// aim 的体检脚本：`<aim仓>/scripts/doctor.py`。
///
/// **入口路径是缝的一部分**（`docs/kernel.md` §2.12.6）：引擎挪了入口，
/// 平台这边什么都不会红——所以收在这里，
/// 体检的调用处与引擎体检都从这里取。
pub fn 体检脚本(aim仓: &Path) -> PathBuf {
    aim仓.join("scripts").join("doctor.py")
}

/// 身份体检的运行信封请求（`engine.run/1`）。
///
/// **输入名 [`身份契约输入名`] 是 aim 侧认的名字**：引擎按名字认输入，
/// 位置无关（`aimkit/run.py` 的适配表，目录的 `inputs` 声明同源）。
/// 体检、跨仓契约用例与体检的目录核对都从这里取名字——
/// 多处各写一份，aim 改了名字就只有一处红，另一处还在装跑通。
pub fn 体检请求(契约路径: &Path) -> serde_json::Value {
    serde_json::json!({
        "schema": 信封请求版本,
        "engine": "aim",
        "capability": "doctor",
        "inputs": [{ "name": 身份契约输入名, "path": 契约路径.to_string_lossy() }],
    })
}

/// 跑一次体检信封的参数：aim 统一入口 + `run` + 请求与结果两个文件。
///
/// **统一入口用能力目录那一个常量**（`形象统一入口`）：入口挪了名字，
/// 体检探针与身份体检要一起红，不能一个知道一个不知道。
pub fn 形象信封参数(请求文件: &Path, 结果文件: &Path) -> Vec<String> {
    vec![
        形象统一入口.to_string(),
        "run".to_string(),
        "--request".to_string(),
        请求文件.to_string_lossy().into_owned(),
        "--result".to_string(),
        结果文件.to_string_lossy().into_owned(),
    ]
}

/// 身份导出器：把契约导成 aim 的 `model.json`。
#[derive(Debug, Clone)]
pub struct 身份导出器 {
    /// 作品目录：`model.json` 与 `assets/` 都在这儿。
    作品目录: PathBuf,
    /// aim 仓：`scripts/doctor.py` 在这儿。
    aim仓: PathBuf,
    /// 跑 aim 脚本的解释器。
    ///
    /// **它是解析出来的结果**（`docs/kernel.md` §2.12.1）：
    /// 界面配置 → 环境变量 → 缺省，解析出来之后传下来。
    /// **这里不许自己再读一遍 `VP_PYTHON`**——那会造出
    /// 「体检说通过、创作跑不起来」。
    解释器: String,
}

/// 导出结果。
#[derive(Debug, Clone, PartialEq)]
pub struct 导出结果 {
    /// 落盘的契约路径。
    pub 契约路径: PathBuf,
    /// 契约版本：内容哈希。
    pub 版本: String,
    /// 硬缺项：缺了 aim 就读不了这份契约。
    ///
    /// 走的是**落盘那一份**的清单——导出成功时它必然是空的
    /// （有硬缺项就不导出），留着是为了调用方一眼看到「齐了没有」。
    pub 硬缺项: Vec<String>,
    /// 软缺项：缺了能降级，但成片会少东西。
    pub 软缺项: Vec<String>,
    /// 导出报告没写成时的原因。**Some 不是导出失败**：契约已经落盘，
    /// 但「同步了没留报告」必须亮给人看——没有报告不能称为同步完。
    pub 报告错误: Option<String>,
}

/// 体检报告。
#[derive(Debug, Clone, PartialEq)]
pub struct 体检报告 {
    /// 退出码：`0` 齐了、`1` 缺东西。
    ///
    /// **只可能是这两个**——`2`（契约读不了）走的是错误分支，
    /// 不会变成一个报告。
    pub 退出码: i32,
    /// doctor 的输出行（stdout 与 stderr 拼在一起）。
    pub 行: Vec<String>,
    /// 齐了没有。
    pub 齐了: bool,
}

/// 导出报告的 schema。**报告升级也涨它**——拿旧解析器读新报告，
/// 读出来的东西似是而非，比读不出来更坏。
pub const 表现包版本: &str = "identity.bundle/1";

/// 一条映射：落到 aim 契约里的字段 ← 平台侧的来源。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 映射项 {
    /// aim 契约里的字段（如 `voice.voice_id`）。
    pub field: String,
    /// 来源（如 `assets(声音).voice_id`）。
    pub from: String,
}

/// 一条省略：没写进契约的项与原因。
///
/// **省略要说清原因**——「没有配置」与「配了但超出引擎认的范围」
/// 是两件事，处理方式不一样（前者去配，后者改值）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 省略项 {
    /// 没写进契约的项（如 `voice.pitch`）。
    pub field: String,
    /// 为什么没有（如 `音调 5 超出 0.5～2`）。
    pub reason: String,
}

/// 一项生效资产的授权事实（照域模型的 [`vp_domain::expression_asset::AssetLicense`] 抄账）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 资产授权 {
    /// 资产所有者。
    pub owner: String,
    /// 授权证明的出处。
    pub proof_ref: String,
    /// 允许的模态（`audio` / `video` / …）。
    pub allowed_modalities: Vec<String>,
    /// 禁止的范围（前缀匹配）。
    pub forbidden_scopes: Vec<String>,
    /// 授权起始时刻。没有就是一直有效。
    pub valid_from: Option<String>,
    /// 授权截止时刻。没有就是不过期。
    pub valid_until: Option<String>,
}

/// 一项生效资产的事实：标识、版本、校验和与授权。
///
/// **校验和进报告**：「这版片子用的声音参数是哪一份」——
/// 参数变了校验和就变（域模型建资产时就算好），对得上才是同一份。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 资产项 {
    /// 资产标识。
    pub asset_id: String,
    /// 资产类型（`voice` / `visual`）。
    pub kind: String,
    /// 版本号。
    pub version: u32,
    /// 参数校验和。
    pub checksum: String,
    /// 授权事实。
    pub license: 资产授权,
}

/// doctor 的结论（体检跑完补进报告；没跑就是 `null`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 体检结论 {
    /// doctor 的退出码：`0` 齐了、`1` 缺素材（会降级）。
    pub exit_code: i32,
    /// 齐了没有。
    pub ready: bool,
}

/// 导出报告（`identity.bundle/1`）。
///
/// **它答的是「这次同步同步了什么」**：哪一版人格、哪些字段进了契约
/// （从哪儿来）、哪些项被省略（为什么）、用了哪些资产（授权与校验和）、
/// 契约的摘要（任务快照记的就是它）。**字段清单从实际落盘的契约算**，
/// 不是从出处表抄——表漏了字段报告不会跟着说谎，只有 `from` 标注
/// 会缺，而那个由用例钉着。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 表现包报告 {
    /// 报告自己的 schema。
    pub schema: String,
    /// 同步到哪个引擎。
    pub engine: String,
    /// 契约内容摘要（`model.json` 的内容哈希；任务快照的
    /// `identity_bundle_digest` 记的就是它）。
    pub bundle_digest: String,
    /// 同步时 aim 契约形状的版本（从 aim 仓的规则读的）。
    pub aim_schema: i64,
    /// 来源人格：谁、哪一版。
    pub persona: 来源人格,
    /// 报告生成时刻。
    pub generated_at: String,
    /// 进了契约的字段与出处。
    pub mapped: Vec<映射项>,
    /// 被省略的项与原因。
    pub omitted: Vec<省略项>,
    /// 生效的身份资产（校验和与授权事实）。
    pub assets: Vec<资产项>,
    /// doctor 的结论；体检还没跑就是 `null`。
    pub doctor: Option<体检结论>,
}

/// 报告的来源人格段。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct 来源人格 {
    /// 数字人标识。
    pub person_id: String,
    /// 人格发布版本标识。
    pub release_id: String,
}

/// aim 契约字段 → 平台侧来源的**出处表**。
///
/// **这是导出映射的自述**：`合人格` / `合资产` 把值写进契约，
/// 这张表说每个字段是从哪儿来的——两处各改各的，报告就在说谎，
/// 所以「映射的非空字段集合 = 报告的 mapped 集合」有用例钉着。
fn 出处(字段: &str) -> Option<&'static str> {
    match 字段 {
        "identity.name" => Some("persona.identity.display_name"),
        "identity.positioning" => Some("persona.identity.positioning"),
        "identity.audience" => Some("persona.identity.audience"),
        "identity.taboos" => Some("persona.identity.redlines"),
        "identity.role" => Some("persona.stance.traits 第一项"),
        "voice.pronunciation" => Some("persona.tone.vocabulary"),
        "voice.voice_id" => Some("assets(声音).voice_id"),
        "voice.voice_name" => Some("assets(声音).timbre"),
        "voice.pitch" => Some("assets(声音).pitch"),
        "voice.speed" => Some("assets(声音).speed"),
        "voice.emotion" => Some("assets(声音).emotion"),
        "voice.measured" => Some("assets(声音).base_frequency 与 speech_rate"),
        "look" => Some("assets(视觉).composition"),
        "look_spec.glasses.style" => Some("assets(视觉).composition"),
        "look_spec.vest_color" => Some("assets(视觉).primary_color"),
        "look_spec.glasses.color" => Some("assets(视觉).primary_color"),
        "look_spec.badge_icon_color" => Some("assets(视觉).palette 第二色"),
        "look_spec.badge_text_color" => Some("assets(视觉).palette 第三色"),
        "brand.colors.deep" => Some("assets(视觉).primary_color"),
        "brand.colors.light" => Some("assets(视觉).palette 第四色"),
        "person" => Some("任务的 person_id"),
        "schema" => Some("aim 的 rules/model-schema.json"),
        _ => None,
    }
}

/// 从落盘的契约算「进了哪些字段」。
///
/// **看的是值，不是表**：字段填了值才算进——出处表里列了、
/// 契约里是空的，那它实际没进，报告里不列（那是 omitted 的事）。
fn 进了的字段(契约: &身份契约) -> Vec<String> {
    let mut 有 = Vec::new();
    let 文字 = |值: &String| !值.trim().is_empty();
    if 文字(&契约.person) {
        有.push("person".to_string());
    }
    if 契约.schema != 0 {
        有.push("schema".to_string());
    }
    if 文字(&契约.identity.name) {
        有.push("identity.name".to_string());
    }
    if 文字(&契约.identity.positioning) {
        有.push("identity.positioning".to_string());
    }
    if 文字(&契约.identity.audience) {
        有.push("identity.audience".to_string());
    }
    if !契约.identity.taboos.is_empty() {
        有.push("identity.taboos".to_string());
    }
    if 文字(&契约.identity.role) {
        有.push("identity.role".to_string());
    }
    if !契约.voice.pronunciation.is_empty() {
        有.push("voice.pronunciation".to_string());
    }
    if 文字(&契约.voice.voice_id) {
        有.push("voice.voice_id".to_string());
    }
    if 文字(&契约.voice.voice_name) {
        有.push("voice.voice_name".to_string());
    }
    if 契约.voice.pitch.is_some() {
        有.push("voice.pitch".to_string());
    }
    if 契约.voice.speed.is_some() {
        有.push("voice.speed".to_string());
    }
    if 契约.voice.emotion.is_some() {
        有.push("voice.emotion".to_string());
    }
    if !契约.voice.measured.is_empty() {
        有.push("voice.measured".to_string());
    }
    if 契约.look.is_some() {
        有.push("look".to_string());
    }
    let 有文字 = |值: &Option<String>| {
        值.as_deref().is_some_and(|文本| !文本.trim().is_empty())
    };
    if 有文字(&契约.look_spec.vest_color) {
        有.push("look_spec.vest_color".to_string());
    }
    if 有文字(&契约.look_spec.badge_icon_color) {
        有.push("look_spec.badge_icon_color".to_string());
    }
    if 有文字(&契约.look_spec.badge_text_color) {
        有.push("look_spec.badge_text_color".to_string());
    }
    if 文字(&契约.look_spec.glasses.style) {
        有.push("look_spec.glasses.style".to_string());
    }
    if 文字(&契约.look_spec.glasses.color) {
        有.push("look_spec.glasses.color".to_string());
    }
    if !契约.brand.colors.is_empty() {
        for 键 in 契约.brand.colors.keys() {
            有.push(format!("brand.colors.{键}"));
        }
    }
    有
}

/// 把生效资产翻译成报告的资产段（校验和与授权事实原样进账）。
fn 资产段(资产: &[IdentityAsset]) -> Vec<资产项> {
    资产
        .iter()
        .map(|一项| 资产项 {
            asset_id: 一项.asset_id.clone(),
            kind: 一项.kind.as_str().to_string(),
            version: 一项.version,
            checksum: 一项.checksum.clone(),
            license: 资产授权 {
                owner: 一项.license.owner.clone(),
                proof_ref: 一项.license.proof_ref.clone(),
                allowed_modalities: 一项
                    .license
                    .allowed_modalities
                    .iter()
                    .map(|模态| 模态.as_str().to_string())
                    .collect(),
                forbidden_scopes: 一项.license.forbidden_scopes.clone(),
                valid_from: 一项
                    .license
                    .valid_from
                    .map(|时刻| 时刻.to_rfc3339()),
                valid_until: 一项
                    .license
                    .valid_until
                    .map(|时刻| 时刻.to_rfc3339()),
            },
        })
        .collect()
}

/// 生成导出报告。
///
/// **`没生效` 是合资产退回来的那份**：超范围没写进契约的项，
/// 报告里如实列出来（`field` 取括号前的字段名，`reason` 带全句）。
fn 生成报告(
    契约: &身份契约,
    摘要: &str,
    aim形状版本: i64,
    人格版本: &str,
    资产: &[IdentityAsset],
    没生效: &[String],
) -> 表现包报告 {
    let mut omitted: Vec<省略项> = 契约
        .软缺项()
        .into_iter()
        .map(|字段| 省略项 {
            field: 字段.clone(),
            reason: "契约里没有——可选，缺了成片会降级".to_string(),
        })
        .collect();
    for 一项 in 没生效 {
        let 字段 = 一项.split('（').next().unwrap_or(一项).to_string();
        omitted.push(省略项 {
            field: 字段,
            reason: 一项.clone(),
        });
    }
    // **没配的资产类也要说**：没有声音资产，音色、音调、语速全是空的——
    // 「某字段是空」与「整类资产没配」是两层原因，只报前者，
    // 用户会去逐个字段找，而真正要做的是去配资产。
    let 有声音 = 资产
        .iter()
        .any(|一项| matches!(一项.params, AssetParams::Voice(_)));
    let 有视觉 = 资产
        .iter()
        .any(|一项| matches!(一项.params, AssetParams::Visual(_)));
    if !有声音 {
        omitted.push(省略项 {
            field: "assets(声音)".to_string(),
            reason: "没配声音资产——音色、音调、语速、情绪都是空的".to_string(),
        });
    }
    if !有视觉 {
        omitted.push(省略项 {
            field: "assets(视觉)".to_string(),
            reason: "没配视觉资产——外观、配色、铭牌色都是空的".to_string(),
        });
    }
    let mapped = 进了的字段(契约)
        .into_iter()
        .map(|字段| 映射项 {
            from: 出处(&字段)
                .unwrap_or("（出处没记——这条映射没进出处表，用例会抓）")
                .to_string(),
            field: 字段,
        })
        .collect();
    表现包报告 {
        schema: 表现包版本.to_string(),
        engine: "aim".to_string(),
        bundle_digest: 摘要.to_string(),
        aim_schema: aim形状版本,
        persona: 来源人格 {
            person_id: 契约.person.clone(),
            release_id: 人格版本.to_string(),
        },
        generated_at: chrono::Utc::now().to_rfc3339(),
        mapped,
        omitted,
        assets: 资产段(资产),
        doctor: None,
    }
}

/// 把报告落盘。
///
/// **落盘失败不算导出失败**——契约已经写成了，报告写不出去
/// 退整个导出，用户的契约反而没了。报错交给调用方展示
/// （「同步了但没留报告」必须让人看见，不能悄悄吞掉）。
fn 落报告(作品目录: &Path, 报告: &表现包报告) -> Result<(), String> {
    let 路径 = 导出报告路径(作品目录);
    let 文本 = serde_json::to_string_pretty(报告)
        .map_err(|错| format!("报告序列化不了：{错}"))?;
    std::fs::write(&路径, 文本)
        .map_err(|错| format!("{} 写不出去：{错}", 路径.display()))
}

/// 读报告并把 doctor 的结论补进去（体检跑完后调用）。
///
/// **报告不在就跳过**：体检可以单独跑（不必先经这次的导出），
/// 没有报告文件就没有可补的账——不编一份空的。
fn 补doctor结论(作品目录: &Path, 结论: 体检结论) {
    let 路径 = 导出报告路径(作品目录);
    let Ok(文本) = std::fs::read_to_string(&路径) else {
        return;
    };
    let Ok(mut 报告) = serde_json::from_str::<表现包报告>(&文本) else {
        return;
    };
    // **schema 对得上才补**：拿旧解析器读新报告是似是而非，
    // 不如不补（doctor 的结论在体检返回值里，丢不了）。
    if 报告.schema != 表现包版本 {
        return;
    }
    报告.doctor = Some(结论);
    if let Ok(文本) = serde_json::to_string_pretty(&报告) {
        let _ = std::fs::write(&路径, 文本);
    }
}

/// 导出失败时的文案（面向人）。
///
/// **硬缺项要指路**：只丢一句「契约读不了」，用户会去反复配已经配过的东西。
/// 硬缺项里真会缺的是 `voice.voice_id`——`schema` 与 `person` 是平台自己填的，
/// 缺了就是平台自己的 bug。
///
/// **这一处是唯一的说法**：通道与体检命令都调它——
/// 两处各写一份文案，过两天就漂了。
pub fn 导出错误文案(错: &导出错误) -> String {
    match 错 {
        导出错误::契约读不了(清单) => format!(
            "身份契约导不出来，{清单}——去创作工坊页的「声音」那一栏把音色配上"
        ),
        其它 => format!("身份契约导不出来：{其它}"),
    }
}

/// 身份来源：导出身份契约要的三样东西——人格契约、人格版本与身份资产。
///
/// **是数据，不是仓储**：端口 trait 一个 `Send`/`Sync` 都没有，
/// 仓储借不进后台线程。组合根在起线程之前把数据取出来，
/// 搬进通道里——后台线程要什么，组合根就给什么。
#[derive(Debug, Clone)]
pub struct 身份来源 {
    /// 生效的人格契约。
    pub 人格: PersonaContract,
    /// 人格的发布版本标识（`PersonaRuntimeContext::persona_release_id`）。
    ///
    /// **报告要记它**：「这版片子同步的是哪一版人」是导出报告的第一行——
    /// 契约里只有字段值，哪一版人格给的，契约自己说不了。
    pub 人格版本: String,
    /// 身份资产：每个资产标识的最新一版（`AssetService::生效资产`）。
    pub 资产: Vec<IdentityAsset>,
}

/// 身份导出错误。
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum 导出错误 {
    /// 写盘失败。
    #[error("契约写不出去：{0}")]
    写不出(String),
    /// 子进程跑不起来（解释器不对、仓路径不对、被杀了……）。
    #[error("体检跑不起来：{0}")]
    跑不了(String),
    /// 契约读不了。
    ///
    /// **文案必须带出缺了哪几项**——`导出()` 走这条时，载荷是
    /// `硬缺项()` 的清单（如 `缺 voice.voice_id`）。
    #[error("契约读不了：{0}")]
    契约读不了(String),
}

impl 身份导出器 {
    /// 造一个导出器。
    ///
    /// **解释器是后补的**（[`身份导出器::带解释器`]）：
    /// 只导出契约的话用不着它，体检才要。
    pub fn new(作品目录: PathBuf, aim仓: PathBuf) -> Self {
        Self {
            作品目录,
            aim仓,
            解释器: String::new(),
        }
    }

    /// 带解释器：体检要跑 aim 的 `doctor.py`，得知道用哪个解释器。
    ///
    /// **传进来，不自己找**：解释器的解析只有一处
    /// （`services::engine`，`docs/kernel.md` §2.12.1）。
    pub fn 带解释器(mut self, 解释器: impl Into<String>) -> Self {
        self.解释器 = 解释器.into();
        self
    }

    /// 人格 → 契约的固定映射。
    ///
    /// **只填能唯一对上的字段**，其余留给调用方：
    /// v-people 的 `audience` 是数组、aim 要的是文字，这里用「、」连起来；
    /// `role` 取 `stance.traits` 的第一条——aim 那边 `role` 是**单值**，
    /// 塞一整个列表进去 aim 读不出来。
    pub fn 合人格(&self, 人格: &PersonaContract, 契约: &mut 身份契约) {
        契约.identity.name = 人格.identity.display_name.clone();
        契约.identity.positioning = 人格.identity.positioning.clone();
        契约.identity.audience = 人格.identity.audience.join("、");
        契约.identity.taboos = 人格.identity.redlines.clone();
        契约.identity.role = 人格
            .stance
            .traits
            .first()
            .cloned()
            .unwrap_or_default();
        契约.voice.pronunciation = 人格.tone.vocabulary.clone();
    }

    /// 身份资产 → 契约。
    ///
    /// 视觉资产的主色与配色能唯一对上 aim 的 `look_spec` 与 `brand.colors`；
    /// 声音资产的**音色标识、音调、语速、情绪原样进 `voice`**——
    /// 这四项以前**根本没有来源**，契约里是空的，成片那一步就卡住
    /// （`docs/kernel.md` §2.11）。基频与语速实测值进 `voice.measured`
    /// （aim 那边的键名是 `f0_median` / `chars_per_sec`），
    /// 音色描述进 `voice.voice_name`——那是 aim 给音色写的展示名。
    ///
    /// **颜色在这一步就筛**：不是 `#RRGGBB` 的主色与配色**直接不填**——
    /// aim 的 `validate()` 查的就是颜色形状，坏颜色会让整份契约读不了。
    ///
    /// **返回值是「没生效的项」**：不合法的音调与语速**不写进契约**，
    /// 而是列出来交给调用方（如实的软缺项）——
    /// 悄悄写进去就是让引擎那边报一个看不懂的错。
    pub fn 合资产(&self, 资产: &[IdentityAsset], 契约: &mut 身份契约) -> Vec<String> {
        let mut 没生效: Vec<String> = Vec::new();
        let 现在 = chrono::Utc::now();
        // 本机创作的使用范围：没有要核对的外发范围，空表——
        // 禁止范围按前缀命中「当前这次使用」的范围，本机使用没有名字可命中。
        let 本机创作: &[String] = &[];
        for 一项 in 资产 {
            // **授权先查**（`aim-design` §5：授权未知的敏感资产，
            // 相应生成能力不可用）：过期、还没生效、模态没获准的资产，
            // 它的参数**不进契约**。这不是降级——配音拿不到授权过的声音，
            // 成片就该被挡在硬缺项上，而不是拿引擎默认的声音顶替。
            // 理由如实进软缺项与报告；域模型那套「允许」只有一份（§2.9）。
            let 模态 = match &一项.params {
                AssetParams::Voice(_) => Modality::Audio,
                AssetParams::Visual(_) => Modality::Video,
            };
            if let Err(授权错) = 一项.license.允许(模态, 现在, 本机创作) {
                let 类 = if matches!(一项.params, AssetParams::Voice(_)) {
                    "assets(声音)"
                } else {
                    "assets(视觉)"
                };
                没生效.push(format!("{类}（{}）", 授权错));
                continue;
            }
            match &一项.params {
                AssetParams::Voice(声) => {
                    if !声.voice_id.trim().is_empty() {
                        契约.voice.voice_id = 声.voice_id.clone();
                    }
                    // 音调与语速**逐项查**：一个超范围不代表另一个也超。
                    // `声.校验()` 一次报一个错，这里要的是「哪几项没生效」。
                    if let Some(音调) = 声.pitch {
                        if (音调下限..=音调上限).contains(&音调) {
                            契约.voice.pitch = Some(音调);
                        } else {
                            没生效.push(format!(
                                "voice.pitch（音调 {音调} 超出 {音调下限}～{音调上限}）"
                            ));
                        }
                    }
                    if let Some(语速) = 声.speed {
                        if (语速下限..=语速上限).contains(&语速) {
                            契约.voice.speed = Some(语速);
                        } else {
                            没生效.push(format!(
                                "voice.speed（语速 {语速} 超出 {语速下限}～{语速上限}）"
                            ));
                        }
                    }
                    if let Some(情绪) = &声.emotion {
                        if !情绪.trim().is_empty() {
                            契约.voice.emotion = Some(情绪.clone());
                        }
                    }
                    契约
                        .voice
                        .measured
                        .insert("f0_median".to_string(), 声.base_frequency);
                    契约
                        .voice
                        .measured
                        .insert("chars_per_sec".to_string(), 声.speech_rate);
                    if !声.timbre.trim().is_empty() {
                        契约.voice.voice_name = 声.timbre.clone();
                    }
                }
                AssetParams::Visual(视) => {
                    if !视.composition.trim().is_empty() {
                        契约.look = Some(视.composition.clone());
                        契约.look_spec.glasses.style = 视.composition.clone();
                    }
                    if 是颜色(&视.primary_color) {
                        契约.look_spec.vest_color = Some(视.primary_color.clone());
                        契约.look_spec.glasses.color = 视.primary_color.clone();
                        契约.brand.colors.insert("deep".to_string(), 视.primary_color.clone());
                    }
                    if let Some(色) = 视.palette.get(1) {
                        if 是颜色(色) {
                            契约.look_spec.badge_icon_color = Some(色.clone());
                        }
                    }
                    if let Some(色) = 视.palette.get(2) {
                        if 是颜色(色) {
                            契约.look_spec.badge_text_color = Some(色.clone());
                        }
                    }
                    if let Some(色) = 视.palette.get(3) {
                        if 是颜色(色) {
                            契约.brand.colors.insert("light".to_string(), 色.clone());
                        }
                    }
                }
            }
        }
        没生效
    }

    /// 导出：把契约与素材写成 aim 的 `model.json`。
    ///
    /// 素材的键名就是契约里 `assets` 那五个位置（`mascot` / `avatar` …）；
    /// **不认识的键不进契约**——aim 的素材段就那五个位置，
    /// 多塞一个 aim 也不认。
    pub fn 导出(
        &self,
        契约: &身份契约,
        素材: &BTreeMap<String, PathBuf>,
    ) -> Result<导出结果, 导出错误> {
        // **先查硬缺项，再问 aim**：硬缺项是**平台自己的事实**——
        // 缺音色就是缺音色，跟 aim 仓配没配、形状是第几版没有关系。
        // 先问 aim 的话，没配 aim 仓的用户只会看到「读不到 aim 的模型形状规则」，
        // 跑去折腾 aim，而真正缺的是创作工坊页「声音」那一栏的音色
        // （`docs/kernel.md` §2.9.1「硬缺项当场说清缺哪几项」）。
        let 硬缺 = 契约.硬缺项();
        if !硬缺.is_empty() {
            // **报错文案要带出缺了哪几项**：调用方要一眼看出「缺音色」
            // 还是「缺身份」，不能只丢一句「契约读不了」。
            let 清单 = 硬缺
                .iter()
                .map(|项| format!("缺 {项}"))
                .collect::<Vec<_>>()
                .join("、");
            return Err(导出错误::契约读不了(清单));
        }

        // **再问 aim 契约是第几版**：版本号是 **aim 的事实**
        // （读 aim 仓的 `rules/model-schema.json`），平台不自己写死一个。
        // 两边对不上就当场停——写出去的契约 aim 读不了，
        // 而报错落在 aim 那一头（"比本仓认识的旧"），
        // 根因却在这一头：用户只会去折腾 aim。
        let 形状 = 读模型形状(&self.aim仓).map_err(导出错误::写不出)?;
        if 形状.版本 != 身份契约版本 {
            return Err(导出错误::写不出(format!(
                "aim 的 model.json 形状是第 {} 版，平台写到第 {} 版——两边对不上，\
                 先把平台（或 aim）改到同一版",
                形状.版本, 身份契约版本
            )));
        }

        // 落盘的那份是**洗过颜色的副本**——不改调用方传进来的契约。
        let mut 落盘 = 契约.clone();
        // **写进文件的那个版本号是 aim 给的**（不是平台自己记的那个）：
        // 平台上一次读到的就是 aim 声明的那一版。
        落盘.schema = 形状.版本;
        洗颜色(&mut 落盘);
        拷素材(&self.作品目录, 素材, &mut 落盘)?;

        let 文本 = 落盘
            .to_json()
            .map_err(|错| 导出错误::写不出(错.to_string()))?;
        std::fs::create_dir_all(&self.作品目录).map_err(|错| {
            导出错误::写不出(format!("{} 建不出来：{错}", self.作品目录.display()))
        })?;
        let 契约路径 = 身份契约路径(&self.作品目录);
        std::fs::write(&契约路径, 文本).map_err(|错| {
            导出错误::写不出(format!("{} 写不出去：{错}", 契约路径.display()))
        })?;

        Ok(导出结果 {
            契约路径,
            // 版本算的是**落盘那一份**——「这版片子用的是哪版人设」
            // 问的是盘上的东西，不是内存里那份。
            版本: 落盘.版本(),
            硬缺项: 落盘.硬缺项(),
            软缺项: 落盘.软缺项(),
            // 低层的 `导出` 不管报告——报告是 `导出身份` 那一层的账
            // （它才拿得着人格版本与资产）。
            报告错误: None,
        })
    }

    /// 导出身份：人格契约 + 身份资产 → `model.json`，**同批写导出报告**。
    ///
    /// **这是平台写 `model.json` 的唯一入口**：aiv 的配音链路读的
    /// 就是这份文件（`AIM_MODEL` 指它）——平台不写它，
    /// 第 3 步就卡在「身份契约还没有」（`docs/kernel.md` §2.9.1）。
    ///
    /// **软缺项 = 契约自身的软缺项 + 合资产没生效的项**：
    /// 超范围的音调与语速不写进契约，但要**如实报出来**——
    /// 悄悄丢掉就没人知道参数被引擎按默认值用了。
    ///
    /// **报告落盘失败不算导出失败**：契约已经写成了，退整个导出
    /// 反而把契约弄丢；错误从 [`导出结果::报告错误`] 交出去，
    /// 调用方必须把它亮给人看——「同步了但没留报告」不算同步完。
    ///
    /// **素材是空的**：平台现在还没有形象素材文件的来源
    /// （视觉资产里只有主色与构图，没有文件路径），
    /// 素材缺失按 aim 的口径是降级，不是错误。
    pub fn 导出身份(
        &self,
        来源: &身份来源,
    ) -> Result<(身份契约, 导出结果), 导出错误> {
        let 人格 = &来源.人格;
        let mut 契约 = 身份契约::空(人格.person_id.clone());
        self.合人格(人格, &mut 契约);
        let 没生效 = self.合资产(&来源.资产, &mut 契约);
        // **硬缺先带上没生效的原因**：缺 `voice.voice_id` 可能正是
        // 授权失效造成的——只说「去把音色配上」，用户会去反复配一个
        // 已经配过的东西；授权的账要说在导出的报错里（§2.9.1 的同一口径）。
        let 硬缺 = 契约.硬缺项();
        if !硬缺.is_empty() && !没生效.is_empty() {
            let 清单 = 硬缺
                .iter()
                .map(|项| format!("缺 {项}"))
                .collect::<Vec<_>>()
                .join("、");
            let 原因 = 没生效
                .iter()
                .map(|项| format!("另有：{项}"))
                .collect::<Vec<_>>()
                .join("；");
            return Err(导出错误::契约读不了(format!("{清单}；{原因}")));
        }
        let mut 结果 = self.导出(&契约, &BTreeMap::new())?;
        结果.软缺项.extend(没生效.iter().cloned());
        // **同批写报告**（`docs/kernel.md` §2.9.1）：没有报告不能称为
        // 「身份已同步」。aim 的形状版本在这上面已经读过（导出时核过），
        // 直接用——不再读一遍规则文件。
        let 报告 = 生成报告(
            &契约,
            &结果.版本,
            身份契约版本,
            &来源.人格版本,
            &来源.资产,
            &没生效,
        );
        结果.报告错误 = 落报告(&self.作品目录, &报告).err();
        Ok((契约, 结果))
    }

    /// 体检：跑 aim 的 doctor（走运行信封）看这份契约齐不齐。
    ///
    /// **只报告，不改**——aim 的 doctor 是「只报告，不改」，
    /// 平台这边也一样：体检是给人看的，不是自动修复器。
    /// 素材不见了的原因是多样的（没生成 / 路径写错 / 素材在别的机器上），
    /// 自作主张补一个空文件只会把问题盖住。
    pub fn 体检(&self) -> Result<体检报告, 导出错误> {
        let 契约路径 = 身份契约路径(&self.作品目录);
        // **解释器没配就说没配**：不许自己找一个顶上——
        // 自己找的那个与体检用的可能不是同一个。
        let 解释器 = self.解释器.trim();
        if 解释器.is_empty() {
            return Err(导出错误::跑不了(
                "没配解释器（去设置页的「引擎」那一节填；老用户也可以设 VP_PYTHON）".to_string(),
            ));
        }
        let 结果 = 跑体检信封(解释器, &self.aim仓, &体检请求(&契约路径))?;

        // **状态与码是两截**（aim 信封的口径）：doctor 的码 0 与 1 都映成
        // ok——码 1 是「缺素材、会降级」的体检结论，不是跑挂；码 2 是
        // 「契约读不了」，信封映成 precondition。
        match 结果.状态.as_str() {
            "ok" => match 结果.退出码 {
                0 => {
                    // **doctor 的结论补进报告**：同步过、体检齐不齐，
                    // 一份账说清（§2.9.1）。
                    补doctor结论(&self.作品目录, 体检结论 { exit_code: 0, ready: true });
                    Ok(体检报告 {
                        退出码: 0,
                        行: 结果.报告,
                        齐了: true,
                    })
                }
                1 => {
                    补doctor结论(&self.作品目录, 体检结论 { exit_code: 1, ready: false });
                    Ok(体检报告 {
                        退出码: 1,
                        行: 结果.报告,
                        齐了: false,
                    })
                }
                // **状态与退出码打架**：aim 只把 0 与 1 映成 ok，
                // 来了别的码说明引擎的信封坏了——照实说，不挑一个信。
                其它 => Err(导出错误::跑不了(format!(
                    "信封自相矛盾：状态是 ok，退出码却是 {其它}（{}）",
                    契约层含义(其它)
                ))),
            },
            "precondition" => Err(导出错误::契约读不了(if 结果.报告.is_empty() {
                结果.诊断.join("\n")
            } else {
                结果.报告.join("\n")
            })),
            其它状态 => Err(导出错误::跑不了(format!(
                // **口径从一处取**（`services::exit_code`）：
                // aim 的退出码是它自己那一份，跟契约层不一样。
                "doctor.py 退出码 {}（{}）：信封说 {}——{}",
                结果.退出码,
                aim体检含义(结果.退出码),
                其它状态,
                结果.诊断.join("；")
            ))),
        }
    }
}

/// 跑一次体检信封：请求落盘 → aim 统一入口 → 读结果。
///
/// **只管把结果拿回来**：ok 里带码 1、precondition 是「契约读不了」，
/// 这些是体检自己的语义，解释在 [`身份导出器::体检`]——这里不抢。
///
/// **引擎没交结果就是没交**（§2.12.7 的「请求坏了也交一份结果」
/// 是引擎的规矩，平台按着这份规矩核它）：跑挂了按进程的账说，
/// 跑成了也不许把「没交结果」当成功——结果信封是流程的唯一凭据。
fn 跑体检信封(
    解释器: &str,
    aim仓: &Path,
    请求: &serde_json::Value,
) -> Result<信封结果, 导出错误> {
    let 临时 = std::env::temp_dir().join(format!("vp-aim-run-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&临时)
        .map_err(|错| 导出错误::跑不了(format!("信封的临时目录建不出来（{}）：{错}", 临时.display())))?;
    let 结果 = 跑体检信封在(&临时, 解释器, aim仓, 请求);
    // **错也要清**：失败路径上留一地临时文件，跑多了把临时目录堆满。
    let _ = std::fs::remove_dir_all(&临时);
    结果
}

/// [`跑体检信封`] 的实体：临时目录建好之后的那段。
fn 跑体检信封在(
    临时: &Path,
    解释器: &str,
    aim仓: &Path,
    请求: &serde_json::Value,
) -> Result<信封结果, 导出错误> {
    let 请求文件 = 临时.join("request.json");
    let 请求文本 =
        serde_json::to_string(请求).map_err(|错| 导出错误::跑不了(format!("请求序列化不了：{错}")))?;
    std::fs::write(&请求文件, 请求文本)
        .map_err(|错| 导出错误::跑不了(format!("请求写不进去（{}）：{错}", 请求文件.display())))?;

    let 结果文件 = 临时.join("result.json");
    let 参数 = 形象信封参数(&请求文件, &结果文件);
    let 参数引用: Vec<&str> = 参数.iter().map(|项| 项.as_str()).collect();
    let 跑 = 跑python(解释器, aim仓, &参数引用, &[], 体检时限).map_err(|错| match 错 {
        vp_executor_runtime::通道错误::Timeout { limit, .. } => 导出错误::跑不了(format!(
            "体检超时（限 {limit} 秒）——引擎没在时限内把体检结果交出来"
        )),
        其它 => 导出错误::跑不了(其它.to_string()),
    })?;

    let 信封 = match std::fs::read_to_string(&结果文件) {
        Ok(文本) => Some(解信封结果(&文本).map_err(|原因| {
            导出错误::跑不了(format!("结果信封读不了（{}）——{}", 结果文件.display(), 原因))
        })?),
        Err(_) => None,
    };
    let Some(信封) = 信封 else {
        return Err(导出错误::跑不了(if 跑.退出码 == 0 {
            format!(
                "退出码是 0，但结果信封没交出来（{}）——流程以 result 为准，这个成功认不了",
                结果文件.display()
            )
        } else {
            format!(
                "结果信封没交出来（{}）——{}",
                结果文件.display(),
                失败说明(&跑, 契约层含义)
            )
        }));
    };
    if 信封.状态 != "ok" && 信封.状态 != "precondition" {
        // **precondition 是体检自己的结论**（契约读不了），交回
        // [`身份导出器::体检`] 解释；其余状态（usage / failed）
        // 才是「这次没跑成」。
        return Err(导出错误::跑不了(体检信封没过的说法(&信封)));
    }
    Ok(信封)
}

/// 信封说没跑成时给人看的那句话。
///
/// **状态词原样带上，人话按 `契约层含义` 说**：状态词是引擎信封里
/// 那套契约词汇，中文的解释在 `services/exit_code.rs`——那份映射
/// 只有一处，体检不另造一份词汇，造了迟早两边对不上。
///
/// **名字里不带「失败说明」**：守卫按调用形状扫「口径要带上」，
/// 名字撞了它的子串扫描，就成了要另立豁免的第二处。
fn 体检信封没过的说法(结果: &信封结果) -> String {
    let mut 出 = format!(
        "信封说 {}（退出码 {}，{}）",
        结果.状态,
        结果.退出码,
        契约层含义(结果.退出码)
    );
    if !结果.诊断.is_empty() {
        出.push('：');
        出.push_str(&结果.诊断.join("；"));
    }
    出
}

/// 是不是 `#RRGGBB` 形式的颜色。
///
/// **照 aim 的口径**（`aimkit/model.py:_color_problems()`）：
/// 去掉首尾空白后正好七个字符、头一个是 `#`、其余六个都是十六进制。
/// 字符数按**字符**算不是按字节——跟 Python 的 `len()` 一样。
///
/// 空串算「没定」而不是「坏颜色」——aim 那边空串是合法的
/// （渲染退回中性色）。
fn 是颜色(值: &str) -> bool {
    let 文本 = 值.trim();
    if 文本.is_empty() {
        return true;
    }
    let 字符: Vec<char> = 文本.chars().collect();
    字符.len() == 7 && 字符[0] == '#' && 字符[1..].iter().all(|字| 字.is_ascii_hexdigit())
}

/// 把不合法的颜色从契约里去掉。
///
/// **丢，不是写空串**：`Option` 字段置 `None`（不写进 JSON），
/// `String` 字段置空串（空串序列化时跳过），
/// `brand.colors` 里坏的那一项**从 map 里删掉**（好颜色留着）。
///
/// 坏颜色会让 aim 整份契约读不了——`validate()` 报的是「形状不对」，
/// 不是「这项没填」。
fn 洗颜色(契约: &mut 身份契约) {
    for 槽 in [
        &mut 契约.look_spec.vest_color,
        &mut 契约.look_spec.badge_icon_color,
        &mut 契约.look_spec.badge_text_color,
    ] {
        if let Some(值) = 槽.as_ref() {
            if !是颜色(值) {
                *槽 = None;
            }
        }
    }
    if !是颜色(&契约.look_spec.glasses.color) {
        契约.look_spec.glasses.color = String::new();
    }
    契约.brand.colors.retain(|_, 值| 是颜色(值));
}

/// 素材拷进作品目录，契约里记相对路径。
///
/// 相对路径是**相对 `model.json` 所在目录**——aim 的 `resolve(base, value)`
/// 就这么解析。
fn 拷素材(
    作品目录: &Path,
    素材: &BTreeMap<String, PathBuf>,
    契约: &mut 身份契约,
) -> Result<(), 导出错误> {
    let 素材目录 = 素材路径(作品目录);
    for (键, 源) in 素材 {
        // **不认识的键不进契约**——aim 的素材段就那五个位置。
        // 连拷贝都不做：拷了没人引用，只是白占地方。
        if !matches!(
            键.as_str(),
            "source" | "mascot" | "mascot_plain" | "avatar" | "pose_sheet"
        ) {
            continue;
        }
        // 素材缺失不是错误，是降级——跳过这一项，契约里那一格就空着。
        if !源.is_file() {
            continue;
        }
        let Some(文件名) = 源.file_name().map(|名| 名.to_string_lossy().to_string()) else {
            continue;
        };
        let 目标 = 素材目录.join(&文件名);
        if !同一文件(源, &目标) {
            std::fs::create_dir_all(&素材目录).map_err(|错| {
                导出错误::写不出(format!("{} 建不出来：{错}", 素材目录.display()))
            })?;
            std::fs::copy(源, &目标).map_err(|错| {
                导出错误::写不出(format!(
                    "{} 拷不到 {}：{错}",
                    源.display(),
                    目标.display()
                ))
            })?;
        }
        let 相对 = format!("assets/{文件名}");
        match 键.as_str() {
            "source" => 契约.assets.source = Some(相对),
            "mascot" => 契约.assets.mascot = Some(相对),
            "mascot_plain" => 契约.assets.mascot_plain = Some(相对),
            "avatar" => 契约.assets.avatar = Some(相对),
            "pose_sheet" => 契约.assets.pose_sheet = Some(相对),
            _ => {}
        }
    }
    Ok(())
}

/// 两个路径是不是同一个文件。
///
/// **比规范化之后的路径，不比字符串**：`/a/../b/x.png` 与 `/b/x.png`
/// 是同一个文件。也不能用 `canonicalize`——目标文件可能还不存在。
fn 同一文件(甲: &Path, 乙: &Path) -> bool {
    规范化(甲) == 规范化(乙)
}

/// 词法规范化：解掉 `.` 与 `..`，不碰文件系统。
fn 规范化(路径: &Path) -> PathBuf {
    let 绝对 = std::path::absolute(路径).unwrap_or_else(|_| 路径.to_path_buf());
    let mut 结果 = PathBuf::new();
    for 段 in 绝对.components() {
        match 段 {
            Component::CurDir => {}
            // `..` 往回退一层——退到根就退不动了（`pop` 返回 false，
            // 根目录不被吃掉）。
            Component::ParentDir => {
                结果.pop();
            }
            其它 => 结果.push(其它.as_os_str()),
        }
    }
    结果
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::envelope::信封结果版本;
    use crate::services::model_schema::测试件::{写形状, 形状表};
    use vp_domain::expression_asset::VisualParams;

    fn 临时作品目录() -> tempfile::TempDir {
        tempfile::tempdir().expect("临时目录")
    }

    /// 一份假 aim 仓：**只有形状规则**（导出要读 aim 的版本号）。
    ///
    /// **为什么要有它**：版本号是 aim 的事实，平台读 aim 仓里那一份——
    /// 假仓也要有那一份，不然「读不到」会盖住别的断言。
    fn 假aim仓() -> tempfile::TempDir {
        let 目录 = tempfile::tempdir().expect("临时目录");
        写形状(目录.path(), 形状表);
        目录
    }

    // —— 体检信封：对桩 aim 仓考「请求怎么写、结果怎么读」。
    // 引擎那头的行为（四条规矩、report 语义、码 1 是结论不是失败）
    // 由跨仓契约用例对真 aim 核。

    /// 找一条能跑的解释器（与 channels 测试同一套路）。
    ///
    /// **不写死路径**：CI 上没有这台机器的固定路径；
    /// 一个都没有就跳过并说一声，比假装跑通强。
    fn 测试解释器() -> Option<String> {
        let mut 候选: Vec<String> = Vec::new();
        if let Ok(路径) = std::env::var("VP_PYTHON") {
            if !路径.trim().is_empty() {
                候选.push(路径);
            }
        }
        候选.push(crate::services::channels::缺省解释器.to_string());
        候选.push("python3".to_string());
        for 解释器 in 候选 {
            let 探针 = ["-c", "import sys; sys.exit(0 if sys.version_info >= (3, 7) else 1)"];
            match 跑python(&解释器, Path::new("/tmp"), &探针, &[], Duration::from_secs(10)) {
                Ok(结果) if 结果.退出码 == 0 => return Some(解释器),
                _ => continue,
            }
        }
        None
    }

    /// 带桩统一入口的桩 aim 仓：按给定剧本交一份体检结果。
    ///
    /// **桩替的是「引擎怎么交结果」，不是引擎本身**：剧本里写什么结果，
    /// 体检就得按信封的规矩读出什么——读不出、读歪了，这里就红。
    fn 体检桩仓(剧本: &str) -> tempfile::TempDir {
        let 目录 = 假aim仓();
        std::fs::write(
            目录
                .path()
                .join(crate::services::engine_capabilities::形象统一入口),
            format!(
                "import json, sys\n\
                 args = sys.argv[1:]\n\
                 request = args[args.index('--request') + 1]\n\
                 result = args[args.index('--result') + 1]\n\
                 {剧本}\n"
            ),
        )
        .expect("写桩入口");
        目录
    }

    /// 一份体检结果剧本。
    ///
    /// **报告与诊断跟着状态走**：引擎的规矩是体检的产出放 report、
    /// 没跑成把话放 diagnostics。
    fn 体检剧本(状态: &str, 退出码: i32, schema: &str) -> String {
        let (报告, 诊断) = match 状态 {
            "ok" => ("['aim 的体检行一', 'aim 的体检行二']", "[]"),
            "precondition" => ("['aim 说契约读不了']", "[]"),
            _ => ("[]", "['引擎自己的一句话']"),
        };
        format!(
            "json.dump({{'schema': '{schema}', 'engine': 'aim', 'capability': 'doctor', \
             'status': '{状态}', 'exit_code': {退出码}, 'artifacts': [], \
             'diagnostics': {诊断}, 'report': {报告}}}, \
             open(result, 'w', encoding='utf-8'), ensure_ascii=False)\n\
             raise SystemExit({退出码})\n"
        )
    }

    #[test]
    fn 体检信封照单全收() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 作品 = 临时作品目录();
        let 仓 = 体检桩仓(&体检剧本("ok", 0, 信封结果版本));
        let 导出器 = 身份导出器::new(作品.path().to_path_buf(), 仓.path().to_path_buf())
            .带解释器(解释器);
        let 报告 = 导出器.体检().expect("桩交了成功结果");
        assert_eq!(报告.退出码, 0);
        assert!(报告.齐了, "码 0 就是齐了：{:?}", 报告);
        assert_eq!(
            报告.行,
            vec!["aim 的体检行一".to_string(), "aim 的体检行二".to_string()],
            "体检的产出从结果的 report 来：{:?}",
            报告.行
        );
    }

    #[test]
    fn 体检信封码1是结论不是失败() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 作品 = 临时作品目录();
        let 仓 = 体检桩仓(&体检剧本("ok", 1, 信封结果版本));
        let 导出器 = 身份导出器::new(作品.path().to_path_buf(), 仓.path().to_path_buf())
            .带解释器(解释器);
        let 报告 = 导出器
            .体检()
            .expect("码 1 是体检的结论（缺素材、会降级），不是跑挂");
        assert_eq!(报告.退出码, 1);
        assert!(!报告.齐了, "码 1 就是不齐：{:?}", 报告);
    }

    #[test]
    fn 体检信封契约读不了走precondition() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 作品 = 临时作品目录();
        let 仓 = 体检桩仓(&体检剧本("precondition", 2, 信封结果版本));
        let 导出器 = 身份导出器::new(作品.path().to_path_buf(), 仓.path().to_path_buf())
            .带解释器(解释器);
        let 错 = 导出器.体检().expect_err("契约读不了是错误");
        assert!(
            matches!(错, 导出错误::契约读不了(ref 原文) if 原文.contains("aim 说契约读不了")),
            "码 2 该落「契约读不了」，把引擎的话带出来：{错}"
        );
    }

    #[test]
    fn 体检信封没跑成把引擎的话带出来() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 作品 = 临时作品目录();
        let 仓 = 体检桩仓(&体检剧本("usage", 1, 信封结果版本));
        let 导出器 = 身份导出器::new(作品.path().to_path_buf(), 仓.path().to_path_buf())
            .带解释器(解释器);
        let 文案 = 导出器.体检().expect_err("usage 不是体检的结论").to_string();
        assert!(文案.contains("usage"), "状态词要原样带出来：{文案}");
        // **人话按契约层那份说**：那份映射只有一处，体检不另造词汇。
        assert!(文案.contains("用法错"), "{文案}");
        assert!(文案.contains("引擎自己的一句话"), "引擎的诊断要带出来：{文案}");
    }

    #[test]
    fn 体检结果信封的schema不对要红() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 作品 = 临时作品目录();
        let 仓 = 体检桩仓(&体检剧本("ok", 0, "engine.result/9"));
        let 导出器 = 身份导出器::new(作品.path().to_path_buf(), 仓.path().to_path_buf())
            .带解释器(解释器);
        let 文案 = 导出器.体检().expect_err("schema 不对不许装没看见").to_string();
        assert!(
            文案.contains("engine.result/9"),
            "要把来的 schema 说出来：{文案}"
        );
    }

    #[test]
    fn 体检没交结果的信封不许当成功() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 作品 = 临时作品目录();
        // **退 0 也不行**：结果信封是流程的唯一凭据，
        // 没有凭据的成功是假成功。
        let 退0 = 体检桩仓("raise SystemExit(0)\n");
        let 导出器 = 身份导出器::new(作品.path().to_path_buf(), 退0.path().to_path_buf())
            .带解释器(解释器.clone());
        let 文案 = 导出器.体检().expect_err("没交结果不算成功").to_string();
        assert!(文案.contains("这个成功认不了"), "{文案}");

        // **退了非 0 又没交结果**：按进程的账说（退出码 + 口径）。
        let 退3 = 体检桩仓("raise SystemExit(3)\n");
        let 导出器 = 身份导出器::new(作品.path().to_path_buf(), 退3.path().to_path_buf())
            .带解释器(解释器);
        let 文案 = 导出器.体检().expect_err("没交结果不算成功").to_string();
        assert!(文案.contains("结果信封没交出来"), "{文案}");
        assert!(文案.contains("退出码 3"), "进程的账要带上：{文案}");
    }

    #[test]
    fn 导出会写出model_json与相对路径的素材() {
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let 素材目录 = 目录.path().join("assets");
        std::fs::create_dir_all(&素材目录).unwrap();
        let 立绘 = 素材目录.join("mascot.png");
        std::fs::write(&立绘, b"\x89PNG\r\n\x1a\n").unwrap();

        let mut 契约 = 身份契约::空("growdu");
        契约.voice.voice_id = "Chinese (Mandarin)_Radio_Host".into();
        契约.assets.mascot = Some("assets/mascot.png".into());

        let 素材 = BTreeMap::from([("mascot".to_string(), 立绘.clone())]);
        let 结果 = 导出.导出(&契约, &素材).expect("导出");

        assert!(结果.契约路径.is_file(), "model.json 要真的落盘");
        let 文本 = std::fs::read_to_string(&结果.契约路径).unwrap();
        let 值: serde_json::Value = serde_json::from_str(&文本).expect("合法 JSON");
        assert_eq!(值["assets"]["mascot"], "assets/mascot.png");
        assert_eq!(值["schema"], 3);
        assert_eq!(结果.版本.len(), 64);

        // **源与目标是同一个路径**（素材本来就在作品目录里）——
        // 这时候不许拷贝。`std::fs::copy(a, a)` 会把那个文件截成 0 字节，
        // 只查 JSON 里路径字符串的断言抓不住，得查字节。
        assert_eq!(
            std::fs::read(&立绘).unwrap(),
            b"\x89PNG\r\n\x1a\n",
            "素材不许被拷成 0 字节——源和目标是同一个文件时"
        );
    }

    #[test]
    fn 硬缺项没补齐就不导出() {
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let 契约 = 身份契约::空("growdu");   // 没有 voice.voice_id
        let 错 = 导出.导出(&契约, &BTreeMap::new()).expect_err("缺音色不该导出");
        assert!(错.to_string().contains("voice.voice_id"),
            "报错要让人一眼看出缺了哪几项：{err}", err = 错);
        assert!(!目录.path().join("model.json").exists(),
            "有硬缺项就不该落 model.json");
    }

    #[test]
    fn 颜色不像rrggbb的就不写进去() {
        // aim 的 validate() 查颜色形状：非空必须是 #RRGGBB。
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let mut 契约 = 身份契约::空("growdu");
        契约.voice.voice_id = "v".into();
        契约.look_spec.vest_color = Some("rgb(1,2,3)".into());
        契约.look_spec.badge_icon_color = Some("#GGGGGG".into());
        契约.look_spec.glasses.color = "rgb(4,5,6)".into();
        契约.brand.colors.insert("deep".into(), "rgb(7,8,9)".into());
        契约.brand.colors.insert("light".into(), "#AABBCC".into());
        导出.导出(&契约, &BTreeMap::new()).expect("导出");
        let 文本 = std::fs::read_to_string(目录.path().join("model.json")).unwrap();
        let 值: serde_json::Value = serde_json::from_str(&文本).unwrap();
        assert!(值["look_spec"].get("vest_color").is_none(),
            "坏颜色会让 aim 读不了契约：{文本}");
        assert!(值["look_spec"].get("badge_icon_color").is_none(),
            "坏颜色会让 aim 读不了契约：{文本}");
        assert!(值["look_spec"].get("glasses").and_then(|镜| 镜.get("color")).is_none(),
            "坏颜色会让 aim 读不了契约：{文本}");
        assert!(值["brand"]["colors"].get("deep").is_none(),
            "坏颜色会让 aim 读不了契约：{文本}");
        assert_eq!(值["brand"]["colors"].get("light").and_then(|色| 色.as_str()),
            Some("#AABBCC"), "好颜色要留着：{文本}");
    }

    #[test]
    fn 素材是拷过去的且源没被毁掉() {
        // 源放在作品目录**外面**——这样「拷进去」真的发生一次拷贝，
        // 断言才同时钉住「拷了」与「没毁掉源」。
        let 目录 = 临时作品目录();
        let 外面 = tempfile::tempdir().expect("临时目录");
        let 立绘 = 外面.path().join("mascot.png");
        std::fs::write(&立绘, b"\x89PNG\r\n\x1a\n").unwrap();

        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let mut 契约 = 身份契约::空("growdu");
        契约.voice.voice_id = "v".into();
        let 素材 = BTreeMap::from([("mascot".to_string(), 立绘.clone())]);
        导出.导出(&契约, &素材).expect("导出");

        // 源还在，字节没变。
        assert_eq!(std::fs::read(&立绘).unwrap(), b"\x89PNG\r\n\x1a\n",
            "导出不许毁掉源文件");

        // 素材真的被拷进作品目录了，而且字节一样。
        let 拷过去 = 目录.path().join("assets").join("mascot.png");
        assert!(拷过去.is_file(), "素材要拷进作品目录：{路径:?}", 路径 = 拷过去);
        assert_eq!(std::fs::read(&拷过去).unwrap(), b"\x89PNG\r\n\x1a\n",
            "拷过去的字节要跟源一样");

        // 契约里记的是**相对 model.json 所在目录**的路径。
        let 文本 = std::fs::read_to_string(目录.path().join("model.json")).unwrap();
        let 值: serde_json::Value = serde_json::from_str(&文本).unwrap();
        assert_eq!(值["assets"]["mascot"], "assets/mascot.png", "{文本}");
    }

    #[test]
    fn 源和目标是同一个文件时跳过拷贝() {
        // 路径写法不同、指向同一个文件：`/a/../b/x.png` 与 `/b/x.png`。
        // **要比规范化之后的路径，比字符串会漏掉这一种。**
        let 目录 = 临时作品目录();
        let 素材目录 = 目录.path().join("assets");
        std::fs::create_dir_all(&素材目录).unwrap();
        let 立绘 = 素材目录.join("mascot.png");
        std::fs::write(&立绘, b"\x89PNG\r\n\x1a\n").unwrap();

        // 源写成带 `..` 的绕路写法。
        let 绕路 = 素材目录.join("..").join("assets").join("mascot.png");
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let mut 契约 = 身份契约::空("growdu");
        契约.voice.voice_id = "v".into();
        let 素材 = BTreeMap::from([("mascot".to_string(), 绕路)]);
        导出.导出(&契约, &素材).expect("导出");

        assert_eq!(
            std::fs::read(&立绘).unwrap(),
            b"\x89PNG\r\n\x1a\n",
            "绕路写法指向同一个文件时也不许拷贝——拷了就把素材抹成 0 字节"
        );
    }

    #[test]
    fn 素材不在了就跳过不报错() {
        // 素材缺失不是错误，是降级——契约里那一格空着，导出照样成功。
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let mut 契约 = 身份契约::空("growdu");
        契约.voice.voice_id = "v".into();
        let 素材 = BTreeMap::from([(
            "mascot".to_string(),
            目录.path().join("没有这个.png"),
        )]);
        let 结果 = 导出.导出(&契约, &素材).expect("素材缺失不该是错误");
        let 文本 = std::fs::read_to_string(&结果.契约路径).unwrap();
        let 值: serde_json::Value = serde_json::from_str(&文本).unwrap();
        assert!(值["assets"].get("mascot").is_none(),
            "没拷到的素材不进契约：{文本}");
    }

    #[test]
    fn 合人格把人格映射进契约() {
        let 人格 = PersonaContract {
            schema_version: "1".into(),
            person_id: "growdu".into(),
            identity: vp_domain::persona::contract::Identity {
                display_name: "Growdu".into(),
                positioning: "给你讲内核的老兵".into(),
                audience: vec!["后端工程师".into(), "数据库内核爱好者".into()],
                redlines: vec!["不谈政治".into()],
                ..Default::default()
            },
            tone: vp_domain::persona::contract::Tone {
                language: "zh".into(),
                vocabulary: BTreeMap::from([("行锁".to_string(), "航锁".to_string())]),
                ..Default::default()
            },
            stance: vp_domain::persona::contract::Stance {
                traits: vec!["冷静克制".into(), "可靠".into()],
                ..Default::default()
            },
            taste: Default::default(),
        };
        let 导出 = 身份导出器::new(PathBuf::from("/tmp/作品"), PathBuf::from("/tmp/aim"));
        let mut 契约 = 身份契约::空("growdu");
        导出.合人格(&人格, &mut 契约);

        assert_eq!(契约.identity.name, "Growdu");
        assert_eq!(契约.identity.positioning, "给你讲内核的老兵");
        // v-people 的 audience 是数组，aim 要的是文字。
        assert_eq!(契约.identity.audience, "后端工程师、数据库内核爱好者");
        assert_eq!(契约.identity.taboos, vec!["不谈政治".to_string()]);
        // role 是单值：只取第一条。
        assert_eq!(契约.identity.role, "冷静克制");
        assert_eq!(
            契约.voice.pronunciation.get("行锁").map(String::as_str),
            Some("航锁")
        );
    }

    #[test]
    fn 合资产把视觉资产映射进契约() {
        let 导出 = 身份导出器::new(PathBuf::from("/tmp/作品"), PathBuf::from("/tmp/aim"));
        let 资产 = IdentityAsset {
            asset_id: "visual-1".into(),
            kind: vp_domain::expression_asset::IdentityAssetKind::Visual,
            version: 1,
            checksum: "abc".into(),
            params: AssetParams::Visual(VisualParams {
                primary_color: "#2B4C7E".into(),
                palette: vec![
                    "#2B4C7E".into(),
                    "#F5A623".into(),
                    "#FFFFFF".into(),
                    "#E8F0FA".into(),
                ],
                composition: "3D 卡通小象幼崽".into(),
            }),
            license: vp_domain::expression_asset::AssetLicense {
                owner: "growdu".into(),
                proof_ref: "测试".into(),
                valid_from: None,
                valid_until: None,
                // 与真实路径同一份授权（`自建授权`）：声音资产默认音频与视频。
                allowed_modalities: vec![
                    vp_domain::artifact::Modality::Audio,
                    vp_domain::artifact::Modality::Video,
                ],
                forbidden_scopes: Vec::new(),
            },
            created_at: chrono::Utc::now(),
        };
        let mut 契约 = 身份契约::空("growdu");
        let 没生效 = 导出.合资产(&[资产], &mut 契约);
        assert!(没生效.is_empty(), "视觉资产不该有没生效的项：{没生效:?}");

        assert_eq!(契约.look.as_deref(), Some("3D 卡通小象幼崽"));
        assert_eq!(契约.look_spec.vest_color.as_deref(), Some("#2B4C7E"));
        assert_eq!(契约.look_spec.glasses.color, "#2B4C7E");
        assert_eq!(契约.look_spec.glasses.style, "3D 卡通小象幼崽");
        assert_eq!(契约.look_spec.badge_icon_color.as_deref(), Some("#F5A623"));
        assert_eq!(契约.look_spec.badge_text_color.as_deref(), Some("#FFFFFF"));
        assert_eq!(契约.brand.colors.get("deep").map(String::as_str), Some("#2B4C7E"));
        assert_eq!(契约.brand.colors.get("light").map(String::as_str), Some("#E8F0FA"));
    }

    #[test]
    fn 合资产时坏颜色就不填() {
        // 坏颜色会让 aim 整份契约读不了——**在这一步就该拦住**，
        // 别等到落盘才发现。
        let 导出 = 身份导出器::new(PathBuf::from("/tmp/作品"), PathBuf::from("/tmp/aim"));
        let 资产 = IdentityAsset {
            asset_id: "visual-1".into(),
            kind: vp_domain::expression_asset::IdentityAssetKind::Visual,
            version: 1,
            checksum: "abc".into(),
            params: AssetParams::Visual(VisualParams {
                primary_color: "rgb(1,2,3)".into(),
                palette: vec!["#2B4C7E".into(), "rgb(4,5,6)".into()],
                composition: "3D 卡通小象幼崽".into(),
            }),
            license: vp_domain::expression_asset::AssetLicense {
                owner: "growdu".into(),
                proof_ref: "测试".into(),
                valid_from: None,
                valid_until: None,
                // 与真实路径同一份授权（`自建授权`）：声音资产默认音频与视频。
                allowed_modalities: vec![
                    vp_domain::artifact::Modality::Audio,
                    vp_domain::artifact::Modality::Video,
                ],
                forbidden_scopes: Vec::new(),
            },
            created_at: chrono::Utc::now(),
        };
        let mut 契约 = 身份契约::空("growdu");
        let 没生效 = 导出.合资产(&[资产], &mut 契约);
        assert!(没生效.is_empty(), "视觉资产不该有没生效的项：{没生效:?}");

        assert!(契约.look_spec.vest_color.is_none(), "坏主色不填：{契约:?}");
        assert!(契约.look_spec.glasses.color.is_empty(), "坏主色不填：{契约:?}");
        assert!(
            !契约.brand.colors.contains_key("deep"),
            "坏主色不填：{契约:?}"
        );
        assert!(契约.look_spec.badge_icon_color.is_none(), "坏配色不填：{契约:?}");
    }

    #[test]
    fn 导出的契约能被aim读() {
        // 没配 VP_AIM_DIR 就跳过——但要在输出里说一声，不许悄悄绿。
        let Ok(aim仓) = std::env::var("VP_AIM_DIR") else {
            eprintln!("跳过：没配 VP_AIM_DIR");
            return;
        };
        let 目录 = 临时作品目录();
        // **解释器也得有**：体检要跑 aim 的 doctor。
        // 没配就跳过——跟没配 aim 仓一个待遇，不许拿一个跑不起来的顶上。
        let 解释器 = match std::env::var("VP_PYTHON") {
            Ok(值) if !值.trim().is_empty() => 值,
            _ => {
                eprintln!("跳过：没配 VP_PYTHON");
                return;
            }
        };
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), PathBuf::from(&aim仓))
            .带解释器(解释器);
        let mut 契约 = 身份契约::空("growdu");
        契约.voice.voice_id = "Chinese (Mandarin)_Radio_Host".into();
        契约.identity.name = "Growdu".into();
        契约.voice.voice_name = "电台男主播".into();
        契约.identity.audience = "在做分布式系统的后端工程师".into();
        导出.导出(&契约, &BTreeMap::new()).expect("导出");

        // 退出码 2（契约读不了）走的是**错误分支**——`体检()` 把它变成
        // `Err(导出错误::契约读不了)`，不会出现在 `体检报告.退出码` 里。
        // 所以断言要挂在 match 的两个分支上，不能写成 `assert_ne!(退出码, 2)`。
        match 导出.体检() {
            Ok(报告) => assert!(
                报告.退出码 == 0 || 报告.退出码 == 1,
                "体检只该报 0（齐了）或 1（缺东西），实际是 {码}：{行:?}",
                码 = 报告.退出码,
                行 = 报告.行
            ),
            Err(错) => panic!("aim 读不了这份契约：{错}"),
        }
    }

    /// 造一份声音资产。
    fn 声音资产(参数: vp_domain::expression_asset::VoiceParams) -> IdentityAsset {
        IdentityAsset {
            asset_id: "voice-1".into(),
            kind: vp_domain::expression_asset::IdentityAssetKind::Voice,
            version: 1,
            checksum: "abc".into(),
            params: AssetParams::Voice(参数),
            license: vp_domain::expression_asset::AssetLicense {
                owner: "growdu".into(),
                proof_ref: "测试".into(),
                valid_from: None,
                valid_until: None,
                // 与真实路径同一份授权（`自建授权`）：声音资产默认音频与视频。
                allowed_modalities: vec![
                    vp_domain::artifact::Modality::Audio,
                    vp_domain::artifact::Modality::Video,
                ],
                forbidden_scopes: Vec::new(),
            },
            created_at: chrono::Utc::now(),
        }
    }

    #[test]
    fn 合资产把音色标识音调语速情绪映射进契约() {
        // 这四项以前**根本没有来源**——契约里是空的，成片那一步就卡住。
        let 导出 = 身份导出器::new(PathBuf::from("/tmp/作品"), PathBuf::from("/tmp/aim"));
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "Chinese (Mandarin)_Radio_Host".into(),
            pitch: Some(-3.5),
            speed: Some(1.1),
            emotion: Some("平静".into()),
            base_frequency: 180.0,
            speech_rate: 5.0,
            timbre: "电台男主播".into(),
        });
        let mut 契约 = 身份契约::空("growdu");
        let 没生效 = 导出.合资产(&[资产], &mut 契约);

        assert!(没生效.is_empty(), "合法参数不该有没生效的项：{没生效:?}");
        assert_eq!(契约.voice.voice_id, "Chinese (Mandarin)_Radio_Host");
        assert_eq!(契约.voice.pitch, Some(-3.5));
        assert_eq!(契约.voice.speed, Some(1.1));
        assert_eq!(契约.voice.emotion.as_deref(), Some("平静"));
        assert_eq!(契约.voice.voice_name, "电台男主播");
    }

    #[test]
    fn 合资产时超范围的音调与语速不写进契约() {
        // 坏参数写进契约就是让引擎那边报一句看不懂的错——
        // 这一步就该剔掉，并**如实报出来**。
        let 导出 = 身份导出器::new(PathBuf::from("/tmp/作品"), PathBuf::from("/tmp/aim"));
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "v".into(),
            pitch: Some(30.0),
            speed: Some(0.1),
            ..Default::default()
        });
        let mut 契约 = 身份契约::空("growdu");
        let 没生效 = 导出.合资产(&[资产], &mut 契约);

        assert_eq!(契约.voice.pitch, None, "超范围的音调不该进契约");
        assert_eq!(契约.voice.speed, None, "超范围的语速不该进契约");
        assert_eq!(没生效.len(), 2, "两项都要报出来：{没生效:?}");
        assert!(
            没生效.iter().any(|项| 项.contains("voice.pitch")),
            "该报出音调那项：{没生效:?}"
        );
        assert!(
            没生效.iter().any(|项| 项.contains("voice.speed")),
            "该报出语速那项：{没生效:?}"
        );
    }

    /// 一份人格契约：只要有 `person_id` 与显示名。
    /// 造一份带版本的身份来源（测试用；人格版本是报告要记的那一行）。
    fn 假来源(
        人格: &PersonaContract,
        资产: Vec<vp_domain::expression_asset::IdentityAsset>,
    ) -> 身份来源 {
        身份来源 {
            人格: 人格.clone(),
            人格版本: "release-测试-1".to_string(),
            资产,
        }
    }

    fn 假人格() -> PersonaContract {
        PersonaContract {
            person_id: "growdu".into(),
            identity: vp_domain::persona::contract::Identity {
                display_name: "Growdu".into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }

    #[test]
    fn 导出身份把人格与声音资产写进model_json() {
        // **这是平台写 `model.json` 的唯一入口**：aiv 的配音链路读它，
        // 平台不写它，第 3 步就卡在「身份契约还没有」。
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "Chinese (Mandarin)_Radio_Host".into(),
            pitch: Some(-3.5),
            speed: Some(1.1),
            emotion: Some("平静".into()),
            ..Default::default()
        });
        let (契约, 结果) = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect("导出身份");

        let 契约路径 = 目录.path().join("model.json");
        assert!(契约路径.is_file(), "导出身份要真的落 model.json");
        let 文本 = std::fs::read_to_string(&契约路径).unwrap();
        let 值: serde_json::Value = serde_json::from_str(&文本).expect("合法 JSON");
        assert_eq!(值["voice"]["voice_id"], "Chinese (Mandarin)_Radio_Host", "{文本}");
        assert_eq!(值["voice"]["pitch"], -3.5, "{文本}");
        assert_eq!(值["person"], "growdu", "{文本}");
        assert_eq!(值["identity"]["name"], "Growdu", "{文本}");
        // 契约与落盘那一份是同一份。
        assert_eq!(契约.voice.voice_id, "Chinese (Mandarin)_Radio_Host");
        assert!(结果.硬缺项.is_empty(), "{结果:?}");
    }

    #[test]
    fn aim的形状版本对不上就不导出() {
        // **版本号是 aim 的事实**：aim 涨了形状（4），平台这边还写着旧的号——
        // 写出去的契约 aim 读不了，而报错落在 aim 那一头（「比本仓认识的旧」），
        // 根因却在这一头。两边对不上就当场停。
        let 目录 = 临时作品目录();
        let aim = tempfile::tempdir().expect("临时目录");
        写形状(aim.path(), r#"{"version": 4}"#);
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let mut 契约 = 身份契约::空("growdu");
        契约.voice.voice_id = "v".into();
        let 错 = 导出
            .导出(&契约, &BTreeMap::new())
            .expect_err("版本对不上就不该导出");
        let 文案 = 错.to_string();
        assert!(文案.contains("第 4 版"), "要说清 aim 是第几版：{文案}");
        assert!(文案.contains("第 3 版"), "也要说清平台写到第几版：{文案}");
        assert!(
            !目录.path().join("model.json").exists(),
            "版本对不上就不该落 model.json——写出去 aim 也读不了"
        );
    }

    // —— 导出报告（identity.bundle/1）：没有报告不能称为「身份已同步」。

    #[test]
    fn 导出身份同批写表现包报告() {
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "Chinese (Mandarin)_Radio_Host".into(),
            pitch: Some(-3.5),
            speed: Some(1.1),
            emotion: Some("平静".into()),
            ..Default::default()
        });
        let (_, 结果) = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect("导出身份");
        assert!(结果.报告错误.is_none(), "报告该写得成：{:?}", 结果.报告错误);

        let 报告文本 =
            std::fs::read_to_string(导出报告路径(目录.path())).expect("报告文件在");
        let 报告: 表现包报告 =
            serde_json::from_str(&报告文本).expect("报告是合法的 identity.bundle/1");
        assert_eq!(报告.schema, "identity.bundle/1");
        assert_eq!(报告.engine, "aim");
        // **摘要与结果同源**：任务快照记的 identity_bundle_digest 就是它。
        assert_eq!(报告.bundle_digest, 结果.版本);
        assert_eq!(报告.aim_schema, 3, "aim 的形状版本从规则文件读的");
        assert_eq!(报告.persona.release_id, "release-测试-1", "{报告:?}");
        assert_eq!(报告.persona.person_id, "growdu");
        // 体检还没跑，doctor 段是空的——不编一个结论充数。
        assert_eq!(报告.doctor, None);
    }

    #[test]
    fn 报告的映射如实列着进契约的字段() {
        // **mapped 从实际契约算，不照出处表抄**：字段列表永远如实，
        // 出处标注（from）错了才有用例可抓。这里两头都钉——
        // mapped 的集合 = 落盘契约里非空的字段集合；
        // 每一条的 from 与出处表一致。
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "v1".into(),
            pitch: Some(-3.5),
            speed: Some(1.1),
            ..Default::default()
        });
        let (契约, _) = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect("导出身份");

        let 报告文本 =
            std::fs::read_to_string(导出报告路径(目录.path())).expect("报告文件在");
        let 报告: 表现包报告 = serde_json::from_str(&报告文本).expect("合法报告");
        let mut mapped字段: Vec<&str> =
            报告.mapped.iter().map(|项| 项.field.as_str()).collect();
        mapped字段.sort_unstable();
        let mut 实际 = 进了的字段(&契约);
        实际.sort_unstable();
        assert_eq!(
            mapped字段, 实际,
            "报告列的映射要与实际进契约的字段一字不差——多列是撒谎，少列是漏账"
        );
        // 出处标注与出处表一致（表漏了的字段标注会写「出处没记」，
        // 那行在这条用例里就是红的——出处表必须把真映射都收进来）。
        for 项 in &报告.mapped {
            assert!(
                !项.from.contains("出处没记"),
                "{} 的来源没进出处表——报告在替一条没人认账的映射作证",
                项.field
            );
            assert_eq!(出处(&项.field), Some(项.from.as_str()), "{} 的标注漂了", 项.field);
        }
    }

    #[test]
    fn 报告的省略段说清为什么() {
        // **省略要带原因**：没配资产与配了但超范围是两件事——
        // 前者去配资产，后者改值。
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "v1".into(),
            pitch: Some(99.0), // 超范围：不写进契约，要进省略段
            ..Default::default()
        });
        let (_, 结果) = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect("导出身份");
        assert!(结果.软缺项.iter().any(|项| 项.contains("voice.pitch")), "{:?}", 结果.软缺项);

        let 报告文本 =
            std::fs::read_to_string(导出报告路径(目录.path())).expect("报告文件在");
        let 报告: 表现包报告 = serde_json::from_str(&报告文本).expect("合法报告");
        // 超范围的项带着原因进了省略段。
        let 音调 = 报告
            .omitted
            .iter()
            .find(|项| 项.field == "voice.pitch")
            .expect("超范围的音调要进省略段");
        assert!(音调.reason.contains("超出"), "{}", 音调.reason);
        // 没配视觉资产也说了——「字段空」与「整类没配」是两层原因。
        assert!(
            报告
                .omitted
                .iter()
                .any(|项| 项.field == "assets(视觉)" && 项.reason.contains("没配")),
            "{:?}",
            报告.omitted
        );
    }

    #[test]
    fn 报告带资产的校验和与授权() {
        // **授权事实进账**：「这版片子用的声音参数是哪一份、谁授的权」
        // 事后要答得上来（aim-design §2：每项资产带摘要与许可）。
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "v1".into(),
            ..Default::default()
        });
        let _ = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect("导出身份");

        let 报告文本 =
            std::fs::read_to_string(导出报告路径(目录.path())).expect("报告文件在");
        let 报告: 表现包报告 = serde_json::from_str(&报告文本).expect("合法报告");
        assert_eq!(报告.assets.len(), 1, "{:?}", 报告.assets);
        let 一份 = &报告.assets[0];
        assert_eq!(一份.asset_id, "voice-1");
        assert_eq!(一份.kind, "voice");
        assert_eq!(一份.license.owner, "growdu");
        assert_eq!(一份.license.proof_ref, "测试");
    }

    #[test]
    fn 体检把doctor结论补进报告() {
        let Some(解释器) = 测试解释器() else {
            eprintln!("跳过：这台机器一个能跑的解释器都没有");
            return;
        };
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf())
            .带解释器(解释器);
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "v1".into(),
            ..Default::default()
        });
        let _ = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect("导出身份");

        let 仓 = 体检桩仓(&体检剧本("ok", 0, 信封结果版本));
        let 带桩 = 身份导出器::new(目录.path().to_path_buf(), 仓.path().to_path_buf())
            .带解释器(导出解释器());
        let 报告 = 带桩.体检().expect("桩交了成功结果");
        assert!(报告.齐了);

        // **同一份报告补上了 doctor 段**——不是重写一份新的：
        // persona 版本与摘要还在，结论接在后面。
        let 报告文本 =
            std::fs::read_to_string(导出报告路径(目录.path())).expect("报告文件在");
        let 表现包: 表现包报告 = serde_json::from_str(&报告文本).expect("合法报告");
        assert_eq!(表现包.persona.release_id, "release-测试-1", "同步那段还在");
        assert_eq!(
            表现包.doctor,
            Some(体检结论 { exit_code: 0, ready: true }),
            "doctor 的结论补进去了：{:?}",
            表现包.doctor
        );
    }

    #[test]
    fn 授权过期的声音资产不进契约() {
        // **生成能力不可用是治理规则不是降级**（aim-design §5）：
        // 过期授权的声音，参数不写进契约——成片被硬缺项挡住，
        // 报错把授权的账带上，别让人去反复配一个已经配过的东西。
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let mut 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "v1".into(),
            ..Default::default()
        });
        资产.license.valid_until = Some(chrono::Utc::now() - chrono::Duration::days(1));
        let 错 = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect_err("授权过期，成片该被挡住");
        let 文案 = 导出错误文案(&错);
        assert!(文案.contains("缺 voice.voice_id"), "{文案}");
        assert!(文案.contains("授权已过期"), "{文案}");
        assert!(
            !导出报告路径(目录.path()).exists(),
            "硬缺就停在导出——契约与报告都不落盘"
        );
    }

    #[test]
    fn 声音资产没获准音频模态也不进契约() {
        // allowed_modalities 没列 audio：这个声音不许配音——
        // 治理闸按域模型那一份「允许」说话（词汇只有一份）。
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let mut 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "v1".into(),
            ..Default::default()
        });
        资产.license.allowed_modalities = vec![vp_domain::artifact::Modality::Video];
        let 错 = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect_err("模态没获准，成片该被挡住");
        let 文案 = 导出错误文案(&错);
        assert!(文案.contains("未获准"), "{文案}");

        // **被拒的账在导出成功的场景里也成立**：合法的声音 + 未获准
        // 视频模态的视觉资产——导出照常走（声音授权是齐的），
        // 视觉的参数不进契约，省略段把原因如实列出来。
        let 合法声音 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "v2".into(),
            ..Default::default()
        });
        let 视觉参数 = vp_domain::expression_asset::AssetParams::Visual(
            vp_domain::expression_asset::VisualParams {
                primary_color: "#112233".into(),
                palette: vec![],
                composition: "立绘".into(),
            },
        );
        let mut 未获准的视觉 = IdentityAsset {
            asset_id: "visual-1".into(),
            kind: vp_domain::expression_asset::IdentityAssetKind::Visual,
            version: 1,
            checksum: "def".into(),
            params: 视觉参数,
            license: 合法声音.license.clone(),
            created_at: chrono::Utc::now(),
        };
        未获准的视觉.license.allowed_modalities =
            vec![vp_domain::artifact::Modality::Image];
        let (_契约, 结果) = 导出
            .导出身份(&假来源(&假人格(), vec![合法声音, 未获准的视觉]))
            .expect("声音授权是齐的，导出照常");
        assert!(
            结果.软缺项
                .iter()
                .any(|项| 项.contains("assets(视觉)") && 项.contains("未获准")),
            "视觉的授权账要进省略段：{:?}",
            结果.软缺项
        );
        assert!(
            结果.报告错误.is_none(),
            "报告里也应有这笔账：{:?}",
            结果.报告错误
        );
        let 报告文本 =
            std::fs::read_to_string(导出报告路径(目录.path())).expect("报告落了盘");
        let 报告: 表现包报告 = serde_json::from_str(&报告文本).expect("合法报告");
        assert!(
            报告
                .omitted
                .iter()
                .any(|项| 项.field == "assets(视觉)" && 项.reason.contains("未获准")),
            "报告的省略段把授权的账带上：{:?}",
            报告.omitted
        );
    }

    #[test]
    fn 报告写不出不算导出失败但要说() {
        // **契约已经写成了**：报告写不出去退整个导出，用户的契约反而没了。
        // 但「同步了没留报告」必须亮出来——没有报告不能称为同步完。
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        // 占住报告的位置：同名目录让报告写不进去。
        std::fs::create_dir_all(导出报告路径(目录.path())).expect("占位");
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "v1".into(),
            ..Default::default()
        });
        let (_, 结果) = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect("契约写成了，导出不算失败");
        assert!(
            目录.path().join("model.json").is_file(),
            "契约要真的落了盘"
        );
        let 原因 = 结果.报告错误.expect("报告写不成要说出来");
        assert!(原因.contains("写不出去"), "{原因}");
    }

    /// 给「体检补 doctor」那条用的解释器：从 [`测试解释器`] 抄一份
    /// （`带解释器` 是 move，前面那个导出器已经拿走了）。
    fn 导出解释器() -> String {
        测试解释器().expect("这台机器得有解释器（上一行已经验过）")
    }

    #[test]
    fn 导出身份缺音色时报错要说清缺哪几项() {
        // 硬缺项只有 `voice.voice_id` 会真的缺（`schema` 与 `person`
        // 是平台自己填的）——报错要说出缺哪几项。
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "".into(),
            ..Default::default()
        });
        let 错 = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect_err("缺音色不该导出");
        assert!(错.to_string().contains("voice.voice_id"), "{err}", err = 错);
        assert!(
            !目录.path().join("model.json").exists(),
            "有硬缺项就不该落 model.json"
        );
    }

    #[test]
    fn aim仓不在时也先报硬缺项() {
        // **硬缺项是平台自己的事实**：没配 aim 仓的用户也得先看到「缺音色」，
        // 而不是一句「读不到 aim 的模型形状规则」——那句话会让人去折腾 aim，
        // 而真正缺的是创作工坊页「声音」那一栏。
        let 目录 = 临时作品目录();
        let 导出 = 身份导出器::new(
            目录.path().to_path_buf(),
            PathBuf::from("/tmp/不存在的-aim"),
        );
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "".into(),
            ..Default::default()
        });
        let 错 = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect_err("缺音色不该导出");
        assert!(错.to_string().contains("voice.voice_id"), "{err}", err = 错);
        assert!(
            !目录.path().join("model.json").exists(),
            "有硬缺项就不该落 model.json"
        );
    }

    #[test]
    fn 读不到形状规则就不导出() {
        // **形状版本是 aim 的事实**：读不到就不拿平台自己那个号顶上——
        // 顶上了就是第二份版本号，而用户只会看到 aim 那边报「比本仓认识的旧」。
        let 目录 = 临时作品目录();
        let 导出 = 身份导出器::new(
            目录.path().to_path_buf(),
            PathBuf::from("/tmp/不存在的-aim"),
        );
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "v".into(),
            ..Default::default()
        });
        let 错 = 导出
            .导出身份(&假来源(&假人格(), vec![资产]))
            .expect_err("读不到形状规则就不该导出");
        assert!(
            错.to_string().contains("model-schema.json"),
            "要说清读不到的是哪一份规则：{err}",
            err = 错
        );
        assert!(
            !目录.path().join("model.json").exists(),
            "读不到形状版本就不该落 model.json——写出去 aim 也读不了"
        );
    }

    #[test]
    fn 导出身份把没生效的项如实报进软缺项() {
        // 超范围的音调不写进契约，但要**报出来**——
        // 悄悄丢掉就没人知道这一版的声音是引擎的默认值。
        let 目录 = 临时作品目录();
        let aim = 假aim仓();
        let 导出 = 身份导出器::new(目录.path().to_path_buf(), aim.path().to_path_buf());
        let 资产 = 声音资产(vp_domain::expression_asset::VoiceParams {
            voice_id: "v".into(),
            pitch: Some(30.0),
            ..Default::default()
        });
        let (_, 结果) = 导出.导出身份(&假来源(&假人格(), vec![资产])).expect("导出身份");
        assert!(
            结果.软缺项.iter().any(|项| 项.contains("voice.pitch")),
            "超范围的音调要报进软缺项：{结果:?}"
        );
    }
}
