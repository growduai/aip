//! 首次启动向导命令。
//!
//! 依据 `docs/design-alignment-v1.0.md` G-08：首版向导可简化。
//!
//! 向导是**实例级**的事：该不该引导、标记完成、给数字人起名。
//! 规则在 `vp_application::commands::setup`；具体怎么存由
//! `SetupRepository` 的实现负责（`docs/kernel.md` §8.1 约束 3）。

use serde::Serialize;
use vp_domain::ports::SetupRepository;

/// 向导状态。
///
/// 字段名沿用后端的 snake_case 序列化结果，与前端 TypeScript 接口同名。
#[derive(Debug, Clone, Serialize)]
pub struct SetupStatusDto {
    /// 是否已经不需要走向导了。
    pub setup_completed: bool,
    /// 数字人当前显示名。
    pub display_name: String,
    /// 数字人标识。
    pub person_id: String,
    /// 实例根目录。
    pub root: String,
    /// 当前数据库 schema 版本。
    pub schema_version: i64,
}

/// 向导命令。
pub struct 向导命令<'a> {
    setup: &'a dyn SetupRepository,
}

impl<'a> 向导命令<'a> {
    /// 造一个向导命令。
    pub fn new(setup: &'a dyn SetupRepository) -> Self {
        Self { setup }
    }

    /// 读向导状态。
    pub fn 读状态(&self) -> Result<SetupStatusDto, String> {
        let 状态 = self.setup.setup_status().map_err(to_string)?;
        Ok(SetupStatusDto {
            setup_completed: 状态.setup_completed,
            display_name: 状态.display_name,
            person_id: 状态.person_id,
            root: 状态.root,
            schema_version: 状态.schema_version,
        })
    }

    /// 标记向导已完成。
    pub fn 标记完成(&self) -> Result<(), String> {
        self.setup.complete_setup().map_err(to_string)
    }

    /// 改数字人显示名。
    ///
    /// 返回改完之后的向导状态：界面上一次就能拿到新名字，
    /// 不用再问一遍。
    pub fn 改显示名(&self, display_name: &str) -> Result<SetupStatusDto, String> {
        self.setup.rename_person(display_name).map_err(to_string)?;
        self.读状态()
    }
}

/// 把错误转成前端可读的字符串。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}
