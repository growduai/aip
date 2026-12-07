//! 嵌入适配器：把文本变成向量。
//!
//! 依据 `docs/kernel.md` §2.3.3 与 §7.4：检索要用向量，产物要能说清
//! 「用了哪个模型」。嵌入模型与生成模型是**两回事**：这里只管把
//! 文本变成向量，不生成内容。
//!
//! 两个实现：
//!
//! - [`MiniMaxEmbedding`]：MiniMax 开放平台的 `embo-01`（远程）
//! - [`LocalEmbedding`]：本机确定性词袋向量（离线兜底，**不是语义向量**）

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::adapter::ProviderError;

/// 嵌入的用途。
///
/// MiniMax 的嵌入接口要区分「入库」与「查询」：同一段文字，
/// 当作文档存进向量库与当作检索词去查，向量是不一样的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum 嵌入用途 {
    /// 入库：给文档切片算向量。
    入库,
    /// 查询：给检索词算向量。
    查询,
}

impl 嵌入用途 {
    /// 接口上的取值。
    pub fn as_str(&self) -> &'static str {
        match self {
            嵌入用途::入库 => "db",
            嵌入用途::查询 => "query",
        }
    }
}

/// 嵌入适配器。
pub trait EmbeddingAdapter: Send + Sync + fmt::Debug {
    /// 供应方标识。
    fn provider_id(&self) -> &str;

    /// 模型标识。
    fn model_id(&self) -> &str;

    /// 把一批文本变成向量。
    ///
    /// 返回的向量个数与传入的文本个数一一对应，顺序不变。
    fn embed(
        &self,
        texts: &[String],
        用途: 嵌入用途,
    ) -> Result<Vec<Vec<f32>>, ProviderError>;
}

/// MiniMax 嵌入适配器。
///
/// 走开放平台的 `POST {endpoint}`，请求体是
/// `{"model": ..., "texts": [...], "type": "db"|"query"}`，
/// 响应是 `{"vectors": [[...], ...]}`。
///
/// **MiniMax 的形状跟 OpenAI 不一样**：参数叫 `texts` 不叫 `input`，
/// 响应字段叫 `vectors` 不叫 `data[].embedding`。照 OpenAI 的形状发
/// 会被拒（缺 `texts` 与 `type`）。
///
/// 还有一个坑：**出错也返回 HTTP 200**，真正的错误在响应体的
/// `base_resp.status_code` 里（1004 是鉴权失败，2013 是参数不对）。
/// 只看 HTTP 状态码会把失败当成功。
pub struct MiniMaxEmbedding {
    agent: ureq::Agent,
    endpoint: String,
    api_key: String,
    model_id: String,
    group_id: Option<String>,
}

impl fmt::Debug for MiniMaxEmbedding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MiniMaxEmbedding")
            .field("endpoint", &self.endpoint)
            .field("model_id", &self.model_id)
            .field("group_id", &self.group_id)
            .field("api_key", &"<隐藏>")
            .finish()
    }
}

impl MiniMaxEmbedding {
    /// 建一个嵌入适配器。
    ///
    /// 端点与密钥由调用方给：适配器不读环境变量，也不读钥匙串
    /// （`docs/kernel.md` §8.1）。
    pub fn new(
        endpoint: impl Into<String>,
        api_key: impl Into<String>,
        model_id: impl Into<String>,
    ) -> Result<Self, ProviderError> {
        let endpoint = endpoint.into().trim_end_matches('/').to_string();
        if endpoint.is_empty() {
            return Err(ProviderError::InvalidRequest("缺少嵌入端点地址".into()));
        }
        let api_key = api_key.into();
        if api_key.trim().is_empty() {
            return Err(ProviderError::InvalidRequest("缺少密钥".into()));
        }

        let agent = ureq::Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(120)))
                .http_status_as_error(false)
                .build(),
        );

        Ok(Self {
            agent,
            endpoint,
            api_key,
            model_id: model_id.into(),
            group_id: None,
        })
    }

    /// 带上 GroupId。
    ///
    /// 开放平台的部分账号要带这个参数，它是账号标识，不是密钥。
    pub fn with_group_id(mut self, group_id: impl Into<String>) -> Self {
        let group_id = group_id.into();
        if !group_id.trim().is_empty() {
            self.group_id = Some(group_id);
        }
        self
    }

    /// 发一次请求。
    fn 调用(&self, texts: &[String], 用途: 嵌入用途) -> Result<Vec<Vec<f32>>, ProviderError> {
        let 体 = 请求体 {
            model: self.model_id.clone(),
            texts: texts.to_vec(),
            r#type: 用途.as_str().to_string(),
        };

        let mut 请求 = self
            .agent
            .post(&self.endpoint)
            .header("content-type", "application/json")
            .header("authorization", format!("Bearer {}", self.api_key));
        if let Some(group_id) = &self.group_id {
            请求 = 请求.query("GroupId", group_id);
        }

        let 响应 = 请求
            .send_json(&体)
            .map_err(|错误| ProviderError::Failed(错误.to_string()))?;

        let 状态 = 响应.status().as_u16();
        let 正文 = 响应
            .into_body()
            .read_to_string()
            .map_err(|错误| ProviderError::Failed(错误.to_string()))?;

        if !(200..300).contains(&状态) {
            return Err(ProviderError::Failed(format!(
                "供应方返回 HTTP {状态}：{正文}"
            )));
        }

        let 解析: 响应体 = serde_json::from_str(&正文)
            .map_err(|错误| ProviderError::Failed(format!("响应解析失败：{错误}；原文：{正文}")))?;

        // HTTP 200 不代表成功：错误在 base_resp 里。
        if 解析.base_resp.status_code != 0 {
            return Err(ProviderError::Failed(format!(
                "供应方报错（{}）：{}",
                解析.base_resp.status_code, 解析.base_resp.status_msg
            )));
        }

        let 向量 = 解析
            .vectors
            .ok_or_else(|| ProviderError::Failed("供应方没有返回向量".into()))?;
        if 向量.len() != texts.len() {
            return Err(ProviderError::Failed(format!(
                "返回的向量个数（{}）与文本个数（{}）对不上",
                向量.len(),
                texts.len()
            )));
        }

        Ok(向量)    }
}

