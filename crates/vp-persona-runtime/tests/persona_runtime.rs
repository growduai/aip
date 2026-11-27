//! 人格运行时的行为测试。
//!
//! 依据 `kernel.md` §2.1.3：Persona Runtime 负责加载当前生效的人格版本、
//! 解析人格契约、解析属性之间的约束与优先级、按任务类型生成表达约束，
//! 并提供统一的人格运行上下文。

mod common;

use common::{假人格仓储, 契约};
use vp_domain::persona::{AssetKind, ContractField, PersonaAsset, PersonaRelease, Tone};
use vp_domain::ports::PersonaRepository;
use vp_persona_runtime::{PersonaError, PersonaRuntime};

fn 装配(repo: &假人格仓储) -> PersonaRuntime<'_> {
    PersonaRuntime::new(repo)
}

#[test]
fn 解析发布版本得到完整契约() {
    let repo = 假人格仓储::new();
    let contract = 契约();
    repo.save_assets(&contract, 1).expect("保存资产");

    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    repo.save_release(&release).expect("保存发布版本");

    let parsed = 装配(&repo).parse_release(&release).expect("解析发布版本");
    assert_eq!(parsed, contract, "发布版本必须能还原出完整契约");
}

#[test]
fn 资产缺失时拒绝解析() {
    let repo = 假人格仓储::new();
    let contract = 契约();
    repo.save_assets(&contract, 1).expect("保存资产");

    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    repo.删资产(&contract.person_id, AssetKind::Taste, 1);

    let error = 装配(&repo)
        .parse_release(&release)
        .expect_err("资产缺失必须被拒绝");
    assert!(
        matches!(error, PersonaError::AssetMissing { kind, .. } if kind == AssetKind::Taste),
        "实际错误：{error:?}"
    );
}

#[test]
fn 资产内容被改动时拒绝解析() {
    // 发布版本记录了资产校验和。资产在发布之后被改过，说明契约与发布记录
    // 已经对不上，必须拒绝，而不是悄悄用新内容。
    let repo = 假人格仓储::new();
    let contract = 契约();
    repo.save_assets(&contract, 1).expect("保存资产");

    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");

    let mut 篡改 = contract.tone.clone();
    篡改.style.push("被偷偷加上的风格".into());
    repo.塞资产(
        &contract.person_id,
        AssetKind::Tone,
        1,
        PersonaAsset::Tone(篡改),
    );

    let error = 装配(&repo)
        .parse_release(&release)
        .expect_err("校验和不符必须被拒绝");
    assert!(
        matches!(error, PersonaError::ChecksumMismatch { kind, .. } if kind == AssetKind::Tone),
        "实际错误：{error:?}"
    );
}

#[test]
fn 可以加载当前生效版本() {
    let repo = 假人格仓储::new();
    let contract = 契约();
    repo.save_assets(&contract, 1).expect("保存资产");

    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    repo.save_release(&release).expect("保存发布版本");
    repo.设生效版本(&contract.person_id, "rel-001");

    let context = 装配(&repo)
        .load_active(&contract.person_id, "technical_article")
        .expect("加载当前生效版本");

    assert_eq!(context.persona_release_id, "rel-001");
    assert_eq!(context.contract, contract);
}

#[test]
fn 没有生效版本时报错() {
    let repo = 假人格仓储::new();
    let error = 装配(&repo)
        .load_active("v-people-growdu", "technical_article")
        .expect_err("没有生效版本必须报错");
    assert!(
        matches!(error, PersonaError::NoActiveRelease(_)),
        "实际错误：{error:?}"
    );
}

#[test]
fn 任务可以指定人格版本() {
    // P1 验收：不同任务可以明确指定人格版本。
    let repo = 假人格仓储::new();

    let mut 旧契约 = 契约();
    旧契约.tone.style = vec!["旧风格".into()];
    repo.save_assets(&旧契约, 1).expect("保存旧资产");

    let mut 新契约 = 契约();
    新契约.tone.style = vec!["新风格".into()];
    repo.save_assets(&新契约, 2).expect("保存新资产");

    let old_release = PersonaRelease::new_draft_with_version("rel-001", &旧契约, 1).expect("创建旧版本");
    repo.save_release(&old_release).expect("保存旧版本");

    let new_release = PersonaRelease::new_draft_with_version("rel-002", &新契约, 2).expect("创建新版本");
    repo.save_release(&new_release).expect("保存新版本");
    repo.设生效版本(&旧契约.person_id, "rel-002");

    let runtime = 装配(&repo);

    let active = runtime
        .load_active(&旧契约.person_id, "technical_article")
        .expect("加载当前生效版本");
    assert_eq!(active.persona_release_id, "rel-002");
    assert_eq!(active.contract.tone.style, vec!["新风格".to_string()]);

    let pinned = runtime
        .load_release("rel-001", "technical_article")
        .expect("加载指定版本");
    assert_eq!(pinned.persona_release_id, "rel-001");
    assert_eq!(
        pinned.contract.tone.style,
        vec!["旧风格".to_string()],
        "指定版本必须拿到该版本的人格，而不是当前生效版本"
    );
}

