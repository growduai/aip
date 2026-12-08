//! 微信公众号通道：把文章写进公众号草稿箱。
//!
//! 依据 `docs/kernel.md` §2.9.1：这是**有外部副作用**的通道——写进草稿箱
//! 就会占用公众号的草稿配额，用户在公众号后台能看见。所以它**必须**
//! 有人点头（`需人工确认` 为真），确认闸没就绪时跑不了。
//!
//! **只写草稿，不群发**：群发是不可逆的，撤不回。发不发由用户自己在
//! 公众号后台决定——v-people 负责把内容准备好摆进去。
//!
//! **踩过的坑**（都不是文档写的那样）：
//!
//! - 取 token 的参数是 `secret`，不是 `appsecret`（用错报 41004）
//! - access_token 放 query，不放 body（放错报 41001）
//! - `draft/update` 会被 WAF 拦（HTTP 501，返回 HTML 不是 JSON）——
//!   所以这里只用 `draft/add`，要改就删了重建

use std::time::Duration;

use ureq::Agent;

use crate::channel::{执行通道, 通道错误};

/// 微信公众号通道的工具名。
///
/// **名字只有一处**：定义在 `vp_domain::skill::tool`（注册表与内置目录
/// 都从那儿取），这里只是把它带出来。
pub use vp_domain::skill::tool::微信公众号工具名;

/// 微信公众号的限额：标题、正文、摘要各能有多长。
///
/// **数字只有一处**：从 aid 仓的 `platforms/wechat/capability.toml` 读
/// （读它的是 `vp_application::services::channels::wechat::读限额`）。
/// **平台不自己写死这几个数**——微信的编辑器改了就跟着改，
/// 写死一份就是又造一个漂移源。
///
/// **按字符算**（与 aid 那边一致：Python 的 `len` 也是按字符，
/// 不是按字节——一个汉字算一个）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct 微信限额 {
    /// 标题上限。
    pub 标题上限: usize,
    /// 正文上限。
    pub 正文上限: usize,
    /// 摘要上限。
    pub 摘要上限: usize,
}

/// 微信公众号配置。
#[derive(Debug, Clone)]
pub struct 微信配置 {
    /// 公众号的 AppID。
    pub app_id: String,
    /// 公众号的 AppSecret。
    ///
    /// **不进数据库、不进日志**——从凭据文件或钥匙串读，构造时给进来。
    pub app_secret: String,
    /// 封面素材的 media_id。
    ///
    /// 草稿必须有封面（微信的 `draft/add` 要求 `thumb_media_id`）。
    /// 用户在公众号后台上传一次封面，把 media_id 配进来。
    pub thumb_media_id: String,
    /// 接口基址。默认是微信官方的。
    pub api_base: String,
    /// 微信的限额：照 aid 声明的能力来。
    ///
    /// **必填**：没有限额就不知道文章合不合格——
    /// 与其发出去让微信报一个看不懂的错，不如自己先拦下来。
    pub 限额: 微信限额,
}

impl 微信配置 {
    /// 用官方基址造一个配置。
    ///
    /// **限额是必填的**：它不是可有可无的调优项——
    /// 少了它，平台就说不清一篇文章能不能发进草稿箱。
    pub fn new(
        app_id: impl Into<String>,
        app_secret: impl Into<String>,
        thumb_media_id: impl Into<String>,
        限额: 微信限额,
    ) -> Self {
        Self {
            app_id: app_id.into(),
            app_secret: app_secret.into(),
            thumb_media_id: thumb_media_id.into(),
            api_base: "https://api.weixin.qq.com".to_string(),
            限额,
        }
    }
}

/// 一篇文章的正文。
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct 微信文章 {
    /// 标题。
    pub title: String,
    /// 正文。可以是纯文本（会被包成段落）或已经是 HTML。
    pub content: String,
    /// 作者。留空就不写。
    #[serde(default)]
    pub author: Option<String>,
    /// 摘要。留空就用正文的头一段。
    #[serde(default)]
    pub digest: Option<String>,
}

