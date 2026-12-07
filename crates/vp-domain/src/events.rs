//! 事件：前后端之间的通知。
//!
//! 依据 `docs/kernel.md` §9.2：长任务不能依赖一次 Command 同步返回结果。
//! 命令立刻返回，过程靠事件说。
//!
//! **事件只负责通知，SQLite 中的状态才是恢复依据**
//! （`docs/kernel.md` §2.6.3）：事件丢了、重复了、乱序了，
//! 任务该是什么状态还是什么状态。消费事件必须考虑幂等、
//! 重复投递、顺序与失败重试。
//!
//! 这一层放在领域层，是因为**智能体运行时也要发事件**：
//! 它才知道任务跑到第几步了。发布口是个接口，
//! 由桌面壳用 Tauri 的 `emit` 实现（`docs/kernel.md` §9）。

use serde::Serialize;
use serde_json::{json, Value};

/// 事件名（SSOT：`docs/kernel.md` §9.2）。
///
/// 事件名是 kebab-case 的稳定字符串——前端按名字订阅，
/// 改名就等于换契约。
pub mod 事件名 {
    /// 任务建好了。
    pub const 任务已创建: &str = "task-created";
    /// 任务开始执行。
    pub const 任务已启动: &str = "task-started";
    /// 任务有进展。
    pub const 任务有进展: &str = "task-progress";
    /// 一个步骤做完了。
    pub const 步骤已完成: &str = "task-step-completed";
    /// 任务在等外部工具。
    pub const 任务在等工具: &str = "task-waiting-tool";
    /// 任务被暂停。
    pub const 任务已暂停: &str = "task-paused";
    /// 任务被恢复。
    pub const 任务已恢复: &str = "task-resumed";
    /// 任务进了复核。
    pub const 任务在复核: &str = "task-reviewing";
    /// 任务完成了。
    pub const 任务已完成: &str = "task-completed";
    /// 任务失败了。
    pub const 任务已失败: &str = "task-failed";
    /// 任务被取消了。
    pub const 任务已取消: &str = "task-cancelled";
    /// 知识导入有进展。
    pub const 知识导入有进展: &str = "knowledge-import-progress";
    /// 知识索引建好了。
    pub const 知识索引已完成: &str = "knowledge-index-completed";
    /// 产物生成了。
    pub const 产物已创建: &str = "artifact-created";
    /// 收到一条反馈。
    pub const 收到反馈: &str = "feedback-received";
    /// 提案建好了。
    pub const 提案已创建: &str = "proposal-created";
    /// 评测跑完了。
    pub const 评测已完成: &str = "evaluation-completed";
    /// 人格发布了。
    pub const 版本已发布: &str = "release-published";
    /// 人格回滚了。
    pub const 版本已回滚: &str = "release-rolled-back";
    /// 人格草稿存好了。
    pub const 人格草稿已保存: &str = "persona-draft-saved";
    /// 人格评测跑完了。
    pub const 人格评测已完成: &str = "persona-evaluation-completed";

    /// 全部事件名。
    ///
    /// 守卫脚本拿这份清单核对 `docs/kernel.md` §9.2：
    /// 规范里加一个事件，这里就得加一个。
    pub const 全部: &[&str] = &[
        任务已创建,
        任务已启动,
        任务有进展,
        步骤已完成,
        任务在等工具,
        任务已暂停,
        任务已恢复,
        任务在复核,
        任务已完成,
        任务已失败,
        任务已取消,
        知识导入有进展,
        知识索引已完成,
        产物已创建,
        收到反馈,
        提案已创建,
        评测已完成,
        版本已发布,
        版本已回滚,
        人格草稿已保存,
        人格评测已完成,
    ];
}

/// 一条事件。
#[derive(Debug, Clone, Serialize)]
pub struct 领域事件 {
    /// 事件名（kebab-case）。
    pub 名字: &'static str,
    /// 载荷。
    pub 载荷: Value,
}

impl 领域事件 {
    /// 用一个名字与一个载荷造事件。
    pub fn new(名字: &'static str, 载荷: Value) -> Self {
        Self { 名字, 载荷 }
    }
}

/// 事件发布口。
///
/// 各层只认这个接口：发到哪里去是外面（桌面壳）的事。
pub trait 事件发布器: Send + Sync {
    /// 发一条事件。
    ///
    /// 发不出去不算失败：事件只是通知，
    /// 真正要紧的状态已经落库了。
    fn 发布(&self, 事件: &领域事件);
}

