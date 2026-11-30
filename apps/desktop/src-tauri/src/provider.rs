//! 供应方选择：文本模态用真供应方还是本地 mock。
//!
//! 依据 `kernel.md` §8.1：**组合根决定用哪个供应方**。
//!
//! **密钥只从环境变量读。** 设置里的 `api_key_ref` 存的是引用
//! （`env:VAR`），不是密钥本身——明文密钥进 `config` 会被校验挡下
//! （`vp_domain::settings` 的 `SuspectedPlaintextSecret`）。
//!
//! 选择的顺序：
//!
//! 1. 设置里配了 `minimax` 供应方 → 按配置的端点与密钥引用来
//! 2. 没配，但环境变量里有 `MINIMAX_API_KEY` → 也用真的
//! 3. 都没有 → 本地 mock（不联网也能跑）
//!
//! 环境取值是**快照**：读一次就定下来，测试也能自己造一份，
//! 不用去改进程环境（并行测试会串味）。

use std::collections::BTreeMap;

use vp_domain::ports::SettingsRepository;
use vp_provider::adapter::ModelAdapter;
use vp_provider::embedding::{EmbeddingAdapter, LocalEmbedding, MiniMaxEmbedding};
use vp_provider::minimax::{MiniMaxProvider, MINIMAX_DEFAULT_MODEL_ID};
use vp_provider::MockProvider;
use vp_storage::repository::OwnedSettingsRepository;

/// MiniMax 的供应方标识。
pub const MINIMAX_PROVIDER_ID: &str = "minimax";

/// 端点环境变量。
pub const 端点变量: &str = "MINIMAX_BASE_URL";

/// 密钥环境变量。
pub const 密钥变量: &str = "MINIMAX_API_KEY";

/// 模型环境变量。
pub const 模型变量: &str = "MINIMAX_MODEL";

/// 嵌入端点环境变量。
pub const 嵌入端点变量: &str = "MINIMAX_EMBEDDING_BASE_URL";

/// 嵌入模型环境变量。
pub const 嵌入模型变量: &str = "MINIMAX_EMBEDDING_MODEL";

/// 环境取值快照。
#[derive(Debug, Clone, Default)]
pub struct 环境取值 {
    变量: BTreeMap<String, String>,
}

impl 环境取值 {
    /// 拍一张当前环境的快照。
    pub fn 读当前() -> Self {
        Self {
            变量: std::env::vars().collect(),
        }
    }

    /// 读一个变量。
    pub fn 读(&self, 键: &str) -> Option<&str> {
        self.变量.get(键).map(|值| 值.as_str())
    }

    /// 设一个变量（测试与手工排查用）。
    pub fn 设(&mut self, 键: &str, 值: &str) {
        self.变量.insert(键.to_string(), 值.to_string());
    }
}

/// 选文本供应方（读当前环境）。
pub fn 选文本供应方(settings: &OwnedSettingsRepository) -> Box<dyn ModelAdapter> {
    选文本供应方从(settings, &环境取值::读当前())
}

/// 选文本供应方（取值口显式给出）。
///
/// 拿不到端点或密钥就退回本地 mock：宁可本机跑，不要拿一个猜的
/// 密钥去调远程——那只会得到一串看不懂的 401。
pub fn 选文本供应方从(
    settings: &OwnedSettingsRepository,
    环境: &环境取值,
) -> Box<dyn ModelAdapter> {
    let 配置 = settings
        .load_provider(MINIMAX_PROVIDER_ID)
        .ok()
        .flatten()
        .filter(|配置| 配置.enabled);

    let 端点 = 配置
        .as_ref()
        .and_then(|配置| 配置.endpoint.clone())
        .or_else(|| 环境.读(端点变量).map(|值| 值.to_string()))
        .filter(|值| !值.trim().is_empty());

    // 密钥：配置里写了引用就以引用为准，解析不出来就退回本地——
    // 不能拿别的变量的密钥凑数，那只会得到一串看不懂的 401。
    // 配置没写引用（或压根没配置）才看环境变量。
    let 密钥 = match 配置.as_ref().and_then(|配置| 配置.api_key_ref.as_deref()) {
        Some(引用) => 解析密钥(引用, 环境),
        None => 环境.读(密钥变量).map(|值| 值.to_string()),
    }
    .filter(|值| !值.trim().is_empty());

    let (Some(端点), Some(密钥)) = (端点, 密钥) else {
        return Box::new(MockProvider::new());
    };

    let 模型 = 选模型(settings, 环境);

    match MiniMaxProvider::new(端点, 密钥, 模型) {
        Ok(供应方) => Box::new(供应方),
        // 端点不合法之类的情况：退回本地，别让应用起不来。
        Err(_) => Box::new(MockProvider::new()),
    }
}

