//! 统一运行信封的**协议层**（`docs/kernel.md` §2.12.7）。
//!
//! schema 常量、结果的形状与解析——引擎无关的部分只有这一份。
//! 各缝的**请求形状函数**留在各自的文件（aid 的 `校验请求`/`编译请求`/
//! `信封参数` 在 `channels/aid.rs`，aim 的 `体检请求`/`形象信封参数` 在
//! `creation/identity_export.rs`）：「一条缝的请求长什么样」是那条缝的
//! 契约，跟引擎的适配表一一对应，收不到一处；「结果怎么读」是共同的
//! 契约，两处各解一份，早晚解出两套语义。
//!
//! 「跑一次信封」的流程（临时目录、请求落盘、跑、读结果）也是各缝一份：
//! 错误类型与 ok 的口径本来就不同（aid 的 ok 只认退出码 0，aim 的 ok
//! 合法含码 1——体检的结论是产出不是失败），硬捏成一个函数，
//! 参数清单比函数体还长。

use std::path::PathBuf;

/// 运行信封请求的 schema（§2.12.7）。
///
/// **由引擎的 run 实现定**（aid 的 `aidkit/run.py`、aim 的
/// `aimkit/run.py`），平台按这份契约写请求；
/// 引擎升了信封的版本，平台的请求就得跟着改——严进是两边的。
pub const 信封请求版本: &str = "engine.run/1";

/// 运行信封结果的 schema。**读结果时也要对**：拿旧解析器读新结果，
/// 读出来的东西似是而非，比读不出来更坏。
pub const 信封结果版本: &str = "engine.result/1";

/// 信封声明的一件产物（`engine.result/1` 的 `artifacts` 一项）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 信封产物 {
    pub 名字: String,
    pub 路径: PathBuf,
    pub 种类: String,
}

/// 信封交回来的结果（`engine.result/1`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct 信封结果 {
    /// 契约层那四个词：`ok` / `usage` / `precondition` / `failed`。
    ///
    /// **状态与退出码是两截**：aid 把 0 映成 ok；aim 的 doctor 把
    /// 0 与 1 都映成 ok（码 1 是「缺素材、会降级」，是体检的结论
    /// 不是跑挂）——调用方按各自的口径解释码，这里只照单收。
    pub 状态: String,
    /// 能力的退出码，原样。
    pub 退出码: i32,
    /// 引擎声明、声明前验过存在的产物。
    pub 产物: Vec<信封产物>,
    /// 失败时引擎自己说的话（截短过的行）。
    pub 诊断: Vec<String>,
    /// 报告类能力（aim 的 doctor）的产出行——stdout 与 stderr 合并、
    /// 引擎侧已截短（20 行 × 200 字符）。跑活的（编译类）没有这一键，
    /// 是空表。
    pub 报告: Vec<String>,
}

/// 把结果文件的内容解成 [`信封结果`]。
///
/// **schema 也要核**：引擎升了信封的版本，平台要当场红——
/// 似是而非地读下去，产物登记就建在两套版本之间。
///
/// **report 与 artifacts 都选读**：目录里声明了不产报告的能力交回来
/// 的结果没有这一键——缺失是「这份结果没有」，不是「结果坏了」。
pub fn 解信封结果(文本: &str) -> Result<信封结果, String> {
    let 值: serde_json::Value =
        serde_json::from_str(文本).map_err(|错| format!("结果不是合法 JSON：{错}"))?;
    let 实际schema = 值.get("schema").and_then(|项| 项.as_str());
    if 实际schema != Some(信封结果版本) {
        return Err(format!(
            "结果的 schema 要是 {信封结果版本}，来了 {}",
            实际schema.unwrap_or("（没有）")
        ));
    }
    let 状态 = 值
        .get("status")
        .and_then(|项| 项.as_str())
        .ok_or("结果里没有 status")?
        .to_string();
    let 退出码 = 值
        .get("exit_code")
        .and_then(|项| 项.as_i64())
        .ok_or("结果里没有 exit_code")? as i32;
    let mut 产物 = Vec::new();
    if let Some(清单) = 值.get("artifacts").and_then(|项| 项.as_array()) {
        for 一项 in 清单 {
            let 路径 = 一项
                .get("path")
                .and_then(|项| 项.as_str())
                .ok_or("artifacts 里有一项没有 path")?;
            产物.push(信封产物 {
                名字: 一项
                    .get("name")
                    .and_then(|项| 项.as_str())
                    .unwrap_or_default()
                    .to_string(),
                路径: PathBuf::from(路径),
                种类: 一项
                    .get("kind")
                    .and_then(|项| 项.as_str())
                    .unwrap_or_default()
                    .to_string(),
            });
        }
    }
    let 诊断 = 值
        .get("diagnostics")
        .and_then(|项| 项.as_array())
        .map(|清单| {
            清单
                .iter()
                .filter_map(|项| 项.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let 报告 = 值
        .get("report")
        .and_then(|项| 项.as_array())
        .map(|清单| {
            清单
                .iter()
                .filter_map(|项| 项.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    Ok(信封结果 {
        状态,
        退出码,
        产物,
        诊断,
        报告,
    })
}
