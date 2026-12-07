//! 工具注册表命令。
//!
//! 工具与技能同一套路：内置工具在首次启动时种下（幂等），之后用户可以
//! 改权限、停用某个工具——技能的工作流引用的工具得是注册表里有的。

use serde::Serialize;
use vp_domain::ports::{AuditRepository, ToolRepository, UserToolRepository};
use vp_domain::skill::tool::{Tool, ToolVersion};
use vp_domain::skill::user_tool::UserTool;

use crate::services::tool::{ToolService, ToolServiceError, 注册用户工具入参};

/// 工具注册表里的一项。
///
/// **带版本号列表**：工具是数据，版本也是数据。界面上要能一眼看见
/// 「这个工具现在有哪几版」——版本藏起来，「停用是真的停用」这种承诺
/// 就没有着落（`docs/kernel.md` §6.1）。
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
    /// 配额窗口内最多调几次。空 = 不限。
    pub quota_limit: Option<i64>,
    /// 配额窗口多长（秒）。
    pub quota_window_seconds: Option<i64>,
    /// 版本号列表，从新到旧。
    pub versions: Vec<String>,
}

/// 用户自定义工具：界面上看得到的那一份。
#[derive(Debug, Clone, Serialize)]
pub struct UserToolDto {
    /// 工具标识。工作流里引用的就是它。
    pub tool_id: String,
    /// 显示名。
    pub display_name: String,
    /// 一句话说明。
    pub description: String,
    /// HTTP 方法。
    pub method: String,
    /// 地址。
    pub url: String,
    /// 时限（秒）。
    pub timeout_seconds: i64,
    /// 密钥**引用**。空 = 不带凭据。
    ///
    /// **这里永远是引用**：密钥本身不进界面、不进数据库
    /// （`docs/kernel.md` §5.4）。
    pub secret_ref: Option<String>,
    /// 是不是只读的方法。
    ///
    /// **只读的不用人工点头**：调了不改外面的世界。
    pub read_only: bool,
}

/// 工具注册表命令。
pub struct 工具命令<'a> {
    tools: &'a dyn ToolRepository,
    /// 审计仓储：数配额用了多少次。
    audits: Option<&'a dyn AuditRepository>,
    /// 用户工具仓储：用户自己加的那些工具。
    user_tools: Option<&'a dyn UserToolRepository>,
}

impl<'a> 工具命令<'a> {
    /// 造一个工具注册表命令。
    pub fn new(tools: &'a dyn ToolRepository) -> Self {
        Self {
            tools,
            audits: None,
            user_tools: None,
        }
    }

    /// 挂上审计仓储（数配额用了多少次）。
    pub fn with_audit(mut self, audits: &'a dyn AuditRepository) -> Self {
        self.audits = Some(audits);
        self
    }

    /// 挂上用户工具仓储。
    pub fn with_user_tools(mut self, user_tools: &'a dyn UserToolRepository) -> Self {
        self.user_tools = Some(user_tools);
        self
    }

    /// 工具服务。
    fn service(&self) -> ToolService<'_> {
        let 服务 = ToolService::new(self.tools);
        let 服务 = match self.audits {
            Some(审计) => 服务.with_audit(审计),
            None => 服务,
        };
        match self.user_tools {
            Some(用户工具) => 服务.with_user_tools(用户工具),
            None => 服务,
        }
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

    /// 设配额：窗口内最多调几次。
    ///
    /// **限额与窗口要一起填**：只填一个说不清「多久调几次」。
    pub fn 设配额(
        &self,
        tool_id: &str,
        限额: Option<i64>,
        窗口秒: Option<i64>,
    ) -> Result<ToolDto, ToolServiceError> {
        let service = self.service();
        let 工具 = service.设配额(tool_id, 限额, 窗口秒)?;
        let 版本 = service.版本列表(tool_id)?;
        Ok(转成_dto(工具, 版本))
    }

    /// 注册一个用户自定义工具。
    pub fn 注册用户工具(
        &self,
        入参: &注册用户工具入参,
    ) -> Result<UserToolDto, ToolServiceError> {
        let 工具 = self.service().注册用户工具(入参)?;
        Ok(转成用户工具_dto(工具))
    }

    /// 列出全部用户自定义工具。
    pub fn 用户工具列表(&self) -> Result<Vec<UserToolDto>, ToolServiceError> {
        let 工具们 = self.service().用户工具列表()?;
        Ok(工具们.into_iter().map(转成用户工具_dto).collect())
    }

    /// 读一个用户自定义工具。
    pub fn 用户工具详情(&self, tool_id: &str) -> Result<UserToolDto, ToolServiceError> {
        let 工具 = self.service().用户工具详情(tool_id)?;
        Ok(转成用户工具_dto(工具))
    }

    /// 删掉一个用户自定义工具。
    pub fn 删除用户工具(&self, tool_id: &str) -> Result<(), ToolServiceError> {
        self.service().删除用户工具(tool_id)
    }

    /// 配额余量：窗口里已经发起过几次、还剩几次。
    pub fn 配额余量(
        &self,
        tool_id: &str,
        数字人: &str,
    ) -> Result<crate::services::tool::配额余量, ToolServiceError> {
        self.service().配额余量(tool_id, 数字人)
    }
}

/// 把用户工具转成界面上那一份。
fn 转成用户工具_dto(工具: UserTool) -> UserToolDto {
    let 只读 = 工具.是只读();
    UserToolDto {
        tool_id: 工具.tool_id,
        display_name: 工具.display_name,
        description: 工具.description,
        method: 工具.method,
        url: 工具.url,
        timeout_seconds: 工具.timeout_seconds,
        secret_ref: 工具.secret_ref,
        read_only: 只读,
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
        quota_limit: 工具.quota_limit,
        quota_window_seconds: 工具.quota_window_seconds,
        versions: 版本.into_iter().map(|版本| 版本.version).collect(),
    }
}
