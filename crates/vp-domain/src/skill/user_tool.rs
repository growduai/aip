//! 用户自定义工具：用户自己加的一个 HTTP 工具。
//!
//! 依据 `docs/kernel.md` §2.9.1：用户自定义工具**也是执行通道**——
//! 它走出这个进程，一样过五道闸（权限、配额、人工确认、超时、审计）。
//!
//! **形态只有一个：HTTP**（方法 + 地址 + 超时）。别的形态本轮不做——
//! 做一半的形态比不做更坏：界面上看着能用，跑起来才发现不行。
//!
//! **密钥不进这里**：要鉴权填**密钥引用**（`env:名字`），
//! 密钥本身从环境变量读。密钥不进数据库、不进日志、不进错误信息
//! （`docs/kernel.md` §5.4）。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// 用户工具的时限上限（秒）。
///
/// **跟执行器的时限上限一样**：用户能填的时限不许超过它。
/// 时限上限是「由人定」的那一档（`docs/kernel.md` §2.9.1）。
pub const 用户工具时限上限: i64 = 30;

/// 用户工具能用的 HTTP 方法。
///
/// **只读的方法与写的方法分开**：只读不改外面的世界，
/// 写方法有外部副作用——有外部副作用就得有人点头（`docs/kernel.md` §2.9.1）。
pub const 用户工具方法: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE"];

/// 只读的方法：调了不改外面的东西。
pub const 只读方法: &[&str] = &["GET"];

/// 密钥引用的前缀。
///
/// **只有环境变量这一种**：引用是「哪个变量」，不是值本身。
pub const 密钥引用前缀: &str = "env:";

/// 用户自定义的一个工具。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserTool {
    /// 工具标识。工作流里引用的就是它。
    pub tool_id: String,
    /// 显示名。
    pub display_name: String,
    /// 一句话说明。
    pub description: String,
    /// HTTP 方法。大写。
    pub method: String,
    /// 地址。http(s)。
    pub url: String,
    /// 时限（秒）。
    pub timeout_seconds: i64,
    /// 密钥引用，例如 `env:MY_API_TOKEN`。空 = 不带凭据。
    ///
    /// **这里存的是引用不是密钥**：密钥本身从环境变量读，
    /// 不进数据库（`docs/kernel.md` §5.4）。
    pub secret_ref: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl UserTool {
    /// 注册一个用户工具。
    ///
    /// **校验在这里做**：说不清的工具进不来——
    /// 地址不是 http、时限是零、方法不认识、密钥引用不是引用，
    /// 都是「看着能用其实跑不通」。
    pub fn new(
        tool_id: impl Into<String>,
        display_name: impl Into<String>,
        description: impl Into<String>,
        method: impl Into<String>,
        url: impl Into<String>,
        timeout_seconds: i64,
        secret_ref: Option<String>,
    ) -> Result<Self, UserToolError> {
        let tool_id = tool_id.into();
        let display_name = display_name.into();
        let description = description.into();
        let method = method.into().trim().to_ascii_uppercase();
        let url = url.into().trim().to_string();

        if tool_id.trim().is_empty() {
            return Err(UserToolError::EmptyToolId);
        }
        if display_name.trim().is_empty() {
            return Err(UserToolError::EmptyDisplayName);
        }
        // **不能跟内置工具撞名**：撞了就分不清调的是哪一个，
        // 而且内置工具的权限与行为会被用户改掉。
        if crate::skill::tool::查工具(&tool_id).is_some() {
            return Err(UserToolError::BuiltinConflict(tool_id));
        }
        if !用户工具方法.contains(&method.as_str()) {
            return Err(UserToolError::BadMethod(method));
        }
        if !url.starts_with("http://") && !url.starts_with("https://") {
            return Err(UserToolError::BadUrl(url));
        }
        if timeout_seconds <= 0 {
            return Err(UserToolError::BadTimeout(timeout_seconds));
        }
        if timeout_seconds > 用户工具时限上限 {
            return Err(UserToolError::TimeoutTooLong(timeout_seconds));
        }
        let secret_ref = match secret_ref {
            Some(引用) => {
                let 引用 = 引用.trim().to_string();
                if 引用.is_empty() {
                    None
                } else {
                    检查密钥引用(&引用)?;
                    Some(引用)
                }
            }
            None => None,
        };

        Ok(Self {
            tool_id,
            display_name,
            description,
            method,
            url,
            timeout_seconds,
            secret_ref,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
    }

    /// 这个方法是不是只读的。
    ///
    /// **只读的不触发人工确认闸**：调了不改外面的世界。
    /// 写方法有外部副作用——要有人点头（`docs/kernel.md` §2.9.1）。
    pub fn 是只读(&self) -> bool {
        只读方法.contains(&self.method.as_str())
    }

    /// 这个工具要的权限。
    ///
    /// **执行不是读**：走出这个进程去拿（或者写）外面的东西是 `execute`。
    pub fn 权限(&self) -> Vec<String> {
        vec!["execute".to_string()]
    }
}

/// 检查一个密钥引用。
///
/// **只认 `env:变量名` 这一种**：引用是「哪个变量」。
/// 长得像密钥的东西一律拒了——分不清引用与密钥时，
/// 宁可让用户填引用，也不要把密钥写进数据库（`docs/kernel.md` §5.4）。
fn 检查密钥引用(引用: &str) -> Result<(), UserToolError> {
    let Some(变量名) = 引用.strip_prefix(密钥引用前缀) else {
        return Err(UserToolError::BadSecretRef(引用.to_string()));
    };
    let 变量名 = 变量名.trim();
    if 变量名.is_empty() {
        return Err(UserToolError::BadSecretRef(引用.to_string()));
    }
    // 变量名只能是字母、数字与下划线：别的字符说明填的不是变量名。
    if !变量名
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(UserToolError::BadSecretRef(引用.to_string()));
    }
    Ok(())
}

/// 用户工具的错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UserToolError {
    #[error("用户工具缺少 tool_id")]
    EmptyToolId,

    #[error("用户工具缺少显示名")]
    EmptyDisplayName,

    /// 跟内置工具撞名。
    #[error("工具名 {0} 已经是内置工具了，换一个")]
    BuiltinConflict(String),

    /// 方法不认识。
    #[error("方法 {0} 不认识（只有 GET、POST、PUT、PATCH、DELETE）")]
    BadMethod(String),

    /// 地址不是 http(s)。
    #[error("地址不是 http(s)：{0}")]
    BadUrl(String),

    /// 时限不是正数。
    #[error("时限要是正数秒（现在 {0}）")]
    BadTimeout(i64),

    /// 时限超过上限。
    #[error("时限 {0} 秒超过上限 {用户工具时限上限} 秒")]
    TimeoutTooLong(i64),

    /// 密钥引用不对。
    #[error("密钥要填引用（{密钥引用前缀}变量名），不是密钥本身")]
    BadSecretRef(String),
}
