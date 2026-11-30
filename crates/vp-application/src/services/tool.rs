//! 工具注册表的装配。
//!
//! 工具与技能同一套路：内置工具在首次启动时种下（幂等），之后用户可以
//! 改权限、停用某个工具——技能的工作流引用的工具得是注册表里有的。

use vp_domain::ports::ToolRepository;
use vp_domain::skill::tool::{Tool, ToolVersion, 内置工具目录};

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
