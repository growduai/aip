//! 表达运行时的行为测试。
//!
//! 依据 `docs/kernel.md` §4.5：表达运行时负责调用 Provider 生成内容、
//! 产物落盘到本地资产目录、记录 Artifact 与 Provenance，
//! 并在产物生成后做身份一致性检查。

mod common;

use std::collections::BTreeMap;

use common::假产物仓储;
use vp_domain::artifact::{KnowledgeClaimRef, Modality};
use vp_domain::content_ir::{ContentIr, IrSection};
use vp_provider::{MockProvider, MOCK_MODEL_ID};
use vp_expression_runtime::{AssetBundle, ExpressionRequest, ExpressionRuntime};

/// 一份内容中间层：所有模态从它出发。
fn 内容中间层() -> ContentIr {
    ContentIr::new(
        "ir-001",
        "逻辑解码怎么工作",
        "先说结论：它把字节流还原成源程序。",
        vec![IrSection::new(
            "反汇编",
            "从机器码读回指令。",
            vec!["操作码".to_string(), "寄存器".to_string()],
        )],
        "下一篇讲执行器。",
    )
    .expect("构造内容中间层")
}

fn 请求() -> ExpressionRequest {
    ExpressionRequest {
        person_id: "v-people-growdu".to_string(),
        provider_id: "local".to_string(),
        task_id: Some("t-001".to_string()),
        artifact_id: "art-001".to_string(),
        title: Some("第一次回答".to_string()),
        persona_release_id: Some("rel-001".to_string()),
        knowledge_snapshot_id: Some("ks-001".to_string()),
        memory_selection: Some("[{\"memory_id\":\"mem-1\"}]".to_string()),
        skill_version_id: Some("sv-001".to_string()),
        prompt_template_version: Some("tpl-001".to_string()),
        model_id: MOCK_MODEL_ID.to_string(),
        system_prompt: "你是 Growdu，技术型数字人。".to_string(),
        user_prompt: "逻辑解码怎么用？".to_string(),
        context: vec!["知识片段：逻辑解码把字节流还原成源程序。".to_string()],
        parameters: BTreeMap::new(),
        claim_refs: Vec::new(),
        ir: None,
        assets: AssetBundle::default(),
        scopes: Vec::new(),
    }
}

fn 运行时<'a>(
    provider: &'a MockProvider,
    artifacts: &'a 假产物仓储,
    dir: &std::path::Path,
) -> ExpressionRuntime<'a> {
    ExpressionRuntime::new(provider, artifacts, dir.join("assets"))
}

#[test]
fn 表达一次会生成内容() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let 结局 = runtime.express(请求()).expect("表达应当成功");
    assert!(结局.content.contains("逻辑解码怎么用？"));
    assert!(结局.content.contains("你是 Growdu"));
}

#[test]
fn 产物会落盘到资产目录() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let 结局 = runtime.express(请求()).expect("表达应当成功");

    let 路径 = std::path::PathBuf::from(&结局.artifact.path);
    assert!(路径.starts_with(dir.path().join("assets")), "要在资产目录下");
    assert!(路径.exists(), "文件要真的落盘了");

    let 内容 = std::fs::read_to_string(&路径).expect("读回落盘文件");
    assert_eq!(内容, 结局.content, "落盘内容要与生成结果一致");
}

#[test]
fn 产物记录摘要与大小() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let 结局 = runtime.express(请求()).expect("表达应当成功");

    let 摘要 = 结局.artifact.sha256.as_deref().expect("要有摘要");
    assert_eq!(摘要.len(), 64, "sha256 是 64 位十六进制");
    assert_eq!(
        结局.artifact.size_bytes,
        Some(结局.content.len() as i64),
        "大小要对得上"
    );
    assert_eq!(结局.artifact.modality, Modality::Text);
    assert_eq!(结局.artifact.mime_type.as_deref(), Some("text/markdown"));
}

#[test]
fn 产物记录归属与标题() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let 结局 = runtime.express(请求()).expect("表达应当成功");

    assert_eq!(结局.artifact.person_id, "v-people-growdu");
    assert_eq!(结局.artifact.task_id.as_deref(), Some("t-001"));
    assert_eq!(结局.artifact.title.as_deref(), Some("第一次回答"));
    assert_eq!(结局.artifact.artifact_id, "art-001");
}

#[test]
fn 产物与溯源都会入库() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    runtime.express(请求()).expect("表达应当成功");

    let 产物 = artifacts.产物("art-001").expect("产物已经入库");
    assert_eq!(产物.artifact_id, "art-001");
    let 溯源 = artifacts.溯源("art-001").expect("溯源已经入库");
    assert_eq!(溯源.artifact_id, "art-001");
}

