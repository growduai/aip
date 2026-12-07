//! 技能命令：注册、启停与版本查询。
//!
//! 依据 V1.2 §13 清单第 10 项「Agent Runtime 与至少两个可用 Skill」
//! 与 `docs/ui.md` §4.8 的技能管理：技能列表与说明、输入输出契约、
//! 所需权限、已启用 / 已禁用、版本。

use serde::Serialize;
use vp_agent_runtime::plan::SkillWorkflow;
use vp_domain::ports::{SkillRepository, ToolRepository};
use vp_domain::skill::{Skill, SkillVersion};

use crate::services::governance::工具权限;
use crate::services::skill::{SkillService, SkillServiceError};

/// 供前端消费的技能视图。
///
/// 技能本身是领域结构（snake_case）；这里再包一层，
/// 把版本与「服务哪些任务类型」一起带出去——界面要一眼看见
/// 这个技能管什么事。
#[derive(Debug, Clone, Serialize)]
pub struct SkillDto {
    /// 技能标识。
    pub skill_id: String,
    /// 显示名。
    pub display_name: String,
    /// 说明。
    pub description: String,
    /// 输入契约（JSON Schema 文本）。
    pub input_schema: Option<String>,
    /// 输出契约（JSON Schema 文本）。
    pub output_schema: Option<String>,
    /// 所需权限。
    pub permissions: Option<String>,
    /// 启用没有。
    pub enabled: bool,
    /// 版本号列表，从新到旧。
    pub versions: Vec<String>,
    /// 这个技能服务哪些任务类型。
    pub task_types: Vec<String>,
}

/// 内置技能。
///
/// 依据 V1.2 §13 清单第 10 项「Agent Runtime 与至少两个可用 Skill」：
/// 全新实例不能一个技能都没有——技能链路是 P3 的一部分，
/// 没有技能就没人能看见它怎么跑。
///
/// 工作流是**数据**：工具名由智能体运行时定义
/// （`vp_agent_runtime::plan`），这里写的是运行时认识的那套工具名。
/// 每个技能服务一类任务类型，不重叠——挑技能按工作流声明的服务类型
/// 逐个看，撞了就是说不清是谁的活。
const 内置技能: &[(&str, &str, &str, &str)] = &[
    (
        "knowledge-qa",
        "知识问答",
        "先检索本地知识库，再据检索结果回答；引用会带上来源。",
        r#"{"task_types": ["chat"], "steps": [{"name": "检索知识", "tool": "knowledge.search", "input": "{request}"}, {"name": "生成回答", "tool": "expression.generate", "input": "{request}\n{history}"}]}"#,
    ),
    (
        "tech-article",
        "技术文章写作",
        "先检索本地知识库，再写出带来源的技术文章。",
        r#"{"task_types": ["article"], "steps": [{"name": "检索知识", "tool": "knowledge.search", "input": "{request}"}, {"name": "生成正文", "tool": "expression.generate", "input": "{request}\n{history}"}]}"#,
    ),
    (
        "video-script",
        "视频脚本",
        "先检索本地知识库，再写出分镜与口播稿。",
        r#"{"task_types": ["script"], "steps": [{"name": "检索知识", "tool": "knowledge.search", "input": "{request}"}, {"name": "生成脚本", "tool": "expression.generate", "input": "{request}\n{history}"}]}"#,
    ),
    (
        "web-brief",
        "网页速览",
        "先把网页正文抓下来，再据它回答。",
        r#"{"task_types": ["web"], "steps": [{"name": "抓取网页", "tool": "web.fetch", "input": "{request}"}, {"name": "生成回答", "tool": "expression.generate", "input": "{request}\n{history}"}]}"#,
    ),
    (
        "creation",
        "数字创作人",
        "写母稿 → 图文 → 成片，一条龙跑完；每一步的产物都能单独重跑。",
        r#"{"task_types": ["creation"], "steps": [{"name": "写母稿", "tool": "draft.write", "input": "{request}"}, {"name": "图文编译", "tool": "aid.compile", "input": "{history}"}, {"name": "成片", "tool": "aiv.render", "input": "{history}"}]}"#,
    ),
];

