//! 用户自定义工具的通道：调一个用户自己填的 HTTP 地址。
//!
//! 依据 `docs/kernel.md` §2.9.1：用户工具**也是执行通道**——走出这个进程，
//! 一样过五道闸（权限、配额、人工确认、超时、审计）。
//!
//! **密钥从环境变量读**：`secret_ref` 存的是**引用**（`env:名字`），
//! 密钥本身不进数据库、不进日志、不进错误信息（`docs/kernel.md` §5.4）。
//! 这里在**执行那一刻**去读环境变量——读不到就报错，不带着空凭据去调。
//!
//! **方法决定要不要人点头**：只读方法（GET）不改外面的世界，
//! 写方法有外部副作用——有外部副作用就得有人点头。

use std::time::Duration;

use ureq::Agent;

use crate::channel::{执行通道, 通道错误};

/// 最多读多少响应正文。超了截断——整页塞进上下文会把它撑爆。
pub const 最大正文字数: usize = 8000;

/// 用户自定义工具的通道。
///
/// 通道是从**用户工具**造出来的：方法、地址、时限与密钥引用都是
/// 用户填的（`vp_domain::skill::user_tool::UserTool`）。
pub struct 用户工具通道 {
    /// 工具标识。通道名就是它。
    tool_id: String,
    /// HTTP 方法。大写。
    method: String,
    /// 地址。
    url: String,
    /// 时限。
    时限: Duration,
    /// 密钥引用（`env:名字`）。空 = 不带凭据。
    密钥引用: Option<String>,
}

impl 用户工具通道 {
    /// 用一个用户工具造一条通道。
    ///
    /// **只取通道要用的几样**：方法、地址、时限、密钥引用。
    /// 名字与说明是给人看的，通道不关心。
    pub fn new(工具: &vp_domain::skill::user_tool::UserTool) -> Self {
        Self {
            tool_id: 工具.tool_id.clone(),
            method: 工具.method.clone(),
            url: 工具.url.clone(),
            时限: Duration::from_secs(工具.timeout_seconds.max(0) as u64),
            密钥引用: 工具.secret_ref.clone(),
        }
    }

    /// 密钥值：按引用去环境变量里取。
    ///
    /// **取不到就报错**：带着空凭据去调，接口会报一个跟真实原因
    /// 无关的错（401），用户会去看接口而不是看配置。
    /// 报错里**只有变量名，没有值**——值不进错误信息。
    fn 取密钥(&self) -> Result<Option<String>, 通道错误> {
        let Some(引用) = self.密钥引用.as_deref() else {
            return Ok(None);
        };
        let 变量名 = 引用
            .strip_prefix(vp_domain::skill::user_tool::密钥引用前缀)
            .unwrap_or(引用)
            .trim();
        match std::env::var(变量名) {
            Ok(值) if !值.trim().is_empty() => {
                // **HTTP 头只收可见 ASCII**：值里有别的字符时，
                // 底层库只说一句「授权头不是字符串」——用户看不懂，
                // 也不知道是自己配的密钥有问题。
                if !值.chars().all(|c| ('!'..='~').contains(&c)) {
                    return Err(通道错误::Failed {
                        name: self.tool_id.clone(),
                        reason: format!(
                            "密钥引用 {引用} 的值里有不能放进 HTTP 头的字符（只能填可见 ASCII）"
                        ),
                    });
                }
                Ok(Some(值))
            }
            _ => Err(通道错误::Failed {
                name: self.tool_id.clone(),
                reason: format!("密钥引用 {引用} 在环境里没有这个变量（或它是空的）"),
            }),
        }
    }
}

impl 执行通道 for 用户工具通道 {
    fn 名称(&self) -> &str {
        &self.tool_id
    }

    fn 权限(&self) -> &[&str] {
        // **执行不是读**：走出这个进程去拿（或者写）外面的东西是 `execute`。
        &["execute"]
    }

    fn 需人工确认(&self) -> bool {
        // **只读的不用点头**：调了不改外面的世界。
        // 写方法有外部副作用——要有人点头（`docs/kernel.md` §2.9.1）。
        !vp_domain::skill::user_tool::只读方法.contains(&self.method.as_str())
    }

    fn 时限(&self) -> Duration {
        self.时限
    }

