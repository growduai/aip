//! 计划审批闸。
//!
//! 依据 `docs/kernel.md` §2.6.4：计划先给人看，批准了才跑；
//! 改了关键字段，旧的那笔批就不算数。
//!
//! **闸门住的是「跑之前」**：这一层不跑任何步骤，只回答一个问题——
//! 这份计划批过没有？批的是不是眼下这一版？两个都答「是」才放行。
//! 谁批的（人还是产品策略）不归它管：那是记在审批里的事。

use vp_domain::ports::{RepositoryError, TaskRepository};
use vp_domain::task::{Task, TaskStatus, 计划, 计划审批, 计划摘要};

/// 计划闸的错误。
///
/// **文案定死**：界面要把这条错误显示出来，不许含糊。
#[derive(Debug, thiserror::Error)]
pub enum 计划错误 {
    /// 仓储读写出错。
    #[error("仓储出错：{0}")]
    仓储(#[from] RepositoryError),

    /// 找不到这条任务。
    #[error("找不到这个任务：{0}")]
    没有任务(String),

    /// 这份计划还没批。
    #[error("这份计划还没批：{0}")]
    没批(String),

    /// 批过了，但批的不是眼下这一版。
    #[error("计划改过了：{0}")]
    对不上(String),

    /// 任务状态不对：驳回只对还没跑的任务有意义。
    #[error("任务状态不对：{0}")]
    状态(String),
}

/// 计划闸：跑之前核一遍批没批、还对不对得上。
pub struct 计划闸<'a> {
    /// 任务仓储：审批记在任务上。
    仓储: &'a dyn TaskRepository,
}

impl<'a> 计划闸<'a> {
    /// 造一个计划闸。
    pub fn new(仓储: &'a dyn TaskRepository) -> Self {
        Self { 仓储 }
    }

    /// 记一笔批准。
    ///
    /// **批的是眼下这一版**：记下来的摘要与版本号就是这一版的，
    /// 以后计划改了，核闸门时会对不上（`docs/kernel.md` §2.6.4）。
    ///
    /// **谁批的写进记录**：人名，或者「产品策略」——
    /// 按策略自动批的也得留痕，不然事后分不清是人点的还是机器放的。
    pub fn 批准(
        &self,
        task_id: &str,
        计划: &计划,
        谁: &str,
        理由: &str,
    ) -> Result<(), 计划错误> {
        let mut 任务 = self.载任务(task_id)?;
        任务.plan_approval = Some(计划审批::批准(计划, 谁, 理由));
        self.仓储.save_task(&任务)?;
        Ok(())
    }

    /// 记一笔驳回，任务落 `rejected`。
    ///
    /// **驳回是终态**：批过的任务不再跑，
    /// 状态机里 `rejected` 也没有后继（`docs/kernel.md` §2.6.1）。
    ///
    /// **理由必填**：驳回不写理由，事后没人说得清为什么不做。
    pub fn 驳回(
        &self,
        task_id: &str,
        计划: &计划,
        谁: &str,
        理由: &str,
    ) -> Result<(), 计划错误> {
        let 理由 = 理由.trim();
        if 理由.is_empty() {
            return Err(计划错误::状态("驳回要写明理由".to_string()));
        }
        let mut 任务 = self.载任务(task_id)?;
        任务.plan_approval = Some(计划审批::驳回(计划, 谁, 理由));
        // **先退到「处理中」再驳回**：状态机只认 `validating → rejected`，
        // 刚建出来的任务是 `created`，直接驳回是非法转移。
        if 任务.status == TaskStatus::Created {
            任务
                .transition_to(TaskStatus::Validating)
                .map_err(|错| 计划错误::状态(错.to_string()))?;
        }
        if 任务.status != TaskStatus::Rejected {
            任务
                .transition_to(TaskStatus::Rejected)
                .map_err(|错| 计划错误::状态(错.to_string()))?;
        }
        self.仓储.save_task(&任务)?;
        Ok(())
    }

    /// 闸门：跑之前核一遍。
    ///
    /// **两个都要对**：批过了，而且批的是眼下这一版。
    /// 只看「批过了」不够——计划改了以后旧的那笔批还在，
    /// 它批的却是另一份计划（`docs/kernel.md` §2.6.4）。
    pub fn 核批准(&self, task_id: &str, 计划: &计划) -> Result<(), 计划错误> {
        let 任务 = self.载任务(task_id)?;
        let Some(审批) = 任务.plan_approval.as_ref() else {
            return Err(计划错误::没批(format!(
                "「{}」这份计划还没批（任务 {task_id}）",
                计划.goal
            )));
        };
        if !审批.对得上(计划) {
            return Err(计划错误::对不上(format!(
                "批的是第 {} 版（摘要 {}），现在是第 {} 版（摘要 {}）——计划改过了，得重新批",
                审批.plan_version,
                摘要前十二位(&审批.plan_digest),
                计划.version,
                // **当场重算**：字段上的 `digest` 是构造时的缓存，
                // 内容改过它就跟不上了——报错要报内容的摘要。
                摘要前十二位(&计划摘要(计划)),
            )));
        }
        Ok(())
    }

    /// 读任务。
    fn 载任务(&self, task_id: &str) -> Result<Task, 计划错误> {
        self.仓储
            .load_task(task_id)
            .map_err(计划错误::仓储)?
            .ok_or_else(|| 计划错误::没有任务(task_id.to_string()))
    }
}

/// 摘要的前十二位：够认出是哪一份，整串 64 位没人看得下去。
fn 摘要前十二位(摘要: &str) -> &str {
    let 字节 = 摘要.as_bytes();
    if 字节.len() <= 12 {
        return 摘要;
    }
    // **别切在多字节字符中间**：摘要一般是十六进制，可万一不是，
    // 切出一个半个汉字就是乱码。
    let mut 末尾 = 12;
    while 末尾 > 0 && !摘要.is_char_boundary(末尾) {
        末尾 -= 1;
    }
    &摘要[..末尾]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 摘要前十二位不切坏汉字() {
        assert_eq!(摘要前十二位("0123456789abcdef"), "0123456789ab");
        assert_eq!(摘要前十二位("短"), "短");
        // 汉字是三个字节：12 字节正好落在字中间，往回退到字边界。
        let 汉字 = "一二三四五六七八九十";
        let 前 = 摘要前十二位(汉字);
        assert!(汉字.starts_with(前), "不能切出半个字：{前}");
    }
}
