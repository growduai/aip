//! 人格命令：人格的读取、编辑、发布、回滚与版本比较。
//!
//! 人格相关的 JSON 字段沿用 `kernel.md` §2.1.1 的 snake_case，
//! 与人格契约的权威示例一致。
//!
//! 依赖走仓储接口——具体实现由桌面壳这个组合根注入
//! （`kernel.md` §8.1 约束 3）。

use serde::Serialize;
use vp_domain::persona::{PersonaContract, PersonaRelease, ReleaseStatus};
use vp_domain::ports::{PersonaRepository, TaskRepository};
use vp_persona_runtime::{FieldChange, PersonaAnchor};

use crate::events::{事件名, 事件发布器, 人格事件};
use crate::services::persona::{PersonaError, PersonaService};

/// 人格详情：契约全量 + 版本信息 + 预览所需内容。
#[derive(Debug, Clone, Serialize)]
pub struct PersonaDetail {
    /// 当前生效的发布版本。还没有发布时为空。
    pub release_id: Option<String>,
    /// 回滚目标：上一生效版本。还没有上一版时为空。
    ///
    /// `kernel.md` §7.3 说「回滚目标由 `persona_releases.previous_release_id`
    /// 提供，保证『有明确回滚目标』不是空话」——界面上那一栏得显示它，
    /// 不能拿当前版本顶替。
    pub previous_release_id: Option<String>,
    pub status: Option<ReleaseStatus>,
    /// 人格契约全量。
    pub contract: PersonaContract,
    /// 红线约束。
    pub redlines: Vec<String>,
    /// Persona Anchor：身份与核心立场的基准。
    pub anchor: Option<PersonaAnchor>,
}

/// 人格命令。
///
/// 只拿它要用的两个仓储——每次执行要同时锁住十几把锁的仓储不适合
/// 放在这里（`kernel.md` §8.1：运行时通过接口访问存储）。
pub struct 人格命令<'a> {
    persona: &'a dyn PersonaRepository,
    tasks: &'a dyn TaskRepository,
    person_id: String,
    /// 事件发布口：没有就不发——事件只是通知，发不出去不算失败。
    events: Option<&'a dyn 事件发布器>,
}

impl<'a> 人格命令<'a> {
    /// 造一个人格命令。
    pub fn new(
        persona: &'a dyn PersonaRepository,
        tasks: &'a dyn TaskRepository,
        person_id: &str,
    ) -> Self {
        Self {
            persona,
            tasks,
            person_id: person_id.to_string(),
            events: None,
        }
    }

    /// 挂上事件发布口。
    ///
    /// 界面上「人格版本刚发布」这类提示要走事件，不能靠轮询
    /// 拉一遍再对比——那样每次都得问后端一次。
    pub fn 挂上事件(mut self, events: &'a dyn 事件发布器) -> Self {
        self.events = Some(events);
        self
    }

    /// 发一条事件。没挂发布口就什么都不做。
    fn 发(&self, 事件: crate::events::领域事件) {
        if let Some(events) = self.events {
            events.发布(&事件);
        }
    }

    /// 人格编排服务。
    fn service(&self) -> PersonaService<'_> {
        PersonaService::new(self.persona, self.tasks)
    }

    /// 读取当前人格。
    pub fn 读取当前人格(&self) -> Result<PersonaDetail, PersonaError> {
        let service = self.service();
        let person_id = &self.person_id;

        let Some(release) = service.active_release(person_id)? else {
            return Ok(PersonaDetail {
                release_id: None,
                previous_release_id: None,
                status: None,
                contract: PersonaContract {
                    person_id: person_id.clone(),
                    ..Default::default()
                },
                redlines: Vec::new(),
                anchor: None,
            });
        };

        let contract = service.contract_of_release(&release.release_id)?;
        let anchor = release
            .anchor_snapshot
            .as_deref()
            .and_then(|snapshot| PersonaAnchor::from_snapshot(snapshot).ok());

        Ok(PersonaDetail {
            release_id: Some(release.release_id),
            previous_release_id: release.previous_release_id.clone(),
            status: Some(release.status),
            redlines: contract.identity.redlines.clone(),
            contract,
            anchor,
        })
    }

    /// 列出全部人格版本。
    pub fn 列出全部版本(&self) -> Result<Vec<PersonaRelease>, PersonaError> {
        self.service().list_versions(&self.person_id)
    }

    /// 保存人格草稿。
    ///
    /// 草稿不影响当前生效版本。
    pub fn 保存草稿(&self, contract: PersonaContract) -> Result<PersonaRelease, PersonaError> {
        let service = self.service();
        let person_id = &self.person_id;

        // 复用还没发布的草稿；已经发布的版本绝不能被草稿覆盖——
        // 覆盖会让历史版本凭空消失。
        let release_id = service
            .list_versions(person_id)?
            .into_iter()
            .find(|release| release.status == ReleaseStatus::Draft)
            .map(|release| release.release_id)
            .unwrap_or_else(|| format!("draft-{person_id}-{}", uuid::Uuid::new_v4()));

        let 版本 = service.save_draft(&contract, &release_id)?;
        self.发(人格事件(事件名::人格草稿已保存, &版本.release_id, person_id));
        Ok(版本)
    }

    /// 发布人格版本。
    ///
    /// 发布必须带审批人与评测记录，并留下明确的回滚目标。
    pub fn 发布(
        &self,
        release_id: &str,
        approved_by: &str,
        evaluation_id: &str,
    ) -> Result<PersonaRelease, PersonaError> {
        let 版本 = self
            .service()
            .publish(release_id, approved_by, evaluation_id)?;
        self.发(人格事件(事件名::版本已发布, &版本.release_id, &self.person_id));
        Ok(版本)
    }

    /// 回滚到历史版本。
    pub fn 回滚(
        &self,
        target_release_id: &str,
        approved_by: &str,
        evaluation_id: &str,
    ) -> Result<PersonaRelease, PersonaError> {
        let 版本 = self
            .service()
            .rollback(target_release_id, approved_by, evaluation_id)?;
        self.发(人格事件(事件名::版本已回滚, &版本.release_id, &self.person_id));
        Ok(版本)
    }

    /// 比较两个版本，返回发生变化的字段。
    pub fn 比较版本(
        &self,
        left_release_id: &str,
        right_release_id: &str,
    ) -> Result<Vec<FieldChange>, PersonaError> {
        self.service().compare_versions(left_release_id, right_release_id)
    }
}
