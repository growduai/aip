//! 重排适配器：把召回的候选按「跟查询有多相关」重新排一遍。
//!
//! 依据 `docs/kernel.md` §2.7.6 第二阶段的最后一项：混合检索之后还要有
//! 一次精排。混合检索按名次融合（RRF），名次丢掉了分数的大小关系；
//! 重排用更细的相关性判断把候选重新排一遍。
//!
//! 两个实现：
//!
//! - [`MiniMaxRerank`]：用对话模型做精排（远程）
//! - [`LocalRerank`]：本机确定性词面覆盖（离线兜底，**不是语义精排**）
//!
//! **重排是可选的。** 没挂重排器就还是融合后的顺序——不能把重排
//! 变成启动的必要条件（`docs/kernel.md` §2.7.6 末句同款约束）。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use vp_domain::artifact::Modality;

use crate::adapter::{GenerationRequest, ModelAdapter, ProviderError};
use crate::embedding::词元;

/// 一次送给模型的候选上限。
///
/// 再多就太贵也太长：模型上下文有限，而且一次请求的花费随候选数
/// 线性涨。超出的候选保持原顺序，不参与重排。
pub const 候选上限: usize = 40;

/// 送给模型的每个候选的长度上限（字符）。
///
/// 切片本来就短，这里是兜底——别让一段异常长的切片把请求撑爆。
const 每段上限: usize = 300;

/// 重排适配器。
pub trait RerankAdapter: Send + Sync + fmt::Debug {
    /// 供应方标识。
    fn provider_id(&self) -> &str;

    /// 模型标识。
    fn model_id(&self) -> &str;

    /// 给一批候选打相关性分。
    ///
    /// 返回 `(候选下标, 相关性分)`，按分从高到低。
    /// 下标是传入 `candidates` 时的原始位置——重排只换顺序，
    /// 不换候选。
    fn rerank(
        &self,
        query: &str,
        candidates: &[String],
    ) -> Result<Vec<(usize, f64)>, ProviderError>;
}

/// 本机确定性重排：按查询词的覆盖率。
///
/// **这不是语义精排。** 它只数「查询里的词有几个出现在候选里」，
/// 分不出「说法不同、意思相近」。语义精排要靠真实模型
/// （[`MiniMaxRerank`]）。
///
/// 它的用处是**让重排链路在没有远程凭据时也能跑通**：召回、融合、
/// 重排是同一套代码，换上远程重排只是换一个适配器。
///
/// 确定性：同样的文本永远得到同样的顺序——不掺随机数，不掺时间。
#[derive(Debug, Clone)]
pub struct LocalRerank {
    model_id: String,
}

impl LocalRerank {
    /// 建一个本机重排。
    pub fn new() -> Self {
        Self {
            model_id: "local-cover".to_string(),
        }
    }
}

impl Default for LocalRerank {
    fn default() -> Self {
        Self::new()
    }
}

impl RerankAdapter for LocalRerank {
    fn provider_id(&self) -> &str {
        "local"
    }

    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn rerank(
        &self,
        query: &str,
        candidates: &[String],
    ) -> Result<Vec<(usize, f64)>, ProviderError> {
        let 查询词: BTreeSet<String> = 词元(query).into_iter().collect();
        if 查询词.is_empty() {
            // 查询里没有能比的词：谁都覆盖不了谁，保持原顺序。
            return Ok(candidates
                .iter()
                .enumerate()
                .map(|(下标, _)| (下标, 0.0))
                .collect());
        }

        let mut 打分: Vec<(usize, f64)> = candidates
            .iter()
            .enumerate()
            .map(|(下标, 候选)| {
                let 候选词: BTreeSet<String> = 词元(候选).into_iter().collect();
                let 命中 = 查询词.iter().filter(|词| 候选词.contains(*词)).count();
                (下标, 命中 as f64 / 查询词.len() as f64)
            })
            .collect();

        // 稳定排序：同分保持原顺序，不让「并列」变成随机。
        打分.sort_by(|左, 右| 右.1.partial_cmp(&左.1).unwrap_or(std::cmp::Ordering::Equal));
        Ok(打分)
    }
}

/// 用对话模型做精排。
///
/// **MiniMax 官方没有重排端点**（开放平台只有对话、视频、图像、
/// 语音、音乐与文件管理；连嵌入都是遗留接口），所以这里的做法是
/// **用对话模型当重排器**：把查询与候选交给模型，让它给每个候选
/// 打相关性分。
///
/// 代价是每次重排多一次模型调用：比向量检索贵得多，也慢得多。
/// 换来的是真正的语义判断——「说法不同、意思相近」能被排到前面。
///
/// 因此它必须是**可选的**：没配就不用，别让每次检索都多掏一次钱。
pub struct MiniMaxRerank {
    provider: Box<dyn ModelAdapter>,
    model_id: String,
}

impl fmt::Debug for MiniMaxRerank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MiniMaxRerank")
            .field("provider_id", &self.provider.provider_id())
            .field("model_id", &self.model_id)
            .finish()
    }
}

