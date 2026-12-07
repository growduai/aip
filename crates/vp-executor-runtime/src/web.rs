//! 浏览网页通道。
//!
//! 依据 `docs/kernel.md` §2.9.1：执行通道的第一批是「浏览网页」。
//!
//! **它不改变外面的世界**——只是把东西取回来，所以不触发人工确认闸。
//! 但它**走出这个进程**，所以动作是 `execute` 而不是 `read`。
//! 权限在注册表里登记（`tools` 表），与普通工具同一处。

use std::time::Duration;

use ureq::Agent;

use crate::channel::{执行通道, 通道错误};

/// 浏览网页通道的工具名。
///
/// **名字只有一处**：定义在 `vp_domain::skill::tool`（注册表与内置目录
/// 都从那儿取），这里只是把它带出来。
pub use vp_domain::skill::tool::浏览网页工具名;

/// 网页抓取配置。
#[derive(Debug, Clone)]
pub struct 网页抓取配置 {
    /// 整体时限。
    pub 时限: Duration,
    /// 最多读多少正文。超了截断——整页塞进上下文会把它撑爆。
    pub 最大正文字数: usize,
    /// 最多跟几跳重定向。
    pub 最大重定向: u32,
}

impl Default for 网页抓取配置 {
    fn default() -> Self {
        Self {
            时限: Duration::from_secs(20),
            最大正文字数: 8000,
            最大重定向: 5,
        }
    }
}

/// 浏览网页通道。
///
/// 抓一个网址，取出正文。**只读**：不提交表单、不点按钮、不带凭据。
pub struct 浏览网页通道 {
    配置: 网页抓取配置,
}

impl 浏览网页通道 {
    /// 用默认配置建一个通道。
    pub fn new() -> Self {
        Self::with_config(网页抓取配置::default())
    }

    /// 指定配置建一个通道。
    pub fn with_config(配置: 网页抓取配置) -> Self {
        Self { 配置 }
    }
}

impl Default for 浏览网页通道 {
    fn default() -> Self {
        Self::new()
    }
}

impl 执行通道 for 浏览网页通道 {
    fn 名称(&self) -> &str {
        浏览网页工具名
    }

    fn 权限(&self) -> &[&str] {
        // **执行不是读**：走出这个进程去拿外面的东西是 `execute`。
        // 读本地的东西才是 `read`。两者权限不同，「能对外做事」得单独授权。
        &["execute"]
    }

    fn 需人工确认(&self) -> bool {
        // 读网页不改变外面的世界——没有外部副作用，就不用人点头。
        false
    }

    fn 时限(&self) -> Duration {
        self.配置.时限
    }

    fn 执行(&self, 输入: &str) -> Result<String, 通道错误> {
        let 地址 = 归一化地址(输入)?;
        let 客户端 = Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_global(Some(self.配置.时限))
                .timeout_connect(Some(self.配置.时限.min(Duration::from_secs(10))))
                .max_redirects(self.配置.最大重定向)
                .user_agent("v-people/0.1 (local desktop agent)")
                .build(),
        );

        let 响应 = match 客户端.get(&地址).call() {
            Ok(响应) => 响应,
            Err(错误) => {
                return Err(通道错误::Failed {
                    name: 浏览网页工具名.to_string(),
                    reason: 错误.to_string(),
                })
            }
        };

        let 状态 = 响应.status().as_u16();
        let 正文 = match 响应.into_body().read_to_string() {
            Ok(正文) => 正文,
            Err(错误) => {
                return Err(通道错误::Failed {
                    name: 浏览网页工具名.to_string(),
                    reason: 错误.to_string(),
                })
            }
        };

        if !(200..300).contains(&状态) {
            return Err(通道错误::Failed {
                name: 浏览网页工具名.to_string(),
                reason: format!("HTTP {状态}"),
            });
        }

        let 抽出 = 抽取正文(&正文);
        if 抽出.trim().is_empty() {
            return Err(通道错误::Failed {
                name: 浏览网页工具名.to_string(),
                reason: "这个页面里没有抽出正文".to_string(),
            });
        }