impl EmbeddingAdapter for MiniMaxEmbedding {
    fn provider_id(&self) -> &str {
        "minimax"
    }

    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn embed(
        &self,
        texts: &[String],
        用途: 嵌入用途,
    ) -> Result<Vec<Vec<f32>>, ProviderError> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        self.调用(texts, 用途)
    }
}

/// 请求体。
#[derive(Debug, Serialize)]
struct 请求体 {
    model: String,
    texts: Vec<String>,
    r#type: String,
}

/// 响应体。
#[derive(Debug, Default, Deserialize)]
struct 响应体 {
    /// 向量。
    ///
    /// **平台报错时这个字段是 `null`**，不是空数组。所以它得能空——
    /// 否则解析先失败，「余额不足」就被盖成「响应解析失败」。
    #[serde(default)]
    vectors: Option<Vec<Vec<f32>>>,
    #[serde(default)]
    base_resp: 基础响应,
}

/// `base_resp`：MiniMax 把业务错误放在这里，HTTP 状态码照样是 200。
#[derive(Debug, Default, Deserialize)]
struct 基础响应 {
    #[serde(default)]
    status_code: i64,
    #[serde(default)]
    status_msg: String,
}

/// 本机确定性嵌入：词袋 + L2 归一化。
///
/// **这不是语义向量。** 它按词元哈希到固定维度的桶里，能分出
/// 「用词不同但重叠高」与「完全不相干」，但分不出「同义不同词」。
/// 语义向量要靠真实嵌入模型（`MiniMaxEmbedding` 的 `embo-01`）。
///
/// 它的用处是**让向量链路在没有远程凭据时也能跑通**：存储、索引、
/// 召回与混合排序都是同一套代码，换上远程嵌入只是换一个适配器。
///
/// 确定性：同样的文本永远得到同样的向量——不掺随机数，
/// 不掺时间，索引与查询才能对上。
#[derive(Debug, Clone)]
pub struct LocalEmbedding {
    model_id: String,
    dimensions: usize,
}

impl LocalEmbedding {
    /// 默认维度。
    pub const 默认维度: usize = 256;

    /// 建一个本机嵌入。
    pub fn new() -> Self {
        Self {
            model_id: "local-bag".to_string(),
            dimensions: Self::默认维度,
        }
    }

    /// 换一个维度。
    ///
    /// 换维度等于换了一套向量：老向量不能和新向量混用。
    pub fn with_dimensions(mut self, dimensions: usize) -> Self {
        if dimensions > 0 {
            self.dimensions = dimensions;
        }
        self
    }
}

impl Default for LocalEmbedding {
    fn default() -> Self {
        Self::new()
    }
}

impl EmbeddingAdapter for LocalEmbedding {
    fn provider_id(&self) -> &str {
        "local"
    }

    fn model_id(&self) -> &str {
        &self.model_id
    }

    fn embed(
        &self,
        texts: &[String],
        _用途: 嵌入用途,
    ) -> Result<Vec<Vec<f32>>, ProviderError> {
        Ok(texts.iter().map(|文本| self.向量(文本)).collect())
    }
}

