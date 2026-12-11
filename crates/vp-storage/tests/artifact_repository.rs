//! 产物与溯源仓储的集成测试。
//!
//! 覆盖 P3-C6：产物落库与溯源链路。
//! P3 的验收要求产物能追溯模型、人格、知识、Skill 和模板版本
//! （`docs/kernel.md` §13.4），这些环节都要能原样读回来才算数。

use chrono::Utc;
use vp_domain::artifact::{Artifact, KnowledgeClaimRef, Modality, Provenance};
use vp_domain::ports::{ArtifactRepository, PersonRepository, TaskRepository, VPerson};
use vp_domain::task::Task;
use vp_storage::repository::{
    SqliteArtifactRepository, SqlitePersonRepository, SqliteTaskRepository,
};
use vp_storage::sqlite::{apply_migrations, open_database};

const 人: &str = "v-people-growdu";

fn 数据库() -> (tempfile::TempDir, rusqlite::Connection) {
    let dir = tempfile::tempdir().expect("创建临时目录");
    let conn = open_database(&dir.path().join("vpeople.sqlite")).expect("打开数据库");
    apply_migrations(&conn).expect("执行迁移");

    // artifacts.person_id 有外键，先把数字人建出来。
    SqlitePersonRepository::new(&conn)
        .upsert_person(&VPerson {
            person_id: 人.into(),
            display_name: "Growdu".into(),
            positioning: "技术型数字人".into(),
            instance_id: "inst-001".into(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .expect("保存数字人");

    (dir, conn)
}

fn 产物(id: &str, path: &str) -> Artifact {
    Artifact::new(人, id, Modality::Text, path).expect("产物参数应当合法")
}

fn 溯源(artifact_id: &str) -> Provenance {
    Provenance {
        artifact_id: artifact_id.into(),
        persona_release_id: Some("rel-001".into()),
        knowledge_snapshot_id: Some("ks-001".into()),
        memory_selection: Some("[{\"memory_id\":\"mem-1\"}]".into()),
        skill_version_id: Some("sv-001".into()),
        prompt_template_version: Some("tpl-001".into()),
        provider_id: Some("local".into()),
        model_id: Some("mock-text".into()),
        model_version: Some("1.0.0".into()),
        model_parameters: Some("{\"temperature\":0.7}".into()),
        claim_refs: Vec::new(),
        evaluation_id: None,
        identity_contract_version: None,
        engine_id: None,
        engine_version: None,
        created_at: Utc::now(),
    }
}

#[test]
fn 产物可以存取() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    // artifacts.task_id 有外键，关联的任务要先在。
    SqliteTaskRepository::new(&conn)
        .save_task(&Task::new(人, "t-001", "chat").expect("任务参数应当合法"))
        .expect("保存任务应当成功");

    let mut artifact = 产物("art-001", "/tmp/out/回答.md");
    artifact.title = Some("第一次回答".into());
    artifact.task_id = Some("t-001".into());
    artifact.record_digest("abc123", 128);
    artifact.mime_type = Some("text/markdown".into());
    repo.save_artifact(&artifact).expect("保存产物应当成功");

    let 读回 = repo
        .load_artifact("art-001")
        .expect("读取应当成功")
        .expect("产物还在");
    assert_eq!(读回.artifact_id, "art-001");
    assert_eq!(读回.person_id, 人);
    assert_eq!(读回.task_id.as_deref(), Some("t-001"));
    assert_eq!(读回.modality, Modality::Text);
    assert_eq!(读回.title.as_deref(), Some("第一次回答"));
    assert_eq!(读回.path, "/tmp/out/回答.md");
    assert_eq!(读回.sha256.as_deref(), Some("abc123"));
    assert_eq!(读回.size_bytes, Some(128));
    assert_eq!(读回.mime_type.as_deref(), Some("text/markdown"));
}

#[test]
fn 产物不许被静默覆盖() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    let mut artifact = 产物("art-001", "/tmp/out/a.md");
    artifact.record_digest("first", 10);
    repo.save_artifact(&artifact).expect("保存产物应当成功");

    // **同一个标识、内容不一样 → 拒绝**：那是两件东西，
    // 两件得有各自的标识。这里放行了，旧产物的摘要就成了假的
    // （`docs/kernel.md` §7.5）。
    let mut 另一件 = 产物("art-001", "/tmp/out/b.md");
    另一件.record_digest("second", 20);
    let 错 = repo
        .save_artifact(&另一件)
        .expect_err("内容不一样不该被覆盖");
    assert!(
        matches!(错, vp_domain::ports::RepositoryError::产物冲突(_)),
        "该报产物冲突，实际是：{错}"
    );

    // 库里那件没被动过。
    let 读回 = repo
        .load_artifact("art-001")
        .expect("读取应当成功")
        .expect("产物还在");
    assert_eq!(读回.path, "/tmp/out/a.md");
    assert_eq!(读回.sha256.as_deref(), Some("first"));
    assert_eq!(读回.size_bytes, Some(10));
}

#[test]
fn 同一件产物登记两次放行() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    let mut artifact = 产物("art-001", "/tmp/out/a.md");
    artifact.record_digest("same", 10);
    repo.save_artifact(&artifact).expect("保存产物应当成功");

    // **同一件事登记两次不算错**：内容一样，幂等重放。
    repo.save_artifact(&artifact)
        .expect("同一件产物再登记一次应当放行");
}

