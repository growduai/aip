//! 供应方选择：文本模态用真供应方还是本地 mock。
//!
//! 依据 `docs/kernel.md` §8.1：**组合根决定用哪个供应方**。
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
use vp_provider::minimax::{协议形状, MiniMaxProvider, MINIMAX_DEFAULT_MODEL_ID};
use vp_provider::openai::{OpenAiProvider, LOCAL_PROVIDER_ID};
use vp_provider::rerank::{MiniMaxRerank, RerankAdapter};
use vp_provider::MockProvider;
use vp_storage::repository::OwnedSettingsRepository;

use crate::credentials::凭据;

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

/// 协议形状环境变量。
///
/// 猜错形状会 404，所以留一个显式的开关。
pub const 形状变量: &str = "MINIMAX_API_SHAPE";

/// 重排开关环境变量。
///
/// 重排要调模型，每次检索多一次调用——默认不开。
pub const 重排开关变量: &str = "MINIMAX_RERANK";

/// 重排模型环境变量。
///
/// 设了就等于开了重排，并且用这个模型重排。
pub const 重排模型变量: &str = "MINIMAX_RERANK_MODEL";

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

/// 选文本供应方（读当前环境与凭据文件）。
pub fn 选文本供应方(settings: &OwnedSettingsRepository) -> Box<dyn ModelAdapter> {
    选文本供应方从(settings, &环境取值::读当前(), &凭据::default())
}

/// 供应方的三样东西：端点、密钥、模型。
#[derive(Debug, Clone, PartialEq)]
pub struct 供应方参数 {
    /// 端点基址。
    pub 端点: String,
    /// 密钥。
    pub 密钥: String,
    /// 模型标识。
    pub 模型: String,
}

/// 解析供应方参数。
///
/// 优先级（每一项独立判断）：设置里的供应方配置 → 环境变量 → 凭据文件。
/// 活体验证工具与应用共用这一条路，免得两边解析法不一样。
pub fn 解析供应方参数(
    配置: Option<&vp_domain::settings::ProviderConfig>,
    环境: &环境取值,
    凭据: &凭据,
) -> Option<供应方参数> {
    let 端点 = 配置
        .and_then(|配置| 配置.endpoint.clone())
        .or_else(|| 环境.读(端点变量).map(|值| 值.to_string()))
        .or_else(|| 凭据.minimax.base_url.clone())
        .filter(|值| !值.trim().is_empty())?;

    // 密钥：配置里写了引用就以引用为准，解析不出来就退回本地——
    // 不能拿别的变量的密钥凑数，那只会得到一串看不懂的 401。
    // 配置没写引用（或压根没配置）才看环境变量与凭据文件。
    let 密钥 = match 配置.and_then(|配置| 配置.api_key_ref.as_deref()) {
        Some(引用) => 解析密钥(引用, 环境),
        None => 环境
            .读(密钥变量)
            .map(|值| 值.to_string())
            .or_else(|| 凭据.minimax.api_key.clone()),
    }
    .filter(|值| !值.trim().is_empty())?;

    let 模型 = 环境
        .读(模型变量)
        .map(|值| 值.to_string())
        .or_else(|| 凭据.minimax.model.clone())
        .unwrap_or_else(|| MINIMAX_DEFAULT_MODEL_ID.to_string());

    Some(供应方参数 { 端点, 密钥, 模型 })
}

/// 本地供应方的参数：地址与模型。
#[derive(Debug, Clone, PartialEq)]
pub struct 本地供应方参数 {
    /// 端点基址。
    pub 端点: String,
    /// 模型标识。
    pub 模型: String,
}

/// 解析本地供应方参数。
///
/// **本机推理服务默认没有密钥**：所以这里只问地址与模型，
/// 不问密钥——「拿不到密钥就退回 mock」这条对本地供应方不成立。
///
/// **没选模型就不启用**：拿一个猜的模型名去调，只会得到一句
/// 看不懂的「没这个模型」，不如不启用。
pub fn 解析本地供应方参数(settings: &OwnedSettingsRepository) -> Option<本地供应方参数> {
    let 配置 = settings.load_provider(LOCAL_PROVIDER_ID).ok().flatten()?;
    if !配置.enabled {
        return None;
    }
    let 端点 = 配置.endpoint.clone().filter(|值| !值.trim().is_empty())?;
    let 模型 = 选本地模型(settings)?;
    Some(本地供应方参数 { 端点, 模型 })
}

/// 本地供应方用哪个模型：模型档案里最近动过的那个。
///
/// **取最近更新的那份**：界面上「用它」是逐个模型给的，
/// 用户后选的要压过先选的——按标识排序取第一个会拿到先选的那个
/// （仓储是按 `model_id` 排序给的）。
fn 选本地模型(settings: &OwnedSettingsRepository) -> Option<String> {
    let 档案列表 = settings.list_model_profiles(Some(LOCAL_PROVIDER_ID)).ok()?;
    档案列表
        .into_iter()
        .filter(|档案| !档案.model_id.trim().is_empty())
        .max_by_key(|档案| 档案.updated_at)
        .map(|档案| 档案.model_id)
}

