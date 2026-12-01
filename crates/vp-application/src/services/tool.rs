//! 工具注册表的装配。
//!
//! 工具与技能同一套路：内置工具在首次启动时种下（幂等），之后用户可以
//! 改权限、停用某个工具——技能的工作流引用的工具得是注册表里有的。

use vp_domain::ports::{RepositoryError, ToolRepository};
use vp_domain::skill::tool::{Tool, ToolVersion, 内置工具目录};

/// 工具服务错误。
#[derive(Debug, thiserror::Error)]
pub enum ToolServiceError {
    /// 仓储操作失败。
    #[error("仓储操作失败：{0}")]
    Repository(#[from] RepositoryError),

    /// 注册表里没有这个工具。
    #[error("注册表里没有这个工具：{0}")]
    ToolNotFound(String),
}

/// 工具服务。
///
/// 与 `SkillService` 同一套路：工具是数据，版本也是数据——
/// 界面要看得见「这个工具现在有哪几版」，仓储里就得能查。
pub struct ToolService<'a> {
    tools: &'a dyn ToolRepository,
}

impl<'a> ToolService<'a> {
    /// 绑定工具仓储。
    pub fn new(tools: &'a dyn ToolRepository) -> Self {
        Self { tools }
    }

    /// 列出工具。`enabled_only` 为真时只列启用的。
    pub fn 工具列表(&self, enabled_only: bool) -> Result<Vec<Tool>, ToolServiceError> {
        Ok(self.tools.list_tools(enabled_only)?)
    }

    /// 列出某个工具的全部版本，按版本号从新到旧。
    pub fn 版本列表(&self, tool_id: &str) -> Result<Vec<ToolVersion>, ToolServiceError> {
        Ok(self.tools.list_versions(tool_id)?)
    }

    /// 启用或停用一个工具。
    ///
    /// **停用是真的停用**：注册表里停用的工具不注册进运行时，
    /// 技能的工作流也引用不了它。
    pub fn 切换工具(&self, tool_id: &str, enabled: bool) -> Result<Tool, ToolServiceError> {
        let Some(mut 工具) = self.tools.load_tool(tool_id)? else {
            return Err(ToolServiceError::ToolNotFound(tool_id.to_string()));
        };
        工具.enabled = enabled;
        工具.updated_at = chrono::Utc::now();
        self.tools.save_tool(&工具)?;
        Ok(工具)
    }
}

/// 种下内置工具。
///
/// **只在工具不存在时种**：用户改过的（权限改了、停用了）不能被下次启动
/// 覆盖回去。这是幂等的——重复启动不会重复建，也不会盖掉用户的改动。
pub fn 种下内置工具<R: ToolRepository>(仓储: &R) -> Result<(), String> {
    for 说明 in 内置工具目录 {
        if 仓储.load_tool(说明.名称).map_err(to_string)?.is_some() {
            continue;
        }

        let 工具 = Tool::new(
            说明.名称,
            说明.显示名,
            说明.说明,
            serde_json::to_string(说明.权限).map_err(to_string)?,
        )
        .map_err(to_string)?;
        仓储.save_tool(&工具).map_err(to_string)?;

        let 版本 = ToolVersion::new(format!("{}-v1.0.0", 说明.名称), 说明.名称, "1.0.0")
            .map_err(to_string)?;
        仓储.save_version(&版本).map_err(to_string)?;
    }
    Ok(())
}

/// 把错误转成可读的消息。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
