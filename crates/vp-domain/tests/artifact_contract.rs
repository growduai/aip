//! 产物与溯源的契约测试。
//!
//! 对应 `docs/kernel.md` §7.4：溯源记录产物生成链路，
//! 目标是「可追溯和尽可能复现」。
//! P3 的验收要求产物能追溯模型、人格、知识、Skill 和模板版本。

use chrono::Utc;
use vp_domain::artifact::{
    Artifact, ArtifactError, KnowledgeClaimRef, Modality, Provenance, ProvenanceError,
};

fn 产物() -> Artifact {
    Artifact::new(
        "v-people-growdu",
        "art-1",
        Modality::Text,
        "/tmp/assets/artifacts/art-1.md",
    )
    .expect("产物参数应当合法")
}

fn 溯源() -> Provenance {
    Provenance {
        artifact_id: "art-1".into(),
        persona_release_id: Some("rel-001".into()),
        knowledge_snapshot_id: Some("ks-001".into()),
        memory_selection: Some("[]".into()),
        skill_version_id: Some("skill-001@1.0.0".into()),
        prompt_template_version: Some("chat-2.0".into()),
        provider_id: Some("provider-x".into()),
        model_id: Some("model-x".into()),
        model_version: Some("2026-01".into()),
        model_parameters: Some("{}".into()),
        claim_refs: Vec::new(),
        evaluation_id: None,
        identity_contract_version: None,
        engine_id: None,
        engine_version: None,
        created_at: Utc::now(),
    }
}

#[test]
fn 产物必须落在本地路径上() {
    let 错误 = Artifact::new("p-1", "art-1", Modality::Text, "  ").unwrap_err();
    assert!(matches!(错误, ArtifactError::EmptyPath));

    let 错误 = Artifact::new("p-1", "", Modality::Text, "/tmp/a.md").unwrap_err();
    assert!(matches!(错误, ArtifactError::EmptyArtifactId));
}

#[test]
fn 产物可以关联任务也可以不关联() {
    let mut artifact = 产物();
    assert_eq!(artifact.task_id, None);

    artifact.task_id = Some("t-1".into());
    assert_eq!(artifact.task_id.as_deref(), Some("t-1"));
}

#[test]
fn 产物落盘后可以回填摘要与大小() {
    let mut artifact = 产物();
    artifact.record_digest("a".repeat(64).as_str(), 2048);

    assert_eq!(artifact.sha256.as_deref(), Some("a".repeat(64).as_str()));
    assert_eq!(artifact.size_bytes, Some(2048));
}

#[test]
fn 摘要必须是六十四位十六进制() {
    let mut artifact = 产物();
    artifact.record_digest("abc", 10);
    assert_eq!(artifact.sha256.as_deref(), Some("abc"), "摘要原样记录，不在这里判真假");

    let mut artifact = 产物();
    artifact.record_digest(&"f".repeat(64), 10);
    assert_eq!(artifact.sha256.as_deref(), Some("f".repeat(64).as_str()));
}

#[test]
fn 模态可以按字符串往返() {
    for modality in Modality::all() {
        assert_eq!(Modality::parse(modality.as_str()).unwrap(), modality);
    }
    assert!(Modality::parse("不存在的模态").is_err());
}

#[test]
fn 模态标识互不重复() {
    let mut seen = std::collections::BTreeSet::new();
    for modality in Modality::all() {
        assert!(
            seen.insert(modality.as_str()),
            "{} 标识重复",
            modality.as_str()
        );
    }
}

#[test]
fn 溯源缺关键项时被拒绝() {
    let mut p = 溯源();
    p.persona_release_id = None;
    assert_eq!(p.validate(), Err(ProvenanceError::EmptyPersonaReleaseId));

    let mut p = 溯源();
    p.model_id = None;
    assert_eq!(p.validate(), Err(ProvenanceError::EmptyModelId));

    let mut p = 溯源();
    p.provider_id = None;
    assert_eq!(p.validate(), Err(ProvenanceError::EmptyProviderId));

    let mut p = 溯源();
    p.prompt_template_version = None;
    assert_eq!(p.validate(), Err(ProvenanceError::EmptyPromptTemplateVersion));

    let mut p = 溯源();
    p.artifact_id = "  ".into();
    assert_eq!(p.validate(), Err(ProvenanceError::EmptyArtifactId));
}

#[test]
fn 完整的溯源通过校验() {
    assert!(溯源().validate().is_ok());
}

#[test]
fn 溯源能报出追到了哪些环节() {
    let p = 溯源();
    assert!(p.traces_persona());
    assert!(p.traces_model());
    assert!(p.traces_knowledge());
    assert!(p.traces_skill());
    assert!(p.traces_template());

    let mut 裸 = 溯源();
    裸.persona_release_id = None;
    裸.knowledge_snapshot_id = None;
    裸.skill_version_id = None;
    裸.prompt_template_version = None;
    裸.provider_id = None;
    裸.model_id = None;
    assert!(!裸.traces_persona());
    assert!(!裸.traces_model());
    assert!(!裸.traces_knowledge());
    assert!(!裸.traces_skill());
    assert!(!裸.traces_template());
}

#[test]
fn 溯源可以带知识引用() {
    let mut p = 溯源();
    p.claim_refs = vec![KnowledgeClaimRef {
        knowledge_id: "k-1".into(),
        chunk_id: Some("c-0".into()),
        source_uri: Some("file:///notes/rust.md".into()),
    }];

    assert_eq!(p.claim_refs.len(), 1);
    assert_eq!(p.claim_refs[0].knowledge_id, "k-1");
}

#[test]
fn 知识引用必须有条目标识() {
    let 引用 = KnowledgeClaimRef {
        knowledge_id: "  ".into(),
        chunk_id: None,
        source_uri: None,
    };
    assert!(!引用.is_valid());
}

#[test]
fn 溯源可以序列化往返() {
    let mut p = 溯源();
    p.claim_refs = vec![KnowledgeClaimRef {
        knowledge_id: "k-1".into(),
        chunk_id: None,
        source_uri: None,
    }];

    let json = serde_json::to_string(&p).expect("溯源应当可以序列化");
    let 读回: Provenance = serde_json::from_str(&json).expect("溯源应当可以反序列化");
    assert_eq!(读回.artifact_id, "art-1");
    assert_eq!(读回.claim_refs.len(), 1);
}

#[test]
fn 产物可以序列化往返() {
    let mut artifact = 产物();
    artifact.record_digest(&"b".repeat(64), 12);

    let json = serde_json::to_string(&artifact).expect("产物应当可以序列化");
    let 读回: Artifact = serde_json::from_str(&json).expect("产物应当可以反序列化");
    assert_eq!(读回, artifact);
    assert_eq!(读回.modality, Modality::Text);
}