/// 任务事件的载荷。
///
/// 任务相关的十一个事件共用这一份载荷：界面拿到的是同一个形状，
/// 不用按事件名分别写一套解析。
#[derive(Debug, Clone, Serialize)]
pub struct 任务事件载荷 {
    /// 任务标识。
    pub task_id: String,
    /// 数字人标识。
    pub person_id: String,
    /// 任务类型。
    pub task_type: String,
    /// 当前状态。
    pub status: String,
    /// 步骤名（步骤事件用）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    /// 进度（0 到 1）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<f64>,
    /// 附带的说明（失败原因、等待的工具……）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl 任务事件载荷 {
    /// 只有基础字段的载荷：任务标识、数字人、类型与状态。
    pub fn 基础(task_id: &str, person_id: &str, task_type: &str, status: &str) -> Self {
        Self {
            task_id: task_id.to_string(),
            person_id: person_id.to_string(),
            task_type: task_type.to_string(),
            status: status.to_string(),
            step: None,
            progress: None,
            message: None,
        }
    }

    /// 带上步骤、进度与说明。
    pub fn 带进展(
        mut self,
        step: Option<&str>,
        progress: Option<f64>,
        message: Option<&str>,
    ) -> Self {
        self.step = step.map(str::to_string);
        self.progress = progress;
        self.message = message.map(str::to_string);
        self
    }

    /// 事件的载荷。
    pub fn 转载荷(&self) -> Value {
        json!({
            "task_id": self.task_id,
            "person_id": self.person_id,
            "task_type": self.task_type,
            "status": self.status,
            "step": self.step,
            "progress": self.progress,
            "message": self.message,
        })
    }
}

/// 造一条任务事件。
pub fn 任务事件(
    名字: &'static str,
    task_id: &str,
    person_id: &str,
    task_type: &str,
    status: &str,
) -> 领域事件 {
    领域事件::new(
        名字,
        任务事件载荷::基础(task_id, person_id, task_type, status).转载荷(),
    )
}

/// 造一条带步骤与进度的任务事件。
pub fn 任务进展事件(名字: &'static str, 载荷: 任务事件载荷) -> 领域事件 {
    领域事件::new(名字, 载荷.转载荷())
}

/// 人格版本事件的载荷。
///
/// 草稿保存、发布、回滚与人格评测共用这一份形状。
#[derive(Debug, Clone, Serialize)]
pub struct 人格事件载荷 {
    /// 版本标识。
    pub release_id: String,
    /// 数字人标识。
    pub person_id: String,
    /// 评测结果（人格评测事件用）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passed: Option<bool>,
}

/// 造一条人格版本事件。
pub fn 人格事件(名字: &'static str, release_id: &str, person_id: &str) -> 领域事件 {
    领域事件::new(
        名字,
        json!({
            "release_id": release_id,
            "person_id": person_id,
        }),
    )
}

/// 只带标识的事件载荷。
///
/// 反馈、提案、评测、发布这类事件，界面要问的就一句「是哪一条」：
/// 拿到标识自己去库里读详情。载荷塞满字段，
/// 反而会让两边的形状各走各的。
#[derive(Debug, Clone, Serialize)]
pub struct 标识事件载荷 {
    /// 事件对象的标识（反馈 / 提案 / 评测 / 发布的标识）。
    pub id: String,
    /// 数字人标识。
    pub person_id: String,
}

/// 造一条只带标识的事件。
pub fn 标识事件(名字: &'static str, id: &str, person_id: &str) -> 领域事件 {
    领域事件::new(
        名字,
        json!({
            "id": id,
            "person_id": person_id,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 事件名是二十一个() {
        assert_eq!(事件名::全部.len(), 21);
    }

    #[test]
    fn 事件名不重样() {
        let mut 名字们 = 事件名::全部.to_vec();
        名字们.sort_unstable();
        名字们.dedup();
        assert_eq!(名字们.len(), 事件名::全部.len());
    }

    #[test]
    fn 事件名都是_kebab_case() {
        for 名字 in 事件名::全部 {
            assert!(
                名字
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "事件名只能是 kebab-case：{名字}"
            );
        }
    }
}