/// 种下内置技能。
///
/// **只在技能不存在时种**：用户改过的内置技能不能被下次启动覆盖回去。
/// 这是幂等的——重复启动不会重复建，也不会盖掉用户的改动。
///
/// **权限按工作流算出来写进去**（设计的 P10）：不写权限，
/// 权限闸查调用方技能那一半永远不通过，三条通道一步也跑不了。
/// **已有技能只在权限为空时补写**——用户改过的不能被覆盖。
pub fn 种下内置技能<R: SkillRepository, T: ToolRepository>(
    仓储: &R,
    工具仓储: &T,
) -> Result<(), String> {
    for (标识, 显示名, 说明, 工作流) in 内置技能 {
        if let Some(已有) = 仓储.load_skill(标识).map_err(to_string)? {
            // 已有技能：只在**权限为空**时补写。
            //
            // **「空」有三种**：没有（None）、空串、以及 `[]`（空数组的文本）——
            // 后者在语义上就是「没有权限」，与 None 是同一件事。
            // **解析失败不算空**：证不出它是空，就不动它——
            // 数据坏了不是这里要修的事，动了是把别人的东西改掉。
            let 空权限 = match 已有.permissions.as_deref().map(str::trim) {
                None => true,
                Some("") => true,
                Some(文本) => serde_json::from_str::<Vec<String>>(文本)
                    .map(|权限| 权限.is_empty())
                    .unwrap_or(false),
            };
            if 空权限 {
                let mut 技能 = 已有;
                技能.permissions = Some(工具权限(工作流, 工具仓储).map_err(to_string)?);
                仓储.save_skill(&技能).map_err(to_string)?;
            }
            continue;
        }

        let mut 技能 = Skill::new(*标识, *显示名, *说明).map_err(to_string)?;
        技能.permissions = Some(工具权限(工作流, 工具仓储).map_err(to_string)?);
        仓储.save_skill(&技能).map_err(to_string)?;

        let mut 版本 = SkillVersion::new(format!("{标识}-v1.0.0"), *标识, "1.0.0")
            .map_err(to_string)?;
        版本.workflow = Some((*工作流).to_string());
        版本.enabled = true;
        仓储.save_version(&版本).map_err(to_string)?;
    }
    Ok(())
}

/// 技能命令。
pub struct 技能命令<'a> {
    skills: &'a dyn SkillRepository,
}

impl<'a> 技能命令<'a> {
    /// 造一个技能命令。
    pub fn new(skills: &'a dyn SkillRepository) -> Self {
        Self { skills }
    }

    /// 技能服务。
    fn service(&self) -> SkillService<'_> {
        SkillService::new(self.skills)
    }

    /// 列出技能。
    pub fn 列出技能(&self, enabled_only: bool) -> Result<Vec<SkillDto>, SkillServiceError> {
        let service = self.service();

        let mut 结果 = Vec::new();
        for 技能 in service.技能列表(enabled_only)? {
            let 版本 = service.版本列表(&技能.skill_id)?;
            let 任务类型 = 版本
                .iter()
                .filter_map(|版本| 版本.workflow.as_deref())
                .filter_map(|工作流| SkillWorkflow::parse(工作流).ok())
                .flat_map(|工作流| 工作流.task_types)
                .collect::<Vec<_>>();

            结果.push(SkillDto {
                skill_id: 技能.skill_id.clone(),
                display_name: 技能.display_name.clone(),
                description: 技能.description.clone(),
                input_schema: 技能.input_schema.clone(),
                output_schema: 技能.output_schema.clone(),
                permissions: 技能.permissions.clone(),
                enabled: 技能.enabled,
                versions: 版本.iter().map(|版本| 版本.version.clone()).collect(),
                task_types: 任务类型,
            });
        }

        Ok(结果)
    }

    /// 保存一个技能。
    pub fn 保存技能(&self, skill: Skill) -> Result<Skill, SkillServiceError> {
        self.service().保存技能(skill)
    }

    /// 保存一个技能版本。
    pub fn 保存版本(&self, version: SkillVersion) -> Result<SkillVersion, SkillServiceError> {
        self.skills.save_version(&version)?;
        Ok(version)
    }

    /// 启用或停用技能。
    pub fn 切换技能(&self, skill_id: &str, enabled: bool) -> Result<Skill, SkillServiceError> {
        self.service().切换技能(skill_id, enabled)
    }

    /// 列出某个技能的全部版本。
    pub fn 版本列表(&self, skill_id: &str) -> Result<Vec<SkillVersion>, SkillServiceError> {
        self.service().版本列表(skill_id)
    }
}

