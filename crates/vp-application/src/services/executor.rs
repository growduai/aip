//! 执行器：把通道与四道闸串起来。
//!
//! 依据 `kernel.md` §2.9.1：执行通道走出这个进程，会碰到外面的人和系统，
//! 因此比普通工具多四道闸——权限、人工确认、超时、审计。
//!
//! **审计永远要留**：成了败了都留。没留痕的对外动作等于没发生过。
//!
//! 这一层只做编排：它认端口（`ToolRepository`、`AuditRepository`），
//! 不碰具体存储实现（`kernel.md` §8.1 约束 3）。

use std::time::Duration;

use vp_agent_runtime::{Tool, ToolContext, ToolError, ToolOutput};
use vp_domain::governance::AuditEvent;
use vp_domain::ports::{AuditRepository, RepositoryError, SkillRepository, ToolRepository};
use vp_executor_runtime::{执行通道, 通道错误};

/// 执行器错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum 执行器错误 {
    /// 通道名不对。
    #[error("通道 {0} 不存在")]
    NotFound(String),

    /// 通道执行失败。
    #[error("通道 {name} 失败：{reason}")]
    Failed { name: String, reason: String },

    /// 权限不足。
    #[error("通道 {name} 需要的权限 {required} 没拿到（注册表里登记的是 {granted}）")]
    PermissionDenied {
        name: String,
        required: String,
        granted: String,
    },

    /// 要有人点头。
    #[error("通道 {name} 有外部副作用，要有人点头才能执行")]
    NeedsApproval { name: String },

    /// 通道声明的时限超过上限。
    #[error("通道 {name} 声明的时限 {limit} 秒超过上限 {cap} 秒")]
    TimeoutTooLong {
        name: String,
        limit: u64,
        cap: u64,
    },
}

impl From<通道错误> for 执行器错误 {
    fn from(错误: 通道错误) -> Self {
        match 错误 {
            通道错误::NotFound(名字) => 执行器错误::NotFound(名字),
            通道错误::Failed { name, reason } => 执行器错误::Failed { name, reason },
            通道错误::Timeout { name, limit } => 执行器错误::Failed {
                name,
                reason: format!("超时（限 {limit} 秒）"),
            },
            通道错误::PermissionDenied {
                name,
                required,
                granted,
            } => 执行器错误::PermissionDenied {
                name,
                required,
                granted,
            },
            通道错误::NeedsApproval { name } => 执行器错误::NeedsApproval { name },
        }
    }
}

/// 人工确认闸。
///
/// 通道声明有外部副作用时，得有人点头。这个闸回答「点过头没有」。
///
/// **现在没有生产实现**：本轮只有只读的浏览网页通道，没有需要确认的通道。
/// 确认闸随发布类通道一起落地——在那之前，声明了「需人工确认」的通道
/// **一律跑不了**（见 [`执行器工具::过确认闸`]）：有副作用的动作不能因为
/// 「还没做确认界面」就先放过去。
pub trait 确认闸 {
    /// 这个通道在这次执行里批准了吗。
    fn 已批准(&self, 通道名: &str, 主体: &str) -> bool;
}

/// 执行器工具：让智能体运行时能调执行通道。
///
/// 运行时只认 `Tool` 接口，不认具体实现——所以执行通道对运行时来说
/// 就是一个工具；它与普通工具的区别全在这四道闸里。
pub struct 执行器工具<'a> {
    /// 通道。执行器**拥有**它，不借用——借用的话通道活不过这次执行。
    通道: Box<dyn 执行通道>,
    /// 工具注册表：查权限。注册表是用户改过的地方。
    注册表: Option<&'a dyn ToolRepository>,
    /// 技能仓储：查调用方技能的权限。
    技能: Option<&'a dyn SkillRepository>,
    /// 审计仓储：留痕。
    审计: Option<&'a dyn AuditRepository>,
    /// 人工确认闸。没有它，声明了确认的通道跑不了。
    批准: Option<&'a dyn 确认闸>,
    /// 时限上限：通道声明的时限不能超过它。
    时限上限: Duration,
}

