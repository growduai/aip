//! 创作命令：造任务、重跑某一步。
//!
//! **这一层只做两件事**：装配依赖、把结果摆成前后端之间的词汇。
//! 三步怎么跑、状态怎么流转、产物怎么登记，都在
//! `vp_application::services::creation` 里。

use serde::Serialize;

use crate::commands::命令错误;
use crate::services::creation::创作服务;

/// 供前端消费的任务视图。
#[derive(Debug, Clone, Serialize)]
pub struct 创作任务Dto {
    /// 任务标识。
    pub task_id: String,
    /// 任务状态。
    pub status: String,
}

/// 创作命令。
pub struct 创作命令<'a> {
    服务: &'a 创作服务<'a>,
}

impl<'a> 创作命令<'a> {
    /// 造一个创作命令。
    pub fn new(服务: &'a 创作服务<'a>) -> Self {
        Self { 服务 }
    }

    /// 造一个创作任务，返回任务标识。**活儿在后台跑**（后台线程由桌面壳起）。
    pub fn 建任务(&self, person_id: &str, 请求: &str) -> Result<创作任务Dto, 命令错误> {
        let task_id = self
            .服务
            .建任务(person_id, 请求)
            .map_err(|错| 命令错误::业务(错.to_string()))?;
        Ok(创作任务Dto {
            task_id,
            status: "created".to_string(),
        })
    }

    /// 重跑某一步。
    pub fn 重跑步骤(&self, person_id: &str, task_id: &str, 步序: i64) -> Result<(), 命令错误> {
        self.服务
            .重跑步骤(person_id, task_id, 步序)
            .map_err(|错| 命令错误::业务(错.to_string()))
    }
}
