//! 设置服务：模型供应方、模型档案与能力配置的读写。
//!
//! 依据 `docs/ui.md` §4.8 的设置页与 `docs/kernel.md` §2.7.4 的核验分层：
//! 这一层把「用户配了什么」变成「系统怎么用」。
//!
//! **两条硬规则守在这一层**：
//!
//! - L0 与 L1 恒开不可关。关掉它们等于把「可溯源」与「结构完整」
//!   这两道关口撤了（`docs/kernel.md` §2.7.4）。
//! - L2 语义核验默认关闭。默认开启会在用户不知情时把本地资料发往远程，
//!   并产生不可预期的调用成本（`docs/kernel.md` §2.7.4）。
//!
//! 密钥不落库：明文密钥混进供应方配置会被挡下来，
//! 密钥只能存系统钥匙串的引用。

use chrono::Utc;
use vp_domain::ports::{RepositoryError, SettingsRepository};
use vp_domain::settings::{
    是恒开分层, CapabilityConfig, ModelProfile, ProviderConfig, ProviderKind, SettingsError,
};
use vp_provider::adapter::ProviderError;
use vp_provider::openai::{OpenAiProvider, LOCAL_PROVIDER_ID};

/// 设置服务错误。
#[derive(Debug, thiserror::Error)]
pub enum SettingsServiceError {
    /// 仓储操作失败。
    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    /// 配置不合法。
    #[error("配置不合法：{0}")]
    Invalid(#[from] SettingsError),

    /// 必开的核验分层被要求关闭。
    #[error("核验分层「{0}」恒开不可关闭")]
    LayerLocked(String),

    /// 模型服务调用失败。
    #[error("模型服务调用失败：{0}")]
    Provider(#[from] ProviderError),

    /// 本地模型还没配地址。
    #[error("本地模型还没配地址")]
    LocalModelNoEndpoint,
}

/// 本地模型的状态：探活的结果。
///
/// **连不上就说连不上**：不拿一个「看着正常」糊弄过去
/// （`AGENTS.md` §9.1）。
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct 本地模型状态 {
    /// 探测的地址。
    pub endpoint: String,
    /// 连上了没有。
    pub reachable: bool,
    /// 服务报出来的模型个数。
    pub model_count: usize,
    /// 说清楚：通了，还是为什么不通。
    pub detail: String,
}

/// 本地供应方没选模型时用的占位标识。
///
/// **只是占位**：模型清单与状态检查都不看它；
/// 真正跑起来时用的是模型档案里选中的那个模型。
const 本地占位模型: &str = "local";


/// 设置服务。
pub struct SettingsService<'a> {
    settings: &'a dyn SettingsRepository,
}

impl<'a> SettingsService<'a> {
    /// 绑定配置仓储。
    pub fn new(settings: &'a dyn SettingsRepository) -> Self {
        Self { settings }
    }

    /// 列出全部模型供应方配置。
    pub fn 供应方列表(&self) -> Result<Vec<ProviderConfig>, SettingsServiceError> {
        Ok(self.settings.list_providers()?)
    }

    /// 保存模型供应方配置。
    ///
    /// 保存前过一遍校验：明文密钥混进 `config` 会被挡下来。
    pub fn 保存供应方(
        &self,
        provider: ProviderConfig,
    ) -> Result<ProviderConfig, SettingsServiceError> {
        provider.校验()?;
        self.settings.save_provider(&provider)?;
        Ok(provider)
    }

    /// 列出模型档案。`provider_id` 为 `Some` 时只列出该供应方的档案。
    pub fn 模型档案列表(
        &self,
        provider_id: Option<&str>,
    ) -> Result<Vec<ModelProfile>, SettingsServiceError> {
        Ok(self.settings.list_model_profiles(provider_id)?)
    }

    /// 按标识读一个模型档案。
    pub fn 模型档案(&self, model_profile_id: &str) -> Result<Option<ModelProfile>, SettingsServiceError> {
        Ok(self.settings.load_model_profile(model_profile_id)?)
    }