impl MiniMaxRerank {
    /// 用一个对话供应方建重排器。
    ///
    /// 重排模型默认取供应方的第一款模型——重排用哪个模型要说得清，
    /// 不能由调用方随口填一个。
    pub fn new(provider: Box<dyn ModelAdapter>) -> Self {
        let model_id = provider
            .models()
            .first()
            .map(|模型| 模型.model_id.clone())
            .unwrap_or_default();
        Self { provider, model_id }
    }

    /// 换一个重排模型。
    pub fn with_model_id(mut self, model_id: impl Into<String>) -> Self {
        let model_id = model_id.into();
        if !model_id.trim().is_empty() {
            self.model_id = model_id;
        }
        self
    }
}

impl RerankAdapter for MiniMaxRerank {
    fn provider_id(&self) -> &str {
        self.provider.provider_id()
    }

    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn rerank(
        &self,
        query: &str,
        candidates: &[String],
    ) -> Result<Vec<(usize, f64)>, ProviderError> {
        if candidates.is_empty() {
            return Ok(Vec::new());
        }

        let 参与 = candidates.len().min(候选上限);
        let 提示 = 拼提示(query, &candidates[..参与]);

        let 请求 = GenerationRequest {
            provider_id: self.provider.provider_id().to_string(),
            model_id: self.model_id.clone(),
            system_prompt: 重排系统提示.to_string(),
            user_prompt: 提示,
            context: Vec::new(),
            modality: Modality::Text,
            // 温度 0：同样的候选要得到同样的排序。
            parameters: BTreeMap::from([
                ("temperature".to_string(), "0".to_string()),
                ("max_tokens".to_string(), "2048".to_string()),
            ]),
        };

        let 回答 = self.provider.generate(&请求)?;
        解析打分(&回答.content, 参与)
    }
}

/// 给重排器的系统提示。
const 重排系统提示: &str = "\
你是检索重排器。给定一个查询和若干候选片段，判断每个候选与查询的相关程度。
只输出一个 JSON 数组，不要输出任何解释文字，也不要用 Markdown 代码块。
格式：[{\"index\": 0, \"score\": 0.95}, {\"index\": 1, \"score\": 0.10}]
score 是 0 到 1 之间的相关性，index 是候选的编号（原样给出，不要改）。
每个候选都要给一个分；实在没把握就给 0。";

/// 把查询与候选拼成给模型的提示。
fn 拼提示(query: &str, candidates: &[String]) -> String {
    let mut 提示 = String::new();
    提示.push_str("查询：");
    提示.push_str(query.trim());
    提示.push_str("\n\n候选片段：\n");
    for (下标, 候选) in candidates.iter().enumerate() {
        提示.push_str(&format!("[{下标}] {}\n", 截断(候选, 每段上限)));
    }
    提示
}

/// 截断一段文本。
fn 截断(文本: &str, 上限: usize) -> String {
    let 字符: Vec<char> = 文本.chars().collect();
    if 字符.len() <= 上限 {
        return 文本.to_string();
    }
    let mut 结果: String = 字符[..上限].iter().collect();
    结果.push('…');
    结果
}

/// 模型给的一条打分。
#[derive(Debug, serde::Deserialize)]
struct 打分项 {
    index: usize,
    score: f64,
}

/// 从模型的回答里读出打分。
///
/// 模型不总是听话：可能把 JSON 包在 Markdown 代码块里，可能在前面
/// 加一句「好的」，可能给越界的编号，也可能干脆不给 JSON。
///
/// - 抠出第一个 `[` 到最后一个 `]` 之间的内容来解析
/// - 越界或非法的条目丢掉，不让它变成别的候选
/// - 一个都读不出来就报错：让上层保留原顺序，而不是把
///   「没读懂」当成「没有相关性差异」
fn 解析打分(回答: &str, 候选数: usize) -> Result<Vec<(usize, f64)>, ProviderError> {
    let 起 = 回答.find('[');
    let 止 = 回答.rfind(']');
    let (Some(起), Some(止)) = (起, 止) else {
        return Err(ProviderError::Failed(format!(
            "重排模型没有给出可解析的 JSON：{}",
            截断(回答, 200)
        )));
    };
    if 止 < 起 {
        return Err(ProviderError::Failed("重排模型给出的是坏的 JSON".into()));
    }

    let 片段 = &回答[起..=止];
    let 解析: Vec<打分项> = serde_json::from_str(片段).map_err(|错误| {
        ProviderError::Failed(format!("重排模型的 JSON 解析失败：{错误}；原文：{片段}"))
    })?;

    let mut 打分: Vec<(usize, f64)> = 解析
        .into_iter()
        .filter(|项| 项.index < 候选数 && 项.score.is_finite())
        .map(|项| (项.index, 项.score))
        .collect();

    // 稳定排序：同分保持模型给的顺序。
    打分.sort_by(|左, 右| 右.1.partial_cmp(&左.1).unwrap_or(std::cmp::Ordering::Equal));
    Ok(打分)
}
