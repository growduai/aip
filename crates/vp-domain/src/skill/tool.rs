//! 工具：内置目录与注册模型。
//!
//! 技能的工作流里引用工具，工具得是真的存在——沉淀出来的技能要是
//! 调了个不存在的工具，跑到那一步才炸，用户看到的是一句莫名其妙的错。
//!
//! **它只管内置工具**：运行时自己注册的工具不走这里。
//! 目录与实际注册的工具由 `vp-application` 的一条测试守着（漂了就红）。
//!
//! **注册模型**（[`Tool`]、[`ToolVersion`]）说的是「注册进来的工具」：
//! 工具表描述这个工具是什么、要什么权限，版本表记录某次执行用的是哪一版。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 一个工具的说明。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 工具说明 {
    /// 工具名。工作流里引用的就是它。
    pub 名称: &'static str,
    /// 给人看的名字。
    pub 显示名: &'static str,
    /// 这个工具要什么权限。
    pub 权限: &'static [&'static str],
    /// 一句话说明。
    pub 说明: &'static str,
}

/// 知识检索工具的名字。
pub const 知识检索工具名: &str = "knowledge.search";

/// 生成工具的名字。
pub const 生成工具名: &str = "expression.generate";

/// 浏览网页通道的名字。
///
/// **它是「执行」不是「读」**：读本地的东西（知识、记忆）用 `read`，
/// 走出这个进程去拿外面的东西用 `execute`。两者权限不同，技能的
/// 权限是它们的并集——所以「能对外做事」得单独授权。
pub const 浏览网页工具名: &str = "web.fetch";

/// 写母稿通道的名字。
pub const 母稿工具名: &str = "draft.write";

/// 图文编译通道的名字。
///
/// **它只编译，不发布**（设计的 D-6 / M20）：跑的是 aid 的
/// `validate-tree.py` 与 `build-content-units.py`，不碰 `publishkit`。
/// 叫 `publish` 会让人以为它会发出去。
pub const 图文工具名: &str = "aid.compile";

/// 成片通道的名字。
pub const 成片工具名: &str = "aiv.render";

/// 微信公众号通道的名字。
///
/// **它是「发布」**：往外面的系统写东西，是最重的一档权限。
///
/// **它不在内置工具目录里**：技能的工作流引用它会被早失败拦下——
// 发布是产物级动作，由人在界面上发起（`docs/kernel.md` §2.9.1）。
/// 它在工具注册表里（权限 publish），执行器查权限才查得到。
pub const 微信公众号工具名: &str = "wechat.draft";

/// 内置工具目录。
///
/// 权限的写法跟 `docs/kernel.md` §11 的最小权限一致：读、写、发布分开，
/// 不给「全都能干」这一档。
pub const 内置工具目录: &[工具说明] = &[
    工具说明 {
        名称: 知识检索工具名,
        显示名: "知识检索",
        权限: &["read"],
        说明: "检索知识库",
    },
    工具说明 {
        名称: 浏览网页工具名,
        显示名: "浏览网页",
        权限: &["execute"],
        说明: "抓一个网页，取出正文",
    },
    工具说明 {
        名称: 生成工具名,
        显示名: "生成产物",
        权限: &["write"],
        说明: "生成产物",
    },
    工具说明 {
        名称: 母稿工具名,
        显示名: "写母稿",
        权限: &["write"],
        说明: "按人格与形象契约写母稿，落盘到作品目录",
    },
    工具说明 {
        名称: 图文工具名,
        显示名: "图文编译",
        权限: &["write"],
        说明: "校验母稿树并编译出内容单元与图文件",
    },
    工具说明 {
        名称: 成片工具名,
        显示名: "成片渲染",
        权限: &["write", "execute"],
        说明: "骨架 → 配音 → 分镜 → 渲染 → 合成一条片子",
    },
];

/// 查一个工具。查不到就是没有这个工具。
pub fn 查工具(名称: &str) -> Option<&'static 工具说明> {
    内置工具目录.iter().find(|工具| 工具.名称 == 名称)
}

/// 目录里所有工具的名字。
pub fn 内置工具名() -> Vec<&'static str> {
    内置工具目录.iter().map(|工具| 工具.名称).collect()
}

/// 一个注册进来的工具。
///
/// 工具表描述「这个工具是什么、要什么权限、能不能用」，
/// 版本表描述「某次执行用的是哪一版」。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tool {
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
    ///
    /// **只对执行通道有意义**：配额挂在执行器上（`docs/kernel.md` §2.9.1）。
    /// 内部工具不走执行器，给它配额就是「看着能管其实管不着」。
    pub quota_limit: Option<i64>,
    /// 配额窗口多长（秒）。空 = 没有窗口。
    pub quota_window_seconds: Option<i64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// 工具的版本。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolVersion {
    /// 版本标识。
    pub tool_version_id: String,
    /// 属于哪个工具。
    pub tool_id: String,
    /// 版本号，例如 `1.0.0`。
    pub version: String,
    pub created_at: DateTime<Utc>,
}