/// 选嵌入模型。
///
/// MiniMax 的**嵌入端点与对话端点不是一回事**：对话走 agent 网关的
/// Anthropic 形状，嵌入走开放平台的 `/v1/embeddings`——网关没有
/// 嵌入路由。配了嵌入端点就用真的，没配就用本机确定性向量。
pub fn 选嵌入模型(环境: &环境取值) -> Box<dyn EmbeddingAdapter> {
    let 端点 = 环境
        .读(嵌入端点变量)
        .map(|值| 值.to_string())
        .filter(|值| !值.trim().is_empty());
    let 密钥 = 环境
        .读(密钥变量)
        .map(|值| 值.to_string())
        .filter(|值| !值.trim().is_empty());

    if let (Some(端点), Some(密钥)) = (端点, 密钥) {
        let 模型 = 环境.读(嵌入模型变量).unwrap_or("embo-01");
        if let Ok(嵌入) = MiniMaxEmbedding::new(端点, 密钥, 模型) {
            return Box::new(嵌入);
        }
    }

    Box::new(LocalEmbedding::new())
}

/// 选模型标识。
///
/// 优先用这个供应方的模型档案——那是用户在设置页里挑过的；
/// 没有档案就用环境变量；再没有就用默认模型。
fn 选模型(settings: &OwnedSettingsRepository, 环境: &环境取值) -> String {
    if let Ok(档案列表) = settings.list_model_profiles(Some(MINIMAX_PROVIDER_ID)) {
        if let Some(档案) = 档案列表.into_iter().next() {
            if !档案.model_id.trim().is_empty() {
                return 档案.model_id;
            }
        }
    }
    环境
        .读(模型变量)
        .filter(|值| !值.trim().is_empty())
        .unwrap_or(MINIMAX_DEFAULT_MODEL_ID)
        .to_string()
}

/// 解析密钥引用。
///
/// `env:VAR` → 读环境变量 VAR。其余形式（钥匙串等）目前没有实现，
/// 返回 `None`——宁可退回本地 mock，也不要拿一个猜的密钥去调远程。
fn 解析密钥(引用: &str, 环境: &环境取值) -> Option<String> {
    let 变量 = 引用.trim().strip_prefix("env:")?;
    环境
        .读(变量)
        .map(|值| 值.to_string())
        .filter(|值| !值.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 环境变量形式的引用能解析出来() {
        let mut 环境 = 环境取值::default();
        环境.设("VP_TEST_KEY", "sk-测试");

        assert_eq!(
            解析密钥("env:VP_TEST_KEY", &环境).as_deref(),
            Some("sk-测试"),
            "env: 形式要从环境取值里取"
        );
    }

    #[test]
    fn 钥匙串形式的引用不乱猜() {
        let 环境 = 环境取值::default();

        assert_eq!(
            解析密钥("keychain:minimax", &环境),
            None,
            "钥匙串还没实现，不能拿猜的密钥去调远程"
        );
        assert_eq!(解析密钥("明文密钥", &环境), None, "不是 env: 形式的一律不认");
    }

    #[test]
    fn 环境变量没设时解析不出来() {
        assert_eq!(解析密钥("env:VP_TEST_不存在", &环境取值::default()), None);
    }
}