/// 把错误转成可读的消息。
fn to_string<E: std::fmt::Display>(错误: E) -> String {
    错误.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    use vp_domain::skill::tool::内置工具名;
    use vp_storage::repository::{OwnedSkillRepository, OwnedToolRepository};
    use vp_storage::sqlite::{apply_migrations, open_database};

    /// 测试用的仓储：技能仓储与工具仓储，指向同一个临时数据库。
    ///
    /// **schema 得先建好**：`Owned*Repository::open` 只开连接、不跑迁移，
    /// 所以顺序是「先 `open_database` + `apply_migrations`，再开那两个仓储」。
    struct 测试仓储 {
        /// 临时目录：得留着，掉了数据库文件就没了。
        _目录: tempfile::TempDir,
        /// 技能仓储。
        技能: OwnedSkillRepository,
        /// 工具仓储。
        工具: OwnedToolRepository,
    }

    /// 造一套指向同一个临时数据库的技能仓储与工具仓储。
    ///
    /// **工具注册表是空的**：内置技能种下去那一刻通道还没注册，
    /// 所以权限只能从内置工具目录兜底——这正是要验的那条路。
    fn 测试仓储() -> 测试仓储 {
        let 目录 = tempfile::tempdir().expect("创建临时目录");
        let 路径 = 目录.path().join("vpeople.sqlite");
        let conn = open_database(&路径).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");

        测试仓储 {
            技能: OwnedSkillRepository::open(&路径).expect("开技能仓储"),
            工具: OwnedToolRepository::open(&路径).expect("开工具仓储"),
            _目录: 目录,
        }
    }

    #[test]
    fn 种下内置技能会写上权限() {
        let 仓储 = 测试仓储();
        种下内置技能(&仓储.技能, &仓储.工具).expect("种技能");

        let 技能 = 仓储
            .技能
            .load_skill("web-brief")
            .expect("读")
            .expect("有");
        let 权限: Vec<String> =
            serde_json::from_str(&技能.permissions.unwrap_or_default()).unwrap_or_default();

        assert_eq!(
            权限,
            vec!["execute".to_string(), "write".to_string()],
            "web-brief 的权限要正好是工作流里那两个工具要的：{权限:?}"
        );
    }

    #[test]
    fn 已有技能权限为空时要补上() {
        let 仓储 = 测试仓储();
        种下内置技能(&仓储.技能, &仓储.工具).expect("种技能");

        // 模拟老装机：权限从来没写过（NULL）。
        let mut 技能 = 仓储
            .技能
            .load_skill("web-brief")
            .expect("读")
            .expect("有");
        技能.permissions = None;
        仓储.技能.save_skill(&技能).expect("存");

        种下内置技能(&仓储.技能, &仓储.工具).expect("再种");

        let 读回 = 仓储
            .技能
            .load_skill("web-brief")
            .expect("读")
            .expect("有");
        let 权限: Vec<String> =
            serde_json::from_str(&读回.permissions.unwrap_or_default()).unwrap_or_default();
        assert_eq!(
            权限,
            vec!["execute".to_string(), "write".to_string()],
            "老装机的内置技能权限是空的，得补上：{权限:?}"
        );
    }

    #[test]
    fn 权限是空数组时要补上() {
        let 仓储 = 测试仓储();
        种下内置技能(&仓储.技能, &仓储.工具).expect("种技能");

        // `[]` 在语义上就是「没有权限」，与 None 是同一件事。
        let mut 技能 = 仓储
            .技能
            .load_skill("web-brief")
            .expect("读")
            .expect("有");
        技能.permissions = Some("[]".to_string());
        仓储.技能.save_skill(&技能).expect("存");

        种下内置技能(&仓储.技能, &仓储.工具).expect("再种");

        let 读回 = 仓储
            .技能
            .load_skill("web-brief")
            .expect("读")
            .expect("有");
        let 权限: Vec<String> =
            serde_json::from_str(&读回.permissions.unwrap_or_default()).unwrap_or_default();
        assert_eq!(
            权限,
            vec!["execute".to_string(), "write".to_string()],
            "`[]` 是「没有权限」，得补上：{权限:?}"
        );
    }

    #[test]
    fn 权限是空串时要补上() {
        // 空串与纯空白都算「权限为空」——判据那边是 trim 过的。
        for 原值 in ["", "   "] {
            let 仓储 = 测试仓储();
            种下内置技能(&仓储.技能, &仓储.工具).expect("种技能");

            let mut 技能 = 仓储
                .技能
                .load_skill("web-brief")
                .expect("读")
                .expect("有");
            技能.permissions = Some(原值.to_string());
            仓储.技能.save_skill(&技能).expect("存");

            种下内置技能(&仓储.技能, &仓储.工具).expect("再种");

            let 读回 = 仓储
                .技能
                .load_skill("web-brief")
                .expect("读")
                .expect("有");
            let 权限: Vec<String> =
                serde_json::from_str(&读回.permissions.unwrap_or_default()).unwrap_or_default();
            assert_eq!(
                权限,
                vec!["execute".to_string(), "write".to_string()],
                "权限是空串（{原值:?}）时得补上：{权限:?}"
            );
        }
    }

    #[test]
    fn 权限解析失败时不补写() {
        let 仓储 = 测试仓储();
        种下内置技能(&仓储.技能, &仓储.工具).expect("种技能");

        // 解析失败：证不出它是空，就别动它。
        let mut 技能 = 仓储
            .技能
            .load_skill("web-brief")
            .expect("读")
            .expect("有");
        技能.permissions = Some("这不是 JSON".to_string());
        仓储.技能.save_skill(&技能).expect("存");

        种下内置技能(&仓储.技能, &仓储.工具).expect("再种");

        let 读回 = 仓储
            .技能
            .load_skill("web-brief")
            .expect("读")
            .expect("有");
        assert_eq!(
            读回.permissions.as_deref(),
            Some("这不是 JSON"),
            "证不出权限是空，就别动它——数据坏了不是这里要修的事"
        );
    }

    #[test]
    fn 已有技能权限不为空时不覆盖() {
        let 仓储 = 测试仓储();
        种下内置技能(&仓储.技能, &仓储.工具).expect("种技能");

        let mut 技能 = 仓储
            .技能
            .load_skill("web-brief")
            .expect("读")
            .expect("有");
        技能.permissions = Some("[\"read\"]".to_string());
        仓储.技能.save_skill(&技能).expect("存");

        种下内置技能(&仓储.技能, &仓储.工具).expect("再种");

        let 读回 = 仓储
            .技能
            .load_skill("web-brief")
            .expect("读")
            .expect("有");
        assert_eq!(
            读回.permissions.as_deref(),
            Some("[\"read\"]"),
            "用户改过的内置技能不能被下次启动覆盖回去"
        );
    }

    #[test]
    fn 内置技能至少两个() {
        assert!(
            内置技能.len() >= 2,
            "V1.2 §13 清单第 10 项要「至少两个可用 Skill」"
        );
    }

    #[test]
    fn 内置技能的工作流是合法的() {
        for (标识, _, _, 工作流) in 内置技能 {
            let 解析 = SkillWorkflow::parse(工作流)
                .unwrap_or_else(|错误| panic!("{标识} 的工作流应当能解析：{错误}"));

            assert!(
                !解析.task_types.is_empty(),
                "{标识} 要写明服务哪些任务类型，否则挑技能挑不到它"
            );
            assert!(!解析.steps.is_empty(), "{标识} 要有步骤");
            for 步 in &解析.steps {
                assert!(
                    内置工具名().contains(&步.tool.as_str()),
                    "{标识} 用了运行时没有的工具：{}",
                    步.tool
                );
            }
        }
    }

    #[test]
    fn creation技能的三步是写母稿图文编译成片() {
        let 工作流 = 内置技能
            .iter()
            .find(|(标识, ..)| *标识 == "creation")
            .expect("有 creation")
            .3;
        let 解析 = SkillWorkflow::parse(工作流).expect("解析");
        let 步骤: Vec<&str> = 解析.steps.iter().map(|步| 步.tool.as_str()).collect();
        assert_eq!(步骤, vec!["draft.write", "aid.compile", "aiv.render"]);
        assert!(解析.steps[0].input.contains("{request}"), "第 1 步要拿用户原话");
        assert!(解析.steps[1].input.contains("{history}"), "第 2 步要拿前一步的输出");
        assert!(解析.steps[2].input.contains("{history}"), "第 3 步要拿前两步的输出");
        // 三个工具都得在运行时的工具目录里——不在，技能的工作流检查会早失败。
        for 工具 in ["draft.write", "aid.compile", "aiv.render"] {
            assert!(
                内置工具名().contains(&工具),
                "运行时的工具目录里没有 {工具}：{目录:?}",
                目录 = 内置工具名()
            );
        }
    }

    #[test]
    fn creation技能的权限是写和执行() {
        let 仓储 = 测试仓储();
        种下内置技能(&仓储.技能, &仓储.工具).expect("种技能");

        let 技能 = 仓储
            .技能
            .load_skill("creation")
            .expect("读")
            .expect("有");
        let 权限: Vec<String> =
            serde_json::from_str(&技能.permissions.unwrap_or_default()).unwrap_or_default();

        // **权限跟着工具走**：写母稿与图文编译要 `write`，成片要
        // `write` + `execute`。`aiv.render` 的权限声明一改，这条就红——
        // 不然权限闸查调用方技能那一半永远不通过，三条通道一步也跑不了。
        assert_eq!(
            权限,
            vec!["write".to_string(), "execute".to_string()],
            "creation 的权限要跟着三个工具走：{权限:?}"
        );
    }

    #[test]
    fn 内置技能不抢同一个任务类型() {
        // 两个技能服务同一个任务类型时，挑技能只能挑到一个——
        // 说不清是谁的活，用户看到的执行上下文也会含糊。
        let mut 类型: Vec<String> = 内置技能
            .iter()
            .flat_map(|(_, _, _, 工作流)| {
                SkillWorkflow::parse(工作流)
                    .expect("工作流应当能解析")
                    .task_types
            })
            .collect();
        类型.sort();
        let 原来 = 类型.len();
        类型.dedup();

        assert_eq!(类型.len(), 原来, "内置技能不能服务同一个任务类型");
    }
}
