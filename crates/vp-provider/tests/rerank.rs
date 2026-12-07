//! 重排适配器的集成测试。
//!
//! 依据 `docs/kernel.md` §2.7.6 第二阶段的最后一项：混合检索之后还要有
//! 一次精排，把候选按「跟查询有多相关」重新排一遍。
//!
//! 盯两件事：
//! - **模型给的答案要能被读懂**：模型可能把 JSON 包在代码块里，
//!   可能漏给某个候选，也可能给越界的编号——都得接住，不能崩
//! - **读不懂就要报错**：宁可报错让上层保留原顺序，也不能把
//!   「没读懂」当成「没有相关性差异」

use std::sync::{Arc, Mutex};

use vp_domain::artifact::Modality;
use vp_provider::adapter::{
    GenerationRequest, GenerationResponse, ModelAdapter, ModelDescriptor, ProviderError,
};
use vp_provider::rerank::{LocalRerank, MiniMaxRerank, RerankAdapter};

/// 记下发给模型的提示。
#[derive(Debug, Default)]
struct 记录器 {
    提示: Mutex<Vec<String>>,
}

/// 假供应方：回一段固定内容，并把收到的请求记下来。
#[derive(Debug)]
struct 假供应方 {
    回答: String,
    记录: Arc<记录器>,
}

impl 假供应方 {
    /// 造一个假供应方，外加一个能回查的记录器。
    fn 新(回答: &str) -> (Box<dyn ModelAdapter>, Arc<记录器>) {
        let 记录 = Arc::new(记录器::default());
        (
            Box::new(Self {
                回答: 回答.to_string(),
                记录: 记录.clone(),
            }),
            记录,
        )
    }
}

impl ModelAdapter for 假供应方 {
    fn provider_id(&self) -> &str {
        "fake"
    }

    fn models(&self) -> Vec<ModelDescriptor> {
        vec![ModelDescriptor {
            model_id: "fake-model".into(),
            model_version: None,
            modalities: vec![Modality::Text],
        }]
    }

    fn supports(&self, modality: Modality) -> bool {
        modality == Modality::Text
    }

    fn generate(
        &self,
        request: &GenerationRequest,
    ) -> Result<GenerationResponse, ProviderError> {
        self.记录
            .提示
            .lock()
            .expect("锁")
            .push(request.user_prompt.clone());
        Ok(GenerationResponse {
            content: self.回答.clone(),
            model_version: None,
            usage: None,
        })
    }
}

#[test]
fn 本机重排把覆盖查询词多的排在前面() {
    let 重排 = LocalRerank::new();

    let 打分 = 重排
        .rerank(
            "所有权 借用 检查器",
            &[
                "所有权是核心概念".to_string(),
                "所有权与借用检查器都跟生命周期有关".to_string(),
            ],
        )
        .expect("本机重排不该报错");

    assert_eq!(
        打分.first().map(|(下标, _)| *下标),
        Some(1),
        "覆盖查询词更多的候选要排前面：{打分:?}"
    );
}

#[test]
fn 本机重排是确定的() {
    let 重排 = LocalRerank::new();
    let 候选 = vec!["所有权".to_string(), "借用检查器".to_string()];

    let 第一次 = 重排.rerank("所有权", &候选).expect("重排");
    let 第二次 = 重排.rerank("所有权", &候选).expect("重排");

    assert_eq!(第一次, 第二次, "同样的输入必须给同样的顺序");
}

#[test]
fn 本机重排对谁都没覆盖时保持原顺序() {
    let 重排 = LocalRerank::new();

    let 打分 = 重排
        .rerank(
            "量子纠缠",
            &["今天天气不错".to_string(), "适合去散步".to_string()],
        )
        .expect("重排");

    assert_eq!(
        打分.iter().map(|(下标, _)| *下标).collect::<Vec<_>>(),
        vec![0, 1],
        "都没覆盖查询词时不该乱换顺序：{打分:?}"
    );
}

#[test]
fn 模型重排按模型给的分数排序() {
    let (供应方, _记录) = 假供应方::新(r#"[{"index":0,"score":0.2},{"index":1,"score":0.9}]"#);
    let 重排 = MiniMaxRerank::new(供应方);

    let 打分 = 重排
        .rerank("所有权", &["第一条".to_string(), "第二条".to_string()])
        .expect("重排");

    assert_eq!(
        打分,
        vec![(1, 0.9), (0, 0.2)],
        "要按模型给的相关性分从高到低排"
    );
}

#[test]
fn 模型重排能解析包在代码块里的_json() {
    let (供应方, _记录) = 假供应方::新(
        "好的，这是排序结果：\n```json\n[{\"index\":1,\"score\":0.7},{\"index\":0,\"score\":0.3}]\n```\n希望有帮助。",
    );
    let 重排 = MiniMaxRerank::new(供应方);

    let 打分 = 重排
        .rerank("所有权", &["第一条".to_string(), "第二条".to_string()])
        .expect("模型包了代码块也要读得懂");

    assert_eq!(
        打分,
        vec![(1, 0.7), (0, 0.3)],
        "要从代码块里把 JSON 抠出来"
    );
}

#[test]
fn 模型重排忽略越界的候选编号() {
    let (供应方, _记录) = 假供应方::新(r#"[{"index":9,"score":0.99},{"index":1,"score":0.4}]"#);
    let 重排 = MiniMaxRerank::new(供应方);

    let 打分 = 重排
        .rerank("所有权", &["第一条".to_string(), "第二条".to_string()])
        .expect("越界编号不该让重排崩掉");

    assert_eq!(
        打分,
        vec![(1, 0.4)],
        "编号越界的候选要丢掉，不能当成别的候选：{打分:?}"
    );
}

#[test]
fn 模型重排遇到不是_json的回答就报错() {
    let (供应方, _记录) = 假供应方::新("我觉得第一条最相关");
    let 重排 = MiniMaxRerank::new(供应方);

    let 结果 = 重排.rerank("所有权", &["第一条".to_string(), "第二条".to_string()]);

    assert!(
        结果.is_err(),
        "读不懂模型的回答要报错，让上层保留原顺序，而不是当成「没有相关性差异」"
    );
}

#[test]
fn 模型重排把查询与候选都发给模型() {
    let (供应方, 记录) = 假供应方::新(r#"[{"index":0,"score":0.5}]"#);
    let 重排 = MiniMaxRerank::new(供应方);

    重排
        .rerank(
            "所有权怎么用",
            &["第一条内容".to_string(), "第二条内容".to_string()],
        )
        .expect("重排");

    let 提示 = 记录.提示.lock().expect("锁").clone();
    assert_eq!(提示.len(), 1, "应当只调模型一次");
    assert!(
        提示[0].contains("所有权怎么用"),
        "查询要发给模型：{提示:?}"
    );
    assert!(
        提示[0].contains("第一条内容") && 提示[0].contains("第二条内容"),
        "候选内容要发给模型：{提示:?}"
    );
}

#[test]
fn 重排器要报出自己的供应方与模型() {
    let (供应方, _记录) = 假供应方::新(r#"[]"#);
    let 重排 = MiniMaxRerank::new(供应方);

    assert_eq!(重排.provider_id(), "fake", "要说得清用了哪个供应方");
    assert_eq!(重排.model_id(), "fake-model", "要说得清用了哪个模型");
}
