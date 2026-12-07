//! 实例服务：跨运行时编排数字人主体。
//!
//! 应用层只依赖 `vp_domain::ports` 的接口，不接触具体存储实现
//! （`docs/kernel.md` §8.1 约束 3）。

use vp_domain::ports::{PersonRepository, RepositoryError, VPerson};

/// 实例概览。
///
/// 应用层看到的实例：标识来自实例本身，显示名来自数字人主体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceOverview {
    pub instance_id: String,
    pub person_id: String,
    pub display_name: String,
    pub schema_version: i64,
    pub root: String,
}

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

    /// 汇总实例概览。
    ///
    /// 显示名实时从仓储接口读取，不使用调用方传入的快照；
    /// 数字人不存在时显示名为空字符串。
    pub fn overview(
        &self,
        instance_id: &str,
        person_id: &str,
        schema_version: i64,
        root: &str,
    ) -> Result<InstanceOverview, RepositoryError> {
        let person = self.people.get_person(person_id)?;
        Ok(InstanceOverview {
            instance_id: instance_id.to_string(),
            person_id: person_id.to_string(),
            display_name: person.map(|p| p.display_name).unwrap_or_default(),
            schema_version,
            root: root.to_string(),
        })
    }
}