impl Tool {
    /// 注册一个工具。
    pub fn new(
        tool_id: impl Into<String>,
        display_name: impl Into<String>,
        description: impl Into<String>,
        permissions: impl Into<String>,
    ) -> Result<Self, ToolError> {
        let tool_id = tool_id.into();
        let display_name = display_name.into();
        let description = description.into();
        let permissions = permissions.into();

        if tool_id.trim().is_empty() {
            return Err(ToolError::EmptyToolId);
        }
        if display_name.trim().is_empty() {
            return Err(ToolError::EmptyDisplayName);
        }
        if permissions.trim().is_empty() {
            return Err(ToolError::EmptyPermissions);
        }

        Ok(Self {
            tool_id,
            display_name,
            description,
            permissions,
            enabled: true,
            quota_limit: None,
            quota_window_seconds: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
    }

    /// 设配额：窗口内最多调几次。
    ///
    /// **限额与窗口要一起填**：只填一个说不清「多久调几次」——
    /// 自己猜一个默认值不是用户的意思，那是在替用户做决定。
    /// 两个都不填 = 不限。
    pub fn 设配额(
        &mut self,
        限额: Option<i64>,
        窗口秒: Option<i64>,
    ) -> Result<(), ToolError> {
        match (限额, 窗口秒) {
            (None, None) => {}
            (Some(限额), Some(窗口秒)) => {
                if 限额 <= 0 {
                    return Err(ToolError::QuotaInvalid(format!(
                        "配额限额要是正数（现在 {限额}）"
                    )));
                }
                if 窗口秒 <= 0 {
                    return Err(ToolError::QuotaInvalid(format!(
                        "配额窗口要是正数秒（现在 {窗口秒}）"
                    )));
                }
            }
            (Some(_), None) => return Err(ToolError::QuotaIncomplete("窗口长度")),
            (None, Some(_)) => return Err(ToolError::QuotaIncomplete("限额")),
        }
        self.quota_limit = 限额;
        self.quota_window_seconds = 窗口秒;
        Ok(())
    }

    /// 这个工具有没有配额。
    ///
    /// **两个都填了才算有**：只填一个的状态进不来（设的时候就被拦了），
    /// 真进来了也是**拦住**而不是当不限——那等于把一个说不清的配额
    /// 悄悄放过去。
    pub fn 配额(&self) -> Option<(i64, i64)> {
        match (self.quota_limit, self.quota_window_seconds) {
            (Some(限额), Some(窗口秒)) => Some((限额, 窗口秒)),
            _ => None,
        }
    }
}

impl ToolVersion {
    /// 版本号的可比较形式。跟技能版本同一套规则。
    pub fn version_key(&self) -> Vec<crate::skill::VersionSegment> {
        crate::skill::version_key(&self.version)
    }

    /// 是否比另一个版本新。
    pub fn is_newer_than(&self, other: &Self) -> bool {
        crate::skill::compare_keys(&self.version_key(), &other.version_key())
            == std::cmp::Ordering::Greater
    }

    /// 登记一个工具版本。
    pub fn new(
        tool_version_id: impl Into<String>,
        tool_id: impl Into<String>,
        version: impl Into<String>,
    ) -> Result<Self, ToolError> {
        let tool_version_id = tool_version_id.into();
        let tool_id = tool_id.into();
        let version = version.into();

        if tool_version_id.trim().is_empty() {
            return Err(ToolError::EmptyToolVersionId);
        }
        if tool_id.trim().is_empty() {
            return Err(ToolError::EmptyToolId);
        }
        if version.trim().is_empty() {
            return Err(ToolError::EmptyVersion);
        }

        Ok(Self {
            tool_version_id,
            tool_id,
            version,
            created_at: Utc::now(),
        })
    }
}

/// 工具与工具版本的错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ToolError {
    #[error("工具缺少 tool_id")]
    EmptyToolId,

    #[error("工具缺少显示名")]
    EmptyDisplayName,

    #[error("工具缺少权限声明")]
    EmptyPermissions,

    #[error("工具版本缺少 tool_version_id")]
    EmptyToolVersionId,

    #[error("工具版本缺少版本号")]
    EmptyVersion,

    /// 配额只填了一半。
    #[error("配额要连{0}一起填：只填一半说不清「多久调几次」")]
    QuotaIncomplete(&'static str),

    /// 配额的值不合法。
    #[error("配额不合法：{0}")]
    QuotaInvalid(String),
}
