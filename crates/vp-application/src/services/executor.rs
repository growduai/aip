//! 执行器：把通道与五道闸串起来。
//!
//! 依据 `docs/kernel.md` §2.9.1：执行通道走出这个进程，会碰到外面的人和系统，
//! 因此比普通工具多五道闸——权限、配额、人工确认、超时、审计。
//!
//! **审计永远要留**：成了败了都留。没留痕的对外动作等于没发生过。
//!
//! 这一层只做编排：它认端口（`ToolRepository`、`AuditRepository`），
//! 不碰具体存储实现（`docs/kernel.md` §8.1 约束 3）。

use std::time::Duration;

use vp_agent_runtime::{Tool, ToolContext, ToolError, ToolOutput};
use vp_domain::executor::ExecutorApproval;
use vp_domain::governance::{AuditEvent, 通道调用动作};
use vp_domain::ports::{
    ApprovalRepository, AuditRepository, RepositoryError, SkillRepository, ToolRepository,
};
use vp_domain::task::TaskStep;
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

    /// 超配额。
    #[error("通道 {name} 超配额：{window_seconds} 秒内最多调 {limit} 次，已经调了 {used} 次")]
    QuotaExceeded {
        name: String,
        limit: i64,
        used: u64,
        window_seconds: i64,
    },

    /// 配额没配全。
    #[error("通道 {name} 的配额没配全（缺窗口长度），不能放行")]
    QuotaIncomplete { name: String },

    /// 配额数不出来。
    #[error("通道 {name} 的配额数不出来，不能放行")]
    QuotaUncountable { name: String },

    /// 批准没能标成已用。
    #[error("通道 {name} 的批准没能标成已用，不能放行")]
    ApprovalUnconsumable { name: String },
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
/// **生产实现在下面**（[`批准确认闸`]）：从批准表里找批准，
/// 发布到公众号那条路已经挂上它（`commands/executor.rs` 的发布编排）。
/// 声明了「需人工确认」而没有批准的通道**一律跑不了**
/// （见 [`执行器工具::过确认闸`]）：有副作用的动作不能没人点头就放过去。
pub trait 确认闸 {
    /// 这个通道对这件事批准了吗。
    ///
    /// * `数字人`：谁家的数字人
    /// * `通道名`：要走的通道
    /// * `主体`：哪一件事（产物标识、任务标识……）
    fn 已批准(&self, 数字人: &str, 通道名: &str, 主体: &str) -> bool;
}

/// 从批准表里找批准的确认闸。
///
/// **批准是一次性的**（`docs/kernel.md` §2.9.1）：执行**之前**就把找到的批准
/// 用掉——失败不等于没发出去，用掉才是安全的；用过就不能再批同一件事。
pub struct 批准确认闸<'a> {
    批准: &'a dyn ApprovalRepository,
}

impl<'a> 批准确认闸<'a> {
    /// 绑定批准仓储。
    pub fn new(批准: &'a dyn ApprovalRepository) -> Self {
        Self { 批准 }
    }
}

impl 确认闸 for 批准确认闸<'_> {
    fn 已批准(&self, 数字人: &str, 通道名: &str, 主体: &str) -> bool {
        // 读不出来就当没人点头——宁可拦住，也不要因为一次读不到
        // 就把有副作用的动作放过去。
        matches!(
            self.批准
                .find_unconsumed_approval(数字人, 通道名, 主体),
            Ok(Some(_))
        )
    }
}

/// 记一条批准。
///
/// 返回批准标识——执行前要拿它把批准用掉。
pub fn 记批准(
    批准仓储: &dyn ApprovalRepository,
    数字人: &str,
    通道名: &str,
    主体: &str,
    谁批的: &str,
) -> Result<String, RepositoryError> {
    let 标识 = format!("approval-{}", uuid::Uuid::new_v4());
    let 批准 = ExecutorApproval::new(
        标识.clone(),
        数字人,
        通道名,
        主体,
        谁批的,
        chrono::Utc::now(),
    );
    批准仓储.save_approval(&批准)?;
    Ok(标识)
}

