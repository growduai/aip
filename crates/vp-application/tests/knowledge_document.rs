//! 文档导入编排的集成测试。
//!
//! 覆盖 `docs/kernel.md` §2.7.1 的前半段流程：文件导入 → 文件解析 → 内容提取
//! → 清洗 → 切块 → 核验 → 入库。应用层只经由仓储接口访问数据，
//! 不直接依赖数据库驱动（`docs/kernel.md` §8.1 约束 5）。

use chrono::Utc;
use vp_application::services::knowledge::{
    DocumentImportRequest, KnowledgeError, KnowledgeService,
};
use vp_domain::knowledge::{KnowledgeLifecycle, Sensitivity, VerificationStatus};
use vp_domain::ports::PersonRepository;
use vp_storage::repository::{
    SqliteKnowledgeRepository, SqliteKnowledgeSearchRepository, SqlitePersonRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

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

fn 文档请求(文件名: &str, 内容: &[u8]) -> DocumentImportRequest {
    DocumentImportRequest {
        person_id: "v-people-growdu".into(),
        file_name: 文件名.to_string(),
        bytes: 内容.to_vec(),
        source_uri: format!("file:///导入/{文件名}"),
        knowledge_type: "技术笔记".into(),
        title: None,
        sensitivity: Sensitivity::Normal,
        valid_from: None,
        valid_until: None,
        needs_human: None,
        启用语义核验: None,
    }
}

#[test]
fn 导入markdown文件后条目生效且标题取自一级标题() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    let 原文 = "# PostgreSQL 逻辑解码\n\n逻辑解码把变更流复制到订阅端，供下游消费。\n";
    let 结局 = service
        .import_document(文档请求("逻辑解码.md", 原文.as_bytes()))
        .expect("导入应当成功");

    assert_eq!(结局.format, vp_knowledge_runtime::DocumentFormat::Markdown);
    assert_eq!(结局.outcome.item.title, "PostgreSQL 逻辑解码");
    assert_eq!(结局.outcome.item.lifecycle, KnowledgeLifecycle::Active);
    assert_eq!(
        结局.outcome.item.verification_status,
        VerificationStatus::Passed
    );
    assert!(!结局.outcome.chunks.is_empty(), "应当切出片段");
}

#[test]
fn 显式标题优先于自动识别的标题() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    let mut 请求 = 文档请求("逻辑解码.md", "# 一级标题\n\n正文内容在这里。\n".as_bytes());
    请求.title = Some("我给的标题".into());

    let 结局 = service.import_document(请求).expect("导入应当成功");
    assert_eq!(结局.outcome.item.title, "我给的标题");
}

#[test]
fn 没有可识别标题时用文件名() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    let 结局 = service
        .import_document(文档请求("会议纪要.txt", "会议讨论了发布节奏。".as_bytes()))
        .expect("导入应当成功");

    assert_eq!(结局.outcome.item.title, "会议纪要");
}

#[test]
fn 导入后来源指向原文件() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    service
        .import_document(文档请求("纪要.txt", "会议讨论了发布节奏。".as_bytes()))
        .expect("导入应当成功");

    let 命中 = service
        .retrieve("v-people-growdu", "发布节奏", 5)
        .expect("检索应当成功");
    assert!(!命中.is_empty(), "应当检索得到");
    assert_eq!(命中[0].source_uri, "file:///导入/纪要.txt");
}

#[test]
fn 未知扩展名报错() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    let 错误 = service
        .import_document(文档请求("数据.bin", b"\x00\x01"))
        .expect_err("未知扩展名必须失败");

    assert!(
        matches!(错误, KnowledgeError::UnsupportedFile(ref 名) if 名 == "数据.bin"),
        "实际错误：{错误:?}"
    );
}

#[test]
fn 图片文件报不支持() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    let 错误 = service
        .import_document(文档请求("截图.png", b"\x89PNG"))
        .expect_err("图片必须失败");

    assert!(
        matches!(错误, KnowledgeError::Parse(_)),
        "实际错误：{错误:?}"
    );
}

#[test]
fn 空文件报解析错误() {
    let (_dir, conn) = 数据库!();
    let knowledge = SqliteKnowledgeRepository::new(&conn);
    let search = SqliteKnowledgeSearchRepository::new(&conn);
    let service = KnowledgeService::new(&knowledge, &search);

    let 错误 = service
        .import_document(文档请求("空.txt", b"   \n  "))
        .expect_err("空文件必须失败");

    assert!(
        matches!(错误, KnowledgeError::Parse(_)),
        "实际错误：{错误:?}"
    );
}
