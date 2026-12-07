//! 设置命令：模型供应方、模型档案、能力配置与实例目录清单。
//!
//! 依据 `docs/ui.md` §4.8 的设置页：模型配置、本地模型、语音配置、
//! 知识核验设置、隐私设置与数据管理。
//!
//! 配置的规则在 `vp_application::services::settings`（服务层）；
//! 这一层把它摆成前后端之间的词汇。

use crate::services::settings::SettingsService;
use serde::Serialize;
use vp_domain::instance::InstancePaths;
use vp_domain::ports::{MaintenanceRepository, SettingsRepository};
use vp_domain::settings::{CapabilityConfig, ModelProfile, ProviderConfig, ProviderKind};

/// 本地模型的状态从服务层来——它是前后端之间的词汇。
pub use crate::services::settings::本地模型状态;

/// 供应方配置详情：只给非密信息。
///
/// **凭据不出这道门**（`docs/kernel.md` §11.2、`AGENTS.md` §5.4）：
/// 密钥引用本身也不带出去，只给「配了没有」这个布尔——
/// 钥匙串里那把钥匙叫什么，界面用不着知道。
#[derive(Debug, Clone, Serialize)]
pub struct ProviderConfigDetail {
    /// 供应方标识。
    pub provider_id: String,
    /// 显示名。
    pub display_name: String,
    /// 服务种类。
    pub kind: ProviderKind,
    /// 接口地址。
    pub endpoint: Option<String>,
    /// 启用没有。
    pub enabled: bool,
    /// 附加配置：长得像密钥的键已经剔掉。
    pub config: std::collections::BTreeMap<String, String>,
    /// 配了密钥引用没有。
    pub has_api_key_ref: bool,
    /// 这个供应方名下挂了哪些模型。
    pub model_ids: Vec<String>,
    /// 创建时刻。
    pub created_at: chrono::DateTime<chrono::Utc>,
    /// 更新时刻。
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

/// 设置命令。
///
/// 配置与目录清单是两条线：配置走配置仓储，目录清单走实例维护端口
/// （目录布局是存储层的事）。
pub struct 设置命令<'a> {
    settings: &'a dyn SettingsRepository,
    maintenance: &'a dyn MaintenanceRepository,
}

impl<'a> 设置命令<'a> {
    /// 造一个设置命令。
    pub fn new(
        settings: &'a dyn SettingsRepository,
        maintenance: &'a dyn MaintenanceRepository,
    ) -> Self {
        Self {
            settings,
            maintenance,
        }
    }

    /// 设置服务。
    fn service(&self) -> SettingsService<'_> {
        SettingsService::new(self.settings)
    }

    /// 列出全部模型供应方配置。
    pub fn 供应方列表(&self) -> Result<Vec<ProviderConfig>, String> {
        self.service().供应方列表().map_err(to_string)
    }

    /// 保存一个模型供应方配置。
    pub fn 保存供应方(&self, provider: ProviderConfig) -> Result<ProviderConfig, String> {
        self.service().保存供应方(provider).map_err(to_string)
    }

    /// 读一个模型供应方的配置详情。
    ///
    /// **只给非密信息**：密钥引用本身不出去，只给「配了没有」——
    /// 钥匙串里那把钥匙叫什么，界面用不着知道（`docs/kernel.md` §11.2）。
    pub fn 供应方详情(&self, provider_id: &str) -> Result<ProviderConfigDetail, String> {
        let 配置 = self
            .settings
            .load_provider(provider_id)
            .map_err(to_string)?
            .ok_or_else(|| format!("找不到供应方配置：{provider_id}"))?;

        let 档案 = self
            .service()
            .模型档案列表(Some(provider_id))
            .map_err(to_string)?;

        Ok(ProviderConfigDetail {
            provider_id: 配置.provider_id.clone(),
            display_name: 配置.display_name.clone(),
            kind: 配置.kind,
            endpoint: 配置.endpoint.clone(),
            enabled: 配置.enabled,
            config: 配置.非密配置(),
            has_api_key_ref: 配置
                .api_key_ref
                .as_deref()
                .is_some_and(|引用| !引用.trim().is_empty()),
            model_ids: 档案.into_iter().map(|档案| 档案.model_id).collect(),
            created_at: 配置.created_at,
            updated_at: 配置.updated_at,
        })
    }

    /// 列出模型档案。
    pub fn 模型档案列表(&self, provider_id: Option<&str>) -> Result<Vec<ModelProfile>, String> {
        self.service().模型档案列表(provider_id).map_err(to_string)
    }

    /// 保存一个模型档案。
    pub fn 保存模型档案(&self, profile: ModelProfile) -> Result<ModelProfile, String> {
        self.service().保存模型档案(profile).map_err(to_string)
    }

    /// 列出能力配置。
    pub fn 能力配置列表(&self, person_id: Option<&str>) -> Result<Vec<CapabilityConfig>, String> {
        self.service().能力配置列表(person_id).map_err(to_string)
    }

    /// 读一项能力配置。
    pub fn 能力配置(
        &self,
        capability: &str,
        person_id: Option<&str>,
    ) -> Result<CapabilityConfig, String> {
        self.service()
            .能力配置(capability, person_id)
            .map_err(to_string)
    }

    /// 设一个能力开关。
    pub fn 设开关(
        &self,
        capability: &str,
        person_id: Option<&str>,
        key: &str,
        value: bool,
    ) -> Result<CapabilityConfig, String> {
        self.service()
            .设开关(capability, person_id, key, value)
            .map_err(to_string)
    }

    /// 列出实例的目录清单。
    pub fn 实例目录清单(&self) -> Result<InstancePaths, String> {
        self.maintenance.instance_paths().map_err(to_string)
    }

    /// 读本地模型的地址。
    ///
    /// 没配就是空字符串——不是一个猜的地址。
    pub fn 本地模型地址(&self) -> Result<String, String> {
        self.service().本地模型地址().map_err(to_string)
    }

    /// 存本地模型的地址。
    ///
    /// **只存地址**：本机推理服务默认没有密钥。
    pub fn 保存本地模型地址(&self, 地址: &str) -> Result<String, String> {
        self.service().保存本地模型地址(地址).map_err(to_string)
    }

    /// 读本机服务上的模型清单。
    ///
    /// **真的发请求**：发不出去就报错，不返回一个空的。
    pub fn 本地模型列表(&self) -> Result<Vec<String>, String> {
        self.service().本地模型列表().map_err(to_string)
    }

    /// 选用本机服务上的一个模型：存成本地供应方的模型档案。
    ///
    /// **档案由这一层建**：界面只报「选了哪个模型」，
    /// 档案归哪个供应方、标识怎么拼，规矩在服务层
    /// （`docs/kernel.md` §2.13.4）。
    pub fn 选用本地模型(&self, 模型: &str) -> Result<ModelProfile, String> {
        self.service().选用本地模型(模型).map_err(to_string)
    }

    /// 本地模型的状态检查。
    ///
    /// 真的去连一下：连上了就说连上了，连不上就说连不上。
    pub fn 本地模型状态(&self) -> Result<本地模型状态, String> {
        self.service().本地模型状态().map_err(to_string)
    }
}

/// 把编排层错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
