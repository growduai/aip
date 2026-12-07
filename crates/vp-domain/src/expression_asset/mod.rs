//! 声音与视觉身份资产。
//!
//! 人格四资产（Identity / Tone / Stance / Taste）说的是「这个数字人
//! 是谁、什么性格」；身份资产说的是「同一套数字人在不同模态里
//! 怎么说话、怎么好看」——音色、语速、主色、构图。
//!
//! 资产是**可版本化**的：同一套身份可以有多个版本，产物要记着
//! 自己用的是哪一版（`docs/kernel.md` §13.6 验收：可追溯声音/视觉资产版本）。
//!
//! 资产还带着**授权信息**（所有者、授权证明、使用期限、可用模态、
//! 禁止范围）。这不是摆设：授权过期、超出可用模态、命中禁止范围，
//! 都不许出活（`docs/design-alignment-v1.0.md` 缺口 G-04）。
//!
//! P5 落地。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use crate::artifact::Modality;

/// 身份资产类型。
///
/// 叫「身份资产类型」而不是「资产类型」：人格那边已经有一个
/// `AssetKind`（Identity / Tone / Stance / Taste），两个同名枚举
/// 在同一层里迟早撞车（`docs/kernel.md` §13.6）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IdentityAssetKind {
    /// 声音资产：音色、语速。
    Voice,
    /// 视觉资产：主色、配色、构图。
    Visual,
}

impl IdentityAssetKind {
    /// 稳定标识，用于持久化与跨文档契约。
    pub fn as_str(&self) -> &'static str {
        match self {
            IdentityAssetKind::Voice => "voice",
            IdentityAssetKind::Visual => "visual",
        }
    }

    /// 这个类型的资产允许用于哪些模态。
    ///
    /// 声音资产用于音频，视频里也带声音；视觉资产用于图片与视频。
    pub fn 默认模态(&self) -> Vec<Modality> {
        match self {
            IdentityAssetKind::Voice => vec![Modality::Audio, Modality::Video],
            IdentityAssetKind::Visual => vec![Modality::Image, Modality::Video],
        }
    }
}

/// 授权信息。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetLicense {
    /// 资产所有者。
    pub owner: String,
    /// 授权证明的出处：文件路径、合同编号或工单号。
    pub proof_ref: String,
    /// 授权起始时刻。没有就是一直有效。
    #[serde(default)]
    pub valid_from: Option<DateTime<Utc>>,
    /// 授权截止时刻。
    #[serde(default)]
    pub valid_until: Option<DateTime<Utc>>,
    /// 允许使用的模态。
    pub allowed_modalities: Vec<Modality>,
    /// 禁止的范围。
    ///
    /// 按**前缀**匹配：禁止项写 `external` 时，
    /// `external.social` 也算命中。
    #[serde(default)]
    pub forbidden_scopes: Vec<String>,
}

/// 授权检查没过。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LicenseError {
    /// 授权还没生效。
    #[error("身份资产授权尚未生效（{起始}）")]
    NotYetValid {
        /// 授权起始时刻。
        起始: DateTime<Utc>,
    },

    /// 授权已经过期。
    #[error("身份资产授权已过期（{截止}）")]
    Expired {
        /// 授权截止时刻。
        截止: DateTime<Utc>,
    },

    /// 这个模态没获准使用。
    #[error("身份资产未获准用于{模态}模态")]
    ModalityNotAllowed {
        /// 模态标识。
        模态: String,
    },

    /// 命中禁止范围。
    #[error("身份资产命中禁止范围：{范围}")]
    ForbiddenScope {
        /// 命中的范围。
        范围: String,
    },
}

impl AssetLicense {
    /// 这个授权允许在给定时刻、用给定模态、用给定范围出活吗。
    ///
    /// 检查有先后：先看有效期，再看模态，最后看禁止范围。
    /// 同时踩中好几条时，先报最根本的那条——
    /// 「授权过期」比「这个模态没授权」更值得先说。
    pub fn 允许(
        &self,
        模态: Modality,
        时刻: DateTime<Utc>,
        范围: &[String],
    ) -> Result<(), LicenseError> {
        if let Some(起始) = self.valid_from {
            if 时刻 < 起始 {
                return Err(LicenseError::NotYetValid { 起始 });
            }
        }
        if let Some(截止) = self.valid_until {
            if 时刻 > 截止 {
                return Err(LicenseError::Expired { 截止 });
            }
        }
        if !self.allowed_modalities.contains(&模态) {
            return Err(LicenseError::ModalityNotAllowed {
                模态: 模态.as_str().to_string(),
            });
        }
        for 项 in &self.forbidden_scopes {
            if 项.trim().is_empty() {
                continue;
            }
            for 范围项 in 范围 {
                if 范围项.starts_with(项.trim()) {
                    return Err(LicenseError::ForbiddenScope {
                        范围: 范围项.clone(),
                    });
                }
            }
        }
        Ok(())
    }
}