/// 选文本供应方（取值口显式给出）。
///
/// **本地供应方优先**：本机推理服务默认没有密钥，
/// 「拿不到端点或密钥就退回 mock」这条对它不成立。
/// 本地供应方启用、也选了模型，就用它。
///
/// 拿不到端点或密钥就退回本地 mock：宁可本机跑，不要拿一个猜的
/// 密钥去调远程——那只会得到一串看不懂的 401。
pub fn 选文本供应方从(
    settings: &OwnedSettingsRepository,
    环境: &环境取值,
    凭据: &凭据,
) -> Box<dyn ModelAdapter> {
    if let Some(本地) = 解析本地供应方参数(settings) {
        // 地址非空才走到这里，所以建供应方不会失败。
        // **建成了就不退回 mock**：端点通不通是请求时候的事，
        // 到时候如实报错，不静默换一个供应方。
        if let Ok(供应方) = OpenAiProvider::new(本地.端点, 本地.模型) {
            return Box::new(供应方);
        }
    }

    let 配置 = settings
        .load_provider(MINIMAX_PROVIDER_ID)
        .ok()
        .flatten()
        .filter(|配置| 配置.enabled);

    let Some(参数) = 解析供应方参数(配置.as_ref(), 环境, 凭据) else {
        return Box::new(MockProvider::new());
    };

    // 模型档案优先：那是用户在设置页里挑过的。
    let 模型 = 选模型(settings, 环境, 凭据);

    let 形状 = 选形状(&参数.端点, 环境);
    match MiniMaxProvider::with_shape(参数.端点, 参数.密钥, 模型, 形状) {
        Ok(供应方) => Box::new(供应方),
        // 端点不合法之类的情况：退回本地，别让应用起不来。
        Err(_) => Box::new(MockProvider::new()),
    }
}

/// 按参数建一个供应方。
///
/// 应用与活体验证工具都走这里，免得两边建法不一样。
pub fn 建供应方(参数: &供应方参数, 环境: &环境取值) -> Box<dyn ModelAdapter> {
    let 形状 = 选形状(&参数.端点, 环境);
    match MiniMaxProvider::with_shape(
        参数.端点.clone(),
        参数.密钥.clone(),
        参数.模型.clone(),
        形状,
    ) {
        Ok(供应方) => Box::new(供应方),
        // 端点不合法之类的情况：退回本地，别让应用起不来。
        Err(_) => Box::new(MockProvider::new()),
    }
}

/// 选协议形状。
///
/// 公开平台（`api.minimax.*`）讲 OpenAI 形状，agent 网关讲 Anthropic 形状。
/// 端点能看出来就按端点来；看不出来（自定义端点）就用环境变量指定。
pub fn 选形状(端点: &str, 环境: &环境取值) -> 协议形状 {
    match 环境.读(形状变量).map(|值| 值.trim()) {
        Some("openai") => return 协议形状::OpenAi,
        Some("anthropic") => return 协议形状::Anthropic,
        _ => {}
    }
    if 端点.contains("api.minimax") {
        协议形状::OpenAi
    } else {
        协议形状::Anthropic
    }
}

/// 选嵌入模型。
///
/// MiniMax 的**嵌入端点与对话端点不是一回事**：对话走 agent 网关的
/// Anthropic 形状，嵌入走开放平台的 `/v1/embeddings`——网关没有
/// 嵌入路由。配了嵌入端点就用真的，没配就用本机确定性向量。
pub fn 选嵌入模型(环境: &环境取值, 凭据: &凭据) -> Box<dyn EmbeddingAdapter> {
    let 端点 = 选嵌入端点(环境, 凭据);
    // 密钥与对话那面同源：环境变量 → 凭据文件。
    // 忘了从凭据文件取，配置了嵌入端点也会悄悄退回本地向量——
    // 看着「能用」，其实语义检索根本没生效。
    let 密钥 = 环境
        .读(密钥变量)
        .map(|值| 值.to_string())
        .or_else(|| 凭据.minimax.api_key.clone())
        .filter(|值| !值.trim().is_empty());

    if let (Some(端点), Some(密钥)) = (端点, 密钥) {
        let 模型 = 环境
            .读(嵌入模型变量)
            .map(|值| 值.to_string())
            .or_else(|| 凭据.minimax.embedding.model.clone())
            .unwrap_or_else(|| "embo-01".to_string());
        if let Ok(嵌入) = MiniMaxEmbedding::new(端点, 密钥, 模型) {
            return Box::new(嵌入);
        }
    }

    Box::new(LocalEmbedding::new())
}