/// 发布通道提供者。
///
/// 凭据在桌面层（凭据文件、钥匙串），应用层不读文件——所以这里是个
/// 接口，具体实现由组合根给。
///
/// **通道会被注册进运行时**：技能的工作流可以引用它们，但确认闸会拦住
/// 有副作用的动作（没有针对这件事的批准就跑不了）。不注册的话，
/// 技能的工作流引用了它要到运行时才炸——太晚了。
pub trait 发布通道提供者 {
    /// 产出要注册进运行时的发布通道。
    fn 通道(&self) -> Vec<(String, Box<dyn 执行通道>)>;
}

/// 通道从哪儿来。
///
/// **两种都要有**：
///
/// - **拥有**：临时造一条通道就跑一次（发布命令那样）。
/// - **借用**：通道组里装着三条通道，编排要反复跑它们
///   （重跑某一步就是再跑一遍）——拥有的话通道跑一次就没了。
///
/// 借用的安全性由生命周期保证：通道活不过这一次执行，编译器会拦下来。
enum 通道来源<'a> {
    /// 拥有通道。
    拥有(Box<dyn 执行通道>),
    /// 借用通道。
    借用(&'a dyn 执行通道),
}

impl<'a> 通道来源<'a> {
    /// 取到通道本身。
    fn 取(&self) -> &dyn 执行通道 {
        match self {
            通道来源::拥有(通道) => &**通道,
            通道来源::借用(通道) => *通道,
        }
    }
}

/// 执行器工具：让智能体运行时能调执行通道。
///
/// 运行时只认 `Tool` 接口，不认具体实现——所以执行通道对运行时来说
/// 就是一个工具；它与普通工具的区别全在这五道闸里。
pub struct 执行器工具<'a> {
    /// 通道。见 [`通道来源`]。
    通道: 通道来源<'a>,
    /// 工具注册表：查权限。注册表是用户改过的地方。
    注册表: Option<&'a dyn ToolRepository>,
    /// 技能仓储：查调用方技能的权限。
    技能: Option<&'a dyn SkillRepository>,
    /// 审计仓储：留痕。
    审计: Option<&'a dyn AuditRepository>,
    /// 人工确认闸。没有它，声明了确认的通道跑不了。
    批准: Option<&'a dyn 确认闸>,
    /// 批准仓储：执行前把批准用掉。
    批准仓储: Option<&'a dyn ApprovalRepository>,
    /// 时限上限：通道声明的时限不能超过它。
    时限上限: Duration,
}

impl<'a> 执行器工具<'a> {
    /// 用默认时限上限（30 秒）建一个，通道由执行器**拥有**。
    pub fn new(通道: Box<dyn 执行通道>) -> Self {
        Self {
            通道: 通道来源::拥有(通道),
            注册表: None,
            技能: None,
            审计: None,
            批准: None,
            批准仓储: None,
            时限上限: Duration::from_secs(30),
        }
    }