/// 音调的下限：`-12`。
///
/// **这是 MiniMax 的口径**（`t2a_v2` 的 `voice_setting.pitch`），
/// 不是平台自定的审美标准。写进领域层是为了让**界面、导出器与适配器
/// 拿同一把尺子**——三处各写一个数，早晚会对不上
/// （`docs/kernel.md` §2.11）。
pub const 音调下限: f64 = -12.0;

/// 音调的上限：`12`。
pub const 音调上限: f64 = 12.0;

/// 语速的下限：`0.5`。
pub const 语速下限: f64 = 0.5;

/// 语速的上限：`2.0`。
pub const 语速上限: f64 = 2.0;

/// 声音参数。
///
/// **语音参数只有一个来源**：音色标识、音调、语速、情绪都在这里，
/// 导出成契约时原样进 `voice`（`docs/kernel.md` §2.11）。
/// 以前这四项**根本没有来源**——契约里那几个字段是空的，
/// 成片那一步就卡住。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VoiceParams {
    /// 引擎认的音色标识。
    ///
    /// **原样传进引擎**（MiniMax 的 `voice_setting.voice_id`、
    /// aiv 的 `model.json` 的 `voice.voice_id`），平台不做映射。
    /// 空 = 还没定音色：导出时契约会报硬缺项 `voice.voice_id`。
    #[serde(default)]
    pub voice_id: String,
    /// 音调：`音调下限`～`音调上限`。
    ///
    /// `None` = 不调，用引擎的默认。
    #[serde(default)]
    pub pitch: Option<f64>,
    /// 语速倍率：`语速下限`～`语速上限`。
    ///
    /// **与 `speech_rate` 不是一回事**：那个是实测值（每秒念几个字），
    /// 这个是引擎那边的倍率。
    #[serde(default)]
    pub speed: Option<f64>,
    /// 情绪：开心、平静、激动……
    ///
    /// `None` = 不指定。
    #[serde(default)]
    pub emotion: Option<String>,
    /// 基频（Hz）。中文口播大致落在 120～260。
    pub base_frequency: f64,
    /// 语速：每秒念多少个字符（实测值）。
    pub speech_rate: f64,
    /// 音色描述：沉稳、 brisk、播音腔……
    pub timbre: String,
}

impl VoiceParams {
    /// 参数自检。
    ///
    /// **范围按 MiniMax 的口径**（`音调下限`…`语速上限`）：
    /// 超范围的参数在**进引擎之前**就被拒，不让它跑到引擎那边才报错。
    ///
    /// **`voice_id` 空不算错**：音色还没定是正常状态。
    /// 真要用的时候导出器会报硬缺项 `voice.voice_id`——
    /// 那是「契约齐不齐」的问题，不是「这份参数不合法」。
    pub fn 校验(&self) -> Result<(), AssetError> {
        if let Some(音调) = self.pitch {
            // 用 `!contains()`：NaN 与任何数比较都是 false，
            // `contains` 也就是 false——写成 `值 < 下界 || 值 > 上界` 的话
            // NaN 会**悄悄通过**（两个比较都是 false，取反后是 true）。
            if !(音调下限..=音调上限).contains(&音调) {
                return Err(AssetError::参数不合法 {
                    说明: format!("音调 {音调} 超出 {音调下限}～{音调上限}"),
                });
            }
        }
        if let Some(语速) = self.speed {
            if !(语速下限..=语速上限).contains(&语速) {
                return Err(AssetError::参数不合法 {
                    说明: format!("语速 {语速} 超出 {语速下限}～{语速上限}"),
                });
            }
        }
        Ok(())
    }
}