/// 微信公众号通道。
///
/// **只写草稿，不群发。**
pub struct 微信公众号通道 {
    配置: 微信配置,
    客户端: Agent,
}

impl 微信公众号通道 {
    /// 造一个通道。
    pub fn new(配置: 微信配置) -> Self {
        let 客户端 = Agent::new_with_config(
            ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(30)))
                .timeout_connect(Some(Duration::from_secs(10)))
                .user_agent("v-people/0.1 (local desktop agent)")
                .build(),
        );
        Self { 配置, 客户端 }
    }

    /// 取 access_token。
    ///
    /// **两个坑**：参数是 `secret` 不是 `appsecret`；access_token 放 query。
    fn 取令牌(&self) -> Result<String, 通道错误> {
        let 地址 = format!(
            "{}/cgi-bin/token?grant_type=client_credential&appid={}&secret={}",
            self.配置.api_base, self.配置.app_id, self.配置.app_secret
        );
        let 正文 = self
            .客户端
            .get(&地址)
            .call()
            .map_err(|错误| 通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: format!("取 access_token 失败：{错误}"),
            })?
            .into_body()
            .read_to_string()
            .map_err(|错误| 通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: 错误.to_string(),
            })?;

        let 值: serde_json::Value = serde_json::from_str(&正文).map_err(|错误| 通道错误::Failed {
            name: 微信公众号工具名.to_string(),
            reason: format!("access_token 响应不是 JSON：{错误}"),
        })?;

        if let Some(错误码) = 值.get("errcode").and_then(|v| v.as_i64()) {
            let 说明 = 值
                .get("errmsg")
                .and_then(|v| v.as_str())
                .unwrap_or("没说为什么");
            return Err(通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: format!("微信返回错误 {错误码}：{说明}"),
            });
        }

        值.get("access_token")
            .and_then(|v| v.as_str())
            .filter(|t| !t.is_empty())
            .map(|t| t.to_string())
            .ok_or_else(|| 通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: "微信没给 access_token".to_string(),
            })
    }

    /// 新建一篇草稿。
    ///
    /// **只用 `draft/add`**：`draft/update` 会被 WAF 拦（HTTP 501，
    /// 返回的是 HTML 错误页不是 JSON），要改就删了重建。
    ///
    /// **进来的时候本地项已经查过**（调用方查的封面、限额）：这里的错
    /// 都是「请求可能已经发出去了」，调用方会把它报成「结果未知」。
    fn 建草稿(&self, 文章: &微信文章, 令牌: &str) -> Result<String, 通道错误> {
        // 调用方查过非空；这里再取一次，不要 `unwrap`。
        let 封面 = self.配置.thumb_media_id.trim();

        let 载荷 = serde_json::json!({
            "articles": [{
                "title": 文章.title,
                "author": 文章.author.clone().unwrap_or_default(),
                // **摘要到这里已经有了**（`按限额核` 按上限裁好才轮到这儿）。
                "digest": 文章.digest.clone().unwrap_or_default(),
                "content": 正文转html(&文章.content),
                "thumb_media_id": 封面,
                "need_open_comment": 0,
                "only_fans_can_comment": 0,
            }]
        });

        let 地址 = format!(
            "{}/cgi-bin/draft/add?access_token={}",
            self.配置.api_base, 令牌
        );
        let 响应 = self
            .客户端
            .post(&地址)
            .send_json(载荷)
            .map_err(|错误| 通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: format!("建草稿失败：{错误}"),
            })?;

        let 状态 = 响应.status().as_u16();
        let 正文 = 响应
            .into_body()
            .read_to_string()
            .map_err(|错误| 通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: 错误.to_string(),
            })?;

        // WAF 会返回 HTML 错误页（HTTP 501）——不是 JSON，要说清楚。
        if !(200..300).contains(&状态) {
            return Err(通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: format!("微信返回 HTTP {状态}：{}", 截断(&正文, 200)),
            });
        }

        let 值: serde_json::Value = serde_json::from_str(&正文).map_err(|错误| 通道错误::Failed {
            name: 微信公众号工具名.to_string(),
            reason: format!("草稿响应不是 JSON（可能被 WAF 拦了）：{错误}"),
        })?;

        if let Some(错误码) = 值.get("errcode").and_then(|v| v.as_i64()) {
            let 说明 = 值
                .get("errmsg")
                .and_then(|v| v.as_str())
                .unwrap_or("没说为什么");
            return Err(通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: format!("微信返回错误 {错误码}：{说明}"),
            });
        }

        值.get("media_id")
            .and_then(|v| v.as_str())
            .map(|m| m.to_string())
            .ok_or_else(|| 通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: "微信没给草稿的 media_id".to_string(),
            })
    }
}

