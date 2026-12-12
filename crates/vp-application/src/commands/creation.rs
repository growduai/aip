//! 创作命令：造任务、重跑某一步。
//!
//! **这一层只做两件事**：装配依赖、把结果摆成前后端之间的词汇。
//! 三步怎么跑、状态怎么流转、产物怎么登记，都在
//! `vp_application::services::creation` 里。

use serde::Serialize;

use crate::commands::命令错误;
use crate::services::creation::{本次计划, 创作服务};

/// 供前端消费的任务视图。
#[derive(Debug, Clone, Serialize)]
pub struct 创作任务Dto {
    /// 任务标识。
    pub task_id: String,
    /// 任务状态。
    pub status: String,
}

/// 计划里的一步（给界面看的）。
///
/// **字段名用英文**：这是前后端之间的词汇（`contract/*.json`）。
#[derive(Debug, Clone, Serialize)]
pub struct 计划步骤Dto {
    /// 步骤名。
    pub name: String,
    /// 这一步依赖哪几步。
    pub depends_on: Vec<String>,
    /// 这一步调哪个通道。
    pub channel: String,
    /// 这一步的产物是哪个键。
    pub artifact_key: String,
    /// 这一步有没有对外副作用。
    pub external: bool,
}

/// 一份计划（给界面看的）。
///
/// **摘要给的是完整值**：界面上要截成几位是界面自己的事，
/// 后端给全串，界面上截短了还能让人核得出是不是同一份。
#[derive(Debug, Clone, Serialize)]
pub struct 计划Dto {
    /// 这次要做什么。
    pub goal: String,
    /// 第几版计划。
    pub version: i64,
    /// 计划内容的摘要。
    pub digest: String,
    /// 步骤，按要跑的顺序排。
    pub steps: Vec<计划步骤Dto>,
    /// 这份计划要不要人点头。
    pub needs_approval: bool,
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

    /// 预览这份计划：跑之前给人看的那个东西。
    ///
    /// **不写库**：计划是短期、可重算的值对象，
    /// 预览就是把它算出来给人看一眼（`docs/kernel.md` §2.6.4）。
    pub fn 预览计划(&self) -> 计划Dto {
        let 计划 = 本次计划();
        计划Dto {
            goal: 计划.goal.clone(),
            version: 计划.version,
            digest: 计划.digest.clone(),
            steps: 计划
                .steps
                .iter()
                .map(|步| 计划步骤Dto {
                    name: 步.name.clone(),
                    depends_on: 步.depends_on.clone(),
                    channel: 步.channel.clone(),
                    artifact_key: 步.artifact_key.clone(),
                    external: 步.external,
                })
                .collect(),
            needs_approval: 计划.要人点头(),
        }
    }

    /// 批准这份计划。
    pub fn 批准计划(&self, task_id: &str, 谁: &str) -> Result<(), 命令错误> {
        self.服务
            .批准计划(task_id, 谁)
            .map_err(|错| 命令错误::业务(错.to_string()))
    }

    /// 驳回这份计划：任务落 `rejected`。
    pub fn 驳回计划(&self, task_id: &str, 谁: &str, 理由: &str) -> Result<(), 命令错误> {
        self.服务
            .驳回计划(task_id, 谁, 理由)
            .map_err(|错| 命令错误::业务(错.to_string()))
    }
}
