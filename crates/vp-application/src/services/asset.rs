//! 身份资产的保存服务。
//!
//! **保存就是存一版新的**：同一份身份资产的每次修改都存成新版本，
//! 旧版本留在清单里——产物记着自己用的是哪一版，回头翻得出来
//! （`docs/kernel.md` §2.11）。
//!
//! 这一层管三件事：
//! - **版本号由它算**：仓储只报「现在最高是第几版」，下一版是这一层的事；
//! - **校验和重算**：校验和是参数的摘要，由参数算出来，不由调用方给；
//! - **参数要过校验**：音调、语速超范围的存不进去
//!   （范围见 `docs/kernel.md` §2.11）。

use std::collections::BTreeMap;

use chrono::Utc;
use vp_domain::expression_asset::{
    AssetLicense, AssetParams, IdentityAsset, IdentityAssetKind, VoiceParams,
};
use vp_domain::ports::{IdentityAssetRepository, RepositoryError};

/// 主声音资产的标识前缀。
///
/// **一份实例只有一份主声音**：界面上那四个输入改的就是它。
/// 标识是定出来的（`voice-{person_id}`），不是随机的——
/// 随机的话每次保存都变成一份新资产，版本就断了。
pub const 主声音前缀: &str = "voice-";

/// 保存声音资产的入参。
///
/// **只带语音参数**：音色标识、音调、语速、情绪。
/// 基频与实测语速是**测出来的**，不是人填的——它们跟着上一版走。
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct 保存声音资产入参 {
    /// 音色标识。空 = 还没定音色（导出时报硬缺项 `voice.voice_id`）。
    pub voice_id: String,
    /// 音调：`-12`～`12`。
    pub pitch: Option<f64>,
    /// 语速倍率：`0.5`～`2.0`。
    pub speed: Option<f64>,
    /// 情绪。
    pub emotion: Option<String>,
}

/// 身份资产的保存错误。
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum 资产错误 {
    /// 仓储不可用。
    #[error("身份资产仓储不可用：{0}")]
    仓储(String),

    /// 资产本身不合法（超范围、缺授权……）。
    #[error("身份资产不合法：{0}")]
    不合法(String),

    /// 存的不是声音资产。
    #[error("这里只能保存声音资产")]
    不是声音,
}

/// 身份资产的保存服务。
pub struct AssetService<'a> {
    /// 身份资产仓储。
    assets: &'a dyn IdentityAssetRepository,
    /// 当前数字人。
    person_id: String,
}

impl<'a> AssetService<'a> {
    /// 造一个保存服务。
    pub fn new(assets: &'a dyn IdentityAssetRepository, person_id: &str) -> Self {
        Self {
            assets,
            person_id: person_id.to_string(),
        }
    }

    /// 主声音资产的标识。
    ///
    /// **定出来的，不是随机的**：随机标识会让每次保存都变成一份新资产，
    /// 「这份声音的第几版」就断了。
    pub fn 主声音标识(&self) -> String {
        format!("{主声音前缀}{}", self.person_id)
    }

