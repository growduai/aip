//! 设置服务：模型供应方、模型档案与能力配置的读写。
//!
//! 依据 `ui.md` §4.8 的设置页与 `kernel.md` §2.7.4 的核验分层：
//! 这一层把「用户配了什么」变成「系统怎么用」。
//!
//! **两条硬规则守在这一层**：
//!
//! - L0 与 L1 恒开不可关。关掉它们等于把「可溯源」与「结构完整」
//!   这两道关口撤了（`kernel.md` §2.7.4）。
//! - L2 语义核验默认关闭。默认开启会在用户不知情时把本地资料发往远程，
//!   并产生不可预期的调用成本（`kernel.md` §2.7.4）。
//!
//! 密钥不落库：明文密钥混进供应方配置会被挡下来，
//! 密钥只能存系统钥匙串的引用。

use vp_domain::ports::{RepositoryError, SettingsRepository};
use vp_domain::settings::{
    是恒开分层, CapabilityConfig, ModelProfile, ProviderConfig, SettingsError,
};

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
}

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