#[test]
fn 产物位置挪了也算同一件() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    let mut artifact = 产物("art-001", "/tmp/out/a.md");
    artifact.record_digest("same", 10);
    repo.save_artifact(&artifact).expect("保存产物应当成功");

    // **归档时挪的是同一件东西**：内容没变，位置变了。
    let mut 挪走的 = artifact.clone();
    挪走的.path = "/tmp/out/versions/art-001/a.md".to_string();
    repo.save_artifact(&挪走的)
        .expect("位置挪了还是同一件，应当放行");

    let 读回 = repo
        .load_artifact("art-001")
        .expect("读取应当成功")
        .expect("产物还在");
    assert_eq!(读回.path, "/tmp/out/versions/art-001/a.md");
    assert_eq!(读回.sha256.as_deref(), Some("same"));
}

#[test]
fn 找不到的产物读回为空() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    assert!(repo.load_artifact("不存在").expect("读取应当成功").is_none());
}

#[test]
fn 产物按数字人与任务列出() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    // artifacts.task_id 有外键，任务要先在。
    let task_repo = SqliteTaskRepository::new(&conn);
    for task_id in ["t-001", "t-002"] {
        task_repo
            .save_task(&Task::new(人, task_id, "studio").expect("任务参数应当合法"))
            .expect("保存任务应当成功");
    }

    let mut 甲 = 产物("art-001", "/tmp/out/a.md");
    甲.task_id = Some("t-001".into());
    repo.save_artifact(&甲).expect("保存产物应当成功");

    let mut 乙 = 产物("art-002", "/tmp/out/b.md");
    乙.task_id = Some("t-002".into());
    repo.save_artifact(&乙).expect("保存产物应当成功");

    let 全部 = repo.list_artifacts(人, None).expect("列出应当成功");
    assert_eq!(全部.len(), 2);

    let 指定任务 = repo
        .list_artifacts(人, Some("t-001"))
        .expect("列出应当成功");
    assert_eq!(指定任务.len(), 1);
    assert_eq!(指定任务[0].artifact_id, "art-001");
}

#[test]
fn 别人的产物不会被列出来() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    SqlitePersonRepository::new(&conn)
        .upsert_person(&VPerson {
            person_id: "v-people-别人".into(),
            display_name: "别人".into(),
            positioning: "另一个数字人".into(),
            instance_id: "inst-001".into(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
        })
        .expect("保存另一个数字人");

    let 别人的 = Artifact::new("v-people-别人", "art-other", Modality::Text, "/tmp/other.md")
        .expect("产物参数应当合法");
    repo.save_artifact(&别人的).expect("保存产物应当成功");

    let 全部 = repo.list_artifacts(人, None).expect("列出应当成功");
    assert!(全部.is_empty(), "别人的产物不该出现在这里");
}

#[test]
fn 溯源可以存取() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    repo.save_artifact(&产物("art-001", "/tmp/out/a.md"))
        .expect("保存产物应当成功");
    repo.save_provenance(&溯源("art-001")).expect("保存溯源应当成功");

    let 读回 = repo
        .load_provenance("art-001")
        .expect("读取应当成功")
        .expect("溯源还在");
    assert_eq!(读回.artifact_id, "art-001");
    assert_eq!(读回.persona_release_id.as_deref(), Some("rel-001"));
    assert_eq!(读回.knowledge_snapshot_id.as_deref(), Some("ks-001"));
    assert_eq!(读回.skill_version_id.as_deref(), Some("sv-001"));
    assert_eq!(读回.prompt_template_version.as_deref(), Some("tpl-001"));
    assert_eq!(读回.provider_id.as_deref(), Some("local"));
    assert_eq!(读回.model_id.as_deref(), Some("mock-text"));
    assert_eq!(读回.model_version.as_deref(), Some("1.0.0"));
    assert!(读回.traces_persona());
    assert!(读回.traces_model());
    assert!(读回.traces_knowledge());
    assert!(读回.traces_skill());
    assert!(读回.traces_template());
}

#[test]
fn 溯源引用知识条目会往返() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    repo.save_artifact(&产物("art-001", "/tmp/out/a.md"))
        .expect("保存产物应当成功");

    let mut provenance = 溯源("art-001");
    provenance.claim_refs = vec![
        KnowledgeClaimRef {
            knowledge_id: "k-001".into(),
            chunk_id: Some("c-000".into()),
            source_uri: Some("file:///notes/rust.md".into()),
        },
        KnowledgeClaimRef {
            knowledge_id: "k-002".into(),
            chunk_id: None,
            source_uri: None,
        },
    ];
    repo.save_provenance(&provenance).expect("保存溯源应当成功");

    let 读回 = repo
        .load_provenance("art-001")
        .expect("读取应当成功")
        .expect("溯源还在");
    assert_eq!(读回.claim_refs.len(), 2);
    assert_eq!(读回.claim_refs[0].knowledge_id, "k-001");
    assert_eq!(读回.claim_refs[0].chunk_id.as_deref(), Some("c-000"));
    assert_eq!(读回.claim_refs[1].knowledge_id, "k-002");
    assert_eq!(读回.claim_refs[1].chunk_id, None);
}

