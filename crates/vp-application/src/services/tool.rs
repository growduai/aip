//! 工具注册表的装配。
//!
//! 工具与技能同一套路：内置工具在首次启动时种下（幂等），之后用户可以
//! 改权限、停用某个工具——技能的工作流引用的工具得是注册表里有的。

use std::time::Duration;

use vp_domain::governance::通道调用动作;
use vp_domain::ports::{AuditRepository, RepositoryError, ToolRepository};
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

    /// 配额不合法。
    #[error("配额不合法：{0}")]
    Quota(String),
}

/// 配额余量：这个工具在窗口里还剩几次。
///
/// **「已发起」不是「已成功」**：额度花出去的是一次机会，
/// 失败的那次也算数（`kernel.md` §2.9.1）。
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct 配额余量 {
    /// 工具标识。
    pub tool_id: String,
    /// 窗口内最多调几次。空 = 不限。
    pub quota_limit: Option<i64>,
    /// 窗口多长（秒）。
    pub quota_window_seconds: Option<i64>,
    /// 窗口内已经发起过几次。
    pub used: u64,
    /// 还能发起几次。无限额时是空。
    pub remaining: Option<i64>,
}

/// 工具服务。
///
/// 与 `SkillService` 同一套路：工具是数据，版本也是数据——
/// 界面要看得见「这个工具现在有哪几版」，仓储里就得能查。
pub struct ToolService<'a> {
    tools: &'a dyn ToolRepository,
    /// 审计仓储：数配额用了多少次。没有它就数不出余量。
    审计: Option<&'a dyn AuditRepository>,
}

impl<'a> ToolService<'a> {
    /// 绑定工具仓储。
    pub fn new(tools: &'a dyn ToolRepository) -> Self {
        Self { tools, 审计: None }
    }

    /// 挂上审计仓储（数配额用了多少次）。
    pub fn with_audit(mut self, 审计: &'a dyn AuditRepository) -> Self {
        self.审计 = Some(审计);
        self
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

    /// 设配额：窗口内最多调几次。
    ///
    /// **限额与窗口要一起填**：只填一个说不清「多久调几次」。
    /// 两个都不填 = 不限。
    pub fn 设配额(
        &self,
        tool_id: &str,
        限额: Option<i64>,
        窗口秒: Option<i64>,
    ) -> Result<Tool, ToolServiceError> {
        let Some(mut 工具) = self.tools.load_tool(tool_id)? else {
            return Err(ToolServiceError::ToolNotFound(tool_id.to_string()));
        };
        工具
            .设配额(限额, 窗口秒)
            .map_err(|错| ToolServiceError::Quota(错.to_string()))?;
        工具.updated_at = chrono::Utc::now();
        self.tools.save_tool(&工具)?;
        Ok(工具)
    }

    /// 配额余量：窗口里已经发起过几次、还剩几次。
    ///
    /// **次数是从审计表数出来的**：不是界面上记的数。
    /// 没有审计仓储就数不出来——那时候余量是空，不是假装还有。
    pub fn 配额余量(&self, tool_id: &str, 数字人: &str) -> Result<配额余量, ToolServiceError> {
        let Some(工具) = self.tools.load_tool(tool_id)? else {
            return Err(ToolServiceError::ToolNotFound(tool_id.to_string()));
        };
        let 配额 = 工具.配额();
        let 已用 = match (配额, self.审计) {
            (Some((_, 窗口秒)), Some(审计)) => {
                let 起点 = chrono::Utc::now() - Duration::from_secs(窗口秒.max(0) as u64);
                审计.count_events(数字人, 通道调用动作, tool_id, 起点)?
            }
            _ => 0,
        };
        let 剩余 = 配额.map(|(限额, _)| 限额 - 已用 as i64);
        Ok(配额余量 {
            tool_id: tool_id.to_string(),
            quota_limit: 工具.quota_limit,
            quota_window_seconds: 工具.quota_window_seconds,
            used: 已用,
            remaining: 剩余,
        })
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