        Ok(截断(&抽出, self.配置.最大正文字数))
    }
}

/// 把输入里的地址取出来。
///
/// 输入可能是一整句话（「帮我看看 https://example.com 讲了什么」），
/// 也可能就是一个地址。两种都得认。
pub fn 归一化地址(输入: &str) -> Result<String, 通道错误> {
    let 文本 = 输入.trim();
    let 候选 = 文本
        .split_whitespace()
        .find(|词| 词.starts_with("http://") || 词.starts_with("https://"))
        .unwrap_or(文本)
        .trim_matches(|c: char| c.is_whitespace() || "\"'<>()[]".contains(c));

    if 候选.is_empty() {
        return Err(通道错误::Failed {
            name: 浏览网页工具名.to_string(),
            reason: "没给网址".to_string(),
        });
    }
    if !候选.starts_with("http://") && !候选.starts_with("https://") {
        return Err(通道错误::Failed {
            name: 浏览网页工具名.to_string(),
            reason: format!("不是 http(s) 地址：{候选}"),
        });
    }
    Ok(候选.to_string())
}

/// 从 HTML 里抽出正文。
///
/// **够用就好**：去掉脚本、样式、标签，剩下的空白压掉。
/// 不追求完整 HTML 解析——那要拖一整套解析器进来，而这一层只要
/// 「让模型读到这段话」。
pub fn 抽取正文(html: &str) -> String {
    let mut 正文 = String::with_capacity(html.len());
    // 正在跳过的标签名（script / style）。它们的**内容**也不该留下。
    let mut 跳过内容: Option<&str> = None;
    let mut 剩余 = html;

    while let Some(起) = 剩余.find('<') {
        if 跳过内容.is_none() {
            正文.push_str(&剩余[..起]);
        }
        剩余 = &剩余[起..];

        let 标签结束 = match 剩余.find('>') {
            Some(位) => 位,
            None => {
                // 没有闭合的 '>'：剩下的都是文本
                if 跳过内容.is_none() {
                    正文.push_str(&剩余[1..]);
                }
                break;
            }
        };

        let 标签 = &剩余[1..标签结束];
        let 小写 = 标签.to_ascii_lowercase();
        let 名字 = 小写.split_whitespace().next().unwrap_or("");
        let 名字 = 名字.trim_start_matches('/');

        match 跳过内容 {
            Some(开着) => {
                // 找到同名结束标签就退出跳过态
                if 名字 == 开着 {
                    跳过内容 = None;
                }
            }
            None => {
                if 名字 == "script" || 名字 == "style" {
                    跳过内容 = Some(if 名字 == "script" { "script" } else { "style" });
                } else if 是块级(名字) {
                    // 块级标签之间留换行，否则整页挤成一行
                    正文.push('\n');
                }
            }
        }

        剩余 = &剩余[标签结束 + 1..];
    }

    if 跳过内容.is_none() {
        正文.push_str(剩余);
    }
    压空白(&正文)
}

/// 这个标签是不是块级的（要另起一行）。
fn 是块级(名字: &str) -> bool {
    matches!(
        名字,
        "p" | "div"
            | "br"
            | "li"
            | "ul"
            | "ol"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "tr"
            | "section"
            | "article"
            | "header"
            | "footer"
            | "blockquote"
            | "pre"
            | "table"
    )
}

/// 把连续空白压成单个空格。
fn 压空白(文本: &str) -> String {
    let mut 结果 = String::with_capacity(文本.len());
    let mut 上个是空白 = false;
    for 字符 in 文本.chars() {
        if 字符.is_whitespace() {
            if !上个是空白 && !结果.is_empty() {
                结果.push(' ');
            }
            上个是空白 = true;
        } else {
            结果.push(字符);
            上个是空白 = false;
        }
    }
    结果.trim().to_string()
}

/// 截断到上限，并说明被截了。
fn 截断(文本: &str, 上限: usize) -> String {
    if 文本.chars().count() <= 上限 {
        return 文本.to_string();
    }
    let 截到: String = 文本.chars().take(上限).collect();
    format!("{截到}\n\n（正文太长，已截断）")
}