/// 视觉参数。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VisualParams {
    /// 主色，`#RRGGBB`。
    pub primary_color: String,
    /// 配色表。
    pub palette: Vec<String>,
    /// 构图说明。
    pub composition: String,
}

/// 身份资产的参数。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AssetParams {
    /// 声音参数。
    Voice(VoiceParams),
    /// 视觉参数。
    Visual(VisualParams),
}

/// 身份资产不合法。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AssetError {
    /// 缺少标识。
    #[error("身份资产缺少标识")]
    MissingId,

    /// 资产类型与参数对不上。
    #[error("身份资产类型与参数对不上：{类型}")]
    KindMismatch {
        /// 声明的类型。
        类型: String,
    },

    /// 授权没有所有者。
    #[error("身份资产授权缺少所有者")]
    MissingOwner,

    /// 参数超出取值范围。
    #[error("身份资产参数不合法：{说明}")]
    参数不合法 {
        /// 是哪个参数、为什么。
        说明: String,
    },
}

/// 一个身份资产。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdentityAsset {
    /// 资产标识。
    pub asset_id: String,
    /// 资产类型。
    pub kind: IdentityAssetKind,
    /// 版本号，从 1 开始。
    pub version: u32,
    /// 参数的校验和：同参数同校验和，参数变了校验和就变。
    pub checksum: String,
    /// 参数。
    pub params: AssetParams,
    /// 授权。
    pub license: AssetLicense,
    /// 创建时刻。
    pub created_at: DateTime<Utc>,
}

impl IdentityAsset {
    /// 建一个身份资产。
    ///
    /// 校验和由参数算出来，不由调用方给——
    /// 参数和校验和必须对得上，否则「可追溯」就是空话。
    pub fn new(
        asset_id: impl Into<String>,
        kind: IdentityAssetKind,
        params: AssetParams,
        license: AssetLicense,
    ) -> Result<Self, AssetError> {
        let asset = Self {
            asset_id: asset_id.into(),
            kind,
            version: 1,
            checksum: 校验和(&params),
            params,
            license,
            created_at: Utc::now(),
        };
        asset.校验()?;
        Ok(asset)
    }

    /// 校验这个资产合不合格。
    pub fn 校验(&self) -> Result<(), AssetError> {
        if self.asset_id.trim().is_empty() {
            return Err(AssetError::MissingId);
        }
        if self.license.owner.trim().is_empty() {
            return Err(AssetError::MissingOwner);
        }
        let 对得上 = matches!(
            (&self.kind, &self.params),
            (IdentityAssetKind::Voice, AssetParams::Voice(_)) | (IdentityAssetKind::Visual, AssetParams::Visual(_))
        );
        if !对得上 {
            return Err(AssetError::KindMismatch {
                类型: self.kind.as_str().to_string(),
            });
        }
        // **参数也要查**：音调、语速超范围的话，这份资产造出来就没法用。
        // 放在这里查（而不是只在保存时查）是因为资产能从文件里读回来——
        // 读回来的那份也得过同一道检查。
        if let AssetParams::Voice(参数) = &self.params {
            参数.校验()?;
        }
        Ok(())
    }

    /// 这个资产在给定条件下能不能出活。
    pub fn 允许(
        &self,
        模态: Modality,
        时刻: DateTime<Utc>,
        范围: &[String],
    ) -> Result<(), LicenseError> {
        self.license.允许(模态, 时刻, 范围)
    }

    /// 声音参数。类型对不上就是没有。
    pub fn 声音参数(&self) -> Option<&VoiceParams> {
        match &self.params {
            AssetParams::Voice(参数) => Some(参数),
            AssetParams::Visual(_) => None,
        }
    }

    /// 视觉参数。类型对不上就是没有。
    pub fn 视觉参数(&self) -> Option<&VisualParams> {
        match &self.params {
            AssetParams::Visual(参数) => Some(参数),
            AssetParams::Voice(_) => None,
        }
    }
}

/// 参数的校验和：sha256 十六进制。
///
/// 摘要算法放在 `vp_common` 里：写入侧和读取侧必须用同一份实现，
/// 各写一遍早晚会对不上（`docs/kernel.md` §2.3.3）。
fn 校验和(params: &AssetParams) -> String {
    let 文本 = serde_json::to_string(params).unwrap_or_default();
    vp_common::文本摘要(&文本)
}
