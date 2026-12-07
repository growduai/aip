//! 创作命令层的集成测试。
//!
//! 覆盖 `get_artifact`：详情 = 产物本体 + 溯源 + 内容摘要。
//! 摘要只给开头一段与字节数，正文另有命令——详情页不该一次拉走整份作品。

use chrono::Utc;
use vp_application::commands::studio::产物命令;
use vp_domain::artifact::{Artifact, Modality, Provenance};
use vp_domain::ports::{ArtifactRepository, PersonRepository};
use vp_storage::repository::{SqliteArtifactRepository, SqlitePersonRepository};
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

/// 登记一个文本产物，并把正文写到磁盘上。
fn 建产物(仓储: &SqliteArtifactRepository, 目录: &std::path::Path) -> Artifact {
    let 路径 = 目录.join("art-1.txt");
    std::fs::write(&路径, "第一段正文\n第二段正文").expect("写产物应当成功");

    let mut 产物 = Artifact::new("v-people-growdu", "art-1", Modality::Text, 路径.to_string_lossy())
        .expect("产物参数应当合法");
    产物.mime_type = Some("text/plain".to_string());
    产物.sha256 = Some("a".repeat(64));
    仓储.save_artifact(&产物).expect("存产物应当成功");
    产物
}

/// 一条溯源。
fn 溯源() -> Provenance {
    Provenance {
        artifact_id: "art-1".into(),
        persona_release_id: Some("rel-001".into()),
        knowledge_snapshot_id: None,
        memory_selection: None,
        skill_version_id: None,
        prompt_template_version: Some("tpl-1".into()),
        provider_id: Some("mock".into()),
        model_id: Some("mock-local".into()),
        model_version: None,
        model_parameters: None,
        claim_refs: Vec::new(),
        evaluation_id: None,
        identity_contract_version: None,
        engine_id: None,
        engine_version: None,
        created_at: Utc::now(),
    }
}

#[test]
fn 产物详情带着产物本体与溯源() {
    let (dir, conn) = 数据库!();
    let artifacts = SqliteArtifactRepository::new(&conn);
    建产物(&artifacts, dir.path());
    artifacts.save_provenance(&溯源()).expect("存溯源应当成功");

    let 详情 = 产物命令::new(&artifacts)
        .读产物详情("art-1".to_string())
        .expect("读详情应当成功");

    assert_eq!(详情.artifact.artifact_id, "art-1");
    assert_eq!(详情.artifact.modality, Modality::Text);
    assert_eq!(详情.provenance.as_ref().unwrap().provider_id.as_deref(), Some("mock"));
}

#[test]
fn 产物详情的内容摘要给出字节数与开头一段() {
    let (dir, conn) = 数据库!();
    let artifacts = SqliteArtifactRepository::new(&conn);
    建产物(&artifacts, dir.path());

    let 详情 = 产物命令::new(&artifacts)
        .读产物详情("art-1".to_string())
        .expect("读详情应当成功");

    assert_eq!(详情.content.mime_type, "text/plain");
    assert_eq!(详情.content.size_bytes, "第一段正文\n第二段正文".len() as i64);
    assert!(详情.content.file_exists);
    assert_eq!(详情.content.text_preview.as_deref(), Some("第一段正文\n第二段正文"));
    assert_eq!(详情.content.sha256.as_deref(), Some("a".repeat(64).as_str()));
}

#[test]
fn 产物文件不在磁盘上时如实说不在() {
    let (_dir, conn) = 数据库!();
    let artifacts = SqliteArtifactRepository::new(&conn);
    let mut 产物 = Artifact::new(
        "v-people-growdu",
        "art-2",
        Modality::Text,
        "/tmp/根本不存在的产物文件.txt",
    )
    .expect("产物参数应当合法");
    产物.mime_type = Some("text/plain".to_string());
    artifacts.save_artifact(&产物).expect("存产物应当成功");

    let 详情 = 产物命令::new(&artifacts)
        .读产物详情("art-2".to_string())
        .expect("读详情应当成功");

    assert!(!详情.content.file_exists);
    assert!(详情.content.text_preview.is_none());
}

#[test]
fn 读不存在的产物会报错() {
    let (_dir, conn) = 数据库!();
    let artifacts = SqliteArtifactRepository::new(&conn);

    let 结局 = 产物命令::new(&artifacts).读产物详情("art-不存在".to_string());

    assert!(结局.is_err());
    assert!(结局.unwrap_err().contains("找不到产物"));
}