    /// 保存一份声音资产：版本 +1，校验和重算。
    ///
    /// **旧版本留着**：同一份身份资产的每次修改都是新版本，
    /// 产物记着自己用的是哪一版。
    ///
    /// **授权沿用上一版的**：授权是别人的东西，用户改音色参数
    /// 不等于换了一份授权。第一版是本机自建的，授权就是自建的。
    pub fn 保存声音资产(
        &self,
        入参: &保存声音资产入参,
    ) -> Result<IdentityAsset, 资产错误> {
        let 资产标识 = self.主声音标识();

        // **版本号从仓储问出来，不自己数**：
        // 仓储只报「现在最高是第几版」，下一版是这一层的事
        // （`IdentityAssetRepository::最新版本`）。
        let 最新 = self
            .assets
            .最新版本(&资产标识)
            .map_err(|错| 资产错误::仓储(错.to_string()))?;
        let 下一版 = 最新.map(|版本| 版本 + 1).unwrap_or(1);

        // 上一版的**参数与授权**要带过来：基频与实测语速是测出来的，
        // 授权是别人给的权利——两样都不该因为改了一次音色就没了。
        let 上一版 = match 最新 {
            Some(版本) => self
                .assets
                .load_asset(&资产标识, 版本)
                .map_err(|错| 资产错误::仓储(错.to_string()))?,
            None => None,
        };

        let 旧参数 = 上一版.as_ref().and_then(|资产| 资产.声音参数());
        let 参数 = AssetParams::Voice(VoiceParams {
            voice_id: 入参.voice_id.trim().to_string(),
            pitch: 入参.pitch,
            speed: 入参.speed,
            emotion: 入参.emotion.clone(),
            // 基频与实测语速是**测出来的**：上一版有就带着，
            // 没有就是「没测过」（0 表示没测，导出时不写进契约）。
            base_frequency: 旧参数.map(|参数| 参数.base_frequency).unwrap_or(0.0),
            speech_rate: 旧参数.map(|参数| 参数.speech_rate).unwrap_or(0.0),
            timbre: 旧参数.map(|参数| 参数.timbre.clone()).unwrap_or_default(),
        });

        let 授权 = 上一版
            .as_ref()
            .map(|资产| 资产.license.clone())
            .unwrap_or_else(|| 自建授权(&self.person_id));

        // `IdentityAsset::new` 顺带算校验和并跑一遍校验：
        // 音调、语速超范围的存不进去（`docs/kernel.md` §2.11）。
        let 新 = IdentityAsset::new(资产标识, IdentityAssetKind::Voice, 参数, 授权)
            .map_err(|错| 资产错误::不合法(错.to_string()))?;

        let 新 = IdentityAsset {
            version: 下一版,
            created_at: Utc::now(),
            ..新
        };

        self.assets
            .save_asset(&新)
            .map_err(|错| 资产错误::仓储(错.to_string()))?;
        Ok(新)
    }

    /// 这个资产标识的最新版本号。
    pub fn 最新版本(&self, asset_id: &str) -> Result<Option<u32>, 资产错误> {
        self.assets
            .最新版本(asset_id)
            .map_err(|错: RepositoryError| 资产错误::仓储(错.to_string()))
    }

    /// 这个数字人当前生效的身份资产：每个资产标识的最新一版。
    ///
    /// **只取每个资产标识的最高版本**：清单里存着全部版本，
    /// 全导进契约的话哪一版生效取决于清单顺序——那是随机的。
    ///
    /// **声音资产只认主声音**：契约里只有一份 `voice`，
    /// 别的声音资产不进契约（`docs/kernel.md` §2.11）。
    ///
    /// **视觉资产全要**：契约的视觉段是从视觉资产来的，
    /// 有几份就合几份。
    pub fn 生效资产(&self) -> Result<Vec<IdentityAsset>, 资产错误> {
        let 全部 = self
            .assets
            .list_assets(None)
            .map_err(|错| 资产错误::仓储(错.to_string()))?;
        let 主声音 = self.主声音标识();
        let mut 最新: BTreeMap<String, IdentityAsset> = BTreeMap::new();
        for 资产 in 全部 {
            if 资产.kind == IdentityAssetKind::Voice && 资产.asset_id != 主声音 {
                continue;
            }
            let 槽 = 最新
                .entry(资产.asset_id.clone())
                .or_insert_with(|| 资产.clone());
            if 资产.version > 槽.version {
                *槽 = 资产.clone();
            }
        }
        Ok(最新.into_values().collect())
    }
}

/// 本机自建资产的授权。
///
/// **不编造别人的授权**：平台自己建的资产，所有者就是当前数字人，
/// 授权证明写「本机创建」。可用模态取声音资产的默认模态
/// （音频与视频）。
fn 自建授权(person_id: &str) -> AssetLicense {
    AssetLicense {
        owner: person_id.to_string(),
        proof_ref: "本机创建".to_string(),
        valid_from: Some(Utc::now()),
        valid_until: None,
        allowed_modalities: IdentityAssetKind::Voice.默认模态(),
        forbidden_scopes: Vec::new(),
    }
}