impl 执行通道 for 微信公众号通道 {
    fn 名称(&self) -> &str {
        微信公众号工具名
    }

    fn 权限(&self) -> &[&str] {
        // 发布：往外面的系统写东西，是最重的一档权限。
        &["publish"]
    }

    fn 需人工确认(&self) -> bool {
        // 写进草稿箱就是外部副作用——用户得点头。
        true
    }

    fn 时限(&self) -> Duration {
        Duration::from_secs(30)
    }

    fn 执行(&self, 输入: &str) -> Result<String, 通道错误> {
        // 先按 JSON 读一遍，再逐项检查——这样缺哪一项就说哪一项，
        // 而不是甩一句 serde 的英文。
        let 值: serde_json::Value = serde_json::from_str(输入.trim()).map_err(|错误| {
            通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: format!("文章格式不对（要 JSON，带 title 与 content）：{错误}"),
            }
        })?;
        let 标题 = 值.get("title").and_then(|v| v.as_str()).unwrap_or("");
        let 正文 = 值.get("content").and_then(|v| v.as_str()).unwrap_or("");
        if 标题.trim().is_empty() {
            return Err(通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: "文章没有标题".to_string(),
            });
        }
        if 正文.trim().is_empty() {
            return Err(通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: "文章没有正文".to_string(),
            });
        }
        let 文章 = 微信文章 {
            title: 标题.to_string(),
            content: 正文.to_string(),
            author: 值.get("author").and_then(|v| v.as_str()).map(|s| s.to_string()),
            digest: 值.get("digest").and_then(|v| v.as_str()).map(|s| s.to_string()),
        };

        // **先按限额核，再碰网络**：超限的文章发出去，
        // 微信只会回一个看不懂的错码，用户还得自己去猜是哪儿超了。
        let 文章 = 按限额核(&文章, &self.配置.限额).map_err(|理由| 通道错误::Failed {
            name: 微信公众号工具名.to_string(),
            reason: 理由,
        })?;

        // **封面也在碰网络之前查**：没有封面微信会拒——说清楚是缺什么，
        // 别让人对着错误码猜；而且这一笔还没往外发，报「失败」是准确的
        // （不是「结果未知」）。
        if self.配置.thumb_media_id.trim().is_empty() {
            return Err(通道错误::Failed {
                name: 微信公众号工具名.to_string(),
                reason: "没有封面素材：在公众号后台上传一次封面，把 media_id 配进凭据".to_string(),
            });
        }

        // **取令牌与建草稿两笔分开记**（`docs/kernel.md` §2.9.1）。
        //
        // 进程可能在两笔中间被杀，网络可能断。**建草稿这笔一旦请求到了
        // 微信，本地怎么报错都收不回来**——所以它失败要留成「未知」：
        // 可能是没发出去，也可能是发完了回信没收到。报成 `Failed` 会让
        // 调用方以为没发，用户再点一次就是同一篇草稿建两遍
        // （微信没有草稿的去重键）。
        //
        // 取令牌失败时草稿一笔都没动，报 `Failed` 是准确的。
        let 令牌 = self.取令牌()?;
        let 草稿标识 = match self.建草稿(&文章, &令牌) {
            Ok(标识) => 标识,
            Err(错误) => {
                return Ok(serde_json::json!({
                    "status": "unknown",
                    "message": format!("草稿这笔没记下结果：{错误}"),
                })
                .to_string());
            }
        };
        Ok(format!(
            "已写进公众号草稿箱：{}\n\n（草稿还在草稿箱里，发不发由你在公众号后台决定。）",
            草稿标识
        ))
    }
}