    /// 借用一条通道建一个。
    ///
    /// **给要反复跑同一条通道的调用方**（创作编排）：
    /// 通道在调用方手里，执行器只是借用一下。
    pub fn 借用(通道: &'a dyn 执行通道) -> Self {
        Self {
            通道: 通道来源::借用(通道),
            注册表: None,
            技能: None,
            审计: None,
            批准: None,
            批准仓储: None,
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

    /// 挂上批准仓储（执行前把批准用掉）。
    pub fn with_approvals(mut self, 批准仓储: &'a dyn ApprovalRepository) -> Self {
        self.批准仓储 = Some(批准仓储);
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
        let 需要: Vec<String> = self.通道.取().权限().iter().map(|项| 项.to_string()).collect();
        if 需要.is_empty() {
            return Ok(());
        }
        let 名字 = self.通道.取().名称().to_string();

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
    ///
    /// 返回用掉的批准标识：执行**之前**要把这条批准标成用掉，
    /// 下次再要发同一件事，得重新点头。
    fn 过确认闸(
        &self,
        数字人: &str,
        主体: &str,
    ) -> Result<Option<String>, 执行器错误> {
        if !self.通道.取().需人工确认() {
            return Ok(None);
        }
        let Some(闸) = self.批准 else {
            return Err(执行器错误::NeedsApproval {
                name: self.通道.取().名称().to_string(),
            });
        };
        if !闸.已批准(数字人, self.通道.取().名称(), 主体) {
            return Err(执行器错误::NeedsApproval {
                name: self.通道.取().名称().to_string(),
            });
        }
        // **必须能指出是哪一条批准**：调用方要在执行**之前**把它标成用掉。
        // 没有批准仓储、或者查不到那条批准——说不清这次是不是用掉过的
        // 批准，就不发（和「标不成已用也不发」是同一条口径）。
        let Some(仓储) = self.批准仓储 else {
            return Err(执行器错误::ApprovalUnconsumable {
                name: self.通道.取().名称().to_string(),
            });
        };
        match 仓储.find_unconsumed_approval(数字人, self.通道.取().名称(), 主体) {
            Ok(Some(批准)) => Ok(Some(批准.approval_id)),
            _ => Err(执行器错误::ApprovalUnconsumable {
                name: self.通道.取().名称().to_string(),
            }),
        }
    }

    /// 超时这一道闸。
    ///
    /// 通道声明的时限不能超过上限——**上限由人定**，不由通道自己放宽。
    fn 过时限闸(&self) -> Result<(), 执行器错误> {
        let 声明 = self.通道.取().时限();
        if 声明 > self.时限上限 {
            return Err(执行器错误::TimeoutTooLong {
                name: self.通道.取().名称().to_string(),
                limit: 声明.as_secs(),
                cap: self.时限上限.as_secs(),
            });
        }
        Ok(())
    }

    /// 配额这一道闸。
    ///
    /// **配额管的是「调了多少次」**：次数从审计表数——成功失败都算，
    /// 因为额度花出去的是**一次机会**，不是一次成功。
    ///
    /// **窗口是滚动的**：最近 N 秒里调过几次。
    ///
    /// **数不出来就拦住**：有配额却数不出用了多少，等于没有配额——
    /// 那正是「界面上写着有配额，实际照跑」。
    fn 过配额闸(&self, 数字人: &str) -> Result<(), 执行器错误> {
        let 名字 = self.通道.取().名称().to_string();
        let Some(注册表) = self.注册表 else {
            return Ok(());
        };
        // 注册表里读不到这个工具 → 权限闸会拦，这里不重复拦。
        let Ok(Some(工具)) = 注册表.load_tool(&名字) else {
            return Ok(());
        };

        let Some((限额, 窗口秒)) = 工具.配额() else {
            // **配额只填了一半**：说不清的配额不放行——
            // 当成「不限」就是给了一个看着有、其实没有的配额。
            if 工具.quota_limit.is_some() || 工具.quota_window_seconds.is_some() {
                return Err(执行器错误::QuotaIncomplete { name: 名字 });
            }
            return Ok(());
        };

        let Some(审计) = self.审计 else {
            return Err(执行器错误::QuotaUncountable { name: 名字 });
        };
        let 起点 = chrono::Utc::now() - Duration::from_secs(窗口秒.max(0) as u64);
        let 已用 = 审计
            .count_events(数字人, 通道调用动作, &名字, 起点)
            .map_err(|_| 执行器错误::QuotaUncountable {
                name: 名字.clone(),
            })?;
        if 已用 >= 限额 as u64 {
            return Err(执行器错误::QuotaExceeded {
                name: 名字,
                limit: 限额,
                used: 已用,
                window_seconds: 窗口秒,
            });
        }
        Ok(())
    }

    /// 留一条审计。
    ///
    /// **成败都留**：没留痕的对外动作等于没发生过。
    fn 记审计(&self, 数字人: &str, 主体: &str, 结果: &Result<String, 执行器错误>) {
        let Some(仓储) = self.审计 else {
            return;
        };
        let Ok(mut 事件) = AuditEvent::new(
            uuid::Uuid::new_v4().to_string(),
            通道调用动作,
        ) else {
            return;
        };
        事件.person_id = Some(数字人.to_string());
        事件.target = Some(self.通道.取().名称().to_string());
        事件.detail = Some(format!(
            "主体 {主体}：{}",
            match 结果 {
                Ok(输出) => format!("成功：{}", 摘要(输出)),
                Err(错误) => format!("失败：{错误}"),
            }
        ));
        事件.actor = Some(数字人.to_string());
        // 审计写不进去不该把执行本身拖垮——但也不该装作写成功了。
        let _ = 仓储.append_event(&事件);
    }
}

impl<'a> Tool<'a> for 执行器工具<'a> {
    fn name(&self) -> &str {
        self.通道.取().名称()
    }

    /// 对外提交的步骤带「外部提交」的幂等键，别的通道不给。
    ///
    /// **这个键的意思是「这次提交尝试过」，不是「重跑安全」**：
    /// 外面的系统未必去重（微信的草稿就没有去重键），同一篇发两次
    /// 就是两篇。所以它不能像普通幂等键那样当恢复重试的通行证——
    /// 恢复决策认出前缀会按「结果未知」处理，不自动重发
    /// （`docs/kernel.md` §2.9.1）。键里带输入的内容摘要：
    /// 同一份内容得到同一个键，「同一件事只尝试过这一种」才指得出来。
    ///
    /// 没有副作用的通道不给键：给键就是告诉恢复「可以自动重试」，
    /// 而这些通道本来就该由有键的调用方（创作编排那样）自己决定。
    fn idempotency_key(&self, input: &str) -> Option<String> {
        if !self.通道.取().需人工确认() {
            return None;
        }
        Some(TaskStep::外部提交键(
            self.通道.取().名称(),
            &vp_common::文本摘要(input),
        ))
    }

    fn invoke(
        &self,
        input: &str,
        context: &ToolContext<'_>,
    ) -> Result<ToolOutput, ToolError> {
        let 数字人 = context.request.person_id.clone();
        let 主体 = 主体标识(input, context);
        let 调用技能: Vec<String> = context
            .request
            .skill_versions
            .iter()
            .map(|引用| 引用.skill_id.clone())
            .collect();

        let 结果 = (|| {
            self.过权限闸(&调用技能)?;
            // **配额在确认之前问**：先让人点头再发现超配额，
            // 那次点头就白点了——人已经知道了，下次还得再点。
            self.过配额闸(&数字人)?;
            let 批准标识 = self.过确认闸(&数字人, &主体)?;
            self.过时限闸()?;
            // **批准在动作发出前就用掉**（`docs/kernel.md` §2.9.1）。
            //
            // 一旦开始执行，外面可能已经收到了——失败不等于没发出去。
            // 成功才用掉的话，超时、进程被杀、回信没收到这些「结果未知」
            // 都会把批准留着，恢复扫描一重试就悄悄又发一遍。
            // 用不掉也不发：说不清这次是不是用掉过的批准，就不出去。
            if let (Some(标识), Some(仓储)) = (批准标识, self.批准仓储) {
                if 仓储.consume_approval(&标识, chrono::Utc::now()).is_err() {
                    return Err(执行器错误::ApprovalUnconsumable {
                        name: self.通道.取().名称().to_string(),
                    });
                }
            }
            let 输出 = self.通道.取().执行(input).map_err(执行器错误::from)?;
            Ok(输出)
        })();

        self.记审计(&数字人, &主体, &结果);

        match 结果 {
            Ok(输出) => Ok(ToolOutput {
                output: 输出,
                claim_refs: Vec::new(),
            }),
            // 等人点头不是失败：任务该停在「等工具」上，
            // 点头之后接着跑，而不是被判成失败。
            Err(执行器错误::NeedsApproval { name }) => Err(ToolError::NeedsApproval {
                name,
                reason: "这个通道有外部副作用，要有人点头才能执行".to_string(),
            }),
            Err(错误) => Err(ToolError::Failed {
                name: self.通道.取().名称().to_string(),
                reason: 错误.to_string(),
            }),
        }
    }
}

/// 从输入里取主体标识。
///
/// 通道的输入是 JSON 时，`subject_id` 就是「哪一件事」——
/// 批准是对着它点的，没点错别的。没有就用任务标识。
fn 主体标识(输入: &str, 上下文: &ToolContext<'_>) -> String {
    serde_json::from_str::<serde_json::Value>(输入.trim())
        .ok()
        .and_then(|值| {
            值.get("subject_id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        })
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| 上下文.request.task_id.clone())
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