impl<'a> 执行器工具<'a> {
    /// 用默认时限上限（30 秒）建一个。
    pub fn new(通道: Box<dyn 执行通道>) -> Self {
        Self {
            通道,
            注册表: None,
            技能: None,
            审计: None,
            批准: None,
            时限上限: Duration::from_secs(30),
        }
    }

    /// 挂上工具注册表（查权限）。
    pub fn with_registry(mut self, 注册表: &'a dyn ToolRepository) -> Self {
        self.注册表 = Some(注册表);
        self
    }

    /// 挂上技能仓储（查调用方技能的权限）。
    pub fn with_skills(mut self, 技能: &'a dyn SkillRepository) -> Self {
        self.技能 = Some(技能);
        self
    }

    /// 挂上审计仓储（留痕）。
    pub fn with_audit(mut self, 审计: &'a dyn AuditRepository) -> Self {
        self.审计 = Some(审计);
        self
    }

    /// 挂上人工确认闸。
    pub fn with_approval(mut self, 批准: &'a dyn 确认闸) -> Self {
        self.批准 = Some(批准);
        self
    }

    /// 指定时限上限。
    pub fn with_timeout_cap(mut self, 上限: Duration) -> Self {
        self.时限上限 = 上限;
        self
    }

    /// 权限这一道闸。
    ///
    /// **两处都查**：
    ///
    /// 1. **注册表**：注册表是用户改过的地方——用户把权限收紧了，
    ///    通道就该真的不能用。
    /// 2. **调用方技能**：技能发布时算出的权限是它自己的授权；
    ///    没有那个权限的技能不许调这个通道。
    fn 过权限闸(&self, 调用技能: &[String]) -> Result<(), 执行器错误> {
        let 需要: Vec<String> = self.通道.权限().iter().map(|项| 项.to_string()).collect();
        if 需要.is_empty() {
            return Ok(());
        }
        let 名字 = self.通道.名称().to_string();

        // 注册表：没登记就是用户没给这个通道权限。
        if let Some(注册表) = self.注册表 {
            match 注册表.load_tool(&名字) {
                Ok(Some(工具)) => {
                    let 已有: Vec<String> =
                        serde_json::from_str(&工具.permissions).unwrap_or_default();
                    for 一项 in &需要 {
                        if !已有.contains(一项) {
                            return Err(执行器错误::PermissionDenied {
                                name: 名字,
                                required: 一项.clone(),
                                granted: 工具.permissions.clone(),
                            });
                        }
                    }
                }
                Ok(None) => {
                    return Err(执行器错误::PermissionDenied {
                        name: 名字,
                        required: 需要.join("、"),
                        granted: "（注册表里没有这个工具）".to_string(),
                    })
                }
                // 读不出来不拦：宁可照常用，也不要因为一次读不到就把
                // 整个数字人瘫了（与 `ExecutionEnv::工具可用` 同一路）。
                Err(_) => {}
            }
        }

        // 调用方技能：没有那个权限的技能不许调这个通道。
        if !调用技能.is_empty() {
            if let Some(技能仓储) = self.技能 {
                let mut 持权 = false;
                for 技能标识 in 调用技能 {
                    let Ok(Some(技能)) = 技能仓储.load_skill(技能标识) else {
                        continue;
                    };
                    let 权限文本 = 技能.permissions.clone().unwrap_or_default();
                    let 技能权限: Vec<String> =
                        serde_json::from_str(&权限文本).unwrap_or_default();
                    if 需要.iter().all(|一项| 技能权限.contains(一项)) {
                        持权 = true;
                        break;
                    }
                }
                if !持权 {
                    return Err(执行器错误::PermissionDenied {
                        name: 名字,
                        required: 需要.join("、"),
                        granted: "调用它的技能没有这些权限".to_string(),
                    });
                }
            }
        }

        Ok(())
    }