#[test]
fn 溯源记录生成链路的每一环() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let 结局 = runtime.express(请求()).expect("表达应当成功");
    let 溯源 = &结局.provenance;

    assert_eq!(溯源.persona_release_id.as_deref(), Some("rel-001"));
    assert_eq!(溯源.knowledge_snapshot_id.as_deref(), Some("ks-001"));
    assert_eq!(溯源.skill_version_id.as_deref(), Some("sv-001"));
    assert_eq!(溯源.prompt_template_version.as_deref(), Some("tpl-001"));
    assert_eq!(溯源.provider_id.as_deref(), Some("local"));
    assert_eq!(溯源.model_id.as_deref(), Some(MOCK_MODEL_ID));
    assert_eq!(溯源.model_version.as_deref(), Some("1.0.0"));
    assert!(溯源.traces_persona());
    assert!(溯源.traces_model());
    assert!(溯源.traces_knowledge());
    assert!(溯源.traces_skill());
    assert!(溯源.traces_template());
}

#[test]
fn 模型参数会进溯源() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let mut request = 请求();
    request
        .parameters
        .insert("temperature".to_string(), "0.7".to_string());

    let 结局 = runtime.express(request).expect("表达应当成功");
    let 参数 = 结局.provenance.model_parameters.as_deref().expect("参数要记录");
    assert!(参数.contains("temperature"));
    assert!(参数.contains("0.7"));
}

#[test]
fn 引用知识条目会进溯源() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let mut request = 请求();
    request.claim_refs = vec![KnowledgeClaimRef {
        knowledge_id: "k-001".into(),
        chunk_id: Some("c-000".into()),
        source_uri: Some("file:///notes/rust.md".into()),
    }];

    let 结局 = runtime.express(request).expect("表达应当成功");
    assert_eq!(结局.provenance.claim_refs.len(), 1);
    assert_eq!(结局.provenance.claim_refs[0].knowledge_id, "k-001");
}

#[test]
fn 缺人格版本时不记产物() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let mut request = 请求();
    request.persona_release_id = None;

    let 结果 = runtime.express(request);
    assert!(结果.is_err(), "人格版本没冻结住就不该产出");
    assert!(artifacts.产物("art-001").is_none(), "产物不该入库");
}

#[test]
fn 缺提示模板版本时不记产物() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let mut request = 请求();
    request.prompt_template_version = None;

    let 结果 = runtime.express(request);
    assert!(结果.is_err(), "模板版本没冻结住就不该产出");
    assert!(artifacts.产物("art-001").is_none(), "产物不该入库");
}

#[test]
fn 供应方对不上时不记产物() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let mut request = 请求();
    request.provider_id = "别的供应方".to_string();

    let 结果 = runtime.express(request);
    assert!(结果.is_err(), "请求要的供应方和运行时绑的不是一套配置");
    assert!(artifacts.产物("art-001").is_none(), "产物不该入库");
}

#[test]
fn 缺模型标识时直接拒绝() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let mut request = 请求();
    request.model_id = String::new();

    let 结果 = runtime.express(request);
    assert!(结果.is_err());
    assert!(artifacts.产物("art-001").is_none());
}

#[test]
fn 资产目录不存在时会自动创建() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    assert!(!dir.path().join("assets").exists());
    runtime.express(请求()).expect("表达应当成功");
    assert!(dir.path().join("assets").exists(), "资产目录要被建出来");
}

#[test]
fn 同一产物标识会覆盖写入() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    runtime.express(请求()).expect("表达应当成功");
    runtime.express(请求()).expect("表达应当成功");

    assert_eq!(artifacts.产物("art-001").expect("产物已经入库").artifact_id, "art-001");
    assert_eq!(artifacts.列表长度(), 1);
}

#[test]
fn 没有内容中间层时产物不记它() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let 结局 = runtime.express(请求()).expect("表达应当成功");

    assert!(
        结局.artifact.content_ir_id.is_none(),
        "单体模态的旧路径没有内容中间层"
    );
}

#[test]
fn 带内容中间层时产物记着它() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let mut request = 请求();
    request.ir = Some(内容中间层());

    let 结局 = runtime.express(request).expect("表达应当成功");

    assert_eq!(结局.artifact.content_ir_id.as_deref(), Some("ir-001"));
}

#[test]
fn 内容中间层会投进这一模态的稿件要求() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let mut request = 请求();
    request.ir = Some(内容中间层());

    let 结局 = runtime.express(request).expect("表达应当成功");

    assert!(
        结局.content.contains("逻辑解码怎么工作"),
        "内容中间层要进稿件要求，模型才看得见共享的语义"
    );
    assert!(结局.content.contains("操作码"));
}

#[test]
fn 内容中间层能落盘到资产目录() {
    let provider = MockProvider::new();
    let artifacts = 假产物仓储::new();
    let dir = tempfile::tempdir().expect("创建临时目录");
    let runtime = 运行时(&provider, &artifacts, dir.path());

    let 路径 = runtime.save_content_ir(&内容中间层()).expect("落盘");

    assert!(路径.exists(), "内容中间层要真的落盘");
    assert!(路径.starts_with(dir.path().join("assets")));
    let 文本 = std::fs::read_to_string(&路径).expect("读回落盘文件");
    assert!(文本.contains("ir-001"));
    assert!(文本.contains("逻辑解码怎么工作"));
}
