//! 工具注册表命令。
//!
//! 工具与技能同一套路：内置工具在首次启动时种下（幂等），之后用户可以
//! 改权限、停用某个工具——技能的工作流引用的工具得是注册表里有的。

use serde::Serialize;
use vp_domain::ports::ToolRepository;
use vp_domain::skill::tool::{Tool, ToolVersion};

use crate::services::tool::{ToolService, ToolServiceError};

/// 工具注册表里的一项。
///
/// **带版本号列表**：工具是数据，版本也是数据。界面上要能一眼看见
/// 「这个工具现在有哪几版」——版本藏起来，「停用是真的停用」这种承诺
/// 就没有着落（`kernel.md` §6.1）。
#[derive(Debug, Clone, Serialize)]
pub struct ToolDto {
    /// 工具标识。工作流里引用的就是它。
    pub tool_id: String,
    /// 显示名。
    pub display_name: String,
    /// 一句话说明。
    pub description: String,
    /// 这个工具要的权限（JSON 数组文本）。
    pub permissions: String,
    /// 能不能用。停用的工具不该被技能引用。
    pub enabled: bool,
    /// 版本号列表，从新到旧。
    pub versions: Vec<String>,
}

/// 工具注册表命令。
pub struct 工具命令<'a> {
    tools: &'a dyn ToolRepository,
}

impl<'a> 工具命令<'a> {
    /// 造一个工具注册表命令。
    pub fn new(tools: &'a dyn ToolRepository) -> Self {
        Self { tools }
    }

    /// 工具服务。
    fn service(&self) -> ToolService<'_> {
        ToolService::new(self.tools)
    }

    /// 列出注册表里的工具。
    pub fn 列出工具(&self) -> Result<Vec<ToolDto>, ToolServiceError> {
        let service = self.service();
        let 工具列表 = service.工具列表(false)?;

        let mut 结果 = Vec::new();
        for 工具 in 工具列表 {
            let 版本 = service.版本列表(&工具.tool_id)?;
            结果.push(转成_dto(工具, 版本));
        }
        Ok(结果)
    }

    /// 启用或停用一个工具。
    ///
    /// **停用是真的停用**：注册表里停用的工具不注册进运行时，
    /// 技能的工作流也引用不了它。
    pub fn 切换工具(&self, tool_id: &str, enabled: bool) -> Result<ToolDto, ToolServiceError> {
        let service = self.service();
        let 工具 = service.切换工具(tool_id, enabled)?;
        let 版本 = service.版本列表(tool_id)?;
        Ok(转成_dto(工具, 版本))
    }

    /// 列出某个工具的全部版本。
    pub fn 版本列表(&self, tool_id: &str) -> Result<Vec<ToolVersion>, ToolServiceError> {
        self.service().版本列表(tool_id)
    }
}

/// 把工具与它的版本拼成界面要的那一项。
fn 转成_dto(工具: Tool, 版本: Vec<ToolVersion>) -> ToolDto {
    ToolDto {
        tool_id: 工具.tool_id,
        display_name: 工具.display_name,
        description: 工具.description,
        permissions: 工具.permissions,
        enabled: 工具.enabled,
        versions: 版本.into_iter().map(|版本| 版本.version).collect(),
    }
}