    /// 人工确认这一道闸。
    ///
    /// 通道声明了有外部副作用，就得有人点头。**确认闸没就绪时一律拒绝**——
    /// 有副作用的动作不能因为「还没做确认界面」就先放过去。
    fn 过确认闸(&self, 主体: &str) -> Result<(), 执行器错误> {
        if !self.通道.需人工确认() {
            return Ok(());
        }
        let Some(闸) = self.批准 else {
            return Err(执行器错误::NeedsApproval {
                name: self.通道.名称().to_string(),
            });
        };
        if !闸.已批准(self.通道.名称(), 主体) {
            return Err(执行器错误::NeedsApproval {
                name: self.通道.名称().to_string(),
            });
        }
        Ok(())
    }

    /// 超时这一道闸。
    ///
    /// 通道声明的时限不能超过上限——**上限由人定**，不由通道自己放宽。
    fn 过时限闸(&self) -> Result<(), 执行器错误> {
        let 声明 = self.通道.时限();
        if 声明 > self.时限上限 {
            return Err(执行器错误::TimeoutTooLong {
                name: self.通道.名称().to_string(),
                limit: 声明.as_secs(),
                cap: self.时限上限.as_secs(),
            });
        }
        Ok(())
    }

    /// 留一条审计。
    ///
    /// **成败都留**：没留痕的对外动作等于没发生过。
    fn 记审计(&self, 主体: &str, 结果: &Result<String, 执行器错误>) {
        let Some(仓储) = self.审计 else {
            return;
        };
        let Ok(mut 事件) = AuditEvent::new(
            uuid::Uuid::new_v4().to_string(),
            "executor.channel_called",
        ) else {
            return;
        };
        事件.person_id = Some(主体.to_string());
        事件.target = Some(self.通道.名称().to_string());
        事件.detail = Some(match 结果 {
            Ok(输出) => format!("成功：{}", 摘要(输出)),
            Err(错误) => format!("失败：{错误}"),
        });
        事件.actor = Some(主体.to_string());
        // 审计写不进去不该把执行本身拖垮——但也不该装作写成功了。
        let _ = 仓储.append_event(&事件);
    }
}

impl<'a> Tool<'a> for 执行器工具<'a> {
    fn name(&self) -> &str {
        self.通道.名称()
    }

    fn invoke(
        &self,
        input: &str,
        context: &ToolContext<'_>,
    ) -> Result<ToolOutput, ToolError> {
        let 主体 = context.request.person_id.clone();
        let 调用技能: Vec<String> = context
            .request
            .skill_versions
            .iter()
            .map(|引用| 引用.skill_id.clone())
            .collect();

        let 结果 = (|| {
            self.过权限闸(&调用技能)?;
            self.过确认闸(&主体)?;
            self.过时限闸()?;
            self.通道.执行(input).map_err(执行器错误::from)
        })();

        self.记审计(&主体, &结果);

        match 结果 {
            Ok(输出) => Ok(ToolOutput {
                output: 输出,
                claim_refs: Vec::new(),
            }),
            Err(错误) => Err(ToolError::Failed {
                name: self.通道.名称().to_string(),
                reason: 错误.to_string(),
            }),
        }
    }
}

/// 审计里的输出摘要：只留头一点，别把整页正文塞进审计表。
fn 摘要(输出: &str) -> String {
    let 头: String = 输出.chars().take(120).collect();
    if 输出.chars().count() > 120 {
        format!("{头}…")
    } else {
        头
    }
}

/// 仓储错误转执行器错误。
impl From<RepositoryError> for 执行器错误 {
    fn from(错误: RepositoryError) -> Self {
        执行器错误::Failed {
            name: "执行器".to_string(),
            reason: 错误.to_string(),
        }
    }
}