    /// 保存模型档案。
    pub fn 保存模型档案(
        &self,
        profile: ModelProfile,
    ) -> Result<ModelProfile, SettingsServiceError> {
        profile.校验()?;
        self.settings.save_model_profile(&profile)?;
        Ok(profile)
    }

    /// 列出能力配置。`person_id` 为 `Some` 时只列出该数字人的配置。
    pub fn 能力配置列表(
        &self,
        person_id: Option<&str>,
    ) -> Result<Vec<CapabilityConfig>, SettingsServiceError> {
        Ok(self.settings.list_capability_configs(person_id)?)
    }

    /// 保存能力配置。
    pub fn 保存能力配置(
        &self,
        config: CapabilityConfig,
    ) -> Result<CapabilityConfig, SettingsServiceError> {
        config.校验()?;
        self.settings.save_capability_config(&config)?;
        Ok(config)
    }

    /// 读一项能力配置。
    ///
    /// 没有就现造一份**默认的**（全部开关为关），但**不落库**——
    /// 只是读一下不该往库里塞东西。
    pub fn 能力配置(
        &self,
        capability: &str,
        person_id: Option<&str>,
    ) -> Result<CapabilityConfig, SettingsServiceError> {
        let id = 配置标识(capability, person_id);
        if let Some(已有) = self.settings.load_capability_config(&id)? {
            return Ok(已有);
        }

        let mut 配置 = CapabilityConfig::new(id, capability)?;
        配置.person_id = person_id.map(|值| 值.to_string());
        Ok(配置)
    }

    /// 设一个开关并落库。
    ///
    /// 必开的核验分层（L0、L1）关不掉：这一条由服务守着，
    /// 界面上也就不用再各自判断一遍。
    pub fn 设开关(
        &self,
        capability: &str,
        person_id: Option<&str>,
        键: &str,
        值: bool,
    ) -> Result<CapabilityConfig, SettingsServiceError> {
        if !值 && 是恒开分层(键) {
            return Err(SettingsServiceError::LayerLocked(键.to_string()));
        }

        let mut 配置 = self.能力配置(capability, person_id)?;
        配置.设开关(键, 值);
        self.settings.save_capability_config(&配置)?;
        Ok(配置)
    }

    /// 本地模型的地址。
    ///
    /// **没配就是空字符串**：不是一个猜的地址。
    pub fn 本地模型地址(&self) -> Result<String, SettingsServiceError> {
        Ok(self
            .settings
            .load_provider(LOCAL_PROVIDER_ID)?
            .and_then(|配置| 配置.endpoint)
            .unwrap_or_default())
    }

    /// 存本地模型的地址。
    ///
    /// **本机推理服务默认没有密钥**：这里只存地址，
    /// 不存密钥、也不存密钥引用（`AGENTS.md` §5.4）。
    ///
    /// 地址存成一条供应方配置：这样它与远程供应方在同一个地方，
    /// 界面上的「本地供应方」那一列也就有东西可列。
    pub fn 保存本地模型地址(&self, 地址: &str) -> Result<String, SettingsServiceError> {
        let 地址 = 地址.trim();
        let mut 配置 = match self.settings.load_provider(LOCAL_PROVIDER_ID)? {
            Some(已有) => 已有,
            None => ProviderConfig::new(LOCAL_PROVIDER_ID, "本地模型", ProviderKind::Llm)?,
        };
        配置.endpoint = (!地址.is_empty()).then(|| 地址.to_string());
        // 标出它是本机供应方：界面上与远程供应方分开列。
        配置
            .config
            .insert("local".to_string(), "true".to_string());
        配置.enabled = true;
        配置.updated_at = Utc::now();
        self.settings.save_provider(&配置)?;
        Ok(地址.to_string())
    }