    fn 执行(&self, 输入: &str) -> Result<String, 通道错误> {
        let 密钥 = self.取密钥()?;
        let 客户端 = Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_global(Some(self.时限))
                .timeout_connect(Some(self.时限.min(Duration::from_secs(10))))
                .user_agent("v-people/0.1 (local desktop agent)")
                .build(),
        );

        let 响应 = match self.method.as_str() {
            "GET" => {
                // GET 没有请求体：输入进查询串。
                带授权(客户端.get(&self.url), 密钥.as_deref())
                    .query("input", 输入)
                    .call()
            }
            "DELETE" => 带授权(客户端.delete(&self.url), 密钥.as_deref()).call(),
            "POST" => 发体(带授权(客户端.post(&self.url), 密钥.as_deref()), 输入),
            "PUT" => 发体(带授权(客户端.put(&self.url), 密钥.as_deref()), 输入),
            "PATCH" => 发体(带授权(客户端.patch(&self.url), 密钥.as_deref()), 输入),
            // 方法是领域层校验过的，走到这里说明有不一致——报清楚，不猜。
            其他 => {
                return Err(通道错误::Failed {
                    name: self.tool_id.clone(),
                    reason: format!("方法 {其他} 不认识"),
                })
            }
        };

        let 响应 = match 响应 {
            Ok(响应) => 响应,
            // **4xx/5xx 要说清是哪个状态码**：ureq 默认把 4xx/5xx
            // 变成错误，错误文案里只有状态码，不带正文。
            Err(ureq::Error::StatusCode(码)) => {
                return Err(通道错误::Failed {
                    name: self.tool_id.clone(),
                    reason: format!("HTTP {码}"),
                })
            }
            Err(错误) => {
                return Err(通道错误::Failed {
                    name: self.tool_id.clone(),
                    reason: 错误.to_string(),
                })
            }
        };

        let 状态 = 响应.status().as_u16();
        let 正文 = match 响应.into_body().read_to_string() {
            Ok(正文) => 正文,
            Err(错误) => {
                return Err(通道错误::Failed {
                    name: self.tool_id.clone(),
                    reason: 错误.to_string(),
                })
            }
        };

        if !(200..300).contains(&状态) {
            return Err(通道错误::Failed {
                name: self.tool_id.clone(),
                reason: format!("HTTP {状态}"),
            });
        }

        Ok(截断(&正文, 最大正文字数))
    }
}

/// 这个输入像不像 JSON。
///
/// 像就按 JSON 发（接口多半要 JSON），不像就按纯文本发——
/// 发一个解析不了的 JSON，接口报的是格式错，看不出是平台发错了。
fn 看起来像json(输入: &str) -> bool {
    let 文本 = 输入.trim();
    文本.starts_with('{') || 文本.starts_with('[')
}

/// 给请求挂上授权头。
///
/// **没有密钥就不挂**：挂一个空的 `Authorization` 会让接口报 401，
/// 看不出是平台没配凭据还是密钥本身不对。
fn 带授权<B>(
    请求: ureq::RequestBuilder<B>,
    密钥: Option<&str>,
) -> ureq::RequestBuilder<B> {
    match 密钥 {
        Some(值) => 请求.header("Authorization", &format!("Bearer {值}")),
        None => 请求,
    }
}

/// 发一个带请求体的请求。
///
/// **能解析成 JSON 就按 JSON 发**，不能就按纯文本发。
///
/// **发的是原文**：解析只用来判断「这是不是 JSON」，
/// 不用它重新序列化一遍——重新序列化会把用户的字节改了
/// （缩进、键序），接口收到的东西就不是用户写的东西了。
fn 发体(
    请求: ureq::RequestBuilder<ureq::typestate::WithBody>,
    输入: &str,
) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    if 看起来像json(输入) && serde_json::from_str::<serde_json::Value>(输入).is_ok() {
        请求
            .header("Content-Type", "application/json; charset=utf-8")
            .send(输入)
    } else {
        请求.send(输入)
    }
}

/// 截断到上限，并说明被截了。
fn 截断(文本: &str, 上限: usize) -> String {
    if 文本.chars().count() <= 上限 {
        return 文本.to_string();
    }
    let 截到: String = 文本.chars().take(上限).collect();
    format!("{截到}\n\n（正文太长，已截断）")
}
