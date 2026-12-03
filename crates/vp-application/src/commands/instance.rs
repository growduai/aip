//! 实例信息命令：当前实例是什么、它装在哪儿。
//!
//! 数字人显示名实时经由仓储接口读取（编排层 → 接口 → 适配器），
//! 不回吐启动时的快照。

use serde::Serialize;
use vp_domain::ports::PersonRepository;

use crate::services::instance::InstanceService;

/// 供前端消费的实例信息。
///
/// 字段名必须与 `apps/desktop/contract/instance-info.json` 一致，
/// 因此序列化统一用 camelCase，与前端 TypeScript 接口同名。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceInfoDto {
    pub instance_id: String,
    pub person_id: String,
    pub display_name: String,
    pub schema_version: i64,
    pub root: String,
    pub person_created: bool,
}

/// 实例命令。
pub struct 实例命令<'a> {
    people: &'a dyn PersonRepository,
}

impl<'a> 实例命令<'a> {
    /// 造一个实例命令。
    pub fn new(people: &'a dyn PersonRepository) -> Self {
        Self { people }
    }

    /// 汇总当前实例信息。
    pub fn 汇总实例信息(
        &self,
        instance_id: &str,
        person_id: &str,
        schema_version: i64,
        root: &str,
        person_created: bool,
    ) -> Result<InstanceInfoDto, vp_domain::ports::RepositoryError> {
        let overview = InstanceService::new(self.people)
            .overview(instance_id, person_id, schema_version, root)?;

        Ok(InstanceInfoDto {
            instance_id: overview.instance_id,
            person_id: overview.person_id,
            display_name: overview.display_name,
            schema_version: overview.schema_version,
            root: overview.root,
            person_created,
        })
    }
}