    /// 读本机服务上的模型清单。
    ///
    /// **真的发请求**（`GET {地址}/models`）：界面上那串模型名
    /// 得是服务自己报的。发不出去就报错——
    /// 不返回一个空的，更不退回本机 mock（`AGENTS.md` §9.1）。
    pub fn 本地模型列表(&self) -> Result<Vec<String>, SettingsServiceError> {
        let 地址 = self.本地模型地址()?;
        if 地址.trim().is_empty() {
            return Err(SettingsServiceError::LocalModelNoEndpoint);
        }
        let 供应方 = OpenAiProvider::new(地址, 本地占位模型)?;
        Ok(供应方.模型列表()?)
    }

    /// 选用本机服务上的一个模型：存成本地供应方的模型档案。
    ///
    /// **档案归本地供应方**：供应方标识与档案标识的规矩在这一层定，
    /// 界面只报「选了哪个模型」。两边各写一份，早晚对不上——
    /// 对不上时，界面选的模型与后端跑的不是同一个
    /// （`docs/kernel.md` §2.13.4）。
    ///
    /// **档案标识跟着模型走**：同一个模型重复选就是改同一条档案；
    /// 换模型就是新的一条——后端取最近动过的那条来跑，
    /// 所以后选的那个压得住先选的。
    pub fn 选用本地模型(&self, 模型: &str) -> Result<ModelProfile, SettingsServiceError> {
        let 模型 = 模型.trim();
        let 档案 = ModelProfile::new(本地模型档案标识(模型), LOCAL_PROVIDER_ID, 模型)?;

        // 档案挂在供应方名下：供应方还没建，档案挂不上去。
        // 这一条也是给人看的——先配地址，再谈选哪个模型。
        if self.本地模型地址()?.trim().is_empty() {
            return Err(SettingsServiceError::LocalModelNoEndpoint);
        }

        档案.校验()?;
        self.settings.save_model_profile(&档案)?;
        Ok(档案)
    }

    /// 本地模型的状态：真的去连一下。
    ///
    /// **结论只有两种**：连上了，或者连不上（外加一句为什么）。
    /// 「看着正常」不算结论。
    pub fn 本地模型状态(&self) -> Result<本地模型状态, SettingsServiceError> {
        let 地址 = self.本地模型地址()?;
        if 地址.trim().is_empty() {
            return Ok(本地模型状态 {
                endpoint: String::new(),
                reachable: false,
                model_count: 0,
                detail: "还没填本地模型地址".to_string(),
            });
        }

        let 供应方 = match OpenAiProvider::new(&地址, 本地占位模型) {
            Ok(供应方) => 供应方,
            Err(错误) => {
                return Ok(本地模型状态 {
                    endpoint: 地址,
                    reachable: false,
                    model_count: 0,
                    detail: format!("地址不合法：{错误}"),
                })
            }
        };

        match 供应方.模型列表() {
            Ok(列表) => Ok(本地模型状态 {
                endpoint: 地址,
                reachable: true,
                model_count: 列表.len(),
                detail: format!("连上了，服务说有 {} 个模型", 列表.len()),
            }),
            Err(错误) => Ok(本地模型状态 {
                endpoint: 地址,
                reachable: false,
                model_count: 0,
                detail: format!("连不上：{错误}"),
            }),
        }
    }
}

/// 能力配置标识：全局的用能力名，带数字人的加上数字人。
///
/// 标识要稳定：同一个开关反复开关都落在同一行上，
/// 不能每次开出一个新配置。
fn 配置标识(capability: &str, person_id: Option<&str>) -> String {
    match person_id {
        Some(数字人) => format!("{capability}-{数字人}"),
        None => capability.to_string(),
    }
}

/// 本地供应方的模型档案标识。
///
/// **标识跟着模型走**：同一个模型重复选就是改同一条档案，
/// 换模型就是新的一条。
///
/// 这条规矩只有一处写：桌面壳的测试与界面都不自己拼——
/// 各拼一份，拼歪了就是「界面选的模型」与「后端跑的模型」不是同一个。
pub fn 本地模型档案标识(模型: &str) -> String {
    format!("{LOCAL_PROVIDER_ID}-{模型}")
}