#[test]
fn 恒定约束永远在场() {
    // 红线是独立约束，不随主题加载而省略（kernel.md §2.1.3）。
    let repo = 假人格仓储::new();
    let contract = 契约();
    repo.save_assets(&contract, 1).expect("保存资产");
    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    repo.save_release(&release).expect("保存发布版本");
    repo.设生效版本(&contract.person_id, "rel-001");

    let context = 装配(&repo)
        .load_active(&contract.person_id, "technical_article")
        .expect("加载当前生效版本");

    assert_eq!(context.redlines, contract.identity.redlines);
    assert!(context.loads(ContractField::IdentityDisplayName));
    assert!(context.loads(ContractField::IdentityRedlines));
    assert!(
        context.loads(ContractField::StanceSafetyConstraints),
        "安全约束必须始终加载"
    );
    assert!(
        context.loads(ContractField::ToneForbiddenPhrases),
        "禁语必须始终加载"
    );
}

#[test]
fn 与任务无关的字段被裁掉() {
    // 禁止把所有人格资产无差别拼进上下文（kernel.md §2.1.3）。
    let repo = 假人格仓储::new();
    let contract = 契约();
    repo.save_assets(&contract, 1).expect("保存资产");
    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    repo.save_release(&release).expect("保存发布版本");
    repo.设生效版本(&contract.person_id, "rel-001");

    let runtime = 装配(&repo);

    let 对话 = runtime
        .load_active(&contract.person_id, "conversation")
        .expect("加载对话场景");
    let 文章 = runtime
        .load_active(&contract.person_id, "technical_article")
        .expect("加载文章场景");

    assert!(
        !对话.loads(ContractField::TastePreferredModels),
        "对话场景不该加载能力偏好里的模型选择"
    );
    assert!(
        文章.loads(ContractField::TasteFormats),
        "文章场景应当加载内容形式偏好"
    );
    assert_ne!(
        对话.loaded_fields, 文章.loaded_fields,
        "不同任务类型必须加载不同的人格字段"
    );
}

#[test]
fn 未知任务类型只加载基线() {
    let repo = 假人格仓储::new();
    let contract = 契约();
    repo.save_assets(&contract, 1).expect("保存资产");
    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    repo.save_release(&release).expect("保存发布版本");
    repo.设生效版本(&contract.person_id, "rel-001");

    let context = 装配(&repo)
        .load_active(&contract.person_id, "某种没见过的任务")
        .expect("加载当前生效版本");

    assert!(context.loads(ContractField::IdentityDisplayName));
    assert!(
        !context.loads(ContractField::TastePreferredModels),
        "未知任务类型不得被当成文章场景"
    );
}

#[test]
fn 加载策略可以覆盖() {
    let repo = 假人格仓储::new();
    let contract = 契约();
    repo.save_assets(&contract, 1).expect("保存资产");
    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    repo.save_release(&release).expect("保存发布版本");
    repo.设生效版本(&contract.person_id, "rel-001");

    let mut policy = vp_persona_runtime::PersonaLoadPolicy::default();
    policy.by_task_type.insert(
        "conversation".to_string(),
        vec![ContractField::TastePreferredModels],
    );

    let runtime = PersonaRuntime::with_policy(&repo, policy);
    let context = runtime
        .load_active(&contract.person_id, "conversation")
        .expect("加载当前生效版本");

    assert!(
        context.loads(ContractField::TastePreferredModels),
        "覆盖后的策略必须生效"
    );
}

#[test]
fn 投影后的契约只保留已加载字段() {
    let repo = 假人格仓储::new();
    let contract = 契约();
    repo.save_assets(&contract, 1).expect("保存资产");
    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    repo.save_release(&release).expect("保存发布版本");
    repo.设生效版本(&contract.person_id, "rel-001");

    let context = 装配(&repo)
        .load_active(&contract.person_id, "conversation")
        .expect("加载当前生效版本");

    let projected = context.projected();
    assert_eq!(projected.identity, contract.identity, "身份必须完整保留");
    assert_eq!(projected.tone.forbidden_phrases, contract.tone.forbidden_phrases);
    assert!(
        projected.taste.preferred_models.is_empty(),
        "未加载的字段不得出现在投影里"
    );
}

#[test]
fn 运行时只依赖仓储接口() {
    // 本测试的意义：如果有人给 vp-persona-runtime 加上了 vp-storage 依赖，
    // 架构守卫 crates/vp-application/tests/workspace_layout.rs 会失败。
    // 这里的替身完全不依赖存储实现，运行时就必须能工作。
    let repo = 假人格仓储::new();
    let contract = 契约();
    repo.save_assets(&contract, 1).expect("保存资产");
    let release = PersonaRelease::new_draft("rel-001", &contract).expect("创建草稿");
    repo.save_release(&release).expect("保存发布版本");
    repo.设生效版本(&contract.person_id, "rel-001");

    let repo: &dyn vp_domain::ports::PersonaRepository = &repo;
    let context = PersonaRuntime::new(repo)
        .load_active(&contract.person_id, "technical_article")
        .expect("加载当前生效版本");

    assert_eq!(context.contract.person_id, "v-people-growdu");
    let _ = Tone::default();
}
