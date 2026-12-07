//! 引擎命令：引擎配置的读写与体检。
//!
//! 依据 `docs/ui.md` §4.8 的设置页「引擎」分组与 `docs/kernel.md` §2.12
//! 「引擎的获取与体检」：三个引擎仓在平台外面，路径靠界面配置与
//! 环境变量两档解析，体检逐项给真实结论。
//!
//! **体检要真的跑**：探针、目录、版本都得有实际执行的结果，
//! 不许拿静态文案冒充（`docs/kernel.md` §9.1）。

use crate::services::engine::{引擎服务, 引擎状态, 引擎配置, 环境读取};
use vp_domain::ports::SettingsRepository;

/// 引擎命令。
///
/// 环境从外面给进来：命令层不直接读 `std::env`，
/// 免得没法在测试里换一套环境。
pub struct 引擎命令<'a> {
    settings: &'a dyn SettingsRepository,
    环境: &'a dyn 环境读取,
}

impl<'a> 引擎命令<'a> {
    /// 造一个引擎命令。
    pub fn new(settings: &'a dyn SettingsRepository, 环境: &'a dyn 环境读取) -> Self {
        Self { settings, 环境 }
    }

    /// 引擎服务。
    fn service(&self) -> 引擎服务<'_> {
        引擎服务::new(self.settings)
    }

    /// 读引擎配置。
    pub fn 读配置(&self) -> Result<引擎配置, String> {
        self.service().读配置().map_err(to_string)
    }

    /// 存引擎配置。
    pub fn 存配置(&self, 配置: 引擎配置) -> Result<引擎配置, String> {
        self.service().存配置(&配置).map_err(to_string)
    }

    /// 读当前生效的路径状态。
    ///
    /// **界面配置优先，环境变量兜底**（`docs/kernel.md` §2.12）。
    pub fn 状态(&self) -> Result<引擎状态, String> {
        let 配置 = self.service().读配置().map_err(to_string)?;
        Ok(self.service().状态(&配置, self.环境))
    }

    /// 体检：解释器、依赖、三个仓、版本。
    pub fn 体检(&self) -> Result<crate::services::engine::体检报告, String> {
        let 配置 = self.service().读配置().map_err(to_string)?;
        Ok(self.service().体检(&配置, self.环境))
    }
}

/// 错误转成给界面看的那句话。
fn to_string(错: crate::services::engine::引擎错误) -> String {
    错.to_string()
}
