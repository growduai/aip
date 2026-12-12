//! 通道：对外做事的出口。
//!
//! 依据 `docs/kernel.md` §2.9.1：技能的工作流按通道名引用对外动作。
//! 每个通道自己声明要什么权限、有没有外部副作用——**闸靠这些声明**，
//! 不靠调用方猜。

use std::time::Duration;

/// 通道错误。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum 通道错误 {
    /// 通道名不对。
    #[error("通道 {0} 不存在")]
    NotFound(String),

    /// 通道执行失败。
    #[error("通道 {name} 执行失败：{reason}")]
    Failed { name: String, reason: String },

    /// 超时。
    #[error("通道 {name} 超时（限 {limit} 秒）")]
    Timeout { name: String, limit: u64 },

    /// 权限不足。
    #[error("通道 {name} 需要的权限 {required} 没拿到（调用方有 {granted}）")]
    PermissionDenied {
        name: String,
        required: String,
        granted: String,
    },

    /// 需要人工确认，但没有确认记录。
    #[error("通道 {name} 有外部副作用，要有人点头才能执行")]
    NeedsApproval { name: String },
}

/// 执行通道。
///
/// 通道是「对外做事」的出口。实现者要回答三件事：
///
/// 1. **叫什么**——技能的工作流按这个名字引用它
/// 2. **要什么权限**——`docs/kernel.md` §2.9 的动作维度（read / write / publish …）
/// 3. **有没有外部副作用**——有的话必须走人工确认闸
///
/// **`Send + Sync` 是给并行分支用的**（`docs/kernel.md` §2.6.2）：
/// 互不依赖的步骤同时跑，每一步在自己的线程里过五道闸、调通道——
/// 通道必须能同时从两个线程借用。通道本来就只是声明加配置的被动出口
/// （跑子进程、调模型），实现者不该在这里藏可变状态；真要计数，用原子量。
pub trait 执行通道: Send + Sync {
    /// 通道名。技能的工作流按它引用。
    fn 名称(&self) -> &str;

    /// 这个通道要的权限。
    ///
    /// 多个权限都要满足——不是「任一」。
    fn 权限(&self) -> &[&str];

    /// 有没有外部副作用。
    ///
    /// **有副作用的通道必须声明为 true**：声明了才走人工确认闸，
    /// 不声明就不许有副作用。没声明却偷偷改了外面世界的通道，
    /// 是「发布、支付、删除等外部副作用不能由普通文本生成直接触发」这条
    /// 约束被绕开。
    fn 需人工确认(&self) -> bool {
        false
    }

    /// 这个通道的时限。超了就中断。
    fn 时限(&self) -> Duration {
        Duration::from_secs(30)
    }

    /// 执行。
    ///
    /// 输入是工作流给的那一段（可能带占位符）。返回值是给后续步骤看的文本。
    fn 执行(&self, 输入: &str) -> Result<String, 通道错误>;

    /// 校验通道名非空。
    ///
    /// 空名字会让工作流里的引用指向一个说不清的东西。
    fn 校验(&self) -> Result<(), 通道错误> {
        if self.名称().trim().is_empty() {
            return Err(通道错误::NotFound(String::new()));
        }
        Ok(())
    }
}
