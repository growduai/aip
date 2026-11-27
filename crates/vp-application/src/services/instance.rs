//! 实例服务：跨运行时编排数字人主体。
//!
//! 应用层只依赖 `vp_domain::ports` 的接口，不接触具体存储实现
//! （`kernel.md` §8.1 约束 3）。

use vp_domain::ports::{PersonRepository, RepositoryError, VPerson};

/// 实例服务。
pub struct InstanceService<'a> {
    people: &'a dyn PersonRepository,
}

impl<'a> InstanceService<'a> {
    pub fn new(people: &'a dyn PersonRepository) -> Self {
        Self { people }
    }

    /// 确保数字人存在，返回是否为本次新建。
    pub fn ensure_person(&self, person: &VPerson) -> Result<bool, RepositoryError> {
        let existing = self.people.get_person(&person.person_id)?;
        self.people.upsert_person(person)?;
        Ok(existing.is_none())
    }

    /// 查询当前数字人。
    pub fn current_person(&self, person_id: &str) -> Result<Option<VPerson>, RepositoryError> {
        self.people.get_person(person_id)
    }
}