impl LocalEmbedding {
    /// 算一段文本的向量。
    fn 向量(&self, 文本: &str) -> Vec<f32> {
        let mut 桶: BTreeMap<usize, f32> = BTreeMap::new();
        for 词元 in 词元(文本) {
            let 位置 = 哈希(&词元) % self.dimensions;
            *桶.entry(位置).or_insert(0.0) += 1.0;
        }

        let mut 向量 = vec![0.0f32; self.dimensions];
        let mut 长度平方 = 0.0f32;
        for (位置, 次数) in 桶 {
            // 次线性缩放：同一个词出现十次，不该有十倍的分量。
            let 分量 = 1.0 + 次数.ln();
            向量[位置] = 分量;
            长度平方 += 分量 * 分量;
        }
        let 长度 = 长度平方.sqrt();
        if 长度 > 0.0 {
            for 分量 in 向量.iter_mut() {
                *分量 /= 长度;
            }
        }
        向量
    }
}

/// 切出词元。
///
/// 中文按字与相邻二字组切，英文与数字按空白切的小写词。
/// 二字组让「解码」「逻辑解码」这种同义不同形的说法有一点重合。
///
/// 重排那一路也用这个切法：两路对「词」的理解要一致。
pub(crate) fn 词元(文本: &str) -> Vec<String> {
    let mut 结果 = Vec::new();
    let 字: Vec<char> = 文本.chars().filter(|c| !c.is_whitespace()).collect();

    for 字符 in &字 {
        if 字符.is_ascii_alphanumeric() {
            continue;
        }
        结果.push(字符.to_string());
    }
    for 窗口 in 字.windows(2) {
        let 片段: String = 窗口.iter().collect();
        if 片段.chars().all(|c| !c.is_ascii_alphanumeric()) {
            结果.push(片段);
        }
    }

    for 词 in 文本.split_whitespace() {
        let 词 = 词.trim_matches(|c: char| !c.is_alphanumeric());
        if 词.len() >= 2 && 词.chars().all(|c| c.is_ascii_alphanumeric()) {
            结果.push(词.to_lowercase());
        }
    }

    结果
}

/// 稳定的字符串哈希。
///
/// 不用 `DefaultHasher`：它的实现不保证跨版本稳定，
/// 而向量要跨版本可比——索引存下来的向量，查询时还得能用。
fn 哈希(词元: &str) -> usize {
    let mut 哈希值: u64 = 0xcbf2_9ce4_8422_2325;
    for 字节 in 词元.as_bytes() {
        哈希值 ^= *字节 as u64;
        哈希值 = 哈希值.wrapping_mul(0x0000_0100_0000_01b3);
    }
    哈希值 as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 同样的文本得到同样的向量() {
        let 嵌入 = LocalEmbedding::new();
        let 文本 = "逻辑解码把字节流还原成源程序".to_string();

        let 第一次 = 嵌入.embed(std::slice::from_ref(&文本), 嵌入用途::入库).unwrap();
        let 第二次 = 嵌入.embed(&[文本], 嵌入用途::入库).unwrap();

        assert_eq!(第一次, 第二次, "向量必须确定，否则索引与查询对不上");
    }

    #[test]
    fn 向量是归一化的() {
        let 嵌入 = LocalEmbedding::new();
        let 向量 = 嵌入
            .embed(&["逻辑解码".to_string()], 嵌入用途::入库)
            .unwrap()
            .remove(0);

        let 长度: f32 = 向量.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((长度 - 1.0).abs() < 1e-5, "向量要归一化，长度是 {长度}");
    }

    #[test]
    fn 词重叠越多余弦越近() {
        let 嵌入 = LocalEmbedding::new();
        let 文 = |t: &str| 嵌入.embed(&[t.to_string()], 嵌入用途::查询).unwrap().remove(0);
        let 余弦 = |a: &Vec<f32>, b: &Vec<f32>| -> f32 {
            a.iter().zip(b).map(|(x, y)| x * y).sum()
        };

        let 查询 = 文("逻辑解码怎么用");
        let 近 = 文("逻辑解码的执行入口");
        let 远 = 文("今天天气不错适合散步");

        assert!(
            余弦(&查询, &近) > 余弦(&查询, &远),
            "重叠多的要更近：近 {} 远 {}",
            余弦(&查询, &近),
            余弦(&查询, &远)
        );
    }

    #[test]
    fn 空文本得到零向量() {
        let 嵌入 = LocalEmbedding::new();
        let 向量 = 嵌入
            .embed(&["".to_string()], 嵌入用途::入库)
            .unwrap()
            .remove(0);

        assert!(向量.iter().all(|x| *x == 0.0), "空文本不该有分量");
    }

    #[test]
    fn 用途决定接口参数() {
        assert_eq!(嵌入用途::入库.as_str(), "db");
        assert_eq!(嵌入用途::查询.as_str(), "query");
    }
}
