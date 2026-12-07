//! 重排接进检索链路的集成测试。
//!
//! 依据 `docs/kernel.md` §2.7.6 第二阶段：混合检索之后还要有 Rerank。
//!
//! 盯三件事：
//! - **重排只换顺序，不换候选**：过滤口径（生命周期、核验状态、
//!   知识分类）在重排前后必须一样
//! - **重排坏了不能把检索带坏**：重排器报错就退回融合后的顺序
//! - **重排要在更大的候选池里挑**：只返回一条时，池子里也得有得挑

use std::sync::Mutex;

use chrono::Utc;
use vp_application::services::knowledge::KnowledgeService;
use vp_domain::ports::PersonRepository;
use vp_knowledge_runtime::ImportRequest;
use vp_provider::adapter::ProviderError;
use vp_provider::rerank::RerankAdapter;
use vp_storage::repository::{
    SqliteKnowledgeRepository, SqliteKnowledgeSearchRepository, SqlitePersonRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

/// 假重排器：按说好的顺序排，并记下它看到了几个候选。
#[derive(Debug)]
struct 假重排 {
    /// 给出的下标顺序（按相关性从高到低）。
    顺序: Vec<usize>,
    /// 是否报错。
    失败: bool,
    /// 看到的候选。
    看到的: Mutex<Vec<Vec<String>>>,
}

impl 假重排 {
    fn 按(顺序: Vec<usize>) -> Self {
        Self {
            顺序,
            失败: false,
            看到的: Mutex::new(Vec::new()),
        }
    }

    fn 坏的() -> Self {
        Self {
            顺序: Vec::new(),
            失败: true,
            看到的: Mutex::new(Vec::new()),
        }
    }
}

impl RerankAdapter for 假重排 {
    fn provider_id(&self) -> &str {
        "fake"
    }

    fn model_id(&self) -> &str {
        "fake-rerank"
    }

    fn rerank(
        &self,
        _query: &str,
        candidates: &[String],
    ) -> Result<Vec<(usize, f64)>, ProviderError> {
        self.看到的.lock().expect("锁").push(candidates.to_vec());
        if self.失败 {
            return Err(ProviderError::Failed("重排器坏了".into()));
        }
        let 总数 = candidates.len();
        // 名次越靠前，分越高：重排器就是靠分说话的。
        Ok(self
            .顺序
            .iter()
            .enumerate()
            .filter(|(_, 下标)| **下标 < 总数)
            .map(|(名次, 下标)| (*下标, 1.0 - 名次 as f64 * 0.01))
            .collect())
    }
}

/// 建好一个带数字人的实例数据库。
macro_rules! 数据库 {
    () => {{
        let dir = tempfile::tempdir().expect("创建临时目录");
        let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
        apply_migrations(&conn).expect("执行迁移");

        SqlitePersonRepository::new(&conn)
            .upsert_person(&vp_domain::ports::VPerson {
                person_id: "v-people-growdu".into(),
                display_name: "Growdu".into(),
                positioning: "技术型数字人".into(),
                instance_id: "inst-001".into(),
                created_at: Utc::now(),
                updated_at: Utc::now(),
            })
            .expect("保存数字人");

        (dir, conn)
    }};
}

/// 导入三条能同时被检索到的知识。
fn 导入三条(服务: &KnowledgeService<'_>) {
    for (编号, 内容) in [
        ("k-1", "苹果派的做法是先把面皮擀薄。"),
        ("k-2", "香蕉派的做法是先把香蕉切碎。"),
        ("k-3", "樱桃派的做法是先把樱桃去核。"),
    ] {
        let _ = 服务.import(ImportRequest {
            person_id: "v-people-growdu".into(),
            knowledge_id: Some(编号.into()),
            title: 编号.into(),
            knowledge_type: "技术笔记".into(),
            content: 内容.into(),
            source_uri: format!("file:///notes/{编号}.md"),
            source_locator: None,
            sensitivity: Default::default(),
            valid_from: None,
            valid_until: None,
            needs_human: None,
        }, None);
    }
}

#[test]
fn 配了重排器就按重排给的顺序返回() {
    let (_dir, conn) = 数据库!();
    let 知识 = SqliteKnowledgeRepository::new(&conn);
    let 检索 = SqliteKnowledgeSearchRepository::new(&conn);

    let 服务 = KnowledgeService::new(&知识, &检索);
    导入三条(&服务);

    let 重排 = 假重排::按(vec![2, 0, 1]);
    let 带重排 = KnowledgeService::new(&知识, &检索).with_rerank(&重排);

    let 命中 = 带重排
        .retrieve("v-people-growdu", "派的做法", 10)
        .expect("检索应当成功");

    assert!(命中.len() >= 3, "三条都该召回：{命中:?}");
    assert!(
        命中[0].content.contains("樱桃派"),
        "重排器说第三条最相关，它就该排第一：{命中:?}"
    );
}

#[test]
fn 重排器报错就保留原来的顺序() {
    let (_dir, conn) = 数据库!();
    let 知识 = SqliteKnowledgeRepository::new(&conn);
    let 检索 = SqliteKnowledgeSearchRepository::new(&conn);

    let 服务 = KnowledgeService::new(&知识, &检索);
    导入三条(&服务);

    let 基线 = 服务
        .retrieve("v-people-growdu", "派的做法", 10)
        .expect("检索应当成功");

    let 重排 = 假重排::坏的();
    let 带重排 = KnowledgeService::new(&知识, &检索).with_rerank(&重排);

    let 命中 = 带重排
        .retrieve("v-people-growdu", "派的做法", 10)
        .expect("重排坏了也不能让检索失败");

    let 前者: Vec<&str> = 命中.iter().map(|命中| 命中.content.as_str()).collect();
    let 后者: Vec<&str> = 基线.iter().map(|命中| 命中.content.as_str()).collect();
    assert_eq!(前者, 后者, "重排坏了就退回融合后的顺序");
}

#[test]
fn 重排只换顺序不换候选() {
    let (_dir, conn) = 数据库!();
    let 知识 = SqliteKnowledgeRepository::new(&conn);
    let 检索 = SqliteKnowledgeSearchRepository::new(&conn);

    let 服务 = KnowledgeService::new(&知识, &检索);
    导入三条(&服务);

    let 基线 = 服务
        .retrieve("v-people-growdu", "派的做法", 10)
        .expect("检索应当成功");

    // 重排器只给了一个候选的分数，其余的没给。
    let 重排 = 假重排::按(vec![1]);
    let 带重排 = KnowledgeService::new(&知识, &检索).with_rerank(&重排);

    let 命中 = 带重排
        .retrieve("v-people-growdu", "派的做法", 10)
        .expect("检索应当成功");

    let mut 基线集合: Vec<&str> = 基线.iter().map(|命中| 命中.content.as_str()).collect();
    let mut 命中集合: Vec<&str> = 命中.iter().map(|命中| 命中.content.as_str()).collect();
    基线集合.sort();
    命中集合.sort();

    assert_eq!(
        基线集合, 命中集合,
        "重排只换顺序，不该多出或少掉候选：{命中:?}"
    );
    assert!(
        命中[0].content.contains("香蕉派"),
        "被重排过的候选要排前面：{命中:?}"
    );
}

#[test]
fn 只返回一条时重排器也要看到整个池子() {
    let (_dir, conn) = 数据库!();
    let 知识 = SqliteKnowledgeRepository::new(&conn);
    let 检索 = SqliteKnowledgeSearchRepository::new(&conn);

    let 服务 = KnowledgeService::new(&知识, &检索);
    导入三条(&服务);

    let 重排 = 假重排::按(vec![2, 0, 1]);
    let 带重排 = KnowledgeService::new(&知识, &检索).with_rerank(&重排);

    let 命中 = 带重排
        .retrieve("v-people-growdu", "派的做法", 1)
        .expect("检索应当成功");

    let 看到 = 重排.看到的.lock().expect("锁").clone();
    assert!(
        !看到.is_empty() && 看到[0].len() >= 3,
        "重排器要看到整个召回池，不只是要返回的那一条：{看到:?}"
    );
    assert_eq!(命中.len(), 1, "最终还是只返回一条");
    assert!(
        命中[0].content.contains("樱桃派"),
        "该返回重排器排第一的那条：{命中:?}"
    );
}

#[test]
fn 没挂重排器时顺序跟没重排时一样() {
    let (_dir, conn) = 数据库!();
    let 知识 = SqliteKnowledgeRepository::new(&conn);
    let 检索 = SqliteKnowledgeSearchRepository::new(&conn);

    let 服务 = KnowledgeService::new(&知识, &检索);
    导入三条(&服务);

    let 基线 = 服务
        .retrieve("v-people-growdu", "派的做法", 10)
        .expect("检索应当成功");

    // 挂一个什么都不说的重排器：它没给出任何候选的分数。
    let 重排 = 假重排::按(Vec::new());
    let 带重排 = KnowledgeService::new(&知识, &检索).with_rerank(&重排);

    let 命中 = 带重排
        .retrieve("v-people-growdu", "派的做法", 10)
        .expect("检索应当成功");

    let 前者: Vec<&str> = 命中.iter().map(|命中| 命中.content.as_str()).collect();
    let 后者: Vec<&str> = 基线.iter().map(|命中| 命中.content.as_str()).collect();
    assert_eq!(前者, 后者, "重排器没给分就保持原顺序");
}