/// 选重排器。
///
/// **重排要调模型**，每次检索多一次调用：默认不开。
/// 设了 `MINIMAX_RERANK=1` 就用文本模型重排；设了
/// `MINIMAX_RERANK_MODEL` 就用那个模型重排（同时也等于开了）。
///
/// 拿不到端点或密钥就不重排：宁可少排一次，也不要拿猜的密钥去调远程。
///
/// **为什么用对话模型重排**：MiniMax 开放平台没有重排端点
/// （只有对话、视频、图像、语音、音乐与文件管理），拿对话模型
/// 当重排器是眼下唯一能接上真实供应方的路子。
pub fn 选重排器(
    settings: &OwnedSettingsRepository,
    环境: &环境取值,
    凭据: &凭据,
) -> Option<Box<dyn RerankAdapter>> {
    let 指定模型 = 环境
        .读(重排模型变量)
        .map(|值| 值.trim().to_string())
        .filter(|值| !值.is_empty());
    let 开关 = 环境
        .读(重排开关变量)
        .map(|值| {
            matches!(
                值.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "on" | "yes"
            )
        })
        .unwrap_or(false);
    // 没开就别建：重排不是检索的必要条件。
    if 指定模型.is_none() && !开关 {
        return None;
    }

    let 配置 = settings
        .load_provider(MINIMAX_PROVIDER_ID)
        .ok()
        .flatten()
        .filter(|配置| 配置.enabled);
    let 参数 = 解析供应方参数(配置.as_ref(), 环境, 凭据)?;

    let 重排模型 = 指定模型.unwrap_or_else(|| 选模型(settings, 环境, 凭据));
    选重排器从(&参数, 环境, &重排模型)
}

/// 选重排器（供应方参数已经解析好的那一面）。
///
/// 实况验证工具走这里：它已经有端点与密钥了，不用再解析一遍。
pub fn 选重排器从(
    参数: &供应方参数,
    环境: &环境取值,
    重排模型: &str,
) -> Option<Box<dyn RerankAdapter>> {
    let 形状 = 选形状(&参数.端点, 环境);
    let 供应方 = MiniMaxProvider::with_shape(
        参数.端点.clone(),
        参数.密钥.clone(),
        重排模型.to_string(),
        形状,
    )
    .ok()?;
    Some(Box::new(MiniMaxRerank::new(Box::new(供应方))))
}

/// 选嵌入端点。
///
/// 公开平台的嵌入端点是 `{基址}/embeddings`，可以直接派生。
/// **agent 网关没有嵌入路由**，所以网关不派生——派生出来的只会 503。
pub fn 选嵌入端点(环境: &环境取值, 凭据: &凭据) -> Option<String> {
    if let Some(端点) = 环境
        .读(嵌入端点变量)
        .map(|值| 值.to_string())
        .filter(|值| !值.trim().is_empty())
    {
        return Some(端点);
    }
    if let Some(端点) = 凭据.minimax.embedding.base_url.clone() {
        if !端点.trim().is_empty() {
            return Some(端点);
        }
    }
    let 基址 = 环境.读(端点变量)?;
    if 基址.contains("api.minimax") {
        Some(format!("{}/embeddings", 基址.trim_end_matches('/')))
    } else {
        None
    }
}

/// 选模型标识。
///
/// 优先用这个供应方的模型档案——那是用户在设置页里挑过的；
/// 没有档案就用环境变量；再没有就用默认模型。
fn 选模型(settings: &OwnedSettingsRepository, 环境: &环境取值, 凭据: &凭据) -> String {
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
        .map(|值| 值.to_string())
        .or_else(|| 凭据.minimax.model.clone())
        .unwrap_or_else(|| MINIMAX_DEFAULT_MODEL_ID.to_string())
}

/// 解析密钥引用。
///
/// - `env:VAR` → 读环境变量 VAR
/// - `keychain:服务[:账号]` → 读系统钥匙串
///
/// 认不出来就返回 `None`——宁可退回本地 mock，也不要拿一个猜的密钥去
/// 调远程，那只会得到一串看不懂的 401。
pub fn 解析密钥(引用: &str, 环境: &环境取值) -> Option<String> {
    let 引用 = 引用.trim();
    if let Some(变量) = 引用.strip_prefix("env:") {
        return 环境
            .读(变量)
            .map(|值| 值.to_string())
            .filter(|值| !值.trim().is_empty());
    }
    钥匙串密钥(引用)
}

/// 从系统钥匙串读密钥。
///
/// macOS 用系统自带的 `security` 命令行，不引依赖；其他平台
/// 没有对应实现 → 返回 `None`。
///
/// 参照 `docs/v-people-single-machine-architecture-v1.2.md` §11：API Key 用
/// 系统钥匙串这样的安全凭据设施，不落在普通文件里。
#[cfg(target_os = "macos")]
fn 钥匙串密钥(引用: &str) -> Option<String> {
    let 剩余 = 引用.trim().strip_prefix("keychain:")?;
    let (服务, 账号) = match 剩余.split_once(':') {
        Some((服务, 账号)) => (服务, 账号),
        None => (剩余, "v-people"),
    };
    if 服务.trim().is_empty() {
        return None;
    }

    let 输出 = std::process::Command::new("security")
        .args([
            "find-generic-password",
            "-s",
            服务,
            "-a",
            账号,
            "-w",
        ])
        .output()
        .ok()?;

    if !输出.status.success() {
        return None;
    }
    let 文本 = String::from_utf8(输出.stdout).ok()?;
    let 文本 = 文本.trim().to_string();
    (!文本.is_empty()).then_some(文本)
}

#[cfg(not(target_os = "macos"))]
fn 钥匙串密钥(_引用: &str) -> Option<String> {
    None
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