/// 按限额核一遍文章：超了就说清超了多少，摘要按上限裁好。
///
/// **标题超限就报错，不悄悄裁**：标题是文章的门面，
/// 裁掉一半再发出去，用户看到的是另一个标题。
///
/// **摘要按上限裁**：裁的时候**省略号算在上限里**——
/// 微信按字符数收摘要，多出一个字符就是「摘要超长」，草稿建不出来。
///
/// **正文超限就报错**：正文超了一档的容量，
/// 平台不会替用户裁半篇文章——那发出去的是残篇。
pub fn 按限额核(文章: &微信文章, 限额: &微信限额) -> Result<微信文章, String> {
    let 标题长 = 文章.title.chars().count();
    if 标题长 > 限额.标题上限 {
        return Err(format!(
            "标题 {标题长} 字，微信的上限是 {} 字——先把标题改短",
            限额.标题上限
        ));
    }
    let 正文长 = 文章.content.chars().count();
    if 正文长 > 限额.正文上限 {
        return Err(format!(
            "正文 {正文长} 字，微信这一档的容量是 {} 字——先把文章拆短",
            限额.正文上限
        ));
    }
    let 摘要 = match &文章.digest {
        Some(摘要) => 截断(摘要, 限额.摘要上限),
        None => 摘要(文章, 限额.摘要上限),
    };
    Ok(微信文章 {
        title: 文章.title.clone(),
        content: 文章.content.clone(),
        author: 文章.author.clone(),
        digest: Some(摘要),
    })
}

/// 正文转 HTML。
///
/// 微信的 `content` 收 HTML。纯文本按空行分段包成 `<p>`；
/// 已经带标签的（`<p`、`<h`、`<img`）就当 HTML 原样用。
fn 正文转html(正文: &str) -> String {
    let 文本 = 正文.trim();
    if 文本.contains("<p")
        || 文本.contains("<h")
        || 文本.contains("<img")
        || 文本.contains("<section")
    {
        return 文本.to_string();
    }
    文本
        .split("\n\n")
        .filter(|段| !段.trim().is_empty())
        .map(|段| {
            let 换好 = 段.trim().replace('\n', "<br/>");
            format!("<p>{换好}</p>")
        })
        .collect::<Vec<String>>()
        .join("")
}

/// 取摘要：正文头一段，最多 `上限` 字。
fn 摘要(文章: &微信文章, 上限: usize) -> String {
    let 头 = 文章
        .content
        .trim()
        .split("\n\n")
        .next()
        .unwrap_or("")
        .trim();
    截断(头, 上限)
}

/// 截断到上限并说明被截了。
///
/// **省略号算在上限里**：截出 `上限 - 1` 个字再加省略号，
/// 正好 `上限` 个——微信按字符数收摘要，
/// 多出一个字符就是「摘要超长」，草稿建不出来。
fn 截断(文本: &str, 上限: usize) -> String {
    if 文本.chars().count() <= 上限 {
        return 文本.to_string();
    }
    if 上限 == 0 {
        return String::new();
    }
    let 截到: String = 文本.chars().take(上限 - 1).collect();
    format!("{截到}…")
}