#[test]
fn 溯源覆盖保存() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    repo.save_artifact(&产物("art-001", "/tmp/out/a.md"))
        .expect("保存产物应当成功");
    repo.save_provenance(&溯源("art-001")).expect("保存溯源应当成功");

    let mut 新的 = 溯源("art-001");
    新的.model_id = Some("mock-text-v2".into());
    repo.save_provenance(&新的).expect("覆盖保存应当成功");

    let 读回 = repo
        .load_provenance("art-001")
        .expect("读取应当成功")
        .expect("溯源还在");
    assert_eq!(读回.model_id.as_deref(), Some("mock-text-v2"));
}

#[test]
fn 产物按创建时间倒序列出() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    let mut 旧 = 产物("art-旧", "/tmp/out/旧.md");
    旧.created_at = Utc::now() - chrono::Duration::hours(2);
    repo.save_artifact(&旧).expect("保存产物应当成功");

    let mut 新 = 产物("art-新", "/tmp/out/新.md");
    新.created_at = Utc::now();
    repo.save_artifact(&新).expect("保存产物应当成功");

    let 全部 = repo.list_artifacts(人, None).expect("列出应当成功");
    assert_eq!(全部.len(), 2);
    assert_eq!(全部[0].artifact_id, "art-新", "新的产物应当排在前面");
    assert_eq!(全部[1].artifact_id, "art-旧");
}

#[test]
fn 溯源按数字人列出() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    for id in ["art-001", "art-002"] {
        repo.save_artifact(&产物(id, "/tmp/out/a.md"))
            .expect("保存产物应当成功");
        repo.save_provenance(&溯源(id)).expect("保存溯源应当成功");
    }

    let 全部 = repo.list_provenance(人).expect("列出应当成功");
    assert_eq!(全部.len(), 2);
    assert!(全部.iter().all(|p| p.traces_model()));
}

#[test]
fn 溯源能存住身份契约版本() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);
    repo.save_artifact(&产物("art-001", "/tmp/out/a.md"))
        .expect("保存产物应当成功");

    let mut p = 溯源("art-001");
    p.identity_contract_version = Some("a".repeat(64));
    repo.save_provenance(&p).expect("保存溯源应当成功");

    let 读回 = repo
        .load_provenance("art-001")
        .expect("读取应当成功")
        .expect("溯源还在");
    let 期望 = "a".repeat(64);
    assert_eq!(读回.identity_contract_version.as_deref(), Some(期望.as_str()));
}

#[test]
fn 列出来的溯源也带着身份契约版本() {
    // 列表是**另一条 SELECT**——只改读写那一对，这一列在这儿就是空的。
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);
    repo.save_artifact(&产物("art-001", "/tmp/out/a.md"))
        .expect("保存产物应当成功");

    let mut p = 溯源("art-001");
    p.identity_contract_version = Some("b".repeat(64));
    repo.save_provenance(&p).expect("保存溯源应当成功");

    let 全部 = repo.list_provenance(人).expect("列出应当成功");
    assert_eq!(全部.len(), 1);
    let 期望 = "b".repeat(64);
    assert_eq!(
        全部[0].identity_contract_version.as_deref(),
        Some(期望.as_str()),
        "列表那条路也要带得上：{:?}",
        全部[0].identity_contract_version
    );
}

#[test]
fn 覆盖保存会改掉身份契约版本() {
    // 覆盖保存走的是 `ON CONFLICT DO UPDATE SET`——那一段漏了新列，
    // 旧值就会留在库里，「这次用的是哪版人设」查出来是上一次的。
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);
    repo.save_artifact(&产物("art-001", "/tmp/out/a.md"))
        .expect("保存产物应当成功");

    let mut p = 溯源("art-001");
    p.identity_contract_version = Some("a".repeat(64));
    repo.save_provenance(&p).expect("保存溯源应当成功");

    // 覆盖保存用一份「没有身份契约版本」的溯源：新值要盖掉旧值，
    // 跟 persona_release_id、model_id 这些列一个规矩。
    let 无版本 = 溯源("art-001");
    repo.save_provenance(&无版本).expect("覆盖保存应当成功");

    let 读回 = repo
        .load_provenance("art-001")
        .expect("读取应当成功")
        .expect("溯源还在");
    assert_eq!(
        读回.identity_contract_version, None,
        "覆盖保存后要是这一版溯源自己带的身份契约版本，不能留上一次的"
    );
}

#[test]
fn 没有产物的溯源读回为空() {
    let (_dir, conn) = 数据库();
    let repo = SqliteArtifactRepository::new(&conn);

    assert!(repo
        .load_provenance("不存在")
        .expect("读取应当成功")
        .is_none());
}
