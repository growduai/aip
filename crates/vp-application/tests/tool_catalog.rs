//! 内置工具目录的漂移测试。
//!
//! 技能的工作流检查按目录认工具：目录漏了一个工具，沉淀出来的
//! 技能就调不到它；目录多了一个，工作流检查就会放过一个不存在的工具。
//!
//! 所以目录与实际注册的工具必须一致——这条测试就是守这个的。

use vp_agent_runtime::tools::Tool;
use vp_application::services::tools::{生成工具, 知识检索工具, 浏览网页工具};
use vp_domain::skill::tool::内置工具目录;
use vp_provider::MockProvider;
use vp_storage::repository::{OwnedArtifactRepository, SqliteKnowledgeSearchRepository};
use vp_storage::sqlite::{apply_migrations, open_database};

#[test]
fn 目录里的工具就是实际注册的那些() {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");

    let 检索仓储 = SqliteKnowledgeSearchRepository::new(&conn);
    let 产物仓储 = OwnedArtifactRepository::open(&dir.path().join("data").join("vpeople.sqlite"))
        .expect("开产物仓储");

    let 供应方 = MockProvider::new();
    let 资产目录 = dir.path().join("assets");
    let 检索工具 = 知识检索工具::new(&检索仓储);
    let 生成工具实例 = 生成工具::new(&供应方, &产物仓储, &资产目录);

    let 实际的: Vec<String> = vec![
        检索工具.name().to_string(),
        浏览网页工具(None, None, None).name().to_string(),
        生成工具实例.name().to_string(),
        vp_domain::skill::tool::母稿工具名.to_string(),
        vp_domain::skill::tool::图文工具名.to_string(),
        vp_domain::skill::tool::成片工具名.to_string(),
    ];
    let 目录里的: Vec<String> = 内置工具目录.iter().map(|工具| 工具.名称.to_string()).collect();

    assert_eq!(
        实际的, 目录里的,
        "目录与实际注册的工具对不上：技能的工作流检查会认错工具"
    );
}
